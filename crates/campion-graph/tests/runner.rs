//! The adapters through `campion-runner`, on `p edge` files with hand-computed
//! optima.
//!
//! For the forest adapters, edges 1 and 3 of `tiny-edge.dimacs` join nodes 0, 1 and
//! 3 for a weight of -2, and node 2 has only a self-loop.
//!
//! `tiny-bipartite.dimacs` is a path of four nodes with a self-loop on its second.
//! Its last edge is infinite, and it would close an odd cycle if it were present.
//! The path's only maximum matching is edges 0 and 2.
//!
//! `tiny-blossom.dimacs` holds a triangle, and its second edge is infinite.
//!
//! `tiny-weighted.dimacs` is a path whose outer edges weigh 1 and whose middle edge weighs
//! 10, with an infinite edge and a heavy self-loop among its edges. So maximum weight mode
//! takes edge 2 alone, and maximum cardinality mode edges 0 and 4.
//!
//! `tiny-perfect.dimacs` is a four-cycle with an infinite diagonal and a light self-loop.
//! Its lighter perfect matching is edges 4 and 5, and its heavier one edges 0 and 2.
//! `tiny-no-perfect.dimacs` is a star, whose only way to a perfect matching is an infinite
//! edge.
//!
//! `tiny-asn.dimacs` has a parallel arc, so edges 0 and 1 are the cheapest pairs of
//! its only assignment, for a cost of 3. `bottleneck-asn.dimacs` has two assignments:
//! edges 0 and 1, which cost least in total, and edges 2 and 3, whose largest cost of 3
//! is the bottleneck. `k-best-asn.dimacs` has three assignments: edges 0 and 2 for 3, and
//! for 6 both edges 1 and 2, which differ from the first only in a parallel arc, and edges
//! 3 and 4.
//!
//! `flow-max.dimacs` saturates every arc for a flow of 5, and `tiny-max.dimacs` has an
//! infinite arc from its source to its sink.
//!
//! `tiny-sp.dimacs` has nodes 0 and 1 on a cycle through a parallel arc, and node 2 with
//! only a self-loop, so it has two components. The search closes the cycle first, which
//! numbers it after node 2. From node 0, node 1 is dominated by node 0 and node 2 cannot
//! be reached, and from node 2 nothing else can.
//!
//! The degeneracy of `tiny-edge.dimacs` is 2: nodes 0, 1 and 3 form a triangle through a
//! parallel edge, an infinite one and one with no cost, and node 2 has a self-loop alone.
//! That triangle is the file's only one, so its edges have truss number 3.
//!
//! The same triangle needs three colours, and node 2 takes the first. The triangle is
//! also the greedy clique, so the colouring is optimal.
//!
//! The triangle also bounds the treewidth of `tiny-edge.dimacs` at 2. Its nodes need no
//! fill, so min-fill eliminates them and node 2 by id, and min-degree takes node 2, of no
//! neighbours, first. Both reach width 2, the degeneracy and the minor-min-width bound,
//! which proves it optimal.
//!
//! `cut-edge.dimacs` is Stoer and Wagner's example, whose minimum cut has weight 4, and
//! infinite edges connect all the nodes of `infinite-edge.dimacs`. The minimum cut of the
//! digraph `cut-sp.dimacs` enters its first three nodes with a value of 4. A cut tree of the
//! example totals 41, which is the weight of a maximum spanning tree of the values of all
//! pairs, found by enumerating every cut outside this repository.

use std::path::{Path, PathBuf};

use campion_core::{Bound, Limits, Outcome, Solution, SolutionChecker, Status};
use campion_graph::formats::edge;
use campion_graph::runner::{
    AspvallPlassTarjan, BatageljZaversnik, BottleneckThreshold, BronKerbosch, BruteForce, Circulation, Dinic,
    EdgeIterator, Edmonds, FilterKruskal, GlobalCutFile, GreedyColouring, GreedyElimination, Gusfield, HaoOrlin,
    Hierholzer, HopcroftKarp, KURATOWSKI_SUBDIVISION, Kruskal, LeftRight, LengauerTarjan, MaximumCardinalitySearch,
    MinimumArborescence, MisraGries, Murty, Prim, PushRelabel, ShortestAugmentingPath, StoerWagner, Tarjan, WangCheng,
    WeightedBlossom,
};
use campion_graph::spanning::Instance;
use campion_graph::{
    ArcId, EdgeId, NodeId, SimpleGraph, arborescence, assignment, chordal, colouring, cut, cut_tree, degeneracy,
    dominators, flow, generators, matching, planarity, scc, truss,
};
use campion_runner::{Adapter, CostValue, RecordedSolution, RunError, RunRecord, run};

const COST: i64 = -2;
const BYTES: &[u8] = include_bytes!("fixtures/tiny-edge.dimacs");
const BIPARTITE_BYTES: &[u8] = include_bytes!("fixtures/tiny-bipartite.dimacs");
const BLOSSOM_BYTES: &[u8] = include_bytes!("fixtures/tiny-blossom.dimacs");
const ASSIGNMENT_BYTES: &[u8] = include_bytes!("fixtures/tiny-asn.dimacs");
const BOTTLENECK_BYTES: &[u8] = include_bytes!("fixtures/bottleneck-asn.dimacs");
const K_BEST_BYTES: &[u8] = include_bytes!("fixtures/k-best-asn.dimacs");
const FLOW_BYTES: &[u8] = include_bytes!("fixtures/flow-max.dimacs");
const CUT_BYTES: &[u8] = include_bytes!("fixtures/cut-edge.dimacs");
const DIRECTED_CUT_BYTES: &[u8] = include_bytes!("fixtures/cut-sp.dimacs");
const CUT_TREE_TOTAL: i64 = 41;
const SP_BYTES: &[u8] = include_bytes!("fixtures/tiny-sp.dimacs");
const ARBORESCENCE_BYTES: &[u8] = include_bytes!("fixtures/tiny-arborescence.dimacs");

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny-edge.dimacs")
}

fn weighted_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny-weighted.dimacs")
}

fn perfect_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny-perfect.dimacs")
}

fn no_perfect_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny-no-perfect.dimacs")
}

fn blossom_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny-blossom.dimacs")
}

fn bipartite_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny-bipartite.dimacs")
}

fn assignment_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny-asn.dimacs")
}

fn flow_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/flow-max.dimacs")
}

fn cut_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cut-edge.dimacs")
}

fn assert_finds_the_known_optimum(record: &RunRecord<Vec<usize>>, solver: &str) {
    assert_eq!(record.solver.id, solver);
    assert_eq!(record.instance.format, "dimacs");
    assert_eq!(record.costs.digits, 0);
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(record.bound, Some(CostValue::Integer(COST.into())));
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(COST.into()),
            certificate: vec![1, 3],
        })
    );
}

