//! The OR-Library p-median reader on `repeated-edge.pmed`: four nodes on a cycle
//! 1 – 2 – 3 – 4 – 1, whose edge 1 – 2 appears again, reversed, with a heavier weight.

use campion_clustering::Dissimilarity;
use campion_clustering::formats::{PmedError, read_pmed};

const REPEATED_EDGE: &[u8] = include_bytes!("fixtures/repeated-edge.pmed");

#[test]
fn the_repeated_edge_fixture_reads_to_shortest_distances_with_the_last_weight() {
    let pmed = read_pmed(REPEATED_EDGE).unwrap();
    // Edge 1 – 2 weighs 5, its last weight, rather than 1, so node 1 reaches node 3
    // through node 2 in 6, and node 4 directly in 9 or round the cycle in 7.
    #[rustfmt::skip]
    let distances = [
        0, 5, 6, 7,
        5, 0, 1, 2,
        6, 1, 0, 1,
        7, 2, 1, 0,
    ];
    let expected = Dissimilarity::from_square(&distances, 4).unwrap().declare_metric();
    assert_eq!(pmed.dissimilarity, expected);
    assert!(pmed.dissimilarity.is_metric());
    assert_eq!(pmed.medians, 2);
}

#[test]
fn a_single_node_without_edges_reads() {
    let pmed = read_pmed(b"1 0 1\n").unwrap();
    assert_eq!(pmed.dissimilarity.object_count(), 1);
    assert_eq!(pmed.medians, 1);
}

#[test]
fn nodes_that_no_path_joins_are_refused() {
    assert_eq!(
        read_pmed(b"3 1 1\n1 2 4\n"),
        Err(PmedError::Disconnected { first: 0, second: 2 })
    );
}

#[test]
fn a_file_out_of_layout_is_refused_at_its_line() {
    for file in ["3 1 4\n1 2 1\n", "3 1 1\n1 4 1\n", "3 1 1\n1 2 -1\n", "3 2 1\n1 2 1\n"] {
        let error = read_pmed(file.as_bytes()).unwrap_err();
        assert!(matches!(error, PmedError::Layout { .. }), "{file:?}: {error}");
    }
    let PmedError::Layout { line, .. } = read_pmed(b"3 2 1\n1 2 1\n2 x 1\n").unwrap_err() else {
        panic!("a field that is not a number is a layout error");
    };
    assert_eq!(line, Some(3));
}

#[test]
fn weights_too_large_for_the_distances_are_refused() {
    assert_eq!(
        read_pmed(format!("2 1 1\n1 2 {}\n", i64::MAX - 1).as_bytes()),
        Err(PmedError::WeightOutOfRange)
    );
}
