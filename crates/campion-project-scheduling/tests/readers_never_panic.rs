//! Every instance reader returns, with a value or an error, whatever file it
//! is given.

use campion_project_scheduling::formats::{project, rcpsp_max};
use campion_testkit::{property_config, reader_inputs};
use proptest::prelude::*;

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn project_returns(input in reader_inputs(include_bytes!("fixtures/textbook.project"))) {
        let _ = project::read(&input);
    }

    #[test]
    fn rcpsp_max_returns(input in reader_inputs(include_bytes!("fixtures/small.sch"))) {
        let _ = rcpsp_max::read(&input);
    }
}