#[test]
fn every_adapter_finds_the_known_optimum() {
    let kruskal = run(&Kruskal, &fixture(), Limits::default()).unwrap();
    assert_finds_the_known_optimum(&kruskal, "graph.kruskal");

    let filter_kruskal = run(&FilterKruskal, &fixture(), Limits::default()).unwrap();
    assert_finds_the_known_optimum(&filter_kruskal, "graph.filter_kruskal");

    let prim = run(&Prim, &fixture(), Limits::default()).unwrap();
    assert_finds_the_known_optimum(&prim, "graph.prim");

    let brute_force = run(&BruteForce, &fixture(), Limits::default()).unwrap();
    assert_finds_the_known_optimum(&brute_force, "graph.brute_force");
}

#[test]
fn the_checker_accepts_the_certificate() {
    let record = run(&Kruskal, &fixture(), Limits::default()).unwrap();
    let read = edge::read(BYTES).unwrap();
    let instance = Instance::new(&read.graph, &read.weights).unwrap();

    let ids = record.solution.unwrap().certificate;
    let edges = ids.into_iter().map(|id| EdgeId::new(id as u32)).collect();

    assert_eq!(instance.check(&Solution::new(edges, COST).unwrap()), Ok(()));
}

#[test]
fn reading_ignores_the_format() {
    let expected = edge::read(BYTES).unwrap();

    assert_eq!(Kruskal.read("anything", BYTES).unwrap(), expected);
    assert_eq!(FilterKruskal.read("anything", BYTES).unwrap(), expected);
    assert_eq!(Prim.read("anything", BYTES).unwrap(), expected);
    assert_eq!(BruteForce.read("anything", BYTES).unwrap(), expected);
}

#[test]
fn the_matching_adapter_records_the_size_as_cost_and_bound() {
    let record = run(&HopcroftKarp, &bipartite_fixture(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "graph.hopcroft_karp");
    assert_eq!(record.costs.digits, 0);
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(record.bound, Some(CostValue::Integer(2)));
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(2),
            certificate: vec![0, 2],
        })
    );
}

#[test]
fn the_matching_checker_accepts_the_certificate() {
    let record = run(&HopcroftKarp, &bipartite_fixture(), Limits::default()).unwrap();
    let instance = HopcroftKarp.read("dimacs", BIPARTITE_BYTES).unwrap();

    let ids = record.solution.unwrap().certificate;
    let edges = ids.into_iter().map(|id| EdgeId::new(id as u32)).collect();

    let claimed = Solution::new(edges, 2).unwrap();
    assert_eq!(matching::Instance::new(&instance.graph).check(&claimed), Ok(()));
}

#[test]
fn the_matching_certificate_keeps_the_ids_of_the_file() {
    let file = b"p edge 3 3\ne 1 2 9223372036854775807\ne 1 3 9223372036854775807\ne 2 3 5\n";
    let instance = HopcroftKarp.read("dimacs", file).unwrap();
    assert_eq!(instance.file_edges, [EdgeId::new(2)]);

    let report = HopcroftKarp.solve(&instance, Limits::default()).unwrap();

    let solution = report.outcome.solution().unwrap();
    assert_eq!(solution.assignment(), &[2]);
    assert_eq!(solution.cost(), 1);
}

#[test]
fn the_matching_adapter_ignores_the_format() {
    let expected = HopcroftKarp.read("dimacs", BIPARTITE_BYTES).unwrap();

    assert_eq!(HopcroftKarp.read("anything", BIPARTITE_BYTES).unwrap(), expected);
}

#[test]
fn an_odd_cycle_is_a_failed_solve() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../campion-cli/tests/fixtures/triangle.dimacs");

    let error = run(&HopcroftKarp, &fixture, Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Solve { .. }), "{error}");
    assert!(error.to_string().contains("odd cycle of 3 edges"), "{error}");
}

#[test]
fn edmonds_records_the_size_as_cost_and_bound() {
    let record = run(&Edmonds, &blossom_fixture(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "graph.edmonds");
    assert_eq!(record.costs.digits, 0);
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(record.bound, Some(CostValue::Integer(3)));
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(3),
            certificate: vec![3, 5, 6],
        })
    );
}

#[test]
fn the_edmonds_certificate_keeps_the_ids_of_the_file() {
    let instance = Edmonds.read("dimacs", BLOSSOM_BYTES).unwrap();
    assert_eq!(instance.graph.edge_count(), 7);
    assert_eq!(instance.file_edges[1], EdgeId::new(2));

    let report = Edmonds.solve(&instance, Limits::default()).unwrap();

    let solution = report.outcome.solution().unwrap();
    assert_eq!(solution.assignment(), &[3, 5, 6]);
    assert_eq!(solution.cost(), 3);
}

#[test]
fn edmonds_ignores_the_format_it_is_given() {
    let expected = Edmonds.read("dimacs", BLOSSOM_BYTES).unwrap();

    assert_eq!(Edmonds.read("anything", BLOSSOM_BYTES).unwrap(), expected);
}

#[test]
fn edmonds_solves_an_odd_cycle() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../campion-cli/tests/fixtures/triangle.dimacs");

    let record = run(&Edmonds, &fixture, Limits::default()).unwrap();

    assert_eq!(record.status, Status::Optimal);
    assert_eq!(record.bound, Some(CostValue::Integer(1)));
}

#[test]
fn the_weighted_blossom_records_the_weight_as_cost_and_bound() {
    let record = run(&WeightedBlossom::default(), &weighted_fixture(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "graph.weighted_blossom");
    assert_eq!(record.solver.configuration["mode"], "maximum_weight");
    assert_eq!(record.costs.digits, 0);
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(record.bound, Some(CostValue::Integer(10)));
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(10),
            certificate: vec![2],
        })
    );
}

#[test]
fn maximum_cardinality_mode_trades_weight_for_size() {
    let record = run(
        &WeightedBlossom::MaximumCardinality,
        &weighted_fixture(),
        Limits::default(),
    )
    .unwrap();

    assert_eq!(record.solver.id, "graph.weighted_blossom");
    assert_eq!(record.solver.configuration["mode"], "maximum_cardinality");
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(2),
            certificate: vec![0, 4],
        })
    );
}

#[test]
fn minimum_perfect_mode_records_the_lightest_perfect_matching() {
    let record = run(&WeightedBlossom::MinimumPerfect, &perfect_fixture(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "graph.weighted_blossom");
    assert_eq!(record.solver.configuration["mode"], "minimum_perfect");
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(record.bound, Some(CostValue::Integer(7)));
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(7),
            certificate: vec![4, 5],
        })
    );
}

