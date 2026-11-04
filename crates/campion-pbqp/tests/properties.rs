//! Property and metamorphic tests on generated instances.
//!
//! The metamorphic tests compare optima exactly, so they use `i64` and an
//! `f64` scale whose sums do not round.

use campion_core::{Cost, Limits, Outcome, SolutionChecker, Status};
use campion_pbqp::generators::{Uniform, uniform};
use campion_pbqp::{Assignment, Instance, NodeId, brute_force};
use proptest::prelude::*;

const MAX_DRAW: i64 = 40;

fn parameters() -> impl Strategy<Value = Uniform> {
    (1..=6_usize, 1..=4_usize, 0..=100_u32, 0..=40_u32).prop_map(
        |(nodes, max_options, edge_percent, forbidden_percent)| Uniform {
            nodes,
            max_options,
            edge_percent,
            forbidden_percent,
            max_magnitude: MAX_DRAW as u32,
        },
    )
}

fn whole(draw: i64) -> i64 {
    draw
}

/// Costs in eighths, whose sums are exact in `f64`.
fn eighths(draw: i64) -> f64 {
    draw as f64 / 8.0
}

/// Costs in tenths, whose sums round in `f64`.
fn tenths(draw: i64) -> f64 {
    draw as f64 / 10.0
}

/// Lists every assignment, without the solver's enumeration.
fn all_assignments<C: Cost>(instance: &Instance<C>) -> Vec<Assignment> {
    let mut assignments = vec![vec![]];
    for index in 0..instance.node_count() {
        let options = 0..instance.domain_size(NodeId::new(index));
        assignments = assignments
            .iter()
            .flat_map(|prefix: &Assignment| options.clone().map(|option| [prefix.as_slice(), &[option]].concat()))
            .collect();
    }
    assignments
}

/// Returns the lowest cost the checker gives any assignment, or `None` if it
/// rejects them all.
fn checked_optimum<C: Cost>(instance: &Instance<C>) -> Option<C> {
    all_assignments(instance)
        .iter()
        .filter_map(|assignment| instance.recompute_cost(assignment).ok())
        .reduce(|lowest, cost| if cost < lowest { cost } else { lowest })
}

/// Solves to completion and returns the optimum, after checking it.
fn optimum<C: Cost>(instance: &Instance<C>) -> Option<C> {
    match brute_force::solve(instance, Limits::default()).unwrap().outcome {
        Outcome::Optimal(solution) => {
            instance.check(&solution).unwrap();
            Some(solution.cost())
        }
        Outcome::Infeasible => None,
        outcome => panic!("an unlimited solve ended with {:?}", outcome.status()),
    }
}

fn assert_solver_and_checker_agree<C: Cost>(instance: &Instance<C>) {
    assert_eq!(optimum(instance), checked_optimum(instance));
}

fn assert_limited_solve_claims_only_what_it_established<C: Cost>(instance: &Instance<C>, nodes: u64) {
    let limits = Limits {
        nodes: Some(nodes),
        ..Limits::default()
    };
    let report = brute_force::solve(instance, limits).unwrap();
    let assignments = all_assignments(instance).len() as u64;
    let optimum = checked_optimum(instance);

    assert_eq!(report.statistics.nodes, nodes.min(assignments));
    match report.outcome.status() {
        Status::Optimal | Status::Infeasible => assert!(nodes >= assignments),
        Status::Feasible | Status::Unknown => assert!(nodes < assignments),
    }
    if let Some(solution) = report.outcome.solution() {
        instance.check(solution).unwrap();
        assert!(optimum.unwrap() <= solution.cost());
    }
    if report.outcome.status() == Status::Optimal {
        assert_eq!(report.outcome.lower_bound(), optimum);
    }
}

/// The original tables of an instance, in a form that tests can transform and
/// build again.
#[derive(Clone)]
struct Tables<C> {
    nodes: Vec<Vec<C>>,
    edges: Vec<EdgeTable<C>>,
}

#[derive(Clone)]
struct EdgeTable<C> {
    first: usize,
    second: usize,
    rows: usize,
    cols: usize,
    costs: Vec<C>,
}

impl<C: Cost> EdgeTable<C> {
    fn cost(&self, row: usize, col: usize) -> C {
        self.costs[row * self.cols + col]
    }
}

impl<C: Cost> Tables<C> {
    fn of(instance: &Instance<C>) -> Self {
        let nodes = instance
            .nodes()
            .iter()
            .map(|node| instance.vector(node.original_costs()).to_vec())
            .collect();
        let edges = instance
            .edges()
            .iter()
            .map(|edge| {
                let matrix = instance.matrix(edge.original_matrix());
                EdgeTable {
                    first: edge.first().index(),
                    second: edge.second().index(),
                    rows: matrix.rows(),
                    cols: matrix.cols(),
                    costs: matrix.costs().to_vec(),
                }
            })
            .collect();
        Self { nodes, edges }
    }

