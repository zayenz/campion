//! Reading and writing the native fixed-interval format.

use campion_machine_scheduling::formats::intervals;
use campion_machine_scheduling::formats::{ReadError, ReadErrorKind};
use campion_machine_scheduling::generators::{IntervalParameters, generate_intervals};
use campion_machine_scheduling::intervals::{IntervalError, IntervalId, IntervalInstance};

fn round_trip(instance: &IntervalInstance) -> IntervalInstance {
    let mut written = Vec::new();
    intervals::write(instance, &mut written).unwrap();
    intervals::read(&written).unwrap()
}

#[test]
fn generated_instances_round_trip() {
    for max_weight in [None, Some(0), Some(20)] {
        for seed in 1..=3 {
            let parameters = IntervalParameters {
                intervals: 30,
                max_start: 100,
                max_length: 15,
                max_weight,
            };
            let generated = generate_intervals(&parameters, seed).unwrap();
            assert_eq!(round_trip(&generated), generated);
        }
    }
    let empty = IntervalInstance::new(Vec::new()).unwrap();
    assert_eq!(round_trip(&empty), empty);
}

#[test]
fn the_writer_puts_one_record_per_line() {
    let file = b"# A comment.\nintervals 2\n\ninterval 0 0 4 1\ninterval\t1 +3 6 2\n";
    let mut written = Vec::new();
    intervals::write(&intervals::read(file).unwrap(), &mut written).unwrap();

    assert_eq!(written, b"intervals 2\ninterval 0 0 4 1\ninterval 1 3 6 2\n");
}

#[test]
fn a_malformed_file_names_its_line() {
    let wrong_id = b"intervals 2\ninterval 0 0 4 1\ninterval 2 3 6 1\n";
    let error = intervals::read(wrong_id).unwrap_err();
    assert_eq!(error.line, Some(3));
    assert!(matches!(error.kind, ReadErrorKind::Layout { .. }));

    let missing_weight = b"intervals 1\n# The weight is missing.\ninterval 0 0 4\n";
    let error = intervals::read(missing_weight).unwrap_err();
    assert!(matches!(error.kind, ReadErrorKind::Layout { .. }));
    assert!(error.line.is_some_and(|line| line >= 3), "{error}");

    let extra_record = b"intervals 1\ninterval 0 0 4 1\ninterval 1 3 6 1\n";
    let error = intervals::read(extra_record).unwrap_err();
    assert_eq!(error.line, Some(3));
    assert!(matches!(error.kind, ReadErrorKind::Layout { .. }));
}

#[test]
fn a_refused_interval_gives_its_error_at_its_record() {
    let file = b"intervals 3\ninterval 0 0 4 1\n# An empty interval.\ninterval 1 5 5 1\ninterval 2 6 8 1\n";
    let error = intervals::read(file).unwrap_err();
    let expected = IntervalError::Empty {
        interval: IntervalId::new(1),
        start: 5,
        end: 5,
    };
    assert_eq!(
        error,
        ReadError {
            line: Some(4),
            kind: ReadErrorKind::Intervals(expected),
        }
    );
    assert_eq!(
        error.to_string(),
        "line 4: interval 1 ends at 5, no later than its start 5"
    );

    let too_heavy = b"intervals 2\ninterval 0 0 4 9223372036854775807\ninterval 1 5 6 1\n";
    assert_eq!(
        intervals::read(too_heavy).unwrap_err(),
        ReadError {
            line: None,
            kind: ReadErrorKind::Intervals(IntervalError::WeightRange),
        }
    );
}
