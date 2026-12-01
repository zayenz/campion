//! The points reader and writer, and the labels reader and writer, on `two-pairs.points`: two pairs
//! of points, one around (0, 0.5) and one around (10, 10.5).

use campion_clustering::Points;
use campion_clustering::brute_force;
use campion_clustering::formats::{ReadError, ReadErrorKind, read_labels, read_points, write_labels, write_points};
use campion_clustering::generators::{GaussianMixture, gaussian_mixture};
use campion_clustering::kmeans::Instance;
use campion_core::{Limits, Outcome};

const TWO_PAIRS: &[u8] = include_bytes!("fixtures/two-pairs.points");
const TWO_PAIRS_LABELS: &[u8] = include_bytes!("fixtures/two-pairs.labels");

const MIXTURE: GaussianMixture = GaussianMixture {
    points: 200,
    dimension: 3,
    clusters: 4,
    centre_range: 1000.0,
    deviation: 3.5,
    seed: 11,
};

fn read_error(input: &str) -> ReadError {
    read_points(input.as_bytes()).unwrap_err()
}

#[test]
fn the_two_pairs_fixture_reads_to_its_points() {
    let expected = Points::new(vec![0.0, 0.0, 0.0, 1.0, 10.0, 10.0, 10.0, 11.0], 4, 2).unwrap();
    assert_eq!(read_points(TWO_PAIRS), Ok(expected));
}

#[test]
fn integers_decimals_and_exponents_read_as_numbers_and_blank_lines_are_skipped() {
    let file = "\n  664159    550946\n\n-1.5\t2e3\r\n";
    let expected = Points::new(vec![664_159.0, 550_946.0, -1.5, 2000.0], 2, 2).unwrap();
    assert_eq!(read_points(file.as_bytes()), Ok(expected));
}

#[test]
fn a_ragged_row_is_refused_at_its_line() {
    let error = read_error("1 2\n\n3 4\n5\n");
    assert_eq!(
        error,
        ReadError {
            line: Some(4),
            kind: ReadErrorKind::RaggedRow { expected: 2, actual: 1 },
        }
    );
}

#[test]
fn a_field_that_is_not_a_finite_number_is_a_layout_error_at_its_line() {
    for field in ["a", "1,5", "nan", "inf", "1e400"] {
        let error = read_error(&format!("1 2\n3 {field}\n"));
        assert_eq!(error.line, Some(2), "{field}");
        assert!(matches!(error.kind, ReadErrorKind::Layout { .. }), "{field}");
    }
}

#[test]
fn a_file_without_points_is_empty() {
    for file in ["", "\n \n\t\n"] {
        assert_eq!(
            read_error(file),
            ReadError {
                line: None,
                kind: ReadErrorKind::Empty,
            }
        );
    }
}

#[test]
fn writing_then_reading_gives_the_same_points() {
    let points = gaussian_mixture::<f64>(&MIXTURE).unwrap();
    let mut written = Vec::new();
    write_points(points.view(), &mut written).unwrap();
    assert_eq!(read_points(&written), Ok(points));

    let narrow = gaussian_mixture::<f32>(&MIXTURE).unwrap();
    let widened: Vec<f64> = narrow.view().coordinates().iter().map(|&x| f64::from(x)).collect();
    let mut written = Vec::new();
    write_points(narrow.view(), &mut written).unwrap();
    assert_eq!(read_points(&written), Ok(Points::new(widened, 200, 3).unwrap()));
}

#[test]
fn the_oracle_labels_of_two_pairs_are_written_one_per_line() {
    let points = read_points(TWO_PAIRS).unwrap();
    let report = brute_force::solve(&Instance::new(points.view(), 2).unwrap(), Limits::default()).unwrap();
    let Outcome::Optimal {
        solution: clustering, ..
    } = report.outcome
    else {
        panic!("the oracle proves its clustering optimal");
    };

    let mut written = Vec::new();
    write_labels(&clustering.assignment().labels, &mut written).unwrap();

    assert_eq!(written, TWO_PAIRS_LABELS);
}

#[test]
fn labels_read_one_per_line_skipping_blank_lines() {
    assert_eq!(read_labels(TWO_PAIRS_LABELS), Ok(vec![0, 0, 1, 1]));
    assert_eq!(read_labels(b"\n 3\n\n7\r\n"), Ok(vec![3, 7]));
    assert_eq!(read_labels(b""), Ok(vec![]));
}

#[test]
fn a_label_that_is_not_a_count_is_a_layout_error_at_its_line() {
    for field in ["-1", "a", "1.5", "1 2"] {
        let error = read_labels(format!("0\n{field}\n").as_bytes()).unwrap_err();
        assert_eq!(error.line, Some(2), "{field}");
        assert!(matches!(error.kind, ReadErrorKind::Layout { .. }), "{field}");
    }
}
