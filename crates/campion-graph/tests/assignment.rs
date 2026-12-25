//! The public behaviour of minimum-cost assignment, its checkers and its oracle.

use std::error::Error;

use campion_core::{CheckError, Cost, Solution, SolutionChecker};
use campion_graph::assignment::{
    Assignment, AssignmentError, AssignmentOutcome, AssignmentStatus, AssignmentWorkspace, DenseAssignment,
    DenseAssignmentWorkspace, DenseInstance, Instance, UnknownNode, Violation, dense_minimum_assignment,
    minimum_assignment,
};
use campion_graph::brute_force::{BruteForceError, MAX_ASSIGNMENT_NODES, assignment_cost, dense_assignment_cost};
use campion_graph::generators::{RandomBipartite, fill_weights, random_bipartite};
use campion_graph::{EdgeId, Graph, NodeId, Sides, SidesError};
use campion_testkit::{best_accepted_cost, property_config, scrambled, shuffled};
use proptest::prelude::*;

const FORBIDDEN: i64 = i64::MAX;

fn edges(ids: &[u32]) -> Vec<EdgeId> {
    ids.iter().copied().map(EdgeId::new).collect()
}

fn nodes(ids: &[u32]) -> Vec<NodeId> {
    ids.iter().copied().map(NodeId::new).collect()
}

fn node(id: u32) -> NodeId {
    NodeId::new(id)
}

fn graph(node_count: u32, ends: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = ends.iter().copied().unzip();
    Graph::from_edges(node_count, &sources, &targets).unwrap()
}

/// A square of two left nodes, 0 and 1, and two right nodes, 2 and 3.
fn square() -> (Graph, Sides) {
    let graph = graph(4, &[(0, 2), (0, 3), (1, 2), (1, 3)]);
    let sides = Sides::new(&graph, vec![false, false, true, true]).unwrap();
    (graph, sides)
}

/// One left node, 0, with an edge to each of the right nodes 1 and 2.
fn fork() -> (Graph, Sides) {
    let graph = graph(3, &[(0, 1), (0, 2)]);
    let sides = Sides::new(&graph, vec![false, true, true]).unwrap();
    (graph, sides)
}

fn optimal_sparse<C: Cost + Copy>(graph: &Graph, sides: &Sides, costs: &[C]) -> Assignment<C> {
    match minimum_assignment(graph, sides, costs).unwrap() {
        AssignmentOutcome::Optimal(found) => found,
        AssignmentOutcome::Infeasible { violator } => panic!("infeasible with violator {violator:?}"),
    }
}

fn optimal_dense<C: Cost + Copy>(rows: u32, columns: u32, costs: &[C]) -> DenseAssignment<C> {
    match dense_minimum_assignment(rows, columns, costs).unwrap() {
        AssignmentOutcome::Optimal(found) => found,
        AssignmentOutcome::Infeasible { violator } => panic!("infeasible with violator {violator:?}"),
    }
}

/// A row-major cost matrix.
#[derive(Debug, Clone)]
struct Matrix<C> {
    rows: u32,
    columns: u32,
    costs: Vec<C>,
}

impl<C: Cost + Copy> Matrix<C> {
    fn instance(&self) -> DenseInstance<'_, C> {
        DenseInstance::new(self.rows, self.columns, &self.costs).unwrap()
    }

    fn solve(&self) -> AssignmentOutcome<DenseAssignment<C>> {
        dense_minimum_assignment(self.rows, self.columns, &self.costs).unwrap()
    }

    fn map<D>(&self, convert: impl Fn(C) -> D) -> Matrix<D> {
        Matrix {
            rows: self.rows,
            columns: self.columns,
            costs: self.costs.iter().copied().map(convert).collect(),
        }
    }
}

/// A graph split by sides, with its costs.
#[derive(Debug, Clone)]
struct Bipartite {
    graph: Graph,
    sides: Sides,
    costs: Vec<i64>,
}

impl Bipartite {
    fn instance(&self) -> Instance<'_, i64> {
        Instance::new(&self.graph, &self.sides, &self.costs).unwrap()
    }

    fn solve(&self) -> AssignmentOutcome<Assignment<i64>> {
        minimum_assignment(&self.graph, &self.sides, &self.costs).unwrap()
    }
}

/// Returns a cost for `index`, a forbidden one about one time in four. The spread
/// is sometimes zero or one, so that ties are common and all-equal costs occur.
fn cost_from(seed: u64, index: usize) -> i64 {
    let spread = [0, 1, 20, 20][(scrambled(seed, 0) % 4) as usize];
    let draw = scrambled(seed, index + 1);
    if draw.is_multiple_of(4) {
        return FORBIDDEN;
    }
    ((draw / 4) % (2 * spread + 1)) as i64 - spread as i64
}

/// A wide, tall or square matrix of up to six rows and columns. The properties and
/// [`every_kind_of_result_occurs`] draw from this one distribution.
fn matrix_from(seed: u64) -> Matrix<i64> {
    let rows = (scrambled(seed, 1000) % 7) as u32;
    let columns = (scrambled(seed, 1001) % 7) as u32;
    Matrix {
        rows,
        columns,
        costs: (0..(rows * columns) as usize)
            .map(|index| cost_from(seed, index))
            .collect(),
    }
}

/// A multigraph with parallel edges, self-loops, isolated nodes and side ids that
/// interleave, small enough for the oracle.
fn bipartite_from(seed: u64) -> Bipartite {
    let node_count = (scrambled(seed, 2000) % 11) as u32;
    let is_right: Vec<bool> = (0..node_count)
        .map(|index| scrambled(seed, 2001 + index as usize).is_multiple_of(2))
        .collect();
    let side = |right: bool| -> Vec<u32> { (0..node_count).filter(|&n| is_right[n as usize] == right).collect() };
    let (lefts, rights) = (side(false), side(true));
    let pick = |choices: &[u32], salt: u64| choices[(salt % choices.len() as u64) as usize];

    let mut ends = Vec::new();
    for index in 0..(scrambled(seed, 2100) % 25) as usize {
        let (first, second) = (scrambled(seed, 2200 + index), scrambled(seed, 2300 + index));
        if second.is_multiple_of(8) && node_count > 0 {
            let loop_node = (first % u64::from(node_count)) as u32;
            ends.push((loop_node, loop_node));
        } else if !lefts.is_empty() && !rights.is_empty() {
            let (left, right) = (pick(&lefts, first), pick(&rights, second));
            ends.push(if second.is_multiple_of(2) {
                (left, right)
            } else {
                (right, left)
            });
        }
    }
    let graph = graph(node_count, &ends);
    let sides = Sides::new(&graph, is_right).unwrap();
    let costs = (0..ends.len()).map(|index| cost_from(seed, index)).collect();
    Bipartite { graph, sides, costs }
}

/// Asserts everything a dense result promises, against the oracle and the checker.
fn assert_dense_result_holds<C: Cost + Copy>(matrix: &Matrix<C>) {
    let oracle = dense_assignment_cost(matrix.rows, matrix.columns, &matrix.costs).unwrap();
    let instance = matrix.instance();
    match matrix.solve() {
        AssignmentOutcome::Optimal(found) => {
            assert_eq!(oracle, Some(found.cost));
            let claimed = Solution::new(found.columns.clone(), found.cost).unwrap();
            assert_eq!(instance.check(&claimed), Ok(()));
            assert_eq!(
                instance.check_potentials(&found.columns, &found.row_potentials, &found.column_potentials),
                Ok(())
            );
        }
        AssignmentOutcome::Infeasible { violator } => {
            assert_eq!(oracle, None);
            assert!(violator.is_sorted());
            assert_eq!(instance.check_violator(&violator), Ok(()));
        }
    }
}

fn assert_sparse_result_holds(bipartite: &Bipartite) {
    let Bipartite { graph, sides, costs } = bipartite;
    let oracle = assignment_cost(graph, sides, costs).unwrap();
    let instance = Instance::new(graph, sides, costs).unwrap();
    match bipartite.solve() {
        AssignmentOutcome::Optimal(found) => {
            assert_eq!(oracle, Some(found.cost));
            assert!(found.edges.is_sorted());
            let claimed = Solution::new(found.edges.clone(), found.cost).unwrap();
            assert_eq!(instance.check(&claimed), Ok(()));
            assert_eq!(instance.check_potentials(&found.edges, &found.potentials), Ok(()));
        }
        AssignmentOutcome::Infeasible { violator } => {
            assert_eq!(oracle, None);
            assert!(violator.is_sorted());
            assert_eq!(instance.check_violator(&violator), Ok(()));
        }
    }
}