#[test]
fn minimum_perfect_mode_records_infeasible_without_a_solution() {
    let record = run(
        &WeightedBlossom::MinimumPerfect,
        &no_perfect_fixture(),
        Limits::default(),
    )
    .unwrap();

    assert_eq!(record.solver.configuration["mode"], "minimum_perfect");
    assert_eq!(record.status, Status::Infeasible);
    assert_eq!(record.solution, None);
}

#[test]
fn weights_out_of_range_are_a_failed_solve() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../campion-cli/tests/fixtures/overflow.dimacs");

    let modes = [
        WeightedBlossom::MaximumWeight,
        WeightedBlossom::MaximumCardinality,
        WeightedBlossom::MinimumPerfect,
    ];
    for mode in modes {
        let error = run(&mode, &fixture, Limits::default()).unwrap_err();

        assert!(matches!(error, RunError::Solve { .. }), "{error}");
        assert!(error.to_string().contains("cost range"), "{error}");
    }
}

#[test]
fn the_assignment_adapter_records_the_cost_and_bound() {
    let record = run(&ShortestAugmentingPath, &assignment_fixture(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "graph.assignment");
    assert_eq!(record.costs.digits, 0);
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(record.bound, Some(CostValue::Integer(3)));
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(3),
            certificate: vec![0, 1],
        })
    );
}

#[test]
fn the_assignment_checker_accepts_the_certificate() {
    let record = run(&ShortestAugmentingPath, &assignment_fixture(), Limits::default()).unwrap();
    let read = ShortestAugmentingPath.read("dimacs", ASSIGNMENT_BYTES).unwrap();
    let instance = assignment::Instance::new(&read.graph, &read.sides, &read.costs).unwrap();

    let ids = record.solution.unwrap().certificate;
    let edges = ids.into_iter().map(|id| EdgeId::new(id as u32)).collect();

    assert_eq!(instance.check(&Solution::new(edges, 3).unwrap()), Ok(()));
}

#[test]
fn the_assignment_adapter_ignores_the_format() {
    let expected = ShortestAugmentingPath.read("dimacs", ASSIGNMENT_BYTES).unwrap();

    assert_eq!(
        ShortestAugmentingPath.read("anything", ASSIGNMENT_BYTES).unwrap(),
        expected
    );
}

#[test]
fn an_infeasible_assignment_has_no_solution() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../campion-cli/tests/fixtures/infeasible-asn.dimacs");

    let record = run(&ShortestAugmentingPath, &fixture, Limits::default()).unwrap();

    assert_eq!(record.status, Status::Infeasible);
    assert_eq!(record.solution, None);
}

#[test]
fn the_bottleneck_adapter_records_the_largest_cost_and_its_edges() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/bottleneck-asn.dimacs");

    let record = run(&BottleneckThreshold, &fixture, Limits::default()).unwrap();

    assert_eq!(record.solver.id, "graph.bottleneck_assignment");
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(record.bound, Some(CostValue::Integer(3)));
    let solution = record.solution.unwrap();
    assert_eq!(solution.cost, CostValue::Integer(3));
    assert_eq!(solution.certificate, [2, 3]);

    let read = BottleneckThreshold.read("anything", BOTTLENECK_BYTES).unwrap();
    let instance = assignment::Instance::new(&read.graph, &read.sides, &read.costs).unwrap();
    let edges: Vec<EdgeId> = solution.certificate.iter().map(|&id| EdgeId::new(id as u32)).collect();
    assert_eq!(instance.check_bottleneck(&edges, &[NodeId::new(1)]), Ok(3));
}

#[test]
fn an_infeasible_bottleneck_assignment_has_no_solution() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../campion-cli/tests/fixtures/infeasible-asn.dimacs");

    let record = run(&BottleneckThreshold, &fixture, Limits::default()).unwrap();

    assert_eq!(record.status, Status::Infeasible);
    assert_eq!(record.solution, None);
}

#[test]
fn the_k_best_adapter_records_the_sum_of_the_costs_and_every_assignment() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/k-best-asn.dimacs");

    let record = run(&Murty::default(), &fixture, Limits::default()).unwrap();

    assert_eq!(record.solver.id, "graph.k_best_assignment");
    assert_eq!(record.solver.configuration["k"], "10");
    assert_eq!(record.status, Status::Feasible);
    let solution = record.solution.unwrap();
    assert_eq!(solution.cost, CostValue::Integer(15));
    assert_eq!(solution.certificate, [2, 0, 2, 2, 1, 2, 2, 3, 4]);

    let read = Murty::default().read("anything", K_BEST_BYTES).unwrap();
    let instance = assignment::Instance::new(&read.graph, &read.sides, &read.costs).unwrap();
    let claimed: Vec<Vec<EdgeId>> = solution
        .certificate
        .chunks(3)
        .map(|chunk| chunk[1..].iter().map(|&id| EdgeId::new(id as u32)).collect())
        .collect();
    assert_eq!(instance.check_k_best(&claimed), Ok(vec![3, 6, 6]));
}

#[test]
fn the_k_best_adapter_lists_only_k_assignments() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/k-best-asn.dimacs");

    let record = run(&Murty { k: 2 }, &fixture, Limits::default()).unwrap();

    assert_eq!(record.solver.configuration["k"], "2");
    let solution = record.solution.unwrap();
    assert_eq!(solution.cost, CostValue::Integer(9));
    assert_eq!(solution.certificate, [2, 0, 2, 2, 1, 2]);
}

#[test]
fn an_infeasible_k_best_assignment_has_no_solution() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../campion-cli/tests/fixtures/infeasible-asn.dimacs");

    let record = run(&Murty::default(), &fixture, Limits::default()).unwrap();

    assert_eq!(record.status, Status::Infeasible);
    assert_eq!(record.solution, None);
}

#[test]
fn an_assignment_that_could_overflow_is_a_failed_solve() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../campion-cli/tests/fixtures/overflow-asn.dimacs");

    let error = run(&ShortestAugmentingPath, &fixture, Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Solve { .. }), "{error}");
    assert!(error.to_string().contains("overflow"), "{error}");
}

#[test]
fn dinic_records_the_flow_and_its_value() {
    let record = run(&Dinic, &flow_fixture(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "graph.dinic");
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(record.bound, Some(CostValue::Integer(5)));
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(5),
            certificate: vec![3, 2, 1, 2, 3],
        })
    );
    assert_eq!(record.statistics.nodes, 0);
}

