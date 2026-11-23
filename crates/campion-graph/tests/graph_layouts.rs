//! How `formats::read_graph` and `formats::read_weighted_graph` tell the layout of a
//! file, and which layouts carry weights.

use campion_graph::formats::{self, ReadErrorKind};

/// `p edge`, Matrix Market, METIS and edge list text for a path of three nodes.
const DIMACS: &[u8] = b"c A path.\np edge 3 2\ne 1 2\ne 2 3\n";
const MATRIX_MARKET: &[u8] = b"%%MatrixMarket matrix coordinate pattern general\n3 3 2\n1 2\n2 3\n";
const METIS: &[u8] = b"3 2\n2\n1 3\n2\n";
const EDGE_LIST: &[u8] = b"0 1\n1 2\n";

fn edge_count(suffix: &str, input: &[u8]) -> u32 {
    formats::read_graph(suffix, input).unwrap().edge_count()
}

#[test]
fn a_p_line_or_a_banner_decides_whatever_the_suffix() {
    for suffix in ["txt", "graph", "mtx", "dimacs", ""] {
        assert_eq!(edge_count(suffix, DIMACS), 2, "{suffix}");
        assert_eq!(edge_count(suffix, b"p col 3 2\ne 1 2\ne 2 3\n"), 2, "{suffix}");
        assert_eq!(edge_count(suffix, MATRIX_MARKET), 2, "{suffix}");
    }
}

#[test]
fn otherwise_the_suffix_decides() {
    for suffix in ["txt", "edges", "el", "tsv"] {
        assert_eq!(edge_count(suffix, EDGE_LIST), 2, "{suffix}");
    }
    for suffix in ["graph", "metis"] {
        assert_eq!(edge_count(suffix, METIS), 2, "{suffix}");
    }
}

#[test]
fn a_matrix_market_suffix_without_its_banner_is_refused_at_line_1() {
    assert_eq!(formats::read_graph("mtx", EDGE_LIST).unwrap_err().line, Some(1));
}

/// Both layouts are lines of integers, but a METIS line of one neighbour is no
/// edge, and an edge list has no header.
#[test]
fn the_suffix_chooses_between_layouts_that_look_alike() {
    assert_eq!(edge_count("graph", METIS), 2);
    assert!(formats::read_graph("txt", METIS).is_err());
    assert!(formats::read_graph("graph", EDGE_LIST).is_err());
}

#[test]
fn an_unlisted_suffix_is_ambiguous() {
    for suffix in ["dat", "", "TXT", "gz"] {
        let error = formats::read_graph(suffix, EDGE_LIST).unwrap_err();

        assert_eq!(error.line, None, "{suffix}");
        assert_eq!(
            error.kind,
            ReadErrorKind::AmbiguousLayout {
                suffix: suffix.to_owned()
            }
        );
    }
}

#[test]
fn weights_come_from_dimacs_metis_and_integer_matrix_market_files() {
    let dimacs = b"p edge 3 2\ne 1 2 5\ne 2 3\n";
    let metis = b"3 2 1\n2 4\n1 4 3 6\n2 6\n";
    let matrix_market = b"%%MatrixMarket matrix coordinate integer general\n3 3 2\n1 2 8\n2 3 9\n";
    let weights = |suffix: &str, input: &[u8]| formats::read_weighted_graph(suffix, input).unwrap().weights;

    assert_eq!(weights("dimacs", dimacs), [5, 1]);
    assert_eq!(weights("graph", metis), [4, 6]);
    assert_eq!(weights("graph", METIS), [1, 1]);
    assert_eq!(weights("mtx", matrix_market), [8, 9]);
}

#[test]
fn a_weighted_read_refuses_layouts_without_weights() {
    let pace = b"p tw 3 2\n1 2\n2 3\n";
    for (suffix, input) in [("txt", EDGE_LIST), ("gr", pace.as_slice())] {
        let error = formats::read_weighted_graph(suffix, input).unwrap_err();

        assert_eq!(error.line, None, "{suffix}");
        assert!(matches!(error.kind, ReadErrorKind::Layout { .. }), "{suffix}");
    }
    assert!(formats::read_weighted_graph("mtx", MATRIX_MARKET).is_err());
    assert!(matches!(
        formats::read_weighted_graph("dat", EDGE_LIST).unwrap_err().kind,
        ReadErrorKind::AmbiguousLayout { .. }
    ));
}