/// Returns every way to give each node of the smaller side a partner, as a column or
/// `None` per row, forbidden pairs included.
fn claims_of(matrix: &Matrix<i64>) -> Vec<Vec<Option<u32>>> {
    let (rows, columns) = (matrix.rows, matrix.columns);
    let is_wide = rows <= columns;
    let (smaller, larger) = if is_wide { (rows, columns) } else { (columns, rows) };
    let mut claims = Vec::new();
    let mut partners = Vec::new();
    collect_partners(smaller, larger, &mut partners, &mut |partners: &[u32]| {
        let mut claim = vec![None; rows as usize];
        for (position, &partner) in partners.iter().enumerate() {
            if is_wide {
                claim[position] = Some(partner);
            } else {
                claim[partner as usize] = Some(position as u32);
            }
        }
        claims.push(claim);
    });
    claims
}

fn collect_partners(smaller: u32, larger: u32, partners: &mut Vec<u32>, emit: &mut impl FnMut(&[u32])) {
    if partners.len() == smaller as usize {
        emit(partners);
        return;
    }
    for partner in 0..larger {
        if !partners.contains(&partner) {
            partners.push(partner);
            collect_partners(smaller, larger, partners, emit);
            partners.pop();
        }
    }
}

/// Potentials that are tight on `claim` and on nothing else in particular: each node
/// of the smaller side holds the cost of its pair, and the larger side holds zero.
fn tight_on(matrix: &Matrix<i64>, claim: &[Option<u32>]) -> (Vec<i64>, Vec<i64>) {
    let mut row_potentials = vec![0; matrix.rows as usize];
    let mut column_potentials = vec![0; matrix.columns as usize];
    for (row, column) in claim.iter().enumerate() {
        let Some(column) = column else { continue };
        let cost = matrix.costs[row * matrix.columns as usize + *column as usize];
        if matrix.rows <= matrix.columns {
            row_potentials[row] = cost;
        } else {
            column_potentials[*column as usize] = cost;
        }
    }
    (row_potentials, column_potentials)
}

/// Returns the largest magnitude that the range check accepts for `rows` nodes on
/// the smaller side.
fn largest_accepted(rows: u32) -> i64 {
    let doublings = (16 * u64::from(rows)).next_power_of_two().ilog2();
    (1_i64 << (63 - doublings)) - 1
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn dense_results_agree_with_the_oracle_and_their_certificates(seed in any::<u64>()) {
        assert_dense_result_holds(&matrix_from(seed));
    }

    #[test]
    fn sparse_results_agree_with_the_oracle_and_their_certificates(seed in any::<u64>()) {
        assert_sparse_result_holds(&bipartite_from(seed));
    }

    #[test]
    fn integer_valued_floats_stay_exact(seed in any::<u64>()) {
        let matrix = matrix_from(seed).map(|cost| if cost == FORBIDDEN { f64::INFINITY } else { cost as f64 });
        assert_dense_result_holds(&matrix);
    }

    #[test]
    fn fractional_floats_stay_close_to_the_oracle(seed in any::<u64>()) {
        let matrix = matrix_from(seed).map(|cost| if cost == FORBIDDEN { f64::INFINITY } else { cost as f64 / 7.0 });
        let oracle = dense_assignment_cost(matrix.rows, matrix.columns, &matrix.costs).unwrap();
        match matrix.solve() {
            AssignmentOutcome::Optimal(found) => prop_assert!((oracle.unwrap() - found.cost).abs() < 1e-9),
            AssignmentOutcome::Infeasible { .. } => prop_assert_eq!(oracle, None),
        }
    }

    #[test]
    fn every_complete_claim_is_judged_by_its_cost(seed in any::<u64>()) {
        let matrix = matrix_from(seed);
        let instance = matrix.instance();
        let claims = claims_of(&matrix);
        let AssignmentOutcome::Optimal(found) = matrix.solve() else {
            prop_assert_eq!(best_accepted_cost(&instance, &claims), None);
            return Ok(());
        };
        prop_assert_eq!(best_accepted_cost(&instance, &claims), Some(found.cost));

        for claim in &claims {
            let Ok(cost) = instance.recompute_cost(claim) else { continue };
            let solver = instance.check_potentials(claim, &found.row_potentials, &found.column_potentials);
            prop_assert_eq!(solver.is_ok(), cost == found.cost, "{:?}", claim);
            if cost > found.cost {
                let (row_potentials, column_potentials) = tight_on(&matrix, claim);
                let tight = instance.check_potentials(claim, &row_potentials, &column_potentials);
                prop_assert!(tight.is_err(), "{:?}", claim);
            }
        }
    }

    #[test]
    fn costs_at_the_limit_of_the_range_stay_exact(seed in any::<u64>()) {
        let rows = 1 + (scrambled(seed, 3000) % 5) as u32;
        let columns = 1 + (scrambled(seed, 3001) % 5) as u32;
        let largest = largest_accepted(rows.min(columns));
        let costs = (0..(rows * columns) as usize)
            .map(|index| [largest, -largest, largest, -largest, 0, FORBIDDEN][(scrambled(seed, index) % 6) as usize])
            .collect();
        assert_dense_result_holds(&Matrix { rows, columns, costs });
    }

    #[test]
    fn permuting_the_edges_keeps_the_optimal_value(seed in any::<u64>(), salt in any::<u64>()) {
        let bipartite = bipartite_from(seed);
        let order = shuffled(bipartite.costs.len(), salt);
        let ends: Vec<(u32, u32)> = order
            .iter()
            .map(|&position| {
                let [first, second] = bipartite.graph.ends(EdgeId::new(position as u32));
                (first.index() as u32, second.index() as u32)
            })
            .collect();
        let permuted = Bipartite {
            graph: graph(bipartite.graph.node_count(), &ends),
            sides: bipartite.sides.clone(),
            costs: order.iter().map(|&position| bipartite.costs[position]).collect(),
        };
        prop_assert_eq!(sparse_value(&permuted), sparse_value(&bipartite));
    }

    #[test]
    fn permuting_rows_and_columns_keeps_the_optimal_value(seed in any::<u64>(), salt in any::<u64>()) {
        let matrix = matrix_from(seed);
        let row_order = shuffled(matrix.rows as usize, salt);
        let column_order = shuffled(matrix.columns as usize, salt ^ 1);
        let costs = row_order
            .iter()
            .flat_map(|&row| column_order.iter().map(move |&column| (row, column)))
            .map(|(row, column)| matrix.costs[row * matrix.columns as usize + column])
            .collect();
        let permuted = Matrix { costs, ..matrix.clone() };
        prop_assert_eq!(dense_value(&permuted), dense_value(&matrix));
    }

    #[test]
    fn a_repeated_call_returns_an_equal_result(seed in any::<u64>()) {
        let matrix = matrix_from(seed);
        prop_assert_eq!(matrix.solve(), matrix.solve());
        let bipartite = bipartite_from(seed);
        prop_assert_eq!(bipartite.solve(), bipartite.solve());
    }
}

fn sparse_value(bipartite: &Bipartite) -> Option<i64> {
    match bipartite.solve() {
        AssignmentOutcome::Optimal(found) => Some(found.cost),
        AssignmentOutcome::Infeasible { .. } => None,
    }
}

fn dense_value(matrix: &Matrix<i64>) -> Option<i64> {
    match matrix.solve() {
        AssignmentOutcome::Optimal(found) => Some(found.cost),
        AssignmentOutcome::Infeasible { .. } => None,
    }
}

/// How often each kind of result occurred for one shape.
#[derive(Debug, Default)]
struct Tally {
    feasible: u32,
    infeasible: u32,
    displacing: u32,
}

impl Tally {
    /// Records a solve that ended in `status`. Its searches displaced earlier choices
    /// if they scanned more rows than there were searches.
    fn record(&mut self, status: AssignmentStatus, scans: u64, searches: u64) {
        match status {
            AssignmentStatus::Optimal => {
                self.feasible += 1;
                self.displacing += u32::from(scans > searches);
            }
            AssignmentStatus::Infeasible => self.infeasible += 1,
        }
    }

