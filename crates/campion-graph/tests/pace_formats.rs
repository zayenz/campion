//! The public behaviour of the PACE `.gr` and `.td` readers and writers.

use campion_graph::formats::pace_td::{self, GraphDecomposition};
use campion_graph::formats::{self, ReadError, ReadErrorKind, edge, pace_gr};
use campion_graph::tree_decomposition::{Instance, TreeDecomposition, min_degree, min_fill};
use campion_graph::{Graph, NodeId};
use campion_testkit::property_config;
use proptest::prelude::*;

const TINY_GR: &[u8] = include_bytes!("fixtures/tiny.gr");
const TINY_TD: &[u8] = include_bytes!("fixtures/tiny.td");

fn nodes(ids: &[u32]) -> Vec<NodeId> {
    ids.iter().map(|&id| NodeId::new(id)).collect()
}

fn written_graph(graph: &Graph) -> Vec<u8> {
    let mut out = Vec::new();
    pace_gr::write(graph, &mut out).unwrap();
    out
}

fn written_decomposition(file: &GraphDecomposition) -> Vec<u8> {
    let mut out = Vec::new();
    pace_td::write(file, &mut out).unwrap();
    out
}

fn graph_error(input: &str) -> ReadError {
    pace_gr::read(input.as_bytes()).unwrap_err()
}

fn decomposition_error(input: &str) -> ReadError {
    pace_td::read(input.as_bytes()).unwrap_err()
}

#[test]
fn the_graph_fixture_reads_to_the_graph_of_its_dimacs_twin() {
    let graph = pace_gr::read(TINY_GR).unwrap();
    let twin = edge::read(include_bytes!("fixtures/cut-edge.dimacs")).unwrap().graph;

    assert_eq!(graph.node_count(), 8);
    assert_eq!(graph.edge_count(), 12);
    assert_eq!(graph, twin);
}

#[test]
fn the_decomposition_fixture_reads_its_bags_in_the_order_of_their_ids() {
    let read = pace_td::read(TINY_TD).unwrap();

    assert_eq!(read.node_count, 8);
    let expected = [[0, 1, 4], [1, 4, 5], [1, 2, 5], [6, 2, 5], [2, 3, 6], [3, 6, 7]];
    assert_eq!(read.decomposition.bags, expected.map(|bag| nodes(&bag)));
    assert_eq!(read.decomposition.edges, [[0, 1], [2, 1], [2, 3], [3, 4], [4, 5]]);
    assert_eq!(read.decomposition.width(), 2);
}

#[test]
fn the_decomposition_fixture_is_a_tree_decomposition_of_the_graph_fixture() {
    let graph = pace_gr::read(TINY_GR).unwrap();
    let read = pace_td::read(TINY_TD).unwrap();

    assert_eq!(
        Instance::new(&graph).check_tree_decomposition(&read.decomposition),
        Ok(())
    );
}

#[test]
fn a_vertex_cover_file_reads_as_its_treewidth_twin() {
    let treewidth = pace_gr::read(b"p tw 3 2\n1 2\n2 3\n").unwrap();

    assert_eq!(pace_gr::read(b"p td 3 2\n1 2\n2 3\n").unwrap(), treewidth);
}

#[test]
fn vertex_cover_mistakes_are_reported_as_treewidth_mistakes() {
    let error = graph_error("c header\np td 3 1\n1 4\n");
    assert!(matches!(error.kind, ReadErrorKind::Layout { .. }), "{error}");
    assert_eq!(error.line, Some(3));
    assert_eq!(
        graph_error("p td 3 2\n1 2\n"),
        ReadError {
            line: Some(1),
            kind: ReadErrorKind::EdgeCount { declared: 2, found: 1 },
        }
    );
}

#[test]
fn another_problem_is_reported_at_the_p_line() {
    for input in ["c header\np edge 3 1\n1 2\n", "c header\np vc 3 1\n1 2\n"] {
        let error = graph_error(input);
        assert_eq!(error.line, Some(2), "{input:?}: {error}");
        assert!(error.to_string().contains("`p tw` or `p td`"), "{input:?}: {error}");
    }
}

#[test]
fn read_graph_follows_a_pace_problem_line_whatever_the_suffix() {
    let expected = pace_gr::read(TINY_GR).unwrap();

    assert_eq!(formats::read_graph("gr", TINY_GR).unwrap(), expected);
    assert_eq!(
        formats::read_graph("dimacs", b"p td 1 1\n1 1\n").unwrap().edge_count(),
        1
    );
}

#[test]
fn write_uses_one_based_ids() {
    let graph = Graph::from_edges(3, &[0, 2], &[1, 1]).unwrap();

    assert_eq!(written_graph(&graph), b"p tw 3 2\n1 2\n3 2\n");
}

#[test]
fn write_puts_the_largest_bag_and_one_based_ids_on_its_lines() {
    let file = GraphDecomposition {
        node_count: 4,
        decomposition: TreeDecomposition {
            bags: vec![nodes(&[0, 1]), nodes(&[]), nodes(&[1, 2, 3])],
            edges: vec![[0, 2], [1, 2]],
        },
    };

    let expected = "s td 3 3 4\nb 1 1 2\nb 2\nb 3 2 3 4\n1 3\n2 3\n";
    assert_eq!(String::from_utf8(written_decomposition(&file)).unwrap(), expected);
    assert_eq!(pace_td::read(expected.as_bytes()).unwrap(), file);
}

