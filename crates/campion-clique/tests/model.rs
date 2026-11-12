//! The checker of `campion_clique::model`, on hand-made sets.

use campion_clique::{Instance, Problem, Violation};
use campion_core::SolutionChecker;
use campion_graph::{EdgeId, Graph, NodeId};

/// A triangle 0, 1, 2 with a pendant node 3 on node 2, a self-loop on node 3 and an edge
/// parallel to the first.
fn graph() -> Graph {
    Graph::from_edges(4, &[0, 1, 2, 2, 3, 1], &[1, 2, 0, 3, 3, 0]).unwrap()
}

fn nodes(ids: &[u32]) -> Vec<NodeId> {
    ids.iter().copied().map(NodeId::new).collect()
}

fn node(id: u32) -> NodeId {
    NodeId::new(id)
}

#[test]
fn the_size_is_the_cost_of_every_solution() {
    let graph = graph();
    let clique = Instance::new(&graph, Problem::MaxClique);
    let independent = Instance::new(&graph, Problem::MaxIndependentSet);
    let cover = Instance::new(&graph, Problem::MinVertexCover);

    assert_eq!(clique.recompute_cost(&nodes(&[2, 0, 1])), Ok(3));
    assert_eq!(clique.recompute_cost(&nodes(&[3])), Ok(1));
    assert_eq!(clique.recompute_cost(&nodes(&[])), Ok(0));
    assert_eq!(independent.recompute_cost(&nodes(&[3, 0])), Ok(2));
    assert_eq!(independent.recompute_cost(&nodes(&[])), Ok(0));
    assert_eq!(cover.recompute_cost(&nodes(&[0, 2])), Ok(2));
    assert_eq!(cover.recompute_cost(&nodes(&[0, 1, 2, 3])), Ok(4));
}

#[test]
fn self_loops_are_inert() {
    let graph = graph();

    // Node 3 has a self-loop, which neither keeps it out nor needs covering.
    assert_eq!(
        Instance::new(&graph, Problem::MaxIndependentSet).recompute_cost(&nodes(&[3])),
        Ok(1)
    );
    assert_eq!(
        Instance::new(&graph, Problem::MinVertexCover).recompute_cost(&nodes(&[1, 2])),
        Ok(2)
    );
}

#[test]
fn a_clique_needs_every_pair_adjacent() {
    let graph = graph();
    let clique = Instance::new(&graph, Problem::MaxClique);

    assert_eq!(
        clique.recompute_cost(&nodes(&[1, 2, 3])),
        Err(Violation::NotAdjacent {
            first: node(1),
            second: node(3)
        })
    );
}

#[test]
fn an_independent_set_has_no_edge_inside() {
    let graph = graph();
    let independent = Instance::new(&graph, Problem::MaxIndependentSet);

    assert_eq!(
        independent.recompute_cost(&nodes(&[3, 2])),
        Err(Violation::Adjacent {
            first: node(2),
            second: node(3)
        })
    );
}

#[test]
fn a_cover_holds_an_end_of_every_edge() {
    let graph = graph();
    let cover = Instance::new(&graph, Problem::MinVertexCover);

    assert_eq!(
        cover.recompute_cost(&nodes(&[0, 3])),
        Err(Violation::UncoveredEdge { edge: EdgeId::new(1) })
    );
    assert_eq!(
        cover.recompute_cost(&nodes(&[])),
        Err(Violation::UncoveredEdge { edge: EdgeId::new(0) })
    );
}

#[test]
fn every_problem_refuses_unknown_and_repeated_nodes() {
    let graph = graph();
    for problem in [Problem::MaxClique, Problem::MaxIndependentSet, Problem::MinVertexCover] {
        let instance = Instance::new(&graph, problem);

        assert_eq!(
            instance.recompute_cost(&nodes(&[0, 4])),
            Err(Violation::NodeOutOfRange { node: node(4) })
        );
        assert_eq!(
            instance.recompute_cost(&nodes(&[2, 0, 2])),
            Err(Violation::RepeatedNode { node: node(2) })
        );
    }
}
