//! Every instance reader returns, with a value or an error, whatever file it
//! is given.

use campion_machine_scheduling::formats::{intervals, machine};
use campion_testkit::{property_config, reader_inputs};
use proptest::prelude::*;

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn machine_returns(input in reader_inputs(include_bytes!("fixtures/weighted-completion.machine"))) {
        let _ = machine::read(&input);
    }

    #[test]
    fn unrelated_machine_returns(input in reader_inputs(include_bytes!("fixtures/unrelated-completion.machine"))) {
        let _ = machine::read(&input);
    }

    #[test]
    fn intervals_returns(input in reader_inputs(include_bytes!("fixtures/weighted.intervals"))) {
        let _ = intervals::read(&input);
    }
}