#[test]
fn dinic_gives_a_certificate_the_checker_accepts() {
    let record = run(&Dinic, &flow_fixture(), Limits::default()).unwrap();
    let read = Dinic.read("dimacs", FLOW_BYTES).unwrap();
    let instance = flow::Instance::directed(&read.graph, &read.capacities, read.source, read.sink).unwrap();

    let flows = record.solution.unwrap().certificate;

    assert_eq!(instance.check(&Solution::new(flows, 5).unwrap()), Ok(()));
}

#[test]
fn dinic_ignores_the_format_it_is_given() {
    assert_eq!(
        Dinic.read("anything", FLOW_BYTES).unwrap(),
        Dinic.read("dimacs", FLOW_BYTES).unwrap()
    );
}

#[test]
fn an_infinite_path_from_source_to_sink_has_no_solution() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny-max.dimacs");

    let record = run(&Dinic, &fixture, Limits::default()).unwrap();

    assert_eq!(record.status, Status::Infeasible);
    assert_eq!(record.solution, None);
}

#[test]
fn a_flow_that_could_overflow_is_a_failed_solve() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../campion-cli/tests/fixtures/overflow-max.dimacs");

    let error = run(&Dinic, &fixture, Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Solve { .. }), "{error}");
    assert!(error.to_string().contains("overflow"), "{error}");
}

/// The fixture's flow saturates every arc, so it is the only maximum flow.
#[test]
fn push_relabel_records_dinics_flow_and_value_in_both_modes() {
    let read = PushRelabel::HighestLabel.read("dimacs", FLOW_BYTES).unwrap();
    let instance = flow::Instance::directed(&read.graph, &read.capacities, read.source, read.sink).unwrap();
    for (adapter, mode) in [
        (PushRelabel::HighestLabel, "highest_label"),
        (PushRelabel::Fifo, "fifo"),
    ] {
        let record = run(&adapter, &flow_fixture(), Limits::default()).unwrap();

        assert_eq!(record.solver.id, "graph.push_relabel");
        assert_eq!(record.solver.configuration["mode"], mode);
        assert_eq!(record.status, Status::Optimal);
        let solution = record.solution.unwrap();
        assert_eq!(solution.cost, CostValue::Integer(5));
        assert_eq!(solution.certificate, [3, 2, 1, 2, 3]);
        assert_eq!(instance.check(&Solution::new(solution.certificate, 5).unwrap()), Ok(()));
    }
}

#[test]
fn push_relabel_records_an_infinite_path_as_infeasible() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny-max.dimacs");
    for adapter in [PushRelabel::HighestLabel, PushRelabel::Fifo] {
        let record = run(&adapter, &fixture, Limits::default()).unwrap();

        assert_eq!(record.status, Status::Infeasible);
        assert_eq!(record.solution, None);
    }
}

#[test]
fn stoer_wagner_records_the_cut_and_its_value() {
    let record = run(&StoerWagner, &cut_fixture(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "graph.stoer_wagner");
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(record.bound, Some(CostValue::Integer(4)));
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(4),
            certificate: vec![false, false, true, true, false, false, true, true],
        })
    );
    assert_eq!(record.statistics.nodes, 0);
}

#[test]
fn stoer_wagner_gives_a_certificate_the_checker_accepts() {
    let record = run(&StoerWagner, &cut_fixture(), Limits::default()).unwrap();
    let read = StoerWagner.read("dimacs", CUT_BYTES).unwrap();
    let instance = cut::Instance::new(&read.graph, &read.weights).unwrap();

    let side = record.solution.unwrap().certificate;

    assert_eq!(instance.check(&Solution::new(side, 4).unwrap()), Ok(()));
}

#[test]
fn stoer_wagner_ignores_the_format_it_is_given() {
    assert_eq!(
        StoerWagner.read("anything", CUT_BYTES).unwrap(),
        StoerWagner.read("dimacs", CUT_BYTES).unwrap()
    );
}

#[test]
fn hao_orlin_records_the_cut_of_a_digraph_and_its_value() {
    let record = run(&HaoOrlin, &named_fixture("cut-sp.dimacs"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "graph.hao_orlin");
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(record.bound, Some(CostValue::Integer(4)));
    let side = vec![true, true, true, false, false, false];
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(4),
            certificate: side.clone(),
        })
    );
    assert_eq!(record.statistics.nodes, 0);
    let GlobalCutFile::Directed(file) = HaoOrlin.read("dimacs", DIRECTED_CUT_BYTES).unwrap() else {
        panic!("a `p sp` file is a digraph");
    };
    let network = cut::Network::directed(&file.graph, &file.weights).unwrap();
    assert_eq!(network.check(&Solution::new(side, 4).unwrap()), Ok(()));
}

#[test]
fn hao_orlin_finds_stoer_and_wagners_value_on_a_graph() {
    let record = run(&HaoOrlin, &cut_fixture(), Limits::default()).unwrap();

    assert_eq!(record.status, Status::Optimal);
    let solution = record.solution.unwrap();
    assert_eq!(solution.cost, CostValue::Integer(4));
    assert!(!solution.certificate[0]);
    let GlobalCutFile::Undirected(file) = HaoOrlin.read("dimacs", CUT_BYTES).unwrap() else {
        panic!("a `p edge` file is a graph");
    };
    let network = cut::Network::undirected(&file.graph, &file.weights).unwrap();
    assert_eq!(network.check(&Solution::new(solution.certificate, 4).unwrap()), Ok(()));
}

#[test]
fn hao_orlin_records_infinite_edges_that_connect_every_node_as_infeasible() {
    let record = run(&HaoOrlin, &named_fixture("infinite-edge.dimacs"), Limits::default()).unwrap();

    assert_eq!(record.status, Status::Infeasible);
    assert_eq!(record.solution, None);
}

#[test]
fn hao_orlin_refuses_another_form_of_file() {
    let error = run(&HaoOrlin, &flow_fixture(), Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Read { .. }), "{error}");
}

#[test]
fn a_negative_capacity_is_a_failed_directed_cut() {
    let error = run(&HaoOrlin, &named_fixture("tiny-sp.dimacs"), Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Solve { .. }), "{error}");
    assert!(error.to_string().contains("not valid"), "{error}");
}

#[test]
fn infinite_edges_that_connect_every_node_have_no_cut() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/infinite-edge.dimacs");

    let record = run(&StoerWagner, &fixture, Limits::default()).unwrap();

    assert_eq!(record.status, Status::Infeasible);
    assert_eq!(record.solution, None);
}

#[test]
fn a_negative_weight_is_a_failed_cut() {
    let error = run(&StoerWagner, &fixture(), Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Solve { .. }), "{error}");
    assert!(error.to_string().contains("not valid"), "{error}");
}