    fn assert_every_kind_occurred(&self) {
        assert!(
            self.feasible > 0 && self.infeasible > 0 && self.displacing > 0,
            "{self:?}"
        );
    }
}

/// Keeps the properties above from passing because the generators miss a case.
#[test]
fn every_kind_of_result_occurs() {
    let mut wide = Tally::default();
    let mut tall = Tally::default();
    let mut square = Tally::default();
    let mut sparse = Tally::default();
    let mut dense_workspace = DenseAssignmentWorkspace::new();
    let mut sparse_workspace = AssignmentWorkspace::new();
    for index in 0..2000 {
        let seed = scrambled(13, index);

        let matrix = matrix_from(seed);
        let tally = match matrix.rows.cmp(&matrix.columns) {
            std::cmp::Ordering::Less => &mut wide,
            std::cmp::Ordering::Greater => &mut tall,
            std::cmp::Ordering::Equal => &mut square,
        };
        let status = dense_workspace.solve(&matrix.instance());
        tally.record(status, dense_workspace.scans(), dense_workspace.searches());

        let bipartite = bipartite_from(seed);
        let status = sparse_workspace.solve(&bipartite.instance());
        sparse.record(status, sparse_workspace.scans(), sparse_workspace.searches());
    }
    wide.assert_every_kind_occurred();
    tall.assert_every_kind_occurred();
    square.assert_every_kind_occurred();
    sparse.assert_every_kind_occurred();
}

#[test]
fn a_square_matrix_gets_its_known_optimum() {
    let found = optimal_dense(3, 3, &[4_i64, 1, 3, 2, 0, 5, 3, 2, 2]);

    assert_eq!(found.columns, [Some(1), Some(0), Some(2)]);
    assert_eq!(found.cost, 5);
}

#[test]
fn negative_costs_need_no_shift() {
    let found = optimal_dense(2, 2, &[-1_i64, -2, -3, -1]);

    assert_eq!(found.columns, [Some(1), Some(0)]);
    assert_eq!(found.cost, -5);
}

#[test]
fn a_tall_matrix_leaves_rows_free() {
    let found = optimal_dense(3, 2, &[1_i64, 2, 3, 4, 0, 9]);

    assert_eq!(found.columns, [Some(1), None, Some(0)]);
    assert_eq!(found.cost, 2);
    assert_eq!(found.row_potentials.len(), 3);
    assert_eq!(found.column_potentials.len(), 2);
}

#[test]
fn a_wide_matrix_leaves_columns_free_with_no_potential() {
    let found = optimal_dense(2, 3, &[1_i64, 2, 9, 3, 1, 9]);

    assert_eq!(found.columns, [Some(0), Some(1)]);
    assert_eq!(found.column_potentials[2], 0);
}

#[test]
fn all_equal_costs_are_solved() {
    let found = optimal_dense(3, 3, &[7_i64; 9]);

    assert_eq!(found.cost, 21);
    assert_eq!(found.columns.iter().flatten().count(), 3);
}

#[test]
fn a_graph_and_its_matrix_agree() {
    let costs = [4_i64, 1, 3, 2, 0, 5, 3, 2, 2];
    let ends: Vec<(u32, u32)> = (0..3)
        .flat_map(|row| (0..3).map(move |column| (row, 3 + column)))
        .collect();
    let graph = graph(6, &ends);
    let sides = Sides::new(&graph, vec![false, false, false, true, true, true]).unwrap();

    let found = optimal_sparse(&graph, &sides, &costs);

    assert_eq!(found.cost, optimal_dense(3, 3, &costs).cost);
    assert_eq!(found.edges, edges(&[1, 3, 8]));
    assert_eq!(found.potentials.len(), 6);
}

#[test]
fn the_smaller_side_may_be_the_right_side_with_interleaved_ids() {
    // Left nodes 0, 2 and 3, and right nodes 1 and 4.
    let graph = graph(5, &[(0, 1), (2, 1), (3, 4), (2, 4)]);
    let sides = Sides::new(&graph, vec![false, true, false, false, true]).unwrap();
    let costs = [5_i64, 1, 2, 9];

    let found = optimal_sparse(&graph, &sides, &costs);

    assert_eq!(found.edges, edges(&[1, 2]));
    assert_eq!(found.cost, 3);
    let instance = Instance::new(&graph, &sides, &costs).unwrap();
    assert_eq!(instance.check_potentials(&found.edges, &found.potentials), Ok(()));
    assert_eq!(
        found.potentials[0], 0,
        "a free node of the larger side has no potential"
    );
}

#[test]
fn a_result_names_the_cheapest_parallel_edge_with_the_lowest_id() {
    let graph = graph(2, &[(0, 1), (1, 0), (0, 1), (0, 1)]);
    let sides = Sides::new(&graph, vec![false, true]).unwrap();

    assert_eq!(optimal_sparse(&graph, &sides, &[3_i64, 2, 2, 5]).edges, edges(&[1]));
    assert_eq!(optimal_sparse(&graph, &sides, &[3, FORBIDDEN, 2, 2]).edges, edges(&[2]));
}

#[test]
fn a_self_loop_is_inert() {
    let graph = graph(2, &[(0, 0), (0, 1), (1, 1)]);
    let sides = Sides::new(&graph, vec![false, true]).unwrap();

    let found = optimal_sparse(&graph, &sides, &[-100_i64, 4, -100]);

    assert_eq!(found.edges, edges(&[1]));
    assert_eq!(found.cost, 4);
}

#[test]
fn empty_shapes_are_optimal_with_no_pairs() {
    for (rows, columns) in [(0, 0), (0, 3), (3, 0)] {
        let found = optimal_dense::<i64>(rows, columns, &[]);

        assert_eq!(found.columns, vec![None; rows as usize]);
        assert_eq!(found.row_potentials, vec![0; rows as usize]);
        assert_eq!(found.column_potentials, vec![0; columns as usize]);
        assert_eq!(found.cost, 0);
        assert_eq!(found.scans, 0);
    }

    let empty = graph(0, &[]);
    let sides = Sides::new(&empty, Vec::new()).unwrap();
    assert_eq!(optimal_sparse::<i64>(&empty, &sides, &[]).edges, []);

    let one_sided = graph(2, &[]);
    let sides = Sides::new(&one_sided, vec![false, false]).unwrap();
    assert_eq!(optimal_sparse::<i64>(&one_sided, &sides, &[]).cost, 0);
}

#[test]
fn infeasible_matrices_give_a_violator() {
    let wide = [FORBIDDEN, 1, FORBIDDEN, 2];
    assert_eq!(
        dense_minimum_assignment(2, 2, &wide),
        Ok(AssignmentOutcome::Infeasible {
            violator: nodes(&[0, 1])
        })
    );

    let tall = [FORBIDDEN; 3];
    assert_eq!(
        dense_minimum_assignment(3, 1, &tall),
        Ok(AssignmentOutcome::Infeasible { violator: nodes(&[3]) })
    );
    let instance = DenseInstance::new(3, 1, &tall).unwrap();
    assert_eq!(instance.check_violator(&nodes(&[3])), Ok(()));
}

#[test]
fn an_isolated_node_of_the_smaller_side_is_the_violator() {
    let graph = graph(4, &[(0, 2), (0, 3)]);
    let sides = Sides::new(&graph, vec![false, false, true, true]).unwrap();

    assert_eq!(
        minimum_assignment(&graph, &sides, &[1_i64, 2]),
        Ok(AssignmentOutcome::Infeasible { violator: nodes(&[1]) })
    );
}

#[test]
fn only_self_loops_on_the_smaller_side_are_infeasible() {
    let graph = graph(3, &[(0, 0), (1, 1)]);
    let sides = Sides::new(&graph, vec![false, true, true]).unwrap();

    assert_eq!(
        minimum_assignment(&graph, &sides, &[1_i64, 2]),
        Ok(AssignmentOutcome::Infeasible { violator: nodes(&[0]) })
    );
}

