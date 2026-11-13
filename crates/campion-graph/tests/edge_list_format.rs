//! The public behaviour of the edge list reader and writer.

use campion_graph::formats::ReadErrorKind;
use campion_graph::formats::edge_list::{self, IdentifiedGraph};
use campion_graph::generators::gnm;
use campion_graph::{Graph, NodeId};
use campion_testkit::property_config;
use proptest::prelude::*;

fn ends(graph: &Graph) -> Vec<(usize, usize)> {
    graph
        .edges()
        .iter()
        .map(|[first, second]| (first.index(), second.index()))
        .collect()
}

fn written(graph: &Graph) -> Vec<u8> {
    let mut out = Vec::new();
    edge_list::write(graph, &mut out).unwrap();
    out
}

fn line_of(input: &str) -> Option<usize> {
    edge_list::read(input.as_bytes()).unwrap_err().line
}

/// The graph of `tiny-edge.dimacs`, which all the tiny fixtures share.
fn tiny_ends() -> Vec<(usize, usize)> {
    vec![(0, 1), (1, 0), (2, 2), (3, 1), (0, 3)]
}

#[test]
fn a_snap_fixture_compacts_its_sparse_ids_in_ascending_order() {
    let read = edge_list::read(include_bytes!("fixtures/tiny-snap.txt")).unwrap();

    assert_eq!(read.file_ids, [10, 20, 35, 1000]);
    assert_eq!(ends(&read.graph), tiny_ends());
}

#[test]
fn a_konect_fixture_ignores_its_percent_comments_and_extra_columns() {
    let read = edge_list::read(include_bytes!("fixtures/tiny-konect.edges")).unwrap();

    assert_eq!(read.file_ids, [1, 2, 3, 4]);
    assert_eq!(ends(&read.graph), tiny_ends());
}

#[test]
fn ids_compact_by_value_rather_than_by_first_appearance() {
    let read = edge_list::read(b"9223372036854775807 5\n5 0\n").unwrap();

    assert_eq!(read.file_ids, [0, 5, 9223372036854775807]);
    assert_eq!(ends(&read.graph), [(2, 1), (1, 0)]);
}

#[test]
fn an_empty_file_is_an_empty_graph() {
    let read = edge_list::read(b"# nothing here\n\n").unwrap();

    assert_eq!(read.graph.node_count(), 0);
    assert!(read.file_ids.is_empty());
}

#[test]
fn mistakes_are_reported_at_their_line() {
    for input in [
        "1 2\n# fine\n3\n",
        "1 2\n\n-1 2\n",
        "1 2\n\n1 x\n",
        "1 2\n\n1 2.5\n",
        "1 2\n\n1 9223372036854775808\n",
    ] {
        assert_eq!(line_of(input), Some(3), "{input}");
        let kind = edge_list::read(input.as_bytes()).unwrap_err().kind;
        assert!(matches!(kind, ReadErrorKind::Layout { .. }), "{input}");
    }
}

#[test]
fn isolated_nodes_are_lost_in_writing() {
    let graph = Graph::from_edges(3, &[2], &[0]).unwrap();

    assert_eq!(written(&graph), b"2 0\n");
    assert_eq!(edge_list::read(&written(&graph)).unwrap().graph.node_count(), 2);
}

#[test]
fn a_generated_graph_survives_a_round_trip() {
    let graph = gnm(50, 400, 7).unwrap();
    let is_isolated = |node| graph.neighbours(NodeId::new(node)).is_empty();
    assert!(!(0..50).any(is_isolated), "an isolated node would be lost");

    let read = edge_list::read(&written(&graph)).unwrap();

    assert_eq!(read.graph, graph);
    assert_eq!(read.file_ids, (0..50).collect::<Vec<u64>>());
}

/// A multigraph that can have parallel edges and self-loops but no isolated
/// node: a cycle through every node comes after the random edges.
fn multigraphs_without_isolated_nodes() -> impl Strategy<Value = Graph> {
    (1..12_u32)
        .prop_flat_map(|nodes| (Just(nodes), prop::collection::vec((0..nodes, 0..nodes), 0..30)))
        .prop_map(|(nodes, edges)| {
            let cycle = (0..nodes).map(|node| (node, (node + 1) % nodes));
            let (sources, targets): (Vec<u32>, Vec<u32>) = edges.into_iter().chain(cycle).unzip();
            Graph::from_edges(nodes, &sources, &targets).unwrap()
        })
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn written_multigraphs_read_back_equal(graph in multigraphs_without_isolated_nodes()) {
        let read = edge_list::read(&written(&graph)).unwrap();

        let file_ids = (0..u64::from(graph.node_count())).collect();
        prop_assert_eq!(read, IdentifiedGraph { graph, file_ids });
    }

    #[test]
    fn arbitrary_bytes_give_an_error_rather_than_a_panic(input in prop::collection::vec(any::<u8>(), 0..200)) {
        let _ = edge_list::read(&input);
    }
}
