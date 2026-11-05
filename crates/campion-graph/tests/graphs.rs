//! The public behaviour of `Graph`, `Digraph` and `GraphBuilder`.

use campion_graph::{ArcId, Digraph, EdgeId, Graph, GraphBuilder, GraphError, NodeId};
use campion_testkit::property_config;
use proptest::prelude::*;

fn node(id: u32) -> NodeId {
    NodeId::new(id)
}

fn nodes(ids: &[u32]) -> Vec<NodeId> {
    ids.iter().copied().map(NodeId::new).collect()
}

fn arcs(ids: &[u32]) -> Vec<ArcId> {
    ids.iter().copied().map(ArcId::new).collect()
}

fn builder_with(node_count: u32, sources: &[u32], targets: &[u32]) -> GraphBuilder {
    let mut builder = GraphBuilder::new();
    builder.add_nodes(node_count).unwrap();
    for (position, (&source, &target)) in sources.iter().zip(targets).enumerate() {
        let edge = builder.add_edge(node(source), node(target)).unwrap();
        assert_eq!(edge.index(), position);
    }
    builder
}

#[test]
fn arc_ids_pair_up_by_their_lowest_bit() {
    let forward = ArcId::new(6);
    let backward = ArcId::new(7);

    assert_eq!(forward.rev(), backward);
    assert_eq!(backward.rev(), forward);
    assert_eq!(forward.edge(), EdgeId::new(3));
    assert_eq!(backward.edge(), EdgeId::new(3));
    assert!(forward.is_forward());
    assert!(!backward.is_forward());
}

#[test]
fn edge_ids_keep_input_order_whichever_way_endpoints_are_given() {
    let graph = Graph::from_edges(3, &[2, 0, 1, 0], &[0, 2, 1, 1]).unwrap();

    assert_eq!(graph.edge_count(), 4);
    assert_eq!(graph.ends(EdgeId::new(0)), [node(2), node(0)]);
    assert_eq!(graph.ends(EdgeId::new(1)), [node(0), node(2)]);
    assert_eq!(
        graph.edges(),
        [
            [node(2), node(0)],
            [node(0), node(2)],
            [node(1), node(1)],
            [node(0), node(1)]
        ]
    );
    assert_eq!(graph.head(ArcId::new(0)), node(0));
    assert_eq!(graph.head(ArcId::new(1)), node(2));
}

#[test]
fn graph_sorts_each_node_by_head_then_arc_id() {
    // Edges: 0 = {2, 0}, 1 = {0, 1}, 2 = {0, 2}, 3 = {1, 0}.
    let graph = Graph::from_edges(3, &[2, 0, 0, 1], &[0, 1, 2, 0]).unwrap();

    assert_eq!(graph.neighbours(node(0)), nodes(&[1, 1, 2, 2]));
    assert_eq!(graph.arcs(node(0)), arcs(&[2, 7, 1, 4]));
    assert_eq!(graph.arcs(node(1)), arcs(&[3, 6]));
    assert_eq!(graph.arcs(node(2)), arcs(&[0, 5]));
}

#[test]
fn parallel_edges_keep_their_own_ids_and_arcs() {
    let graph = Graph::from_edges(2, &[0, 1, 0], &[1, 0, 1]).unwrap();

    assert_eq!(graph.edge_count(), 3);
    assert_eq!(graph.neighbours(node(0)), nodes(&[1, 1, 1]));
    assert_eq!(graph.arcs(node(0)), arcs(&[0, 3, 4]));
    assert_eq!(graph.arcs(node(1)), arcs(&[1, 2, 5]));
    for &arc in graph.arcs(node(0)) {
        assert_eq!(graph.head(arc), node(1));
        assert_eq!(graph.head(arc.rev()), node(0));
    }
}

#[test]
fn a_self_loop_gives_its_node_both_arcs() {
    let graph = Graph::from_edges(2, &[1, 0], &[1, 1]).unwrap();

    assert_eq!(graph.neighbours(node(1)), nodes(&[0, 1, 1]));
    assert_eq!(graph.arcs(node(1)), arcs(&[3, 0, 1]));
    assert_eq!(graph.head(ArcId::new(0)), node(1));
    assert_eq!(graph.head(ArcId::new(1)), node(1));
    assert_eq!(ArcId::new(0).rev(), ArcId::new(1));
    assert_eq!(ArcId::new(1).edge(), EdgeId::new(0));
}

