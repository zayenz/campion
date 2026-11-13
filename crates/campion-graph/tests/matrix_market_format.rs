//! The public behaviour of the Matrix Market reader and writers.

use campion_graph::Graph;
use campion_graph::formats::edge::WeightedGraph;
use campion_graph::formats::{ReadError, ReadErrorKind, WriteError, matrix_market};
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
    matrix_market::write(graph, weights, &mut out).unwrap();
    out
}

fn line_of(input: &str) -> Option<usize> {
    matrix_market::read(input.as_bytes()).unwrap_err().line
}

fn layout_message(input: &str) -> String {
    match matrix_market::read(input.as_bytes()).unwrap_err().kind {
        ReadErrorKind::Layout { message } => message,
        kind => panic!("expected a layout error, got {kind:?}"),
    }
}

const GENERAL: &str = "%%MatrixMarket matrix coordinate pattern general\n";
const SYMMETRIC: &str = "%%MatrixMarket matrix coordinate integer symmetric\n";

#[test]
fn a_general_pattern_fixture_reads_each_entry_as_an_edge() {
    let graph = matrix_market::read(include_bytes!("fixtures/tiny-general.mtx")).unwrap();

    assert_eq!(graph.node_count(), 4);
    assert_eq!(ends(&graph), [(0, 1), (1, 0), (2, 2), (3, 1), (0, 3)]);
}

#[test]
fn a_symmetric_integer_fixture_reads_its_lower_triangle_and_weights() {
    let read = matrix_market::read_weighted(include_bytes!("fixtures/tiny-symmetric.mtx")).unwrap();

    assert_eq!(ends(&read.graph), [(1, 0), (1, 0), (2, 2), (3, 1), (3, 0)]);
    assert_eq!(read.weights, [7, -3, 0, 1, 9]);
}

#[test]
fn an_unweighted_reading_ignores_any_values() {
    for (field, entry) in [("integer", "2 1 5"), ("real", "2 1 -1.5e3"), ("complex", "2 1 0.5 -2")] {
        let input = format!("%%MatrixMarket matrix coordinate {field} general\n2 2 1\n{entry}\n");
        let graph = matrix_market::read(input.as_bytes()).unwrap();

        assert_eq!(ends(&graph), [(1, 0)], "{field}");
    }
}

#[test]
fn the_banner_is_case_insensitive() {
    let graph = matrix_market::read(b"%%MatrixMarket MATRIX Coordinate Pattern GENERAL\n1 1 1\n1 1\n").unwrap();

    assert_eq!(ends(&graph), [(0, 0)]);
}

#[test]
fn a_weighted_reading_takes_only_an_integer_field() {
    for field in ["pattern", "real", "complex"] {
        let input = format!("%%MatrixMarket matrix coordinate {field} general\n1 1 0\n");
        let error = matrix_market::read_weighted(input.as_bytes()).unwrap_err();

        assert_eq!(error.line, Some(1), "{field}");
    }
}

#[test]
fn banners_that_are_not_coordinate_graphs_are_refused_at_line_1() {
    for banner in [
        "",
        "%MatrixMarket matrix coordinate pattern general",
        "%%MatrixMarket vector coordinate pattern general",
        "%%MatrixMarket matrix array real general",
        "%%MatrixMarket matrix coordinate boolean general",
        "%%MatrixMarket matrix coordinate real skew-symmetric",
        "%%MatrixMarket matrix coordinate complex hermitian",
        "%%MatrixMarket matrix coordinate pattern",
    ] {
        assert_eq!(line_of(&format!("{banner}\n1 1 0\n")), Some(1), "{banner}");
    }
}

#[test]
fn a_symmetric_file_refuses_an_entry_above_the_diagonal() {
    let input = format!("{SYMMETRIC}% comment\n3 3 2\n2 1 1\n1 2 1\n");

    assert_eq!(line_of(&input), Some(5));
    assert!(layout_message(&input).contains("lower triangle"));
}

