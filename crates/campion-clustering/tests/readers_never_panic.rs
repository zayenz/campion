//! Every instance reader returns, with a value or an error, whatever file it
//! is given.

use std::num::NonZeroUsize;

use campion_clustering::formats::{read_bvecs, read_fbin, read_fvecs, read_labels, read_pmed, read_points};
use campion_testkit::{property_config, reader_inputs};
use proptest::prelude::*;

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn points_returns(input in reader_inputs(include_bytes!("fixtures/two-pairs.points"))) {
        let _ = read_points(&input);
    }

    #[test]
    fn labels_returns(input in reader_inputs(include_bytes!("fixtures/two-pairs.labels"))) {
        let _ = read_labels(&input);
    }

    #[test]
    fn pmed_returns(input in reader_inputs(include_bytes!("fixtures/repeated-edge.pmed"))) {
        let _ = read_pmed(&input);
    }

    #[test]
    fn fvecs_returns(input in reader_inputs(include_bytes!("fixtures/two-pairs.fvecs")), rows in rows()) {
        let _ = read_fvecs(&input, rows);
    }

    #[test]
    fn bvecs_returns(input in reader_inputs(include_bytes!("fixtures/two-pairs.bvecs")), rows in rows()) {
        let _ = read_bvecs(&input, rows);
    }

    #[test]
    fn fbin_returns(input in reader_inputs(include_bytes!("fixtures/two-pairs.fbin")), rows in rows()) {
        let _ = read_fbin(&input, rows);
    }
}

/// Returns the row limits that the vector readers take.
fn rows() -> impl Strategy<Value = Option<NonZeroUsize>> {
    proptest::option::of((1..6usize).prop_map(|rows| NonZeroUsize::new(rows).unwrap()))
}
