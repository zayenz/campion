//! The public behaviour of the DIMACS `p edge` reader and writers, and of the reader on
//! `p col` files.

use campion_graph::Graph;
use campion_graph::formats::edge::{self, WeightedGraph};
use campion_graph::formats::{ReadError, ReadErrorKind, WriteError};
use campion_graph::generators::{fill_weights, gnm};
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
    edge::write(graph, weights, &mut out).unwrap();
    out
}

fn line_of(input: &str) -> Option<usize> {
    edge::read(input.as_bytes()).unwrap_err().line
}

fn layout_message(input: &str) -> String {
    match edge::read(input.as_bytes()).unwrap_err().kind {
        ReadErrorKind::Layout { message } => message,
        kind => panic!("expected a layout error, got {kind:?}"),
    }
}

#[test]
fn the_fixture_reads_to_its_graph_and_weights() {
    let read = edge::read(include_bytes!("fixtures/tiny-edge.dimacs")).unwrap();

    assert_eq!(read.graph.node_count(), 4);
    assert_eq!(ends(&read.graph), [(0, 1), (1, 0), (2, 2), (3, 1), (0, 3)]);
    assert_eq!(read.weights, [7, -3, 0, 1, i64::MAX]);
}

#[test]
fn colouring_and_matching_forms_read_alike() {
    let colouring = edge::read(b"p edge 2 2\ne 1 2\ne 2 2\n").unwrap();
    let matching = edge::read(b"p edge 2 2\ne 1 2 1\ne 2 2 1\n").unwrap();

    assert_eq!(colouring.weights, [1, 1]);
    assert_eq!(colouring, matching);
}

#[test]
fn a_col_file_reads_as_its_edge_twin() {
    let edge_file = edge::read(b"p edge 3 2\ne 1 2\ne 3 2 4\n").unwrap();

    assert_eq!(
        edge::read(b"c colouring\np col 3 2\ne 1 2\ne 3 2 4\n").unwrap(),
        edge_file
    );
}

#[test]
fn col_mistakes_are_reported_as_edge_mistakes() {
    assert_eq!(line_of("p col 3 2\ne 1 2\ne 1 4\n"), Some(3));
    assert!(layout_message("p col 3 2\ne 1 2\ne 1 4\n").contains("1..3"));
    assert_eq!(
        edge::read(b"c header\np col 3 3\ne 1 2\n"),
        Err(ReadError {
            line: Some(2),
            kind: ReadErrorKind::EdgeCount { declared: 3, found: 1 },
        })
    );
}

#[test]
fn another_problem_is_reported_at_the_p_line() {
    for input in ["c header\np tw 3 1\ne 1 2\n", "c header\np colour 3 1\ne 1 2\n"] {
        assert_eq!(line_of(input), Some(2), "{input}");
        assert!(layout_message(input).contains("`p edge` or `p col`"), "{input}");
    }
}

#[test]
fn line_endings_and_spacing_do_not_matter() {
    let expected = edge::read(b"p edge 2 1\ne 1 2 3\n").unwrap();

    assert_eq!(edge::read(b"p edge 2 1\r\ne 1 2 3\r\n").unwrap(), expected);
    assert_eq!(edge::read(b"p  edge\t2 1  \ne  1\t2  +3").unwrap(), expected);
}

#[test]
fn a_graph_can_be_empty() {
    let read = edge::read(b"p edge 0 0\n").unwrap();
    assert_eq!(read.graph.node_count(), 0);

    let isolated = edge::read(b"p edge 3 0\n").unwrap();
    assert_eq!(isolated.graph.node_count(), 3);
    assert!(isolated.weights.is_empty());
}

#[test]
fn a_wrong_edge_count_is_reported_at_the_p_line() {
    for (input, declared, found) in [
        ("c header\n\np edge 3 3\ne 1 2\ne 2 3\n", 3, 2),
        ("c header\n\np edge 3 1\ne 1 2\ne 2 3\n", 1, 2),
    ] {
        assert_eq!(
            edge::read(input.as_bytes()),
            Err(ReadError {
                line: Some(3),
                kind: ReadErrorKind::EdgeCount { declared, found },
            })
        );
    }
}

#[test]
fn node_ids_out_of_range_are_reported_at_their_line() {
    for input in [
        "p edge 3 2\ne 1 2\ne 1 4\n",
        "p edge 3 2\ne 1 2\ne 4 1 5\n",
        "p edge 3 2\ne 1 2\ne 0 1\n",
        "p edge 3 2\ne 1 2\ne 1 -1 5\n",
    ] {
        assert_eq!(line_of(input), Some(3), "{input}");
        assert!(layout_message(input).contains("1..3"), "{input}");
    }
    assert_eq!(line_of("p edge 0 1\n\ne 1 1\n"), Some(3));
}

#[test]
fn a_missing_p_line_is_reported_where_it_should_be() {
    assert_eq!(line_of("c header\n\ne 1 2\n"), Some(3));
    assert_eq!(line_of("p max 3 2\ne 1 2\n"), Some(1));
    assert_eq!(line_of("c only a comment\n"), Some(2));
    assert_eq!(line_of(""), Some(1));
}

#[test]
fn other_mistakes_are_reported_at_their_line() {
    for input in [
        "p edge 2 2\ne 1 2\np edge 2 1\n",
        "p edge 2 2\ne 1 2\ne 1\n",
        "p edge 2 2\ne 1 2\ne 1 2 3 4\n",
        "p edge 2 2\ne 1 2\ne 1 2 1.5\n",
        "p edge 2 2\ne 1 2\na 1 2\n",
        "p edge 2 2\ne 1 2\ncomment\n",
        "p edge 2 2\ne 1 2\ne 1 2 c trailing comment\n",
    ] {
        assert_eq!(line_of(input), Some(3), "{input}");
    }
}