#[test]
fn bad_input_is_refused() {
    assert_eq!(
        dense_minimum_assignment(2, 2, &[1_i64, 2, 3]),
        Err(AssignmentError::CostCount { expected: 4, costs: 3 })
    );
    assert_eq!(
        dense_minimum_assignment(1, 2, &[1.0, f64::NAN]),
        Err(AssignmentError::InvalidCost { position: 1 })
    );
    assert_eq!(
        dense_minimum_assignment(1, 1, &[f64::NEG_INFINITY]),
        Err(AssignmentError::InvalidCost { position: 0 })
    );
    assert_eq!(
        dense_minimum_assignment::<i64>(u32::MAX, 1, &[]),
        Err(AssignmentError::TooManyNodes { requested: 1 << 32 })
    );

    let (square, sides) = square();
    assert_eq!(
        minimum_assignment(&square, &sides, &[1_i64]),
        Err(AssignmentError::CostCount { expected: 4, costs: 1 })
    );
    let (fork, _) = fork();
    let refused = minimum_assignment(&fork, &sides, &[1_i64, 2]);
    assert_eq!(
        refused,
        Err(AssignmentError::Sides(SidesError::NodeCount { nodes: 3, flags: 4 }))
    );
    assert!(refused.unwrap_err().source().is_some());
}

#[test]
fn an_invalid_cost_on_a_self_loop_is_refused() {
    let graph = graph(2, &[(0, 0), (0, 1)]);
    let sides = Sides::new(&graph, vec![false, true]).unwrap();

    assert_eq!(
        minimum_assignment(&graph, &sides, &[f64::NAN, 1.0]),
        Err(AssignmentError::InvalidCost { position: 0 })
    );
}

#[test]
fn the_range_check_has_exact_boundaries() {
    let limit = 1_i64 << 59;
    assert!(dense_minimum_assignment(1, 1, &[limit - 1]).is_ok());
    assert!(dense_minimum_assignment(1, 1, &[1 - limit]).is_ok());
    for cost in [limit, -limit, i64::MIN, -i64::MAX, i64::MAX - 1] {
        assert_eq!(
            dense_minimum_assignment(1, 1, &[cost]),
            Err(AssignmentError::Overflow),
            "{cost}"
        );
    }

    let limit = 1_i64 << 57;
    assert!(dense_minimum_assignment(3, 3, &[limit - 1; 9]).is_ok());
    assert_eq!(
        dense_minimum_assignment(3, 3, &[limit; 9]),
        Err(AssignmentError::Overflow)
    );

    assert_eq!(
        dense_minimum_assignment(1, 1, &[f64::MAX]),
        Err(AssignmentError::Overflow)
    );
    assert_eq!(
        dense_minimum_assignment(1, 1, &[f64::MIN]),
        Err(AssignmentError::Overflow)
    );
}

#[test]
fn the_range_depends_on_the_smaller_side() {
    let limit = 1_i64 << 59;
    assert!(dense_minimum_assignment(1, 3, &[limit - 1; 3]).is_ok());
    assert!(dense_minimum_assignment(3, 1, &[limit - 1; 3]).is_ok());
    assert_eq!(
        dense_minimum_assignment(2, 3, &[limit - 1; 6]),
        Err(AssignmentError::Overflow)
    );
}

#[test]
fn infinite_costs_and_self_loops_do_not_count_towards_the_range() {
    assert_eq!(optimal_dense(1, 2, &[FORBIDDEN, 5]).cost, 5);

    let graph = graph(2, &[(0, 0), (0, 1), (1, 1)]);
    let sides = Sides::new(&graph, vec![false, true]).unwrap();
    assert_eq!(optimal_sparse(&graph, &sides, &[i64::MIN, 5, i64::MAX - 1]).cost, 5);
}

#[test]
fn the_closed_chain_needs_the_factor_of_r_in_the_range() {
    const ROWS: u32 = 8;
    let largest = largest_accepted(ROWS);
    assert_eq!(largest, (1 << 56) - 1);
    let mut matrix = Matrix {
        rows: ROWS,
        columns: ROWS,
        costs: vec![FORBIDDEN; (ROWS * ROWS) as usize],
    };
    let at = |row: u32, column: u32| (row * ROWS + column) as usize;
    for row in 0..ROWS - 1 {
        matrix.costs[at(row, row)] = -largest;
        matrix.costs[at(row, row + 1)] = largest;
    }
    matrix.costs[at(ROWS - 1, 0)] = largest;

    let found = optimal_dense(ROWS, ROWS, &matrix.costs);

    assert_eq!(found.cost, i64::from(ROWS) * largest);
    let instance = matrix.instance();
    assert_eq!(
        instance.check_potentials(&found.columns, &found.row_potentials, &found.column_potentials),
        Ok(())
    );
    let potentials = found.row_potentials.iter().chain(&found.column_potentials);
    assert!(potentials.map(|potential| potential.abs()).max().unwrap() > i64::from(ROWS) * largest);
}

#[test]
fn the_oracle_finds_known_values() {
    assert_eq!(
        dense_assignment_cost(3, 3, &[4_i64, 1, 3, 2, 0, 5, 3, 2, 2]),
        Ok(Some(5))
    );
    assert_eq!(dense_assignment_cost(3, 2, &[1_i64, 2, 3, 4, 0, 9]), Ok(Some(2)));
    assert_eq!(dense_assignment_cost(2, 2, &[FORBIDDEN, 1, FORBIDDEN, 2]), Ok(None));
    assert_eq!(dense_assignment_cost::<i64>(0, 3, &[]), Ok(Some(0)));
    assert_eq!(dense_assignment_cost(1, 2, &[0.5, 0.25]), Ok(Some(0.25)));

    let graph = graph(2, &[(0, 1), (1, 0), (0, 0)]);
    let sides = Sides::new(&graph, vec![false, true]).unwrap();
    assert_eq!(assignment_cost(&graph, &sides, &[3_i64, 2, -9]), Ok(Some(2)));
}

#[test]
fn the_oracle_refuses_what_it_cannot_search() {
    let columns = MAX_ASSIGNMENT_NODES + 1;
    assert_eq!(
        dense_assignment_cost(1, columns, &vec![0_i64; columns as usize]),
        Err(BruteForceError::TooManyNodes { nodes: columns })
    );
    assert_eq!(
        dense_assignment_cost::<i64>(u32::MAX - 1, 0, &[]),
        Err(BruteForceError::TooManyNodes { nodes: u32::MAX - 1 })
    );
    assert!(dense_assignment_cost(MAX_ASSIGNMENT_NODES, 1, &vec![0_i64; MAX_ASSIGNMENT_NODES as usize]).is_ok());

    let refused = dense_assignment_cost(1, 1, &[i64::MIN]);
    assert_eq!(
        refused,
        Err(BruteForceError::InvalidAssignment(AssignmentError::Overflow))
    );
    assert!(refused.unwrap_err().source().is_some());
}

#[test]
fn certificates_built_by_hand_pass_with_no_solver() {
    let costs = [1_i64, 2, 2, 1];
    let instance = DenseInstance::new(2, 2, &costs).unwrap();
    let diagonal = [Some(0), Some(1)];
    assert_eq!(instance.check_potentials(&diagonal, &[1, 1], &[0, 0]), Ok(()));

    // With equal sides, every node pays its potential, so a constant may shift.
    assert_eq!(instance.check_potentials(&diagonal, &[11, 11], &[-10, -10]), Ok(()));

    let (graph, sides) = fork();
    let costs = [5_i64, 1];
    let instance = Instance::new(&graph, &sides, &costs).unwrap();
    assert_eq!(instance.check_potentials(&edges(&[1]), &[1, 0, 0]), Ok(()));

    let costs = [5_i64, 1];
    let instance = DenseInstance::new(2, 1, &costs).unwrap();
    assert_eq!(instance.check_potentials(&[None, Some(0)], &[0, 0], &[1]), Ok(()));
}