#[test]
fn an_entry_out_of_range_is_reported_at_its_line() {
    for entry in ["4 1", "1 4", "0 1", "1 -1"] {
        let input = format!("{GENERAL}3 3 2\n1 2\n\n{entry}\n");

        assert_eq!(line_of(&input), Some(5), "{entry}");
        assert!(layout_message(&input).contains("1..3"), "{entry}");
    }
}

#[test]
fn a_wrong_entry_count_is_reported_at_the_size_line() {
    for (entries, declared, found) in [("1 2\n", 2, 1), ("1 2\n2 1\n3 3\n", 2, 3)] {
        let input = format!("{GENERAL}% comment\n\n3 3 2\n{entries}");

        assert_eq!(
            matrix_market::read(input.as_bytes()),
            Err(ReadError {
                line: Some(4),
                kind: ReadErrorKind::EdgeCount { declared, found },
            })
        );
    }
}

#[test]
fn other_mistakes_are_reported_at_their_line() {
    for (input, line) in [
        (format!("{GENERAL}2 3 0\n"), 2),
        (format!("{GENERAL}268435457 268435457 0\n"), 2),
        (format!("{GENERAL}2 2\n"), 2),
        (format!("{GENERAL}2 2 1\n1 2 5\n"), 3),
        (format!("{SYMMETRIC}2 2 1\n2 1\n"), 3),
        (format!("{SYMMETRIC}2 2 1\n2 1 1.5\n"), 3),
    ] {
        assert_eq!(line_of(&input), Some(line), "{input}");
    }
}

#[test]
fn write_uses_one_based_ids_in_a_general_matrix() {
    let graph = Graph::from_edges(3, &[2, 0], &[0, 0]).unwrap();

    assert_eq!(
        String::from_utf8(written(&graph, &[5, -1])).unwrap(),
        "%%MatrixMarket matrix coordinate integer general\n3 3 2\n3 1 5\n1 1 -1\n"
    );
    let mut pattern = Vec::new();
    matrix_market::write_unweighted(&graph, &mut pattern).unwrap();
    assert_eq!(
        String::from_utf8(pattern).unwrap(),
        "%%MatrixMarket matrix coordinate pattern general\n3 3 2\n3 1\n1 1\n"
    );
}

#[test]
fn write_refuses_the_wrong_number_of_weights_and_writes_nothing() {
    let graph = Graph::from_edges(2, &[0], &[1]).unwrap();
    let mut out = Vec::new();

    let error = matrix_market::write(&graph, &[], &mut out).unwrap_err();

    assert!(matches!(error, WriteError::WeightCount { edges: 1, weights: 0 }));
    assert!(out.is_empty());
}

#[test]
fn a_generated_graph_survives_a_round_trip() {
    let graph = gnm(50, 200, 7).unwrap();
    let mut weights = vec![0; graph.edge_count() as usize];
    fill_weights(&mut weights, -1000..=1000, 8).unwrap();

    let read = matrix_market::read_weighted(&written(&graph, &weights)).unwrap();

    assert_eq!(read, WeightedGraph { graph, weights });
}

/// A multigraph that can have parallel edges, self-loops and isolated nodes,
/// with its weights.
fn multigraphs() -> impl Strategy<Value = WeightedGraph> {
    (1..12_u32)
        .prop_flat_map(|nodes| {
            (
                Just(nodes),
                prop::collection::vec((0..nodes, 0..nodes, any::<i64>()), 0..40),
            )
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
        let read = matrix_market::read_weighted(&written(&original.graph, &original.weights)).unwrap();

        prop_assert_eq!(read, original);
    }

    #[test]
    fn unweighted_multigraphs_keep_their_edges(original in multigraphs()) {
        let mut out = Vec::new();
        matrix_market::write_unweighted(&original.graph, &mut out).unwrap();

        prop_assert_eq!(matrix_market::read(&out).unwrap(), original.graph);
    }

    #[test]
    fn arbitrary_bytes_give_an_error_rather_than_a_panic(input in prop::collection::vec(any::<u8>(), 0..200)) {
        let _ = matrix_market::read(&input);
        let _ = matrix_market::read_weighted(&input);
    }
}
