//! Every instance reader returns, with a value or an error, whatever file it
//! is given.

use campion_pbqp::formats::{cfn, opengm, papa, pbqp, pbqpgraph, qaplib, uai, wcsp};
use campion_testkit::{property_config, reader_inputs};
use proptest::prelude::*;

/// Scales for an `i64` target, up to past the 18 digits it can hold.
const DIGITS: std::ops::RangeInclusive<u32> = 0..=20;

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn pbqp_returns(input in reader_inputs(include_bytes!("fixtures/tiny.pbqp")), digits in DIGITS) {
        let _ = pbqp::read::<i64>(&input);
        let _ = pbqp::read::<f64>(&input);
        let _ = pbqp::read_with_digits::<i64>(&input, digits);
    }

    #[test]
    fn pbqpgraph_returns(input in reader_inputs(include_bytes!("fixtures/tiny.pbqpgraph")), digits in DIGITS) {
        let _ = pbqpgraph::read::<i64>(&input);
        let _ = pbqpgraph::read::<f64>(&input);
        let _ = pbqpgraph::read_with_digits::<i64>(&input, digits);
    }

    #[test]
    fn cfn_returns(input in reader_inputs(include_bytes!("fixtures/tiny.cfn")), digits in DIGITS) {
        let _ = cfn::read::<i64>(&input);
        let _ = cfn::read::<f64>(&input);
        let _ = cfn::read_with_digits::<i64>(&input, digits);
    }

    #[test]
    fn uai_returns(input in reader_inputs(include_bytes!("fixtures/tiny.uai")), digits in DIGITS) {
        let _ = uai::read::<i64>(&input);
        let _ = uai::read::<f64>(&input);
        let _ = uai::read_with_digits::<i64>(&input, digits);
    }

    #[test]
    fn opengm_returns(input in reader_inputs(include_bytes!("fixtures/tiny.h5")), digits in DIGITS) {
        let _ = opengm::read::<f64>(&input);
        let _ = opengm::read_with_digits::<i64>(&input, digits);
    }

    #[test]
    fn opengm_returns_on_the_latest_hdf5(input in reader_inputs(include_bytes!("fixtures/tiny-latest.h5"))) {
        let _ = opengm::read::<f64>(&input);
        let _ = opengm::read::<i64>(&input);
    }

    #[test]
    fn wcsp_returns(input in reader_inputs(include_bytes!("fixtures/tiny.wcsp"))) {
        let _ = wcsp::read::<i64>(&input);
        let _ = wcsp::read::<f64>(&input);
    }

    #[test]
    fn qaplib_returns(input in reader_inputs(include_bytes!("fixtures/tiny.dat"))) {
        let _ = qaplib::read::<i64>(&input);
        let _ = qaplib::read::<f64>(&input);
    }

    #[test]
    fn qaplib_solution_returns(input in reader_inputs(include_bytes!("fixtures/tiny.sln"))) {
        let _ = qaplib::read_solution::<i64>(&input);
        let _ = qaplib::read_solution::<f64>(&input);
    }

    #[test]
    fn papa_returns(input in reader_inputs(include_bytes!("fixtures/tiny-papa.json"))) {
        let _ = papa::read::<i64>(&input);
        let _ = papa::read::<f64>(&input);
    }
}
