//! Every instance reader returns, with a value or an error, whatever file it
//! is given.

use campion_stable_matching::formats;
use campion_testkit::{property_config, reader_inputs};
use proptest::prelude::*;

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn two_sided_returns(input in reader_inputs(include_bytes!("fixtures/hospitals.stable"))) {
        let _ = formats::read(&input);
    }

    #[test]
    fn roommates_returns(input in reader_inputs(include_bytes!("fixtures/roommates.stable"))) {
        let _ = formats::read(&input);
    }
}