#[test]
fn a_cut_that_could_overflow_is_a_failed_solve() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../campion-cli/tests/fixtures/overflow.dimacs");

    let error = run(&StoerWagner, &fixture, Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Solve { .. }), "{error}");
    assert!(error.to_string().contains("overflow"), "{error}");
}

#[test]
fn gusfield_records_the_tree_and_its_total() {
    let record = run(&Gusfield, &cut_fixture(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "graph.cut_tree");
    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.bound, None);
    let solution = record.solution.unwrap();
    assert_eq!(solution.cost, CostValue::Integer(CUT_TREE_TOTAL.into()));
    assert_eq!(solution.certificate.len(), 2 * 7);
    assert_eq!(record.statistics.nodes, 0);
}

#[test]
fn gusfield_gives_a_certificate_of_a_cut_tree() {
    let record = run(&Gusfield, &cut_fixture(), Limits::default()).unwrap();
    let read = Gusfield.read("dimacs", CUT_BYTES).unwrap();
    let instance = cut_tree::Instance::new(&read.graph, &read.weights).unwrap();

    let certificate = record.solution.unwrap().certificate;
    let edges: Vec<cut_tree::TreeEdge<i64>> = certificate
        .chunks(2)
        .zip(1..)
        .map(|(pair, child)| cut_tree::TreeEdge {
            child: NodeId::new(child),
            parent: NodeId::new(pair[0] as u32),
            value: pair[1],
        })
        .collect();

    assert_eq!(instance.check_minimum(&edges), Ok(()));
    assert_eq!(instance.check(&Solution::new(edges, CUT_TREE_TOTAL).unwrap()), Ok(()));
}

#[test]
fn gusfield_ignores_the_format_it_is_given() {
    assert_eq!(
        Gusfield.read("anything", CUT_BYTES).unwrap(),
        Gusfield.read("dimacs", CUT_BYTES).unwrap()
    );
}

#[test]
fn an_infinite_weight_is_a_failed_cut_tree() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/infinite-edge.dimacs");

    let error = run(&Gusfield, &fixture, Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Solve { .. }), "{error}");
    assert!(error.to_string().contains("not valid"), "{error}");
}

#[test]
fn a_negative_weight_is_a_failed_cut_tree() {
    let error = run(&Gusfield, &fixture(), Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Solve { .. }), "{error}");
    assert!(error.to_string().contains("not valid"), "{error}");
}

#[test]
fn a_cut_tree_that_could_overflow_is_a_failed_solve() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../campion-cli/tests/fixtures/overflow.dimacs");

    let error = run(&Gusfield, &fixture, Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Solve { .. }), "{error}");
    assert!(error.to_string().contains("overflow"), "{error}");
}

#[test]
fn tarjan_reports_the_component_count_with_a_label_per_node() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny-sp.dimacs");

    let record = run(&Tarjan, &fixture, Limits::default()).unwrap();

    assert_eq!(record.solver.id, "graph.scc");
    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.statistics.nodes, 0);
    let solution = record.solution.unwrap();
    assert_eq!(solution.cost, CostValue::Integer(2));
    assert_eq!(solution.certificate, [1, 1, 0]);

    let graph = Tarjan.read("dimacs", SP_BYTES).unwrap();
    let claimed = Solution::new(solution.certificate, 2).unwrap();
    assert_eq!(scc::Instance::new(&graph).check(&claimed), Ok(()));
}

#[test]
fn tarjan_ignores_the_weights() {
    let mut record = Vec::new();
    for weight in ["0", "-5", "9223372036854775807"] {
        let file = format!("p sp 2 2\na 1 2 {weight}\na 2 1 {weight}\n");
        let graph = Tarjan.read("dimacs", file.as_bytes()).unwrap();
        record.push(
            Tarjan
                .solve(&graph, Limits::default())
                .unwrap()
                .outcome
                .solution()
                .unwrap()
                .cost(),
        );
    }

    assert_eq!(record, [1, 1, 1]);
}

fn sp_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny-sp.dimacs")
}

#[test]
fn lengauer_tarjan_reports_the_depth_sum_with_the_dominators_and_the_order() {
    let adapter = LengauerTarjan::default();

    let record = run(&adapter, &sp_fixture(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "graph.dominators");
    assert_eq!(record.solver.configuration["root"], "1");
    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.statistics.nodes, 0);
    let solution = record.solution.unwrap();
    assert_eq!(solution.cost, CostValue::Integer(1));
    assert_eq!(solution.certificate, [-1, 0, -1, 0, 1]);

    let graph = adapter.read("dimacs", SP_BYTES).unwrap();
    let instance = dominators::Instance::new(&graph, adapter.root).unwrap();
    let claimed = [None, Some(NodeId::new(0)), None];
    let order = [NodeId::new(0), NodeId::new(1)];
    assert_eq!(instance.check_low_high(&claimed, &order), Ok(()));
}

#[test]
fn lengauer_tarjan_starts_from_the_root_it_is_given() {
    let adapter = LengauerTarjan { root: NodeId::new(2) };

    let record = run(&adapter, &sp_fixture(), Limits::default()).unwrap();

    assert_eq!(record.solver.configuration["root"], "3");
    let solution = record.solution.unwrap();
    assert_eq!(solution.cost, CostValue::Integer(0));
    assert_eq!(solution.certificate, [-1, -1, -1, 2]);
}

#[test]
fn lengauer_tarjan_fails_on_a_root_the_file_lacks() {
    let adapter = LengauerTarjan { root: NodeId::new(3) };

    let error = run(&adapter, &sp_fixture(), Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Solve { .. }), "{error}");
}

#[test]
fn lengauer_tarjan_refuses_another_form_of_file() {
    let error = run(&LengauerTarjan::default(), &fixture(), Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Read { .. }), "{error}");
}

fn named_fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

#[test]
fn aspvall_plass_tarjan_records_a_satisfying_assignment_at_cost_zero() {
    let record = run(
        &AspvallPlassTarjan,
        &named_fixture("tiny-cnf.dimacs"),
        Limits::default(),
    )
    .unwrap();

    assert_eq!(record.solver.id, "graph.two_sat");
    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.statistics.nodes, 0);
    let solution = record.solution.unwrap();
    assert_eq!(solution.cost, CostValue::Integer(0));
    assert_eq!(solution.certificate, [false, true, false]);
}

#[test]
fn aspvall_plass_tarjan_records_an_unsatisfiable_formula_as_infeasible() {
    let record = run(
        &AspvallPlassTarjan,
        &named_fixture("unsatisfiable-cnf.dimacs"),
        Limits::default(),
    )
    .unwrap();

    assert_eq!(record.status, Status::Infeasible);
    assert_eq!(record.solution, None);
}

