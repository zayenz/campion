//! Compares every solver with the exhaustive oracle on hand-built and seeded instances.

use campion_core::{Limits, Outcome, Report, Status};
use campion_graph::{Digraph, EdgeId, NodeId};
use campion_random::SplitMix64;
use campion_resource_constrained_path::bidirectional::{self, BidirectionalWorkspace};
use campion_resource_constrained_path::brute_force::elementary_paths;
use campion_resource_constrained_path::labelling::{self, LabellingWorkspace};
use campion_resource_constrained_path::{Instance, PathReport};
use campion_testkit::{assert_claims_hold, best_accepted_cost, proven_optimum};

type Solve = fn(&Instance, Limits) -> PathReport;

fn solvers() -> [(&'static str, Solve); 3] {
    [
        ("labelling", labelling::solve),
        ("bidirectional", bidirectional::solve),
        ("bucket-screened", bucket_screened),
    ]
}

fn bucket_screened(instance: &Instance, limits: Limits) -> PathReport {
    BidirectionalWorkspace::with_bucket_screening().solve(instance, limits)
}

/// Builds an instance from node 0 to `sink` with one `(tail, head)` pair and cost per edge,
/// and the consumption of each edge, one value per resource, in edge order.
fn instance(
    nodes: u32,
    edges: &[(u32, u32)],
    costs: &[i64],
    consumption: &[u64],
    budgets: &[u64],
    sink: u32,
) -> Instance {
    let (tails, heads): (Vec<u32>, Vec<u32>) = edges.iter().copied().unzip();
    let graph = Digraph::from_edges(nodes, &tails, &heads).unwrap();
    let (source, sink) = (NodeId::new(0), NodeId::new(sink));
    Instance::new(
        graph,
        source,
        sink,
        consumption.to_vec(),
        budgets.to_vec(),
        costs.to_vec(),
    )
    .unwrap()
}

/// Returns the oracle's optimum after asserting that every solver proves it.
fn assert_solvers_agree(instance: &Instance) -> Option<i64> {
    let optimum = best_accepted_cost(instance, &elementary_paths(instance).unwrap());
    for (name, solve) in solvers() {
        let report = solve(instance, Limits::default());
        assert_eq!(proven_optimum(instance, &report.outcome), optimum, "{name}");
    }
    optimum
}

fn edges(ids: &[u32]) -> Vec<EdgeId> {
    ids.iter().copied().map(EdgeId::new).collect()
}

/// Two prefixes reach node 2. The one through node 1 is cheaper and uses less of the
/// resource, but the only way on from node 2 leads through node 1.
fn competing_visited_sets() -> Instance {
    let arcs = [(0, 1), (1, 2), (0, 3), (3, 2), (2, 1), (1, 4)];
    instance(5, &arcs, &[10, -20, 0, 0, 0, 0], &[0, 0, 1, 1, 0, 0], &[10], 4)
}

#[test]
fn visited_sets_keep_a_costlier_heavier_prefix() {
    assert_eq!(assert_solvers_agree(&competing_visited_sets()), Some(0));
    for (name, solve) in solvers() {
        let report = solve(&competing_visited_sets(), Limits::default());
        assert_eq!(
            report.outcome.solution().unwrap().assignment(),
            &edges(&[2, 3, 4, 5]),
            "{name}"
        );
    }
}

/// At node 1 a cheap prefix uses much of both resources and a dearer one little. The
/// cached minima let the cheap one through, but each parallel edge to the sink takes it
/// over one budget.
fn competing_cost_and_resources() -> Instance {
    let arcs = [(0, 1), (0, 2), (2, 1), (1, 3), (1, 3)];
    let consumption = [3, 2, 0, 0, 1, 0, 2, 0, 0, 3];
    instance(4, &arcs, &[1, 2, 2, 0, 0], &consumption, &[4, 4], 3)
}

#[test]
fn cost_and_resources_keep_prefixes_neither_dominates() {
    assert_eq!(assert_solvers_agree(&competing_cost_and_resources()), Some(4));
}

/// The direct edge gives the first complete path, at cost 1. The longer way costs 10
/// before its last edge, of cost -20.
fn negative_last_arc() -> Instance {
    instance(4, &[(0, 3), (0, 1), (1, 2), (2, 3)], &[1, 5, 5, -20], &[], &[], 3)
}

#[test]
fn a_negative_last_arc_keeps_an_expensive_prefix() {
    assert_eq!(assert_solvers_agree(&negative_last_arc()), Some(-10));
}

/// Nodes 1 and 2 form a cycle of cost -10, which an elementary path cannot repeat.
fn negative_cycle() -> Instance {
    let arcs = [(0, 1), (1, 2), (2, 1), (2, 3), (1, 3)];
    instance(4, &arcs, &[1, -5, -5, 1, 4], &[], &[], 3)
}

#[test]
fn negative_costs_and_a_negative_cycle_stay_finite() {
    assert_eq!(assert_solvers_agree(&negative_cycle()), Some(-3));
}

/// A budget of zero admits only the edges that consume nothing, around a cycle of them.
fn zero_increments() -> Instance {
    let arcs = [(0, 3), (0, 1), (1, 2), (2, 1), (2, 3), (1, 3)];
    instance(4, &arcs, &[9, 1, 1, 1, 1, -5], &[0, 0, 0, 0, 0, 1], &[0], 3)
}

#[test]
fn zero_increments_are_free_of_the_budget() {
    assert_eq!(assert_solvers_agree(&zero_increments()), Some(3));
}

/// Three parallel edges with different costs and consumptions.
fn parallel_arcs() -> Instance {
    instance(2, &[(0, 1), (0, 1), (0, 1)], &[1, 3, 2], &[5, 2, 4], &[4], 1)
}

#[test]
fn parallel_arcs_keep_their_own_ids() {
    assert_eq!(assert_solvers_agree(&parallel_arcs()), Some(2));
    for (name, solve) in solvers() {
        let report = solve(&parallel_arcs(), Limits::default());
        assert_eq!(report.outcome.solution().unwrap().assignment(), &edges(&[2]), "{name}");
    }
}

fn self_loops() -> Instance {
    instance(2, &[(0, 0), (0, 1), (1, 1)], &[-100, 1, -100], &[], &[], 1)
}

#[test]
fn self_loops_never_lie_on_a_path() {
    assert_eq!(assert_solvers_agree(&self_loops()), Some(1));
}

/// The only edge consumes more than the budget, which the cached minima show at once.
fn over_budget() -> Instance {
    instance(2, &[(0, 1)], &[1], &[5], &[4], 1)
}

/// Each resource alone has a way within its budget, but no path keeps both.
fn conflicting_budgets() -> Instance {
    let arcs = [(0, 1), (1, 3), (0, 2), (2, 3)];
    instance(4, &arcs, &[1, 1, 1, 1], &[3, 0, 2, 0, 0, 3, 0, 2], &[4, 4], 3)
}

#[test]
fn infeasible_budgets_are_proven_before_and_during_search() {
    for (name, solve) in solvers() {
        let before = solve(&over_budget(), Limits::default());
        assert_eq!(before.outcome, Outcome::Infeasible, "{name}");
        assert_eq!(before.statistics.nodes, 0, "{name}");
        let during = solve(&conflicting_budgets(), Limits::default());
        assert_eq!(during.outcome, Outcome::Infeasible, "{name}");
        assert!(during.statistics.nodes > 0, "{name}");
    }
    assert_eq!(assert_solvers_agree(&over_budget()), None);
    assert_eq!(assert_solvers_agree(&conflicting_budgets()), None);
}

fn unreachable_sink() -> Instance {
    instance(3, &[(0, 1), (2, 1)], &[1, 1], &[], &[], 2)
}

#[test]
fn an_unreachable_sink_is_infeasible() {
    assert_eq!(assert_solvers_agree(&unreachable_sink()), None);
}

/// The source is the sink, on a cycle of negative cost.
fn source_is_sink() -> Instance {
    instance(2, &[(0, 1), (1, 0)], &[-5, -5], &[1, 1], &[0], 0)
}

#[test]
fn the_source_as_sink_gives_the_empty_path() {
    assert_eq!(assert_solvers_agree(&source_is_sink()), Some(0));
    for (name, solve) in solvers() {
        let report = solve(&source_is_sink(), Limits::default());
        assert_eq!(report.outcome.solution().unwrap().assignment(), &[], "{name}");
    }
}

/// A line through all `nodes` nodes, at cost 1 per edge, and a direct edge of cost
/// `nodes`. The cheapest path has n - 1 edges, the most that the forward and the
/// backward search reach together.
fn line_through_every_node(nodes: u32) -> Instance {
    let mut arcs: Vec<(u32, u32)> = (0..nodes - 1).map(|tail| (tail, tail + 1)).collect();
    arcs.push((0, nodes - 1));
    let mut costs = vec![1; nodes as usize - 1];
    costs.push(i64::from(nodes));
    instance(nodes, &arcs, &costs, &[], &[], nodes - 1)
}

#[test]
fn a_path_through_every_node_is_joined_at_the_edge_caps() {
    for nodes in [5, 6] {
        let optimum = i64::from(nodes) - 1;
        assert_eq!(assert_solvers_agree(&line_through_every_node(nodes)), Some(optimum));
    }
}

/// One resource with a budget near `u64::MAX`, so that each bucket spans about 2^60.
/// Two equal parallel edges lead to node 1 and consume nothing. The cheapest feasible
/// path, 0-1-3-4, joins halves that both consume about half the budget and together
/// exactly the budget. Edge 3 jumps from 0 to exactly the budget in one step. Through
/// node 3 from the source, every way on overflows.
fn large_jumps() -> Instance {
    let budget = u64::MAX - 1;
    let arcs = [(0, 1), (0, 1), (1, 2), (2, 4), (0, 3), (3, 4), (3, 2), (1, 3)];
    let costs = [1, 1, 1, 1, -10, -10, -10, -1];
    let consumption = [0, 0, 0, budget, budget, budget / 2 + 1, 0, budget / 2 - 1];
    instance(5, &arcs, &costs, &consumption, &[budget], 4)
}

#[test]
fn large_jumps_and_overflowing_sums_stay_within_the_budget() {
    assert_eq!(assert_solvers_agree(&large_jumps()), Some(-10));
}

#[test]
fn workspaces_count_labels_dominance_and_joins() {
    let instance = competing_visited_sets();
    let mut forward = LabellingWorkspace::default();
    forward.solve(&instance, Limits::default());
    let counts = forward.counts();
    assert!(counts.labels > 0 && counts.dominance_checks > 0);
    assert_eq!((counts.join_checks, counts.bucket_checks), (0, 0));

    let mut bidirectional = BidirectionalWorkspace::default();
    bidirectional.solve(&instance, Limits::default());
    let counts = bidirectional.counts();
    assert!(counts.labels > 0 && counts.join_checks > 0);
    assert_eq!(counts.bucket_checks, 0);
    bidirectional.solve(&instance, Limits::default());
    assert_eq!(bidirectional.counts(), counts);
}

#[test]
fn a_node_limit_interrupts_with_the_best_path_and_no_bound() {
    let instance = negative_last_arc();
    for (name, solve) in solvers() {
        let none = solve(
            &instance,
            Limits {
                nodes: Some(0),
                ..Limits::default()
            },
        );
        assert_eq!(none.outcome, Outcome::Unknown { bound: None }, "{name}");
        assert_eq!(none.statistics.nodes, 0, "{name}");

        // Extending the empty path finds the direct edge, at cost 1, and leaves the
        // prefix that leads to the optimum of -10 waiting.
        let one = solve(
            &instance,
            Limits {
                nodes: Some(1),
                ..Limits::default()
            },
        );
        assert_eq!(one.outcome.status(), Status::Feasible, "{name}");
        assert_eq!(one.outcome.bound(), None, "{name}");
        assert_eq!(one.outcome.solution().unwrap().assignment(), &edges(&[0]), "{name}");
        assert_eq!(one.statistics.nodes, 1, "{name}");
        assert_claims_hold(&instance, &one.outcome, Some(-10));
    }
}

/// Returns two random instances that differ only in their costs, of 2 to 8 nodes, with
/// self-loops and parallel edges, costs from -10 to 10, up to two resources with frequent
/// zero consumptions, and budgets that range from too tight to slack.
fn random_instances(seed: u64) -> [Instance; 2] {
    let mut random = SplitMix64::new(seed);
    let nodes = 2 + random.below(7) as u32;
    let edge_count = random.below(3 * u64::from(nodes) + 1) as usize;
    let (tails, heads): (Vec<u32>, Vec<u32>) = (0..edge_count)
        .map(|_| {
            (
                random.below(u64::from(nodes)) as u32,
                random.below(u64::from(nodes)) as u32,
            )
        })
        .unzip();
    let graph = Digraph::from_edges(nodes, &tails, &heads).unwrap();
    let resources = random.below(3) as usize;
    let consumption: Vec<u64> = (0..edge_count * resources)
        .map(|_| if random.below(2) == 0 { 0 } else { random.below(4) })
        .collect();
    let budgets: Vec<u64> = (0..resources).map(|_| random.below(2 * u64::from(nodes))).collect();
    let sink = NodeId::new(random.below(u64::from(nodes)) as u32);
    [(); 2].map(|()| {
        let costs = (0..edge_count).map(|_| random.below(21) as i64 - 10).collect();
        Instance::new(
            graph.clone(),
            NodeId::new(0),
            sink,
            consumption.clone(),
            budgets.clone(),
            costs,
        )
        .unwrap()
    })
}

#[test]
fn seeded_instances_agree_with_the_oracle_before_and_after_repricing() {
    let mut labelling = LabellingWorkspace::default();
    let mut bidirectional = BidirectionalWorkspace::default();
    let mut screened = BidirectionalWorkspace::with_bucket_screening();
    for seed in 0..500 {
        let [mut instance, repriced] = random_instances(seed);
        for round in 0..2 {
            if round == 1 {
                instance.set_costs(repriced.costs()).unwrap();
                assert_eq!(instance, repriced, "seed {seed}");
            }
            let optimum = assert_solvers_agree(&instance);
            let report = labelling.solve(&instance, Limits::default());
            assert_eq!(proven_optimum(&instance, &report.outcome), optimum, "seed {seed}");
            let report = bidirectional.solve(&instance, Limits::default());
            assert_eq!(proven_optimum(&instance, &report.outcome), optimum, "seed {seed}");
            let report = screened.solve(&instance, Limits::default());
            assert_eq!(proven_optimum(&instance, &report.outcome), optimum, "seed {seed}");
        }
    }
}

/// Screening skips only comparisons that cannot matter, so it changes nothing but the
/// comparison counts, and on the seeded instances it skips some.
#[test]
fn bucket_screening_changes_only_comparison_counts() {
    let mut plain = BidirectionalWorkspace::default();
    let mut screened = BidirectionalWorkspace::with_bucket_screening();
    let (mut plain_comparisons, mut screened_comparisons) = (0, 0);
    for seed in 0..500 {
        for instance in random_instances(seed) {
            let Report { outcome, statistics } = plain.solve(&instance, Limits::default());
            let screened_report = screened.solve(&instance, Limits::default());
            assert_eq!(screened_report.outcome, outcome, "seed {seed}");
            assert_eq!(screened_report.statistics.nodes, statistics.nodes, "seed {seed}");
            let (plain_counts, screened_counts) = (plain.counts(), screened.counts());
            assert_eq!(screened_counts.labels, plain_counts.labels, "seed {seed}");
            assert!(screened_counts.join_checks <= plain_counts.join_checks, "seed {seed}");
            plain_comparisons += plain_counts.dominance_checks + plain_counts.join_checks;
            screened_comparisons += screened_counts.dominance_checks + screened_counts.join_checks;
        }
    }
    assert!(screened_comparisons < plain_comparisons);
}