#[test]
fn digraph_splits_out_arcs_from_in_arcs() {
    // Edges: 0 = 0 -> 1, 1 = 2 -> 0, 2 = 0 -> 1, 3 = 1 -> 0.
    let graph = Digraph::from_edges(3, &[0, 2, 0, 1], &[1, 0, 1, 0]).unwrap();

    assert_eq!(graph.out_neighbours(node(0)), nodes(&[1, 1]));
    assert_eq!(graph.out_arcs(node(0)), arcs(&[0, 4]));
    assert_eq!(graph.in_arcs(node(0)), arcs(&[7, 3]));
    assert_eq!(graph.all_arcs(node(0)), arcs(&[0, 4, 7, 3]));
    assert_eq!(graph.head(ArcId::new(3)), node(2));

    assert_eq!(graph.out_arcs(node(1)), arcs(&[6]));
    assert_eq!(graph.in_arcs(node(1)), arcs(&[1, 5]));
    assert_eq!(graph.out_arcs(node(2)), arcs(&[2]));
    assert!(graph.in_arcs(node(2)).is_empty());
}

#[test]
fn a_directed_self_loop_is_both_an_out_arc_and_an_in_arc() {
    let graph = Digraph::from_edges(1, &[0], &[0]).unwrap();

    assert_eq!(graph.out_neighbours(node(0)), nodes(&[0]));
    assert_eq!(graph.out_arcs(node(0)), arcs(&[0]));
    assert_eq!(graph.in_arcs(node(0)), arcs(&[1]));
    assert_eq!(graph.all_arcs(node(0)), arcs(&[0, 1]));
}

#[test]
fn an_empty_graph_has_no_nodes_or_edges() {
    let graph = Graph::from_edges(0, &[], &[]).unwrap();
    assert_eq!((graph.node_count(), graph.edge_count()), (0, 0));
    assert!(graph.edges().is_empty());

    let digraph = Digraph::from_edges(0, &[], &[]).unwrap();
    assert_eq!((digraph.node_count(), digraph.edge_count()), (0, 0));
    assert!(digraph.edges().is_empty());

    assert_eq!(GraphBuilder::new().build(), graph);
    assert_eq!(GraphBuilder::new().build_digraph(), digraph);
}

#[test]
fn isolated_nodes_have_no_arcs() {
    let graph = Graph::from_edges(4, &[0], &[2]).unwrap();
    assert_eq!(graph.node_count(), 4);
    assert!(graph.neighbours(node(1)).is_empty());
    assert!(graph.arcs(node(3)).is_empty());

    let digraph = Digraph::from_edges(4, &[0], &[2]).unwrap();
    assert!(digraph.out_neighbours(node(1)).is_empty());
    assert!(digraph.all_arcs(node(3)).is_empty());
}

#[test]
fn an_out_of_range_endpoint_is_rejected() {
    let error = GraphError::UnknownNode {
        edge: EdgeId::new(1),
        node: node(3),
    };

    assert_eq!(Graph::from_edges(3, &[0, 3], &[1, 0]), Err(error));
    assert_eq!(Graph::from_edges(3, &[0, 0], &[1, 3]), Err(error));
    assert_eq!(Digraph::from_edges(3, &[0, 3], &[1, 0]), Err(error));
    assert_eq!(Digraph::from_edges(3, &[0, 0], &[1, 3]), Err(error));
    assert!(Graph::from_edges(0, &[0], &[0]).is_err());
}

#[test]
fn endpoint_arrays_of_different_lengths_are_rejected() {
    let error = GraphError::EndpointCounts { sources: 2, targets: 1 };

    assert_eq!(Graph::from_edges(3, &[0, 1], &[1]), Err(error));
    assert_eq!(Digraph::from_edges(3, &[0, 1], &[1]), Err(error));
}

#[test]
fn the_builder_rejects_an_edge_to_a_node_not_yet_added() {
    let mut builder = GraphBuilder::new();
    assert_eq!(builder.add_nodes(2), Ok(node(0)));
    assert_eq!(
        builder.add_edge(node(0), node(2)),
        Err(GraphError::UnknownNode {
            edge: EdgeId::new(0),
            node: node(2),
        })
    );

    assert_eq!(builder.add_nodes(1), Ok(node(2)));
    assert_eq!(builder.add_edge(node(0), node(2)), Ok(EdgeId::new(0)));
}