#[test]
fn aspvall_plass_tarjan_refuses_another_form_of_file() {
    let error = run(&AspvallPlassTarjan, &fixture(), Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Read { .. }), "{error}");
}

/// `two-triangles.dimacs` has odd nodes 3 and 4, so its trail runs from node 3 by way of
/// both triangles to node 4. `tiny-euler-sp.dimacs` has a surplus at node 1 and a deficit
/// at node 2, so its trail runs from node 1, taking the self-loop at node 2 on the way.
#[test]
fn hierholzer_records_a_trail_of_every_edge_of_a_graph_or_a_digraph() {
    let trails: [(&str, &[u32]); 2] = [
        ("two-triangles.dimacs", &[4, 0, 2, 12, 6, 8, 10]),
        ("tiny-euler-sp.dimacs", &[0, 8, 2, 4, 6]),
    ];
    for (name, arcs) in trails {
        let path = named_fixture(name);
        let record = run(&Hierholzer, &path, Limits::default()).unwrap();

        assert_eq!(record.solver.id, "graph.euler");
        assert_eq!(record.status, Status::Feasible);
        assert_eq!(record.statistics.nodes, 0);
        let solution = record.solution.unwrap();
        assert_eq!(solution.cost, CostValue::Integer(arcs.len() as i128));
        assert_eq!(solution.certificate, arcs, "{name}");
        let instance = Hierholzer.read("dimacs", &std::fs::read(&path).unwrap()).unwrap();
        let trail: Vec<ArcId> = arcs.iter().copied().map(ArcId::new).collect();
        assert_eq!(instance.check_trail(&trail), Ok(()), "{name}");
    }
}

/// The self-loop of `tiny-edge.dimacs` and of `tiny-sp.dimacs` lies apart from their other
/// edges, and the nodes of `tiny-arborescence.dimacs` are out of balance by more than two.
#[test]
fn hierholzer_records_a_graph_without_a_trail_as_infeasible() {
    for name in ["tiny-edge.dimacs", "tiny-sp.dimacs", "tiny-arborescence.dimacs"] {
        let record = run(&Hierholzer, &named_fixture(name), Limits::default()).unwrap();

        assert_eq!(record.status, Status::Infeasible, "{name}");
        assert_eq!(record.solution, None, "{name}");
    }
}

#[test]
fn hierholzer_refuses_another_form_of_file() {
    let error = run(&Hierholzer, &flow_fixture(), Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Read { .. }), "{error}");
}

/// `tiny-min.dimacs` sends 3 units from node 1 to node 3 within its bounds, and only 3 of
/// the 4 units that `infeasible-min.dimacs` asks for can reach its node 3.
#[test]
fn circulation_records_a_feasible_flow_at_cost_zero() {
    let path = named_fixture("tiny-min.dimacs");
    let record = run(&Circulation, &path, Limits::default()).unwrap();

    assert_eq!(record.solver.id, "graph.circulation");
    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.statistics.nodes, 0);
    let solution = record.solution.unwrap();
    assert_eq!(solution.cost, CostValue::Integer(0));
    let instance = Circulation.read("dimacs", &std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(instance.check_flow(&solution.certificate), Ok(()));
}

#[test]
fn circulation_records_a_shortfall_as_infeasible() {
    let record = run(&Circulation, &named_fixture("infeasible-min.dimacs"), Limits::default()).unwrap();

    assert_eq!(record.status, Status::Infeasible);
    assert_eq!(record.solution, None);
}

#[test]
fn circulation_refuses_unbalanced_supplies_and_another_form_of_file() {
    for path in [named_fixture("unbalanced-min.dimacs"), flow_fixture()] {
        let error = run(&Circulation, &path, Limits::default()).unwrap_err();

        assert!(matches!(error, RunError::Read { .. }), "{error}");
    }
}

#[test]
fn tarjan_refuses_another_form_of_file() {
    let error = run(&Tarjan, &fixture(), Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Read { .. }), "{error}");
}

#[test]
fn batagelj_zaversnik_reports_the_degeneracy_with_core_numbers_and_an_order() {
    let record = run(&BatageljZaversnik, &fixture(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "graph.degeneracy");
    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.statistics.nodes, 0);
    let solution = record.solution.unwrap();
    assert_eq!(solution.cost, CostValue::Integer(2));
    assert_eq!(solution.certificate, [2, 2, 0, 2, 2, 3, 1, 0]);

    let graph = BatageljZaversnik.read("dimacs", BYTES).unwrap();
    let (core_numbers, order) = solution.certificate.split_at(graph.node_count() as usize);
    let order: Vec<NodeId> = order.iter().map(|&node| NodeId::new(node)).collect();
    let instance = degeneracy::Instance::new(&graph);
    assert_eq!(instance.check_decomposition(core_numbers, &order, 2), Ok(()));
}

#[test]
fn batagelj_zaversnik_refuses_another_form_of_file() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny-sp.dimacs");

    let error = run(&BatageljZaversnik, &fixture, Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Read { .. }), "{error}");
}

#[test]
fn greedy_colouring_proves_the_triangle_optimal_with_its_clique() {
    for heuristic in [
        GreedyColouring::Dsatur,
        GreedyColouring::LargestFirst,
        GreedyColouring::SmallestLast,
        GreedyColouring::Rlf,
    ] {
        let record = run(&heuristic, &fixture(), Limits::default()).unwrap();

        assert_eq!(record.solver.id, "graph.dsatur");
        assert_eq!(record.status, Status::Optimal);
        assert_eq!(record.bound, Some(CostValue::Integer(3)));
        assert_eq!(record.statistics.nodes, 0);
        let solution = record.solution.unwrap();
        assert_eq!(solution.cost, CostValue::Integer(3));

        let graph = heuristic.read("dimacs", BYTES).unwrap();
        let (colours, clique) = solution.certificate.split_at(graph.node_count() as usize);
        let clique: Vec<NodeId> = clique.iter().map(|&node| NodeId::new(node)).collect();
        let instance = colouring::Instance::new(&graph);
        assert_eq!(instance.check_colouring(colours, 3), Ok(()));
        assert_eq!(instance.check_clique(&clique), Ok(()));
    }
}

#[test]
fn greedy_colouring_names_its_heuristic_and_its_certificate_starts_with_the_colours() {
    let record = run(&GreedyColouring::Dsatur, &fixture(), Limits::default()).unwrap();
    assert_eq!(record.solver.configuration["algorithm"], "dsatur");
    assert_eq!(record.solution.unwrap().certificate, [0, 1, 0, 2, 0, 1, 3]);

    let record = run(&GreedyColouring::SmallestLast, &fixture(), Limits::default()).unwrap();
    assert_eq!(record.solver.configuration["algorithm"], "smallest_last");
}

