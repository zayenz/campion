//! The reductions of `campion_clique::kernel` against the oracle on generated graphs, and
//! on hand-checked shapes, with each lifted set checked against the input graph.

use campion_clique::generators::gnp;
use campion_clique::kernel::{Kernel, Rule, reduce_with};
use campion_clique::{Instance, Problem, brute_force};
use campion_core::{Limits, SolutionChecker};
use campion_graph::{Graph, NodeId};
use campion_testkit::proven_optimum;

const REDUCTIONS: [(&str, &[Rule]); 6] = [
    ("degree", &[Rule::Degree]),
    ("fold", &[Rule::Fold]),
    ("domination", &[Rule::Domination]),
    ("twin", &[Rule::Twin]),
    ("nemhauser_trotter", &[Rule::NemhauserTrotter]),
    ("all", &Rule::ALL),
];

/// Returns a maximum independent set of `graph` from the oracle.
fn oracle_set(graph: &Graph) -> Vec<NodeId> {
    let instance = Instance::new(graph, Problem::MaxIndependentSet);
    let report = brute_force::solve(&instance, Limits::default()).unwrap();
    proven_optimum(&instance, &report.outcome).unwrap();
    report.outcome.solution().unwrap().assignment().clone()
}

fn nodes(ids: &[u32]) -> Vec<NodeId> {
    ids.iter().copied().map(NodeId::new).collect()
}

fn cycle(length: u32) -> Graph {
    let sources: Vec<u32> = (0..length).collect();
    let targets: Vec<u32> = (0..length).map(|node| (node + 1) % length).collect();
    Graph::from_edges(length, &sources, &targets).unwrap()
}

/// Returns the size of `set` if it is an independent set of `graph`, and asserts that the
/// nodes outside it are a vertex cover.
fn independent_size(graph: &Graph, set: &[NodeId], context: &str) -> i64 {
    let size = Instance::new(graph, Problem::MaxIndependentSet)
        .recompute_cost(&set.to_vec())
        .unwrap_or_else(|violation| panic!("{context}: {violation:?}"));
    let cover: Vec<NodeId> = (0..graph.node_count())
        .map(NodeId::new)
        .filter(|node| !set.contains(node))
        .collect();
    assert!(
        Instance::new(graph, Problem::MinVertexCover)
            .recompute_cost(&cover)
            .is_ok(),
        "{context}"
    );
    size
}

/// Asserts that `kernel` keeps the optimum of `graph`, and that both a maximum and an
/// empty independent set of the kernel graph lift to independent sets of `graph` of the
/// promised sizes.
fn assert_preserves_optimum(graph: &Graph, kernel: &Kernel, context: &str) {
    let optimum = oracle_set(graph).len();
    let kernel_set = oracle_set(kernel.graph());
    assert_eq!(kernel_set.len() + kernel.lift_gain(), optimum, "{context}");

    let lifted = kernel.lift(&kernel_set);
    assert!(lifted.is_sorted(), "{context}");
    assert_eq!(independent_size(graph, &lifted, context), optimum as i64, "{context}");
    let lifted_empty = kernel.lift(&[]);
    assert_eq!(
        independent_size(graph, &lifted_empty, context),
        kernel.lift_gain() as i64,
        "{context}"
    );
}

#[test]
fn each_reduction_keeps_the_optimum_of_generated_graphs() {
    for nodes in 1..=16 {
        for edge_percent in [0, 10, 20, 30, 50, 70, 100] {
            for seed in 0..3 {
                let graph = gnp(nodes, edge_percent, u64::from(nodes * 1000 + edge_percent) + seed).unwrap();
                for (name, rules) in REDUCTIONS {
                    assert_preserves_optimum(
                        &graph,
                        &reduce_with(&graph, rules),
                        &format!("{name} {nodes} {edge_percent} {seed}"),
                    );
                }
            }
        }
    }
}

#[test]
fn degree_rules_decide_a_path_by_its_pendant_nodes() {
    // A path 0 to 4 with a self-loop on 2 and a parallel edge 3-4.
    let graph = Graph::from_edges(5, &[0, 1, 2, 3, 2, 4], &[1, 2, 3, 4, 2, 3]).unwrap();

    let kernel = reduce_with(&graph, &[Rule::Degree]);

    assert_eq!(kernel.graph().node_count(), 0);
    assert_eq!(kernel.lift(&[]), nodes(&[0, 2, 4]));
}

#[test]
fn the_triangle_rule_decides_two_joined_triangles() {
    // The triangles 0, 1, 2 and 3, 4, 5, joined by the edge 2-3.
    let graph = Graph::from_edges(6, &[0, 1, 2, 2, 3, 4, 5], &[1, 2, 0, 3, 4, 5, 3]).unwrap();

    let kernel = reduce_with(&graph, &[Rule::Degree]);

    assert_eq!(kernel.graph().node_count(), 0);
    assert_eq!(kernel.lift_gain(), 2);
    assert_preserves_optimum(&graph, &kernel, "two triangles");
}