#[test]
fn counts_beyond_the_limits_are_refused() {
    assert_eq!(line_of("p edge 268435457 0\n"), Some(1));
    assert_eq!(line_of("p edge 4294967295 0\n"), Some(1));
    assert_eq!(line_of("p edge 4294967295 1\ne 1 1\n"), Some(1));
    assert_eq!(line_of("p edge 3 2147483648\n"), Some(1));
    assert_eq!(line_of("p edge 3 99999999999999999999\n"), Some(1));
    assert_eq!(line_of("p edge -1 0\n"), Some(1));
}

#[test]
fn huge_declared_counts_fail_the_count_check() {
    assert_eq!(
        edge::read(b"p edge 268435456 2147483647\ne 268435456 1\n"),
        Err(ReadError {
            line: Some(1),
            kind: ReadErrorKind::EdgeCount {
                declared: 2147483647,
                found: 1,
            },
        })
    );
}

#[test]
fn costs_beyond_i64_are_refused_at_their_line() {
    let highest = edge::read(b"p edge 1 2\ne 1 1 9223372036854775807\ne 1 1 -9223372036854775808\n").unwrap();
    assert_eq!(highest.weights, [i64::MAX, i64::MIN]);

    assert_eq!(line_of("p edge 1 1\n\ne 1 1 9223372036854775808\n"), Some(3));
    assert_eq!(line_of("p edge 1 1\n\ne 1 1 -9223372036854775809\n"), Some(3));
}

#[test]
fn input_that_is_not_utf8_is_an_error() {
    assert!(edge::read(b"p edge 1 0\nc \xff\n").is_err());
}

#[test]
fn write_uses_one_based_ids_and_the_written_costs() {
    let graph = Graph::from_edges(3, &[2, 0, 1], &[0, 0, 2]).unwrap();

    assert_eq!(
        String::from_utf8(written(&graph, &[5, -1, 0])).unwrap(),
        "p edge 3 3\ne 3 1 5\ne 1 1 -1\ne 2 3 0\n"
    );
}

#[test]
fn write_unweighted_has_no_costs_and_reads_back_with_cost_1() {
    let graph = Graph::from_edges(2, &[1, 1], &[0, 0]).unwrap();
    let mut out = Vec::new();
    edge::write_unweighted(&graph, &mut out).unwrap();

    assert_eq!(String::from_utf8(out.clone()).unwrap(), "p edge 2 2\ne 2 1\ne 2 1\n");
    assert_eq!(
        edge::read(&out).unwrap(),
        WeightedGraph {
            graph,
            weights: vec![1, 1]
        }
    );
}

#[test]
fn write_refuses_the_wrong_number_of_weights_and_writes_nothing() {
    let graph = Graph::from_edges(2, &[0], &[1]).unwrap();
    let mut out = Vec::new();

    let error = edge::write(&graph, &[1, 2], &mut out).unwrap_err();

    assert!(matches!(error, WriteError::WeightCount { edges: 1, weights: 2 }));
    assert!(out.is_empty());
}

#[test]
fn a_generated_graph_survives_a_round_trip() {
    let graph = gnm(50, 200, 7).unwrap();
    let mut weights = vec![0; graph.edge_count() as usize];
    fill_weights(&mut weights, -1000..=1000, 8).unwrap();

    let read = edge::read(&written(&graph, &weights)).unwrap();

    assert_eq!(read.graph, graph);
    assert_eq!(read.weights, weights);
}

/// A multigraph that can have parallel edges and self-loops, with its weights.
fn multigraphs() -> impl Strategy<Value = WeightedGraph> {
    (1..12_u32)
        .prop_flat_map(|nodes| {
            let edge = (0..nodes, 0..nodes, any::<i64>());
            (Just(nodes), prop::collection::vec(edge, 0..40))
        })
        .prop_map(|(nodes, edges)| {
            let sources: Vec<u32> = edges.iter().map(|edge| edge.0).collect();
            let targets: Vec<u32> = edges.iter().map(|edge| edge.1).collect();
            WeightedGraph {
                graph: Graph::from_edges(nodes, &sources, &targets).unwrap(),
                weights: edges.iter().map(|edge| edge.2).collect(),
            }
        })
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn written_multigraphs_read_back_equal(original in multigraphs()) {
        let read = edge::read(&written(&original.graph, &original.weights)).unwrap();

        prop_assert_eq!(read, original);
    }

    #[test]
    fn unweighted_multigraphs_keep_their_edges(original in multigraphs()) {
        let mut out = Vec::new();
        edge::write_unweighted(&original.graph, &mut out).unwrap();
        let read = edge::read(&out).unwrap();

        prop_assert_eq!(read.graph, original.graph);
        prop_assert!(read.weights.iter().all(|&weight| weight == 1));
    }

    #[test]
    fn malformed_text_gives_an_error_rather_than_a_panic(
        input in "(p edge |e |c |[0-9]{1,22} |-|\n| ){0,30}",
    ) {
        let _ = edge::read(input.as_bytes());
    }

    #[test]
    fn arbitrary_bytes_give_an_error_rather_than_a_panic(input in prop::collection::vec(any::<u8>(), 0..200)) {
        let _ = edge::read(&input);
    }
}