/// A five-cycle needs three colours, but its largest clique has two nodes, so the clique
/// cannot prove the colouring optimal.
#[test]
fn greedy_colouring_reports_feasible_with_the_clique_as_the_bound() {
    let graph = generators::cycle(5).unwrap();

    let report = GreedyColouring::Dsatur.solve(&graph, Limits::default()).unwrap();

    let Outcome::Feasible { solution, bound } = report.outcome else {
        panic!("a clique of two cannot prove three colours optimal");
    };
    assert_eq!(solution.cost(), 3);
    assert_eq!(bound, Some(Bound::from(2)));
    assert_eq!(solution.assignment().len(), 5 + 2);
}

#[test]
fn greedy_elimination_proves_the_width_that_meets_the_degeneracy() {
    for (adapter, id, order) in [
        (GreedyElimination::MinFill, "graph.min_fill", [0, 1, 2, 3]),
        (GreedyElimination::MinDegree, "graph.min_degree", [2, 0, 1, 3]),
    ] {
        let record = run(&adapter, &fixture(), Limits::default()).unwrap();

        assert_eq!(record.solver.id, id);
        assert_eq!(record.status, Status::Optimal);
        assert_eq!(record.statistics.nodes, 0);
        let solution = record.solution.unwrap();
        assert_eq!(solution.cost, CostValue::Integer(2));
        assert_eq!(solution.certificate, order);
    }
}

/// A grid of three by three nodes has degeneracy 2 and treewidth 3, which the
/// minor-min-width bound meets.
#[test]
fn greedy_elimination_proves_a_width_above_the_degeneracy_by_the_minor_bound() {
    let graph = generators::grid(3, 3).unwrap();

    for adapter in [GreedyElimination::MinFill, GreedyElimination::MinDegree] {
        let report = adapter.solve(&graph, Limits::default()).unwrap();

        let Outcome::Optimal { solution, .. } = report.outcome else {
            panic!("the minor-min-width bound proves width 3 optimal");
        };
        assert_eq!(solution.cost(), 3);
        assert_eq!(solution.assignment().len(), 9);
    }
}

/// A grid of five by five nodes has treewidth 5, and its minor-min-width bound is 4.
#[test]
fn greedy_elimination_reports_feasible_with_the_larger_bound() {
    let graph = generators::grid(5, 5).unwrap();

    for adapter in [GreedyElimination::MinFill, GreedyElimination::MinDegree] {
        let report = adapter.solve(&graph, Limits::default()).unwrap();

        let Outcome::Feasible { solution, bound } = report.outcome else {
            panic!("a bound of 4 cannot prove width 5 optimal");
        };
        assert_eq!(solution.cost(), 5);
        assert_eq!(bound, Some(Bound::from(4)));
    }
}

#[test]
fn greedy_elimination_refuses_another_form_of_file() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny-sp.dimacs");

    let error = run(&GreedyElimination::MinFill, &fixture, Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Read { .. }), "{error}");
}

/// The triangle of nodes 0, 1 and 3 in `tiny-edge.dimacs`, which a parallel edge joins
/// twice, is chordal, and so is node 2, alone with its self-loop.
#[test]
fn maximum_cardinality_search_proves_the_largest_clique_of_a_chordal_graph() {
    let record = run(&MaximumCardinalitySearch, &fixture(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "graph.chordal");
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(record.statistics.nodes, 0);
    let solution = record.solution.unwrap();
    assert_eq!(solution.cost, CostValue::Integer(3));
    assert_eq!(solution.certificate, [2, 1, 3, 0, 0, 1, 3]);

    let graph = MaximumCardinalitySearch.read("dimacs", BYTES).unwrap();
    let (order, clique) = solution.certificate.split_at(graph.node_count() as usize);
    let order: Vec<NodeId> = order.iter().map(|&node| NodeId::new(node)).collect();
    let clique: Vec<NodeId> = clique.iter().map(|&node| NodeId::new(node)).collect();
    assert_eq!(chordal::Instance::new(&graph).check_elimination_order(&order), Ok(()));
    assert_eq!(colouring::Instance::new(&graph).check_clique(&clique), Ok(()));
}

#[test]
fn maximum_cardinality_search_reports_a_graph_with_a_chordless_cycle_infeasible() {
    let square = generators::cycle(4).unwrap();

    let report = MaximumCardinalitySearch.solve(&square, Limits::default()).unwrap();

    assert!(matches!(report.outcome, Outcome::Infeasible));
}

#[test]
fn maximum_cardinality_search_refuses_another_form_of_file() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny-sp.dimacs");

    let error = run(&MaximumCardinalitySearch, &fixture, Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Read { .. }), "{error}");
}

/// The triangle of nodes 0, 1 and 3, whose edges 0 and 1 are parallel, lies beside node 2 with
/// its self-loop, edge 2. The inside of the triangle, the loop and the parallel pair are a
/// face each, and all share the outer face.
#[test]
fn left_right_records_the_rotation_and_the_faces_of_a_planar_graph() {
    let record = run(&LeftRight, &fixture(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "graph.planarity");
    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.statistics.nodes, 0);
    assert_eq!(record.evidence, None);
    let solution = record.solution.unwrap();
    assert_eq!(solution.cost, CostValue::Integer(4));
    // Node 0 has edges 0, 1 and 4, node 1 the parallel two the other way round and edge 3,
    // node 2 its loop and node 3 edges 4 and 3.
    assert_eq!(solution.certificate, [0, 3, 8, 2, 1, 7, 4, 5, 9, 6]);

    let graph = LeftRight.read("dimacs", BYTES).unwrap();
    let embedding = planarity::Embedding {
        rotation: solution.certificate.iter().copied().map(ArcId::new).collect(),
        face_count: 4,
    };
    assert_eq!(planarity::Instance::new(&graph).check_embedding(&embedding), Ok(()));
}

/// The command's test asserts the evidence's payload.
#[test]
fn left_right_records_a_graph_that_is_not_planar_as_infeasible_with_evidence() {
    let record = run(&LeftRight, &named_fixture("kuratowski-edge.dimacs"), Limits::default()).unwrap();

    assert_eq!(record.status, Status::Infeasible);
    assert_eq!(record.solution, None);
    assert_eq!(record.evidence.unwrap().kind, KURATOWSKI_SUBDIVISION);
}

#[test]
fn left_right_refuses_another_form_of_file() {
    let error = run(&LeftRight, &named_fixture("tiny-sp.dimacs"), Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Read { .. }), "{error}");
}