#[test]
fn a_heavier_rectangular_claim_with_plausible_potentials_is_refused() {
    let costs = [5_i64, 1];
    let wide = DenseInstance::new(1, 2, &costs).unwrap();
    assert_eq!(
        wide.check_potentials(&[Some(0)], &[5], &[0, -4]),
        Err(Violation::FreeNodePotential { node: node(2) })
    );
    assert_eq!(
        wide.check_potentials(&[Some(0)], &[1], &[4, 0]),
        Err(Violation::PositivePotential { node: node(1) })
    );

    let tall = DenseInstance::new(2, 1, &costs).unwrap();
    assert_eq!(
        tall.check_potentials(&[Some(0), None], &[0, -4], &[5]),
        Err(Violation::FreeNodePotential { node: node(1) })
    );

    let (graph, sides) = fork();
    let instance = Instance::new(&graph, &sides, &costs).unwrap();
    assert_eq!(
        instance.check_potentials(&edges(&[0]), &[5, 0, -4]),
        Err(Violation::FreeNodePotential { node: node(2) })
    );
}

#[test]
fn a_heavier_square_claim_is_refused_by_its_slack() {
    let costs = [1_i64, 2, 2, 1];
    let instance = DenseInstance::new(2, 2, &costs).unwrap();

    assert_eq!(
        instance.check_potentials(&[Some(1), Some(0)], &[2, 2], &[0, 0]),
        Err(Violation::NegativeSlack {
            ends: [node(0), node(2)]
        })
    );
}

#[test]
fn a_dearer_parallel_edge_is_refused_by_the_cheaper_one() {
    let graph = graph(2, &[(0, 1), (0, 1)]);
    let sides = Sides::new(&graph, vec![false, true]).unwrap();
    let costs = [9_i64, 2];
    let instance = Instance::new(&graph, &sides, &costs).unwrap();

    assert_eq!(
        instance.check_potentials(&edges(&[0]), &[9, 0]),
        Err(Violation::NegativeSlack {
            ends: [node(0), node(1)]
        })
    );
}

#[test]
fn slack_on_a_chosen_pair_is_refused() {
    let costs = [5_i64];
    let instance = DenseInstance::new(1, 1, &costs).unwrap();

    assert_eq!(
        instance.check_potentials(&[Some(0)], &[3], &[0]),
        Err(Violation::SlackOnChosen {
            ends: [node(0), node(1)]
        })
    );
}

#[test]
fn forged_potentials_of_extreme_size_are_refused_without_a_panic() {
    let costs = [5, 1];
    let instance = DenseInstance::new(1, 2, &costs).unwrap();
    let claim = [Some(0)];
    let refused = Err(Violation::PotentialRange { node: node(0) });

    assert_eq!(instance.check_potentials(&claim, &[i64::MIN + 1], &[0, 0]), refused);
    assert_eq!(instance.check_potentials(&claim, &[i64::MIN], &[0, 0]), refused);
    assert_eq!(instance.check_potentials(&claim, &[FORBIDDEN], &[0, 0]), refused);
    assert_eq!(instance.check_potentials(&claim, &[1 << 61], &[0, 0]), refused);

    let costs = [5.0, 1.0];
    let instance = DenseInstance::new(1, 2, &costs).unwrap();
    for potential in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, f64::MAX] {
        assert_eq!(instance.check_potentials(&claim, &[potential], &[0.0, 0.0]), refused);
    }
}

#[test]
fn a_certificate_of_a_graph_is_judged_like_one_of_a_matrix() {
    let (graph, sides) = fork();
    let costs = [5, 1];
    let instance = Instance::new(&graph, &sides, &costs).unwrap();

    assert_eq!(
        instance.check_potentials(&edges(&[1]), &[0, 0, 0]),
        Err(Violation::SlackOnChosen {
            ends: [node(0), node(2)]
        })
    );
    assert_eq!(
        instance.check_potentials(&edges(&[0]), &[1, 4, 0]),
        Err(Violation::PositivePotential { node: node(1) })
    );
    assert_eq!(
        instance.check_potentials(&edges(&[1]), &[i64::MIN, 0, 0]),
        Err(Violation::PotentialRange { node: node(0) })
    );
}

#[test]
fn a_potential_of_the_wrong_count_is_refused() {
    let costs = [1_i64, 2];
    let dense = DenseInstance::new(1, 2, &costs).unwrap();
    assert_eq!(
        dense.check_potentials(&[Some(0)], &[1, 0], &[0, 0]),
        Err(Violation::PotentialCount {
            expected: 1,
            potentials: 2
        })
    );
    assert_eq!(
        dense.check_potentials(&[Some(0)], &[1], &[0]),
        Err(Violation::PotentialCount {
            expected: 2,
            potentials: 1
        })
    );

    let (graph, sides) = fork();
    let instance = Instance::new(&graph, &sides, &costs).unwrap();
    assert_eq!(
        instance.check_potentials(&edges(&[0]), &[1]),
        Err(Violation::PotentialCount {
            expected: 3,
            potentials: 1
        })
    );
}

#[test]
fn a_claim_that_is_no_assignment_of_a_graph_is_refused() {
    let graph = graph(4, &[(0, 2), (1, 2), (1, 3), (0, 0), (0, 3)]);
    let sides = Sides::new(&graph, vec![false, false, true, true]).unwrap();
    let costs = [1, 2, 3, 4, FORBIDDEN];
    let instance = Instance::new(&graph, &sides, &costs).unwrap();
    let violation = |claim: &[u32]| instance.recompute_cost(&edges(claim)).unwrap_err();

    assert_eq!(violation(&[9]), Violation::UnknownEdge { edge: EdgeId::new(9) });
    assert_eq!(violation(&[3]), Violation::SelfLoop { edge: EdgeId::new(3) });
    assert_eq!(
        violation(&[4]),
        Violation::Forbidden {
            ends: [node(0), node(3)]
        }
    );
    assert_eq!(violation(&[0, 1]), Violation::SharedNode { node: node(2) });
    assert_eq!(violation(&[0, 0]), Violation::SharedNode { node: node(0) });
    assert_eq!(violation(&[0]), Violation::Uncovered { node: node(1) });
    assert_eq!(instance.recompute_cost(&edges(&[2, 0])), Ok(4));
    assert_eq!(
        instance.check_potentials(&edges(&[0]), &[0, 0, 0, 0]),
        Err(Violation::Uncovered { node: node(1) })
    );
}

#[test]
fn a_claim_that_is_no_assignment_of_a_matrix_is_refused() {
    let costs = [1, 2, FORBIDDEN, 4, 5, 6];
    let instance = DenseInstance::new(2, 3, &costs).unwrap();
    let violation = |claim: &[Option<u32>]| instance.recompute_cost(&claim.to_vec()).unwrap_err();

    assert_eq!(violation(&[Some(0)]), Violation::RowCount { rows: 2, claimed: 1 });
    assert_eq!(violation(&[Some(3), Some(0)]), Violation::UnknownColumn { column: 3 });
    assert_eq!(
        violation(&[Some(2), Some(0)]),
        Violation::Forbidden {
            ends: [node(0), node(4)]
        }
    );
    assert_eq!(violation(&[Some(1), Some(1)]), Violation::SharedNode { node: node(3) });
    assert_eq!(violation(&[None, Some(1)]), Violation::Uncovered { node: node(0) });
    assert_eq!(instance.recompute_cost(&vec![Some(0), Some(1)]), Ok(6));

    let tall_costs = [1_i64, 2];
    let tall = DenseInstance::new(2, 1, &tall_costs).unwrap();
    assert_eq!(tall.recompute_cost(&vec![None, Some(0)]), Ok(2));
    assert_eq!(
        tall.recompute_cost(&vec![None, None]),
        Err(Violation::Uncovered { node: node(2) })
    );
}

#[test]
fn a_wrong_cost_is_refused() {
    let costs = [1, 2];
    let instance = DenseInstance::new(1, 2, &costs).unwrap();

    assert_eq!(
        instance.check(&Solution::new(vec![Some(0)], 2_i64).unwrap()),
        Err(CheckError::WrongCost {
            claimed: 2,
            recomputed: 1
        })
    );
}

#[test]
fn a_checker_does_not_prove_optimality_on_its_own() {
    let costs = [5, 1];
    let instance = DenseInstance::new(1, 2, &costs).unwrap();

    assert_eq!(instance.check(&Solution::new(vec![Some(0)], 5_i64).unwrap()), Ok(()));
}