    fn build(&self) -> Instance<C> {
        let mut builder = Instance::builder();
        let nodes: Vec<NodeId> = self
            .nodes
            .iter()
            .map(|costs| builder.add_node(costs.clone()).unwrap())
            .collect();
        for edge in &self.edges {
            let matrix = builder.add_matrix(edge.rows, edge.cols, edge.costs.clone()).unwrap();
            builder.add_edge(nodes[edge.first], nodes[edge.second], matrix).unwrap();
        }
        builder.build().unwrap()
    }
}

/// Returns a number that depends on `salt` and `index`, in `-20..=20`.
fn salted_draw(salt: u64, index: usize) -> i64 {
    (scrambled(salt, index) % 41) as i64 - 20
}

/// Returns `0..len` in an order that depends on `salt`.
fn shuffled(len: usize, salt: u64) -> Vec<usize> {
    let mut order: Vec<usize> = (0..len).collect();
    order.sort_by_key(|&index| scrambled(salt, index));
    order
}

fn scrambled(salt: u64, index: usize) -> u64 {
    (index as u64 + 1)
        .wrapping_mul(salt | 1)
        .rotate_left(32)
        .wrapping_mul(0x9e37_79b9_7f4a_7c15)
}

/// Renumbers the nodes and the options of each node.
fn relabelled<C: Cost>(tables: &Tables<C>, salt: u64) -> Tables<C> {
    let old_node_at = shuffled(tables.nodes.len(), salt);
    let mut new_node_of = vec![0; tables.nodes.len()];
    for (new, &old) in old_node_at.iter().enumerate() {
        new_node_of[old] = new;
    }
    let old_option_at: Vec<Vec<usize>> = (0..tables.nodes.len())
        .map(|node| shuffled(tables.nodes[node].len(), salt.wrapping_add(node as u64 + 1)))
        .collect();

    let nodes = old_node_at
        .iter()
        .map(|&old| {
            old_option_at[old]
                .iter()
                .map(|&option| tables.nodes[old][option])
                .collect()
        })
        .collect();
    let edges = tables
        .edges
        .iter()
        .map(|edge| {
            let (old_rows, old_cols) = (&old_option_at[edge.first], &old_option_at[edge.second]);
            EdgeTable {
                first: new_node_of[edge.first],
                second: new_node_of[edge.second],
                costs: old_rows
                    .iter()
                    .flat_map(|&row| old_cols.iter().map(move |&col| edge.cost(row, col)))
                    .collect(),
                ..*edge
            }
        })
        .collect();
    Tables { nodes, edges }
}

fn with_constant_on_node<C: Cost>(tables: &Tables<C>, node: usize, constant: C) -> Tables<C> {
    let mut changed = tables.clone();
    for cost in &mut changed.nodes[node] {
        *cost = cost.plus(constant);
    }
    changed
}

fn with_constant_on_edge<C: Cost>(tables: &Tables<C>, edge: usize, constant: C) -> Tables<C> {
    let mut changed = tables.clone();
    for cost in &mut changed.edges[edge].costs {
        *cost = cost.plus(constant);
    }
    changed
}

/// Replaces each edge with two parallel edges whose matrices add up to it.
fn with_split_edges<C: Cost>(tables: &Tables<C>, salt: u64, scale: fn(i64) -> C) -> Tables<C> {
    let edges = tables
        .edges
        .iter()
        .flat_map(|edge| {
            let parts: Vec<C> = (0..edge.costs.len())
                .map(|index| scale(salted_draw(salt, index)))
                .collect();
            let rests = edge
                .costs
                .iter()
                .zip(&parts)
                .map(|(&cost, &part)| cost.minus(part))
                .collect();
            [EdgeTable { costs: parts, ..*edge }, EdgeTable { costs: rests, ..*edge }]
        })
        .collect();
    Tables {
        nodes: tables.nodes.clone(),
        edges,
    }
}

/// Gives each edge with its endpoints swapped and its matrix transposed.
fn with_transposed_edges<C: Cost>(tables: &Tables<C>) -> Tables<C> {
    let edges = tables
        .edges
        .iter()
        .map(|edge| EdgeTable {
            first: edge.second,
            second: edge.first,
            rows: edge.cols,
            cols: edge.rows,
            costs: (0..edge.cols)
                .flat_map(|col| (0..edge.rows).map(move |row| edge.cost(row, col)))
                .collect(),
        })
        .collect();
    Tables {
        nodes: tables.nodes.clone(),
        edges,
    }
}

fn assert_relabelling_keeps_the_optimum<C: Cost>(instance: &Instance<C>, salt: u64) {
    let changed = relabelled(&Tables::of(instance), salt).build();
    assert_eq!(optimum(&changed), optimum(instance));
}

fn assert_node_constant_shifts_the_optimum<C: Cost>(instance: &Instance<C>, salt: u64, scale: fn(i64) -> C) {
    let tables = Tables::of(instance);
    let node = salt as usize % tables.nodes.len();
    let constant = scale(salted_draw(salt, 0));
    let changed = with_constant_on_node(&tables, node, constant).build();
    assert_eq!(optimum(&changed), optimum(instance).map(|cost| cost.plus(constant)));
}

