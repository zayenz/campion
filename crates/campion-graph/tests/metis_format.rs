//! The public behaviour of the METIS reader and writers.

use campion_graph::formats::edge::WeightedGraph;
use campion_graph::formats::{ReadError, ReadErrorKind, WriteError, metis};
use campion_graph::generators::{fill_weights, gnm};
use campion_graph::{EdgeId, Graph};
use campion_testkit::property_config;
use proptest::prelude::*;

fn ends(graph: &Graph) -> Vec<(usize, usize)> {
    graph
        .edges()
        .iter()
        .map(|[first, second]| (first.index(), second.index()))
        .collect()
}

fn written(graph: &Graph, weights: &[i64]) -> Vec<u8> {
    let mut out = Vec::new();
    metis::write(graph, weights, &mut out).unwrap();
    out
}

fn line_of(input: &str) -> Option<usize> {
    metis::read(input.as_bytes()).unwrap_err().line
}

fn layout_message(input: &str) -> String {
    match metis::read(input.as_bytes()).unwrap_err().kind {
        ReadErrorKind::Layout { message } => message,
        kind => panic!("expected a layout error, got {kind:?}"),
    }
}

/// Returns `original` with its edges in the order that reading gives: by lower
/// end, then by edge id, with the lower end first.
fn in_reading_order(original: &WeightedGraph) -> WeightedGraph {
    let mut edges: Vec<(u32, u32, i64)> = original
        .graph
        .edges()
        .iter()
        .zip(&original.weights)
        .map(|(&[first, second], &weight)| {
            let (lower, higher) = (first.min(second), first.max(second));
            (lower.index() as u32, higher.index() as u32, weight)
        })
        .collect();
    edges.sort_by_key(|&(lower, _, _)| lower);
    let lowers: Vec<u32> = edges.iter().map(|edge| edge.0).collect();
    let highers: Vec<u32> = edges.iter().map(|edge| edge.1).collect();
    WeightedGraph {
        graph: Graph::from_edges(original.graph.node_count(), &lowers, &highers).unwrap(),
        weights: edges.iter().map(|edge| edge.2).collect(),
    }
}

#[test]
fn an_unweighted_fixture_reads_parallel_edges_and_a_node_without_neighbours() {
    let read = metis::read(include_bytes!("fixtures/tiny.graph")).unwrap();

    assert_eq!(read.graph.node_count(), 4);
    assert_eq!(ends(&read.graph), [(0, 1), (0, 1), (0, 3), (1, 3)]);
    assert_eq!(read.weights, [1, 1, 1, 1]);
}

#[test]
fn a_weighted_fixture_pairs_parallel_edges_by_weight() {
    let read = metis::read(include_bytes!("fixtures/tiny-weighted.metis")).unwrap();

    assert_eq!(ends(&read.graph), [(0, 1), (0, 1), (0, 3), (1, 3)]);
    assert_eq!(read.weights, [7, -3, 9, 1]);
}

#[test]
fn blank_lines_after_the_last_node_are_ignored() {
    let read = metis::read(b"3 1\n2\n1\n\n\n\n").unwrap();

    assert_eq!(read.graph.node_count(), 3);
    assert_eq!(ends(&read.graph), [(0, 1)]);
}

#[test]
fn a_graph_can_be_empty() {
    assert_eq!(metis::read(b"0 0\n").unwrap().graph.node_count(), 0);
    assert_eq!(metis::read(b"2 0\n\n\n").unwrap().graph.node_count(), 2);
}

#[test]
fn an_edge_listed_from_one_end_only_is_reported_at_the_line_that_lists_it() {
    for (input, line) in [
        ("% c\n3 2\n2 3\n1\n\n", 3),
        ("3 1\n\n3\n% c\n\n", 3),
        ("3 1\n2\n1 3\n\n", 3),
        ("2 2\n2 2\n1\n", 2),
        ("2 1 1\n2 5\n1 6\n", 3),
    ] {
        assert_eq!(line_of(input), Some(line), "{input}");
        assert!(layout_message(input).contains("does not list it back"), "{input}");
    }
}

#[test]
fn a_node_that_lists_itself_is_refused() {
    let input = "2 1\n1\n\n";

    assert_eq!(line_of(input), Some(2));
    assert!(layout_message(input).contains("itself"));
}

