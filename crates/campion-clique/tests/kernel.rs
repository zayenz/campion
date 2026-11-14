//! The reductions of `campion_clique::kernel` against the oracle on generated graphs, and
//! on hand-checked shapes.

use campion_clique::generators::gnp;
use campion_clique::kernel::{Reduction, nemhauser_trotter, reduce, reduce_degrees};
use campion_clique::{Instance, Problem, brute_force};
use campion_core::Limits;
use campion_graph::{Graph, NodeId};
use campion_testkit::proven_optimum;

type Reducer = fn(&Graph) -> Reduction;

const REDUCTIONS: [(&str, Reducer); 3] = [
    ("reduce_degrees", reduce_degrees),
    ("nemhauser_trotter", nemhauser_trotter),
    ("reduce", reduce),
];

fn oracle_optimum(graph: &Graph) -> i64 {
    let instance = Instance::new(graph, Problem::MaxIndependentSet);
    let report = brute_force::solve(&instance, Limits::default()).unwrap();
    proven_optimum(&instance, &report.outcome).unwrap()
}

/// Returns the subgraph of `graph` induced by `nodes`, in which node i is `nodes[i]`.
fn induced(graph: &Graph, nodes: &[NodeId]) -> Graph {
    let position = |node: NodeId| nodes.iter().position(|&kept| kept == node).map(|index| index as u32);
    let (sources, targets): (Vec<u32>, Vec<u32>) = graph
        .edges()
        .iter()
        .filter_map(|&[first, second]| position(first).zip(position(second)))
        .unzip();
    Graph::from_edges(nodes.len() as u32, &sources, &targets).unwrap()
}

fn nodes(ids: &[u32]) -> Vec<NodeId> {
    ids.iter().copied().map(NodeId::new).collect()
}

/// Asserts that `reduction` is a valid reduction of `graph` that keeps its optimum.
fn assert_preserves_optimum(graph: &Graph, reduction: &Reduction, context: &str) {
    let mut all: Vec<NodeId> = [&reduction.independent, &reduction.cover, &reduction.remaining]
        .into_iter()
        .flatten()
        .copied()
        .collect();
    all.sort_unstable();
    assert_eq!(all, nodes(&(0..graph.node_count()).collect::<Vec<_>>()), "{context}");
    for list in [&reduction.independent, &reduction.cover, &reduction.remaining] {
        assert!(list.is_sorted(), "{context}");
    }
    for &node in &reduction.independent {
        for neighbour in graph.neighbours(node) {
            assert!(
                neighbour == &node || reduction.cover.contains(neighbour),
                "{context}: neighbour {neighbour:?} of {node:?}"
            );
        }
    }
    let kernel_optimum = oracle_optimum(&induced(graph, &reduction.remaining));
    assert_eq!(
        reduction.independent.len() as i64 + kernel_optimum,
        oracle_optimum(graph),
        "{context}"
    );
}

#[test]
fn each_reduction_keeps_the_optimum_of_generated_graphs() {
    for nodes in 1..=16 {
        for edge_percent in [0, 10, 20, 30, 50, 70, 100] {
            for seed in 0..3 {
                let graph = gnp(nodes, edge_percent, u64::from(nodes * 1000 + edge_percent) + seed).unwrap();
                for (name, reduction) in REDUCTIONS {
                    assert_preserves_optimum(
                        &graph,
                        &reduction(&graph),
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

    let reduction = reduce_degrees(&graph);

    assert_eq!(reduction.independent, nodes(&[0, 2, 4]));
    assert_eq!(reduction.cover, nodes(&[1, 3]));
    assert!(reduction.remaining.is_empty());
}

#[test]
fn the_triangle_rule_decides_two_joined_triangles() {
    // The triangles 0, 1, 2 and 3, 4, 5, joined by the edge 2-3.
    let graph = Graph::from_edges(6, &[0, 1, 2, 2, 3, 4, 5], &[1, 2, 0, 3, 4, 5, 3]).unwrap();

    let reduction = reduce_degrees(&graph);

    assert_eq!(reduction.independent.len(), 2);
    assert_eq!(reduction.cover.len(), 4);
    assert!(reduction.remaining.is_empty());
    assert_preserves_optimum(&graph, &reduction, "two triangles");
}

#[test]
fn the_triangle_rule_takes_a_triangle_with_a_pendant_node() {
    // A triangle 0, 1, 2 with a pendant node 3 on node 2.
    let graph = Graph::from_edges(4, &[0, 1, 2, 2], &[1, 2, 0, 3]).unwrap();

    let reduction = reduce_degrees(&graph);

    assert_eq!(reduction.independent, nodes(&[0, 3]));
    assert_eq!(reduction.cover, nodes(&[1, 2]));
}

#[test]
fn an_odd_cycle_stays_open() {
    for length in [5_u32, 7, 9] {
        let sources: Vec<u32> = (0..length).collect();
        let targets: Vec<u32> = (0..length).map(|node| (node + 1) % length).collect();
        let graph = Graph::from_edges(length, &sources, &targets).unwrap();

        let reduction = reduce(&graph);

        assert!(
            reduction.independent.is_empty() && reduction.cover.is_empty(),
            "{length}"
        );
        assert_eq!(reduction.remaining.len(), length as usize);
    }
}

#[test]
fn the_nemhauser_trotter_kernel_decides_a_star() {
    // A star with centre 0 and leaves 1 to 4: the relaxation's optimum sets 0 to 1.
    let graph = Graph::from_edges(5, &[0, 0, 0, 0], &[1, 2, 3, 4]).unwrap();

    let reduction = nemhauser_trotter(&graph);

    assert_eq!(reduction.independent, nodes(&[1, 2, 3, 4]));
    assert_eq!(reduction.cover, nodes(&[0]));
}
