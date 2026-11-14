//! How `formats::read_graph` tells the layout of a file.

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