#[test]
fn a_violator_must_be_a_real_witness() {
    let costs = [FORBIDDEN, 1, FORBIDDEN, 2];
    let instance = DenseInstance::new(2, 2, &costs).unwrap();

    assert_eq!(instance.check_violator(&nodes(&[0, 1])), Ok(()));
    assert_eq!(
        instance.check_violator(&nodes(&[0])),
        Err(Violation::EnoughNeighbours {
            neighbours: 1,
            nodes: 1
        })
    );
    assert_eq!(
        instance.check_violator(&[]),
        Err(Violation::EnoughNeighbours {
            neighbours: 0,
            nodes: 0
        })
    );
    assert_eq!(
        instance.check_violator(&nodes(&[0, 0])),
        Err(Violation::RepeatedNode { node: node(0) })
    );
    assert_eq!(
        instance.check_violator(&nodes(&[4])),
        Err(Violation::UnknownNode { node: node(4) })
    );

    let (graph, sides) = square();
    let costs = [1, 2, FORBIDDEN, FORBIDDEN];
    let instance = Instance::new(&graph, &sides, &costs).unwrap();
    assert_eq!(instance.check_violator(&nodes(&[1])), Ok(()));
    assert_eq!(
        instance.check_violator(&nodes(&[0])),
        Err(Violation::EnoughNeighbours {
            neighbours: 2,
            nodes: 1
        })
    );
    assert_eq!(
        instance.check_violator(&nodes(&[1, 1])),
        Err(Violation::RepeatedNode { node: node(1) })
    );
    assert_eq!(
        instance.check_violator(&nodes(&[7])),
        Err(Violation::UnknownNode { node: node(7) })
    );
}

#[test]
fn a_violator_on_the_larger_side_proves_nothing() {
    // The second column has no neighbours, and the one row still has a partner.
    let costs = [5, FORBIDDEN];
    let instance = DenseInstance::new(1, 2, &costs).unwrap();

    assert_eq!(
        instance.check_violator(&nodes(&[2])),
        Err(Violation::ViolatorSide { node: node(2) })
    );

    let (graph, sides) = fork();
    let instance = Instance::new(&graph, &sides, &costs).unwrap();
    assert_eq!(
        instance.check_violator(&nodes(&[2])),
        Err(Violation::ViolatorSide { node: node(2) })
    );
}

#[test]
fn violations_and_errors_explain_themselves() {
    let violation = Violation::FreeNodePotential { node: node(2) };
    assert_eq!(violation.to_string(), "the free node 2 has a potential other than zero");
    assert_eq!(
        AssignmentError::Overflow.to_string(),
        "the costs are too large, so sums could overflow the cost type"
    );
}

/// Returns the outcome that a dense workspace holds after a solve that ended in
/// `status`, in the form of the free function's.
fn dense_outcome_of(
    workspace: &DenseAssignmentWorkspace<i64>,
    status: AssignmentStatus,
) -> AssignmentOutcome<DenseAssignment<i64>> {
    match status {
        AssignmentStatus::Optimal => AssignmentOutcome::Optimal(DenseAssignment {
            columns: workspace.columns().to_vec(),
            row_potentials: workspace.row_potentials().to_vec(),
            column_potentials: workspace.column_potentials().to_vec(),
            cost: workspace.cost(),
            scans: workspace.scans(),
        }),
        AssignmentStatus::Infeasible => AssignmentOutcome::Infeasible {
            violator: workspace.violator().to_vec(),
        },
    }
}

fn sparse_outcome_of(
    workspace: &AssignmentWorkspace<i64>,
    status: AssignmentStatus,
) -> AssignmentOutcome<Assignment<i64>> {
    match status {
        AssignmentStatus::Optimal => AssignmentOutcome::Optimal(Assignment {
            edges: workspace.edges().to_vec(),
            potentials: workspace.potentials().to_vec(),
            cost: workspace.cost(),
            scans: workspace.scans(),
        }),
        AssignmentStatus::Infeasible => AssignmentOutcome::Infeasible {
            violator: workspace.violator().to_vec(),
        },
    }
}

/// Asserts that a re-solve of `matrix` that ended in `status` has the outcome kind and
/// the cost of a solve from scratch, and a certificate that the checker accepts.
fn assert_dense_resolve_holds(
    workspace: &DenseAssignmentWorkspace<i64>,
    status: AssignmentStatus,
    matrix: &Matrix<i64>,
) {
    let instance = matrix.instance();
    match (status, matrix.solve()) {
        (AssignmentStatus::Optimal, AssignmentOutcome::Optimal(found)) => {
            assert_eq!(workspace.cost(), found.cost);
            assert_eq!(instance.recompute_cost(&workspace.columns().to_vec()), Ok(found.cost));
            let potentials = (workspace.row_potentials(), workspace.column_potentials());
            assert_eq!(
                instance.check_potentials(workspace.columns(), potentials.0, potentials.1),
                Ok(())
            );
        }
        (AssignmentStatus::Infeasible, AssignmentOutcome::Infeasible { .. }) => {
            assert_eq!(instance.check_violator(workspace.violator()), Ok(()));
        }
        (status, outcome) => panic!("a re-solve gave {status:?} and a solve from scratch {outcome:?}"),
    }
}

fn assert_sparse_resolve_holds(workspace: &AssignmentWorkspace<i64>, status: AssignmentStatus, bipartite: &Bipartite) {
    let instance = Instance::new(&bipartite.graph, &bipartite.sides, &bipartite.costs).unwrap();
    match (status, bipartite.solve()) {
        (AssignmentStatus::Optimal, AssignmentOutcome::Optimal(found)) => {
            assert_eq!(workspace.cost(), found.cost);
            assert_eq!(instance.recompute_cost(&workspace.edges().to_vec()), Ok(found.cost));
            assert_eq!(
                instance.check_potentials(workspace.edges(), workspace.potentials()),
                Ok(())
            );
        }
        (AssignmentStatus::Infeasible, AssignmentOutcome::Infeasible { .. }) => {
            assert_eq!(instance.check_violator(workspace.violator()), Ok(()));
        }
        (status, outcome) => panic!("a re-solve gave {status:?} and a solve from scratch {outcome:?}"),
    }
}

/// Applies the change of `step` to `matrix`: new costs for a row or a column, which
/// it returns as the node to declare, or a newly forbidden pair, which needs none.
fn change_matrix(matrix: &mut Matrix<i64>, seed: u64, step: usize) -> Option<NodeId> {
    let (rows, columns) = (matrix.rows as usize, matrix.columns as usize);
    let draw = scrambled(seed, 5000 + step);
    let fresh = |index: usize| cost_from(seed ^ draw, index);
    match draw % 3 {
        0 if rows > 0 => {
            let row = (draw / 3) as usize % rows;
            for column in 0..columns {
                matrix.costs[row * columns + column] = fresh(column);
            }
            Some(node(row as u32))
        }
        1 if columns > 0 => {
            let column = (draw / 3) as usize % columns;
            for row in 0..rows {
                matrix.costs[row * columns + column] = fresh(row);
            }
            Some(node((rows + column) as u32))
        }
        _ if !matrix.costs.is_empty() => {
            let position = (draw / 3) as usize % matrix.costs.len();
            matrix.costs[position] = FORBIDDEN;
            None
        }
        _ => None,
    }
}