#[test]
fn the_builder_rejects_more_nodes_than_ids() {
    let mut builder = GraphBuilder::new();
    builder.add_nodes(u32::MAX).unwrap();

    assert_eq!(builder.add_nodes(1), Err(GraphError::TooManyNodes));
}

#[test]
fn the_builder_agrees_with_from_edges_on_parallel_edges_and_self_loops() {
    let (sources, targets) = ([1, 0, 2, 2, 1], [0, 1, 2, 2, 0]);

    assert_eq!(
        builder_with(4, &sources, &targets).build(),
        Graph::from_edges(4, &sources, &targets).unwrap()
    );
    assert_eq!(
        builder_with(4, &sources, &targets).build_digraph(),
        Digraph::from_edges(4, &sources, &targets).unwrap()
    );
}

/// An arc with its tail, listed straight from the endpoint arrays.
#[derive(Clone, Copy)]
struct ListedArc {
    tail: u32,
    head: u32,
    id: u32,
}

fn listed_arcs(sources: &[u32], targets: &[u32]) -> Vec<ListedArc> {
    let mut listed = Vec::new();
    for (edge, (&source, &target)) in sources.iter().zip(targets).enumerate() {
        let forward = 2 * edge as u32;
        listed.push(ListedArc {
            tail: source,
            head: target,
            id: forward,
        });
        listed.push(ListedArc {
            tail: target,
            head: source,
            id: forward + 1,
        });
    }
    listed
}

/// The arcs that pass `keep`, in the documented order, as ids and heads.
fn sorted(listed: &[ListedArc], keep: impl Fn(&ListedArc) -> bool) -> (Vec<ArcId>, Vec<NodeId>) {
    let mut kept: Vec<ListedArc> = listed.iter().copied().filter(keep).collect();
    kept.sort_by_key(|arc| (arc.head, arc.id));
    (
        kept.iter().map(|arc| ArcId::new(arc.id)).collect(),
        kept.iter().map(|arc| node(arc.head)).collect(),
    )
}

fn edge_arrays() -> impl Strategy<Value = (u32, Vec<u32>, Vec<u32>)> {
    (1..=6_u32).prop_flat_map(|node_count| {
        prop::collection::vec((0..node_count, 0..node_count), 0..=12).prop_map(move |edges| {
            let (sources, targets) = edges.into_iter().unzip();
            (node_count, sources, targets)
        })
    })
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn graph_adjacency_matches_the_edge_list((node_count, sources, targets) in edge_arrays()) {
        let graph = Graph::from_edges(node_count, &sources, &targets).unwrap();
        let listed = listed_arcs(&sources, &targets);

        prop_assert_eq!(&graph, &builder_with(node_count, &sources, &targets).build());
        for tail in 0..node_count {
            let (expected_arcs, expected_heads) = sorted(&listed, |arc| arc.tail == tail);
            prop_assert_eq!(graph.arcs(node(tail)), expected_arcs);
            prop_assert_eq!(graph.neighbours(node(tail)), expected_heads);
        }
        for arc in &listed {
            let id = ArcId::new(arc.id);
            prop_assert_eq!(graph.head(id), node(arc.head));
            prop_assert_eq!(graph.head(id.rev()), node(arc.tail));
            prop_assert_eq!(id.rev().index(), id.index() ^ 1);
            prop_assert_eq!(id.edge().index(), id.index() >> 1);
        }
    }

    #[test]
    fn digraph_adjacency_matches_the_edge_list((node_count, sources, targets) in edge_arrays()) {
        let graph = Digraph::from_edges(node_count, &sources, &targets).unwrap();
        let listed = listed_arcs(&sources, &targets);

        prop_assert_eq!(&graph, &builder_with(node_count, &sources, &targets).build_digraph());
        for tail in 0..node_count {
            let (out_arcs, out_heads) = sorted(&listed, |arc| arc.tail == tail && arc.id % 2 == 0);
            let (in_arcs, _) = sorted(&listed, |arc| arc.tail == tail && arc.id % 2 == 1);
            prop_assert_eq!(graph.out_arcs(node(tail)), &out_arcs);
            prop_assert_eq!(graph.out_neighbours(node(tail)), out_heads);
            prop_assert_eq!(graph.in_arcs(node(tail)), &in_arcs);
            prop_assert_eq!(graph.all_arcs(node(tail)), [out_arcs, in_arcs].concat());
        }
    }
}