fn assert_edge_constant_shifts_the_optimum<C: Cost>(instance: &Instance<C>, salt: u64, scale: fn(i64) -> C) {
    let tables = Tables::of(instance);
    if tables.edges.is_empty() {
        return;
    }
    let edge = salt as usize % tables.edges.len();
    let constant = scale(salted_draw(salt, 0));
    let changed = with_constant_on_edge(&tables, edge, constant).build();
    assert_eq!(optimum(&changed), optimum(instance).map(|cost| cost.plus(constant)));
}

fn assert_splitting_edges_keeps_the_optimum<C: Cost>(instance: &Instance<C>, salt: u64, scale: fn(i64) -> C) {
    let changed = with_split_edges(&Tables::of(instance), salt, scale).build();
    assert_eq!(changed.edge_count(), 2 * instance.edge_count());
    assert_eq!(optimum(&changed), optimum(instance));
}

fn assert_transposing_edges_keeps_the_optimum<C: Cost>(instance: &Instance<C>) {
    let changed = with_transposed_edges(&Tables::of(instance)).build();
    assert_eq!(optimum(&changed), optimum(instance));
}

proptest! {
    #[test]
    fn solver_and_checker_agree_for_i64(parameters in parameters(), seed: u64) {
        assert_solver_and_checker_agree(&uniform(&parameters, seed, whole).unwrap());
    }

    #[test]
    fn solver_and_checker_agree_for_f64(parameters in parameters(), seed: u64) {
        assert_solver_and_checker_agree(&uniform(&parameters, seed, tenths).unwrap());
    }

    #[test]
    fn a_limited_solve_claims_only_what_it_established_for_i64(
        parameters in parameters(),
        seed: u64,
        nodes in 0..80_u64,
    ) {
        let instance = uniform(&parameters, seed, whole).unwrap();
        assert_limited_solve_claims_only_what_it_established(&instance, nodes);
    }

    #[test]
    fn a_limited_solve_claims_only_what_it_established_for_f64(
        parameters in parameters(),
        seed: u64,
        nodes in 0..80_u64,
    ) {
        let instance = uniform(&parameters, seed, tenths).unwrap();
        assert_limited_solve_claims_only_what_it_established(&instance, nodes);
    }

    #[test]
    fn relabelling_keeps_the_optimum_for_i64(parameters in parameters(), seed: u64, salt: u64) {
        assert_relabelling_keeps_the_optimum(&uniform(&parameters, seed, whole).unwrap(), salt);
    }

    #[test]
    fn relabelling_keeps_the_optimum_for_f64(parameters in parameters(), seed: u64, salt: u64) {
        assert_relabelling_keeps_the_optimum(&uniform(&parameters, seed, eighths).unwrap(), salt);
    }

    #[test]
    fn a_node_constant_shifts_the_optimum_for_i64(parameters in parameters(), seed: u64, salt: u64) {
        assert_node_constant_shifts_the_optimum(&uniform(&parameters, seed, whole).unwrap(), salt, whole);
    }

    #[test]
    fn a_node_constant_shifts_the_optimum_for_f64(parameters in parameters(), seed: u64, salt: u64) {
        assert_node_constant_shifts_the_optimum(&uniform(&parameters, seed, eighths).unwrap(), salt, eighths);
    }

    #[test]
    fn an_edge_constant_shifts_the_optimum_for_i64(parameters in parameters(), seed: u64, salt: u64) {
        assert_edge_constant_shifts_the_optimum(&uniform(&parameters, seed, whole).unwrap(), salt, whole);
    }

    #[test]
    fn an_edge_constant_shifts_the_optimum_for_f64(parameters in parameters(), seed: u64, salt: u64) {
        assert_edge_constant_shifts_the_optimum(&uniform(&parameters, seed, eighths).unwrap(), salt, eighths);
    }

    #[test]
    fn splitting_edges_keeps_the_optimum_for_i64(parameters in parameters(), seed: u64, salt: u64) {
        assert_splitting_edges_keeps_the_optimum(&uniform(&parameters, seed, whole).unwrap(), salt, whole);
    }

    #[test]
    fn splitting_edges_keeps_the_optimum_for_f64(parameters in parameters(), seed: u64, salt: u64) {
        assert_splitting_edges_keeps_the_optimum(&uniform(&parameters, seed, eighths).unwrap(), salt, eighths);
    }

    #[test]
    fn transposing_edges_keeps_the_optimum_for_i64(parameters in parameters(), seed: u64) {
        assert_transposing_edges_keeps_the_optimum(&uniform(&parameters, seed, whole).unwrap());
    }

    #[test]
    fn transposing_edges_keeps_the_optimum_for_f64(parameters in parameters(), seed: u64) {
        assert_transposing_edges_keeps_the_optimum(&uniform(&parameters, seed, eighths).unwrap());
    }
}