/// Applies the change of `step` to `bipartite`: new costs for the edges of a node on
/// either side, which it returns as the node to declare, or a newly forbidden edge.
fn change_bipartite(bipartite: &mut Bipartite, seed: u64, step: usize) -> Option<NodeId> {
    let draw = scrambled(seed, 6000 + step);
    let node_count = bipartite.graph.node_count();
    if draw.is_multiple_of(3) && !bipartite.costs.is_empty() {
        let edge = (draw / 3) as usize % bipartite.costs.len();
        bipartite.costs[edge] = FORBIDDEN;
        return None;
    }
    if node_count == 0 {
        return None;
    }
    let changed = node((draw / 3 % u64::from(node_count)) as u32);
    for (index, arc) in bipartite.graph.arcs(changed).iter().enumerate() {
        bipartite.costs[arc.edge().index()] = cost_from(seed ^ draw, index);
    }
    Some(changed)
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn dense_resolves_agree_with_solves_from_scratch(seed in any::<u64>()) {
        let mut matrix = matrix_from(seed);
        let mut workspace = DenseAssignmentWorkspace::new();
        workspace.solve(&matrix.instance());
        for step in 0..8 {
            let changed = change_matrix(&mut matrix, seed, step);
            let status = workspace.reoptimise(&matrix.instance(), changed.as_slice()).unwrap();
            assert_dense_resolve_holds(&workspace, status, &matrix);
        }
    }

    #[test]
    fn sparse_resolves_agree_with_solves_from_scratch(seed in any::<u64>()) {
        let mut bipartite = bipartite_from(seed);
        let mut workspace = AssignmentWorkspace::new();
        workspace.solve(&Instance::new(&bipartite.graph, &bipartite.sides, &bipartite.costs).unwrap());
        for step in 0..8 {
            let changed = change_bipartite(&mut bipartite, seed, step);
            let instance = Instance::new(&bipartite.graph, &bipartite.sides, &bipartite.costs).unwrap();
            let status = workspace.reoptimise(&instance, changed.as_slice()).unwrap();
            assert_sparse_resolve_holds(&workspace, status, &bipartite);
        }
    }

    #[test]
    fn a_reused_workspace_returns_what_the_free_function_returns(seed in any::<u64>(), other in any::<u64>()) {
        let mut dense = DenseAssignmentWorkspace::new();
        let mut sparse = AssignmentWorkspace::new();
        for seed in [seed, other, seed] {
            let matrix = matrix_from(seed);
            let status = dense.solve(&matrix.instance());
            prop_assert_eq!(dense_outcome_of(&dense, status), matrix.solve());

            let bipartite = bipartite_from(seed);
            let instance = Instance::new(&bipartite.graph, &bipartite.sides, &bipartite.costs).unwrap();
            let status = sparse.solve(&instance);
            prop_assert_eq!(sparse_outcome_of(&sparse, status), bipartite.solve());
        }
    }
}

/// Keeps the re-solve properties from passing because their changes miss a case.
#[test]
fn resolves_reach_every_kind_of_result() {
    let (mut feasible, mut infeasible, mut displacing) = (0, 0, 0);
    for index in 0..500 {
        let seed = scrambled(17, index);
        let mut matrix = matrix_from(seed);
        let mut workspace = DenseAssignmentWorkspace::new();
        workspace.solve(&matrix.instance());
        for step in 0..8 {
            let changed = change_matrix(&mut matrix, seed, step);
            match workspace.reoptimise(&matrix.instance(), changed.as_slice()).unwrap() {
                AssignmentStatus::Optimal => feasible += 1,
                AssignmentStatus::Infeasible => infeasible += 1,
            }
            displacing += u32::from(workspace.scans() > workspace.searches());
        }
    }
    assert!(
        feasible > 0 && infeasible > 0 && displacing > 0,
        "{feasible} {infeasible} {displacing}"
    );
}

#[test]
fn a_resolve_after_one_row_change_searches_from_few_rows() {
    let size = 6;
    let mut costs: Vec<i64> = (0..size * size)
        .map(|index| if index % (size + 1) == 0 { 0 } else { 100 })
        .collect();
    let mut workspace = DenseAssignmentWorkspace::new();
    workspace.solve(&DenseInstance::new(size as u32, size as u32, &costs).unwrap());
    // The column reduction matches every row of the diagonal, so no search runs.
    assert_eq!(workspace.searches(), 0);

    costs[2 * size + 3] = -5;
    let instance = DenseInstance::new(size as u32, size as u32, &costs).unwrap();
    assert_eq!(
        workspace.reoptimise(&instance, &[node(2)]),
        Ok(AssignmentStatus::Optimal)
    );
    // Row 2 loses its pair, and resetting its column's potential to 0 frees the row
    // that the reduction transfer gave the highest potential.
    assert!(workspace.searches() <= 2, "{} searches", workspace.searches());
    assert_eq!(workspace.cost(), 0);
    let potentials = (workspace.row_potentials(), workspace.column_potentials());
    assert_eq!(
        instance.check_potentials(workspace.columns(), potentials.0, potentials.1),
        Ok(())
    );
}

#[test]
fn a_resolve_that_becomes_infeasible_gives_a_violator() {
    let mut costs = vec![4, 1, 3, 2, 0, 5, 3, 2, 2];
    let mut workspace = DenseAssignmentWorkspace::new();
    workspace.solve(&DenseInstance::new(3, 3, &costs).unwrap());

    // Rows 1 and 2 keep only column 0, which they cannot share. Rises need no
    // declaration.
    for position in [4, 5, 7, 8] {
        costs[position] = FORBIDDEN;
    }
    let instance = DenseInstance::new(3, 3, &costs).unwrap();
    assert_eq!(workspace.reoptimise(&instance, &[]), Ok(AssignmentStatus::Infeasible));
    assert_eq!(workspace.violator(), nodes(&[1, 2]));
    assert_eq!(instance.check_violator(workspace.violator()), Ok(()));

    // A re-solve goes on from the state that the failed search left.
    costs[5] = 1;
    let instance = DenseInstance::new(3, 3, &costs).unwrap();
    assert_eq!(
        workspace.reoptimise(&instance, &[node(1)]),
        Ok(AssignmentStatus::Optimal)
    );
    assert_eq!(workspace.columns(), [Some(1), Some(2), Some(0)]);
    assert_eq!(workspace.cost(), 5);
}

#[test]
fn a_resolve_with_other_sides_or_shape_solves_from_scratch() {
    let mut dense = DenseAssignmentWorkspace::new();
    dense.solve(&DenseInstance::new(2, 3, &[1, 2, 3, 4, 5, 6]).unwrap());
    let tall = Matrix {
        rows: 3,
        columns: 2,
        costs: vec![1, 2, 3, 4, 5, 6],
    };
    let status = dense.reoptimise(&tall.instance(), &[]).unwrap();
    assert_eq!(dense_outcome_of(&dense, status), tall.solve());

    let (graph, sides) = fork();
    let mut sparse = AssignmentWorkspace::new();
    sparse.solve(&Instance::new(&graph, &sides, &[5, 1]).unwrap());
    let (square, square_sides) = square();
    let costs = [1, 2, 1, 9];
    let status = sparse
        .reoptimise(&Instance::new(&square, &square_sides, &costs).unwrap(), &[])
        .unwrap();
    assert_eq!(
        sparse_outcome_of(&sparse, status),
        minimum_assignment(&square, &square_sides, &costs).unwrap()
    );
}

#[test]
fn a_resolve_naming_an_unknown_node_is_refused_and_keeps_the_result() {
    let costs = [4_i64, 1, 3, 2, 0, 5, 3, 2, 2];
    let instance = DenseInstance::new(3, 3, &costs).unwrap();
    let mut workspace = DenseAssignmentWorkspace::new();
    workspace.solve(&instance);

    assert_eq!(
        workspace.reoptimise(&instance, &[node(6)]),
        Err(UnknownNode { node: node(6) })
    );
    assert_eq!(workspace.columns(), [Some(1), Some(0), Some(2)]);
    assert_eq!(UnknownNode { node: node(6) }.to_string(), "there is no node 6");
}

/// Returns the forced cost of each pair of `matrix`, from a solve.
fn dense_forced_costs(matrix: &Matrix<i64>) -> Vec<i64> {
    let mut workspace = DenseAssignmentWorkspace::new();
    workspace.solve(&matrix.instance());
    workspace.compute_forced_costs(&matrix.instance());
    workspace.forced_costs().to_vec()
}

fn sparse_forced_costs(bipartite: &Bipartite) -> Vec<i64> {
    let instance = Instance::new(&bipartite.graph, &bipartite.sides, &bipartite.costs).unwrap();
    let mut workspace = AssignmentWorkspace::new();
    workspace.solve(&instance);
    workspace.compute_forced_costs(&instance);
    workspace.forced_costs().to_vec()
}

/// Returns `matrix` without one row and one column.
fn without(matrix: &Matrix<i64>, row: usize, column: usize) -> Matrix<i64> {
    let width = matrix.columns as usize;
    let costs = matrix
        .costs
        .iter()
        .enumerate()
        .filter(|&(position, _)| position / width != row && position % width != column)
        .map(|(_, &cost)| cost)
        .collect();
    Matrix {
        rows: matrix.rows - 1,
        columns: matrix.columns - 1,
        costs,
    }
}