#[test]
fn greedy_colouring_refuses_another_form_of_file() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny-sp.dimacs");

    let error = run(&GreedyColouring::Dsatur, &fixture, Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Read { .. }), "{error}");
}

#[test]
fn the_edge_iterator_reports_the_triangles_with_each_node_s_count() {
    let record = run(&EdgeIterator, &fixture(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "graph.triangles");
    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.statistics.nodes, 0);
    let solution = record.solution.unwrap();
    assert_eq!(solution.cost, CostValue::Integer(1));
    assert_eq!(solution.certificate, [1, 1, 0, 1]);
}

#[test]
fn the_edge_iterator_refuses_another_form_of_file() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny-sp.dimacs");

    let error = run(&EdgeIterator, &fixture, Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Read { .. }), "{error}");
}

/// `tiny-edge.dimacs` has two maximal cliques: the triangle 0, 1, 3, through a parallel
/// edge, and node 2, which has only a self-loop.
#[test]
fn bron_kerbosch_reports_the_number_of_maximal_cliques_of_each_size() {
    let record = run(&BronKerbosch, &fixture(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "graph.maximal_cliques");
    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.statistics.nodes, 0);
    let solution = record.solution.unwrap();
    assert_eq!(solution.cost, CostValue::Integer(2));
    assert_eq!(solution.certificate, [0, 1, 0, 1]);
}

/// The path 0 - 1 - 2 - 3 of `tiny-bipartite.dimacs` with its self-loop and with its infinite
/// edge, which is an edge like any other here and closes a triangle.
#[test]
fn misra_gries_reports_each_edge_s_colour_and_none_for_a_self_loop() {
    let record = run(&MisraGries, &bipartite_fixture(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "graph.edge_colouring");
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(record.bound, Some(CostValue::Integer(3)));
    assert_eq!(record.statistics.nodes, 0);
    let solution = record.solution.unwrap();
    assert_eq!(solution.cost, CostValue::Integer(3));
    assert_eq!(solution.certificate, [0, 2, 0, -1, 1]);
}

#[test]
fn misra_gries_reports_feasible_with_the_degree_as_the_bound() {
    let graph = generators::cycle(5).unwrap();

    let report = MisraGries.solve(&graph, Limits::default()).unwrap();

    let Outcome::Feasible { solution, bound } = report.outcome else {
        panic!("a degree of two cannot prove three colours optimal");
    };
    assert_eq!(solution.cost(), 3);
    assert_eq!(bound, Some(Bound::from(2)));
}

/// The triangle of `tiny-edge.dimacs` has a parallel edge.
#[test]
fn misra_gries_fails_on_parallel_edges_beside_an_odd_cycle() {
    let error = run(&MisraGries, &fixture(), Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Solve { .. }), "{error}");
}

#[test]
fn wang_cheng_reports_the_largest_truss_with_each_edge_s_number_and_the_order() {
    let record = run(&WangCheng, &fixture(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "graph.k_truss");
    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.statistics.nodes, 0);
    let solution = record.solution.unwrap();
    assert_eq!(solution.cost, CostValue::Integer(3));
    let (truss_numbers, order) = solution.certificate.split_at(5);
    assert_eq!(truss_numbers, [3, 3, 0, 3, 3]);

    let graph = WangCheng.read("dimacs", BYTES).unwrap();
    let truss_numbers: Vec<Option<u32>> = truss_numbers
        .iter()
        .map(|&number| (number > 0).then_some(number))
        .collect();
    let order: Vec<[NodeId; 2]> = order
        .chunks(2)
        .map(|pair| [NodeId::new(pair[0]), NodeId::new(pair[1])])
        .collect();
    let simple = SimpleGraph::new(&graph);
    assert_eq!(
        truss::Instance::new(&simple).check_decomposition(&truss_numbers, &order, 3),
        Ok(())
    );
}

#[test]
fn wang_cheng_refuses_another_form_of_file() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny-sp.dimacs");

    let error = run(&WangCheng, &fixture, Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Read { .. }), "{error}");
}

fn arborescence_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny-arborescence.dimacs")
}

#[test]
fn minimum_arborescence_reports_the_weight_and_the_edges_from_the_first_node() {
    let adapter = MinimumArborescence::default();

    let record = run(&adapter, &arborescence_fixture(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "graph.arborescence");
    assert_eq!(record.solver.configuration["root"], "1");
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(record.statistics.nodes, 0);
    let solution = record.solution.unwrap();
    assert_eq!(solution.cost, CostValue::Integer(13));
    assert_eq!(solution.certificate, [0, 2, 3, 5]);

    let file = adapter.read("dimacs", ARBORESCENCE_BYTES).unwrap();
    let instance = arborescence::Instance::new(&file.graph, &file.weights, adapter.root).unwrap();
    let edges = solution
        .certificate
        .iter()
        .map(|&edge| EdgeId::new(edge as u32))
        .collect();
    assert_eq!(instance.check(&Solution::new(edges, 13).unwrap()), Ok(()));
}

#[test]
fn minimum_arborescence_starts_from_the_root_it_is_given() {
    let adapter = MinimumArborescence { root: NodeId::new(2) };

    let record = run(&adapter, &arborescence_fixture(), Limits::default()).unwrap();

    assert_eq!(record.solver.configuration["root"], "3");
    let solution = record.solution.unwrap();
    assert_eq!(solution.cost, CostValue::Integer(9));
    assert_eq!(solution.certificate, [2, 3, 5, 8]);
}

#[test]
fn minimum_arborescence_reports_an_unreachable_node_as_infeasible() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny-sp.dimacs");

    let record = run(&MinimumArborescence::default(), &fixture, Limits::default()).unwrap();

    assert_eq!(record.status, Status::Infeasible);
    assert_eq!(record.solution, None);
}

#[test]
fn minimum_arborescence_fails_on_a_root_the_file_lacks() {
    let adapter = MinimumArborescence { root: NodeId::new(5) };

    let error = run(&adapter, &arborescence_fixture(), Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Solve { .. }), "{error}");
}

#[test]
fn minimum_arborescence_fails_on_weights_out_of_range() {
    let adapter = MinimumArborescence::default();
    let file = adapter
        .read("dimacs", b"p sp 2 1\na 1 2 -9223372036854775808\n")
        .unwrap();

    let error = adapter.solve(&file, Limits::default()).unwrap_err();

    assert!(error.to_string().contains("overflow"), "{error}");
}

#[test]
fn minimum_arborescence_refuses_another_form_of_file() {
    let error = run(&MinimumArborescence::default(), &fixture(), Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Read { .. }), "{error}");
}