#[test]
fn the_triangle_rule_takes_a_triangle_with_a_pendant_node() {
    // A triangle 0, 1, 2 with a pendant node 3 on node 2.
    let graph = Graph::from_edges(4, &[0, 1, 2, 2], &[1, 2, 0, 3]).unwrap();

    let kernel = reduce_with(&graph, &[Rule::Degree]);

    assert_eq!(kernel.lift(&[]), nodes(&[0, 3]));
}

#[test]
fn folding_and_the_degree_rules_decide_an_odd_cycle() {
    for length in [5_u32, 7, 9, 101] {
        let graph = cycle(length);

        let kernel = reduce_with(&graph, &[Rule::Degree, Rule::Fold]);

        assert_eq!(kernel.graph().node_count(), 0, "{length}");
        let set = kernel.lift(&[]);
        assert_eq!(
            independent_size(&graph, &set, "odd cycle"),
            i64::from((length - 1) / 2),
            "{length}"
        );
    }
}

#[test]
fn a_fold_lifts_the_merged_node_to_both_ends() {
    // A path 0, 1, 2, 3, 4: folding node 1 merges 0, 1 and 2 into one node adjacent to 3.
    let graph = Graph::from_edges(5, &[0, 1, 2, 3], &[1, 2, 3, 4]).unwrap();

    let kernel = reduce_with(&graph, &[Rule::Fold]);

    // Folding node 3 of the path merged, 3, 4 leaves one node, merging all five.
    assert_eq!(kernel.graph().node_count(), 1);
    assert_eq!(kernel.lift_gain(), 2);
    assert_eq!(kernel.lift(&nodes(&[0])), nodes(&[0, 2, 4]));
    assert_eq!(kernel.lift(&[]), nodes(&[1, 3]));
}

#[test]
fn the_nemhauser_trotter_rule_keeps_an_odd_cycle_open() {
    for length in [5_u32, 7, 9] {
        let kernel = reduce_with(&cycle(length), &[Rule::NemhauserTrotter]);

        assert_eq!(kernel.graph().node_count(), length, "{length}");
        assert_eq!(kernel.lift_gain(), 0, "{length}");
    }
}

#[test]
fn the_nemhauser_trotter_rule_decides_a_star() {
    // A star with centre 0 and leaves 1 to 4: the relaxation's optimum sets 0 to 1.
    let graph = Graph::from_edges(5, &[0, 0, 0, 0], &[1, 2, 3, 4]).unwrap();

    let kernel = reduce_with(&graph, &[Rule::NemhauserTrotter]);

    assert_eq!(kernel.graph().node_count(), 0);
    assert_eq!(kernel.lift(&[]), nodes(&[1, 2, 3, 4]));
}

#[test]
fn domination_covers_the_dominated_nodes_of_a_diamond() {
    // The diamond 0-1, 0-2, 1-2, 1-3, 2-3: node 0 dominates 1, and then 2.
    let graph = Graph::from_edges(4, &[0, 0, 1, 1, 2], &[1, 2, 2, 3, 3]).unwrap();

    let kernel = reduce_with(&graph, &[Rule::Domination]);

    assert_eq!(kernel.graph().node_count(), 2);
    assert_eq!(kernel.graph().edge_count(), 0);
    assert_eq!(kernel.lift_gain(), 0);
    assert_eq!(kernel.lift(&nodes(&[0, 1])), nodes(&[0, 3]));
}

#[test]
fn twins_with_adjacent_neighbours_are_taken() {
    // Twins 0 and 1 with neighbours 2, 3 and 4, an edge 2-3, and a pendant node 5 on 4.
    let graph = Graph::from_edges(6, &[0, 0, 0, 1, 1, 1, 2, 4], &[2, 3, 4, 2, 3, 4, 3, 5]).unwrap();

    let kernel = reduce_with(&graph, &[Rule::Twin]);

    assert_eq!(kernel.graph().node_count(), 1);
    assert_eq!(kernel.lift_gain(), 2);
    assert_eq!(kernel.lift(&nodes(&[0])), nodes(&[0, 1, 5]));
}

#[test]
fn twins_with_independent_neighbours_are_folded() {
    // Twins 0 and 1 with neighbours 2, 3 and 4, each with a pendant node: 2-5, 3-6 and 4-7.
    let graph = Graph::from_edges(8, &[0, 0, 0, 1, 1, 1, 2, 3, 4], &[2, 3, 4, 2, 3, 4, 5, 6, 7]).unwrap();

    let kernel = reduce_with(&graph, &[Rule::Twin]);

    // The pendant nodes 5, 6 and 7 stay, as kernel nodes 0 to 2, around the merged node 3.
    assert_eq!(kernel.graph().node_count(), 4);
    assert_eq!(kernel.graph().edge_count(), 3);
    assert_eq!(kernel.lift_gain(), 2);
    assert_eq!(kernel.lift(&nodes(&[0, 1, 2])), nodes(&[0, 1, 5, 6, 7]));
    assert_eq!(kernel.lift(&nodes(&[3])), nodes(&[2, 3, 4]));
    assert_preserves_optimum(&graph, &kernel, "folded twins");
}