#[test]
fn a_wrong_edge_count_is_reported_at_the_header() {
    for (input, declared, found) in [("% c\n3 2\n2\n1\n\n", 2, 1), ("% c\n3 0\n2\n1\n\n", 0, 1)] {
        assert_eq!(
            metis::read(input.as_bytes()),
            Err(ReadError {
                line: Some(2),
                kind: ReadErrorKind::EdgeCount { declared, found },
            })
        );
    }
}

#[test]
fn other_mistakes_are_reported_at_their_line() {
    for (input, line) in [
        ("3 1\n2\n1 4\n\n", 3),
        ("3 1\n2\n0\n\n", 3),
        ("3 1 1\n2 1\n4 1\n\n", 3),
        ("3 1 1\n2 1\n1\n\n", 3),
        ("3 1 1\n2 1\n1 1.5\n\n", 3),
        ("3 1\n2\n1\n\n3\n", 5),
        ("3 1\n2\n1\n", 4),
        ("3 1 10\n", 1),
        ("3 1 0 1\n", 1),
        ("268435457 0\n", 1),
        ("", 1),
    ] {
        assert_eq!(line_of(input), Some(line), "{input}");
    }
}

#[test]
fn write_lists_each_node_s_edges_in_edge_order() {
    let graph = Graph::from_edges(4, &[2, 0, 1], &[0, 1, 2]).unwrap();

    assert_eq!(
        String::from_utf8(written(&graph, &[5, -1, 3])).unwrap(),
        "4 3 1\n3 5 2 -1\n1 -1 3 3\n1 5 2 3\n\n"
    );
    let mut unweighted = Vec::new();
    metis::write_unweighted(&graph, &mut unweighted).unwrap();
    assert_eq!(String::from_utf8(unweighted).unwrap(), "4 3\n3 2\n1 3\n1 2\n\n");
}

#[test]
fn write_refuses_a_self_loop_or_the_wrong_number_of_weights_and_writes_nothing() {
    let looped = Graph::from_edges(2, &[0, 1], &[1, 1]).unwrap();
    let mut out = Vec::new();

    let error = metis::write_unweighted(&looped, &mut out).unwrap_err();
    assert!(matches!(error, WriteError::SelfLoop { edge } if edge == EdgeId::new(1)));
    let error = metis::write(&looped, &[1], &mut out).unwrap_err();
    assert!(matches!(error, WriteError::WeightCount { edges: 2, weights: 1 }));
    assert!(out.is_empty());
}

#[test]
fn a_generated_graph_survives_a_round_trip() {
    let graph = gnm(50, 200, 7).unwrap();
    let mut weights = vec![0; graph.edge_count() as usize];
    fill_weights(&mut weights, -1000..=1000, 8).unwrap();
    let original = WeightedGraph { graph, weights };

    let read = metis::read(&written(&original.graph, &original.weights)).unwrap();

    assert_eq!(read, in_reading_order(&original));
}

/// A multigraph without self-loops that can have parallel edges and isolated
/// nodes, with its weights.
fn loopless_multigraphs() -> impl Strategy<Value = WeightedGraph> {
    (2..12_u32)
        .prop_flat_map(|nodes| {
            let edge = (0..nodes, 1..nodes, -3..3_i64);
            (Just(nodes), prop::collection::vec(edge, 0..40))
        })
        .prop_map(|(nodes, edges)| {
            // A step of 1 to n - 1 from the first end never returns to it.
            let sources: Vec<u32> = edges.iter().map(|edge| edge.0).collect();
            let targets: Vec<u32> = edges.iter().map(|edge| (edge.0 + edge.1) % nodes).collect();
            WeightedGraph {
                graph: Graph::from_edges(nodes, &sources, &targets).unwrap(),
                weights: edges.iter().map(|edge| edge.2).collect(),
            }
        })
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn written_multigraphs_read_back_in_reading_order(original in loopless_multigraphs()) {
        let read = metis::read(&written(&original.graph, &original.weights)).unwrap();

        prop_assert_eq!(read, in_reading_order(&original));
    }

    #[test]
    fn unweighted_multigraphs_keep_their_edges(original in loopless_multigraphs()) {
        let mut out = Vec::new();
        metis::write_unweighted(&original.graph, &mut out).unwrap();
        let read = metis::read(&out).unwrap();

        prop_assert_eq!(read.graph, in_reading_order(&original).graph);
        prop_assert!(read.weights.iter().all(|&weight| weight == 1));
    }

    #[test]
    fn arbitrary_bytes_give_an_error_rather_than_a_panic(input in prop::collection::vec(any::<u8>(), 0..200)) {
        let _ = metis::read(&input);
    }
}
