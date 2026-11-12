//! The `p ratio` file form: writing then reading gives the same instance, and malformed
//! files give read errors at their lines.

use campion_graph::formats::{ReadError, ReadErrorKind};
use campion_graph::generators::{directed_gnm, fill_weights};
use campion_path_search::formats::{self, TimedDigraph};
use campion_path_search::min_ratio_cycle::Instance;

#[test]
fn writing_then_reading_a_generated_instance_gives_it_back() {
    for seed in 0..10 {
        let graph = directed_gnm(30, 80, seed).unwrap();
        let mut weights = vec![0; graph.edge_count() as usize];
        fill_weights(&mut weights, -1000..=1000, seed + 1).unwrap();
        let mut times = vec![0; graph.edge_count() as usize];
        fill_weights(&mut times, 1..=50, seed + 2).unwrap();
        weights[0] = i64::MAX;
        let mut written = Vec::new();

        formats::write(&Instance::new(&graph, &weights, &times).unwrap(), &mut written).unwrap();

        assert_eq!(
            formats::read(&written).unwrap(),
            TimedDigraph { graph, weights, times },
            "{seed}"
        );
    }
}

/// Returns the line and the kind of the error that reading `file` gives.
fn read_error(file: &str) -> (Option<usize>, ReadErrorKind) {
    let ReadError { line, kind } = formats::read(file.as_bytes()).unwrap_err();
    (line, kind)
}

#[test]
fn malformed_lines_give_read_errors_at_their_lines() {
    for (file, expected_line) in [
        // An arc without its time.
        ("c Two nodes.\np ratio 2 1\na 1 2 3\n", 3),
        // A negative time.
        ("p ratio 2 2\na 1 2 3 1\na 2 1 3 -1\n", 3),
        // A node beyond the count.
        ("p ratio 2 1\n\na 1 3 3 1\n", 3),
        // Another problem.
        ("c Shortest paths.\np sp 2 1\na 1 2 3\n", 2),
    ] {
        let (line, kind) = read_error(file);
        assert_eq!(line, Some(expected_line), "{file}");
        assert!(matches!(kind, ReadErrorKind::Layout { .. }), "{file}");
    }
}

#[test]
fn a_wrong_arc_count_is_reported_at_the_problem_line() {
    assert_eq!(
        read_error("c One arc short.\n\np ratio 2 2\na 1 2 3 1\n"),
        (Some(3), ReadErrorKind::EdgeCount { declared: 2, found: 1 })
    );
}
