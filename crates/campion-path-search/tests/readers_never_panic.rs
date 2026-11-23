//! Every instance reader returns, with a value or an error, whatever file it
//! is given.

use campion_path_search::formats;
use campion_testkit::{property_config, reader_inputs};
use proptest::prelude::*;

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn ratio_returns(input in reader_inputs(include_bytes!("fixtures/tiny-ratio.dimacs"))) {
        let _ = formats::read(&input);
    }
}