#[test]
fn an_empty_bag_ends_with_its_line() {
    let read = pace_td::read(
        b"s td 2 1 1
b 1 1
b 2
1 2
",
    )
    .unwrap();

    assert_eq!(read.decomposition.bags, [nodes(&[0]), nodes(&[])]);
    assert_eq!(read.decomposition.edges, [[0, 1]]);
}

#[test]
fn an_empty_graph_and_decomposition_round_trip() {
    let graph = Graph::from_edges(0, &[], &[]).unwrap();
    assert_eq!(pace_gr::read(&written_graph(&graph)).unwrap(), graph);

    let file = GraphDecomposition {
        node_count: 0,
        decomposition: TreeDecomposition::default(),
    };
    assert_eq!(written_decomposition(&file), b"s td 0 0 0\n");
    assert_eq!(pace_td::read(&written_decomposition(&file)).unwrap(), file);
}

#[test]
fn graph_mistakes_are_reported_at_their_line() {
    for (input, line) in [
        ("c header\np tw 3 1\n1 4\n", 3),
        ("p tw 3 2\n1 2\n2 x\n", 3),
        ("p tw 3 2\n1 2\n\n2 3 4\n", 4),
        ("1 2\n", 1),
    ] {
        let error = graph_error(input);
        assert!(matches!(error.kind, ReadErrorKind::Layout { .. }), "{input:?}: {error}");
        assert_eq!(error.line, Some(line), "{input:?}: {error}");
    }
}

#[test]
fn a_wrong_edge_count_is_reported_at_the_p_line() {
    assert_eq!(
        graph_error("c header\np tw 3 3\n1 2\n2 3\n"),
        ReadError {
            line: Some(2),
            kind: ReadErrorKind::EdgeCount { declared: 3, found: 2 },
        }
    );
}

#[test]
fn decomposition_mistakes_are_reported_at_their_line() {
    for (input, line) in [
        ("s td 2 2 3\nb 1 1 2\nb 1 2 3\n1 2\n", 3),
        ("s td 2 2 3\nb 1 1 4\nb 2 2 3\n1 2\n", 2),
        ("s td 2 2 3\nb 1 1 2 3\nb 2 2 3\n1 2\n", 2),
        ("s td 2 2 3\nb 1 1 2\nb 3 2 3\n1 2\n", 3),
        ("s td 2 2 3\nb 1 1 2\n1 2\n", 3),
        ("s td 1 2 3\nb\n1 2\n", 2),
        ("s td 2 2 3\nb 1 1 2\nb 2 2 3\n1 3\n", 4),
        ("c header\ns td 2 3 3\nb 1 1 2\nb 2 2 3\n1 2\n", 2),
        ("p tw 2 1\n1 2\n", 1),
    ] {
        let error = decomposition_error(input);
        assert!(matches!(error.kind, ReadErrorKind::Layout { .. }), "{input:?}: {error}");
        assert_eq!(error.line, Some(line), "{input:?}: {error}");
    }
}

#[test]
fn a_repeated_bag_and_a_wrong_largest_bag_say_so() {
    let repeated = decomposition_error("s td 2 2 3\nb 2 1 2\nb 2 2 3\n");
    assert_eq!(repeated.to_string(), "line 3: bag 2 has a second line");

    let largest = decomposition_error("s td 1 3 3\nb 1 1 2\n");
    let expected = "line 1: the file declares a largest bag of 3 nodes but its largest has 2";
    assert_eq!(largest.to_string(), expected);
}

/// A multigraph that can have parallel edges and self-loops.
fn multigraphs() -> impl Strategy<Value = Graph> {
    (1..12_u32)
        .prop_flat_map(|nodes| (Just(nodes), prop::collection::vec((0..nodes, 0..nodes), 0..40)))
        .prop_map(|(nodes, edges)| {
            let (sources, targets): (Vec<u32>, Vec<u32>) = edges.into_iter().unzip();
            Graph::from_edges(nodes, &sources, &targets).unwrap()
        })
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn written_multigraphs_read_back_equal(graph in multigraphs()) {
        prop_assert_eq!(pace_gr::read(&written_graph(&graph)).unwrap(), graph);
    }

    #[test]
    fn written_decompositions_read_back_equal_and_valid(graph in multigraphs()) {
        for elimination in [min_fill(&graph), min_degree(&graph)] {
            let file = GraphDecomposition {
                node_count: graph.node_count(),
                decomposition: elimination.decomposition,
            };
            let read = pace_td::read(&written_decomposition(&file)).unwrap();

            prop_assert_eq!(Instance::new(&graph).check_tree_decomposition(&read.decomposition), Ok(()));
            prop_assert_eq!(read, file);
        }
    }

    #[test]
    fn malformed_text_gives_an_error_rather_than_a_panic(
        input in "(p tw |s td |b |c |[0-9]{1,22} |-|\n| ){0,30}",
    ) {
        let _ = pace_gr::read(input.as_bytes());
        let _ = pace_td::read(input.as_bytes());
    }
}