/// Returns, per pair of `matrix`, its cost plus the `value` of the matrix without its
/// row and column, or infinity if the pair is forbidden or that value is `None`.
fn dense_forced_by(matrix: &Matrix<i64>, value: impl Fn(&Matrix<i64>) -> Option<i64>) -> Vec<i64> {
    let width = matrix.columns as usize;
    let forced = |(position, &cost): (usize, &i64)| {
        if cost == FORBIDDEN {
            return FORBIDDEN;
        }
        let rest = value(&without(matrix, position / width, position % width));
        rest.map_or(FORBIDDEN, |rest| rest + cost)
    };
    matrix.costs.iter().enumerate().map(forced).collect()
}

fn dense_oracle_value(matrix: &Matrix<i64>) -> Option<i64> {
    dense_assignment_cost(matrix.rows, matrix.columns, &matrix.costs).unwrap()
}

/// Returns `bipartite` with every other edge at either end of `edge` forbidden, so
/// that an assignment has to use `edge`.
fn forcing(bipartite: &Bipartite, edge: EdgeId) -> Bipartite {
    let mut costs = bipartite.costs.clone();
    for end in bipartite.graph.ends(edge) {
        for arc in bipartite.graph.arcs(end).iter().filter(|arc| arc.edge() != edge) {
            costs[arc.edge().index()] = FORBIDDEN;
        }
    }
    Bipartite {
        costs,
        ..bipartite.clone()
    }
}

/// Returns, per edge of `bipartite`, the `value` of the graph that has to use it, or
/// infinity if the edge is a self-loop, is forbidden or that value is `None`.
fn sparse_forced_by(bipartite: &Bipartite, value: impl Fn(&Bipartite) -> Option<i64>) -> Vec<i64> {
    let forced = |edge: EdgeId| {
        let [first, second] = bipartite.graph.ends(edge);
        if first == second || bipartite.costs[edge.index()] == FORBIDDEN {
            return FORBIDDEN;
        }
        value(&forcing(bipartite, edge)).unwrap_or(FORBIDDEN)
    };
    (0..bipartite.graph.edge_count()).map(EdgeId::new).map(forced).collect()
}

fn sparse_oracle_value(bipartite: &Bipartite) -> Option<i64> {
    assignment_cost(&bipartite.graph, &bipartite.sides, &bipartite.costs).unwrap()
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn dense_forced_costs_agree_with_the_oracle_and_solves_from_scratch(seed in any::<u64>()) {
        let matrix = matrix_from(seed);
        let forced = dense_forced_costs(&matrix);
        prop_assert_eq!(&forced, &dense_forced_by(&matrix, dense_oracle_value));
        prop_assert_eq!(&forced, &dense_forced_by(&matrix, dense_value));
    }

    #[test]
    fn sparse_forced_costs_agree_with_the_oracle_and_solves_from_scratch(seed in any::<u64>()) {
        let bipartite = bipartite_from(seed);
        let forced = sparse_forced_costs(&bipartite);
        prop_assert_eq!(&forced, &sparse_forced_by(&bipartite, sparse_oracle_value));
        prop_assert_eq!(&forced, &sparse_forced_by(&bipartite, sparse_value));
    }

    #[test]
    fn forced_costs_after_a_resolve_agree_with_those_after_a_solve(seed in any::<u64>()) {
        let mut matrix = matrix_from(seed);
        let mut dense = DenseAssignmentWorkspace::new();
        dense.solve(&matrix.instance());
        let mut bipartite = bipartite_from(seed);
        let mut sparse = AssignmentWorkspace::new();
        sparse.solve(&Instance::new(&bipartite.graph, &bipartite.sides, &bipartite.costs).unwrap());
        for step in 0..4 {
            let changed = change_matrix(&mut matrix, seed, step);
            dense.reoptimise(&matrix.instance(), changed.as_slice()).unwrap();
            dense.compute_forced_costs(&matrix.instance());
            prop_assert_eq!(dense.forced_costs(), dense_forced_costs(&matrix));

            let changed = change_bipartite(&mut bipartite, seed, step);
            let instance = Instance::new(&bipartite.graph, &bipartite.sides, &bipartite.costs).unwrap();
            sparse.reoptimise(&instance, changed.as_slice()).unwrap();
            sparse.compute_forced_costs(&instance);
            prop_assert_eq!(sparse.forced_costs(), sparse_forced_costs(&bipartite));
        }
    }
}

#[test]
fn forced_costs_of_instances_too_large_for_the_oracle_agree_with_solves_from_scratch() {
    for (index, (rows, columns)) in [(12, 12), (12, 15), (15, 12)].into_iter().enumerate() {
        let seed = scrambled(19, index);
        let costs = (0..(rows * columns) as usize)
            .map(|position| cost_from(seed, position))
            .collect();
        let matrix = Matrix { rows, columns, costs };
        let forced = dense_forced_costs(&matrix);
        assert!(forced.iter().any(|&cost| cost != FORBIDDEN), "{rows} × {columns}");
        assert_eq!(forced, dense_forced_by(&matrix, dense_value), "{rows} × {columns}");

        let RandomBipartite { graph, sides } = random_bipartite(rows, columns, 6 * rows.max(columns), seed).unwrap();
        let mut costs = vec![0; graph.edge_count() as usize];
        fill_weights(&mut costs, -20..=20, seed).unwrap();
        let bipartite = Bipartite { graph, sides, costs };
        let forced = sparse_forced_costs(&bipartite);
        assert!(forced.iter().any(|&cost| cost != FORBIDDEN), "{rows} + {columns}");
        assert_eq!(forced, sparse_forced_by(&bipartite, sparse_value), "{rows} + {columns}");
    }
}

#[test]
fn parallel_edges_get_their_own_forced_costs() {
    let graph = graph(4, &[(0, 2), (2, 0), (0, 3), (1, 2), (1, 3)]);
    let sides = Sides::new(&graph, vec![false, false, true, true]).unwrap();
    let bipartite = Bipartite {
        graph,
        sides,
        costs: vec![1, 6, 4, 2, 2],
    };

    // The optimum pairs 0 with 3 and 1 with 2, at a cost of 6.
    assert_eq!(sparse_forced_costs(&bipartite), [3, 8, 6, 6, 3]);
}

#[test]
fn a_forbidden_pair_and_a_pair_that_strands_a_row_cost_infinity() {
    let matrix = Matrix {
        rows: 2,
        columns: 2,
        costs: vec![1, 2, FORBIDDEN, 3],
    };

    // Forcing row 0 onto column 1 leaves row 1 only the forbidden column 0.
    assert_eq!(dense_forced_costs(&matrix), [4, FORBIDDEN, FORBIDDEN, 4]);
}

#[test]
fn every_forced_cost_of_an_infeasible_instance_is_infinite() {
    let matrix = Matrix {
        rows: 2,
        columns: 3,
        costs: vec![1, FORBIDDEN, FORBIDDEN, 2, FORBIDDEN, FORBIDDEN],
    };
    assert_eq!(dense_forced_costs(&matrix), [FORBIDDEN; 6]);

    let (graph, sides) = square();
    let bipartite = Bipartite {
        graph,
        sides,
        costs: vec![1, FORBIDDEN, 2, FORBIDDEN],
    };
    assert_eq!(sparse_forced_costs(&bipartite), [FORBIDDEN; 4]);
}

#[test]
fn forced_costs_of_another_shape_solve_it_first_and_a_solve_clears_them() {
    let mut workspace = DenseAssignmentWorkspace::new();
    workspace.solve(&DenseInstance::new(2, 3, &[1, 2, 3, 4, 5, 6]).unwrap());
    let tall = Matrix {
        rows: 3,
        columns: 2,
        costs: vec![1, 2, 3, 4, 5, 6],
    };

    workspace.compute_forced_costs(&tall.instance());
    assert_eq!(workspace.forced_costs(), dense_forced_costs(&tall));
    workspace.solve(&tall.instance());
    assert!(workspace.forced_costs().is_empty());
}

#[test]
fn lexicographic_potentials_can_overflow_with_finite_totals() {
    let m = (1_i64 << 62) + 1;
    let costs = [m, m - 1, -m, -m].map(|v| campion_core::Lex::new([0, v]));
    assert_eq!(
        dense_minimum_assignment(2, 2, &costs).unwrap_err(),
        AssignmentError::Overflow
    );
}
