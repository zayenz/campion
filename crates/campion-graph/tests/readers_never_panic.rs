//! Every instance reader returns, with a value or an error, whatever file it
//! is given.

use campion_graph::formats::{self, asn, cnf, edge, edge_list, matrix_market, max, metis, min, pace_gr, pace_td, sp};
use campion_testkit::{property_config, reader_inputs};
use proptest::prelude::*;

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn dimacs_returns(input in reader_inputs(include_bytes!("fixtures/tiny-min.dimacs"))) {
        let _ = formats::read(&input);
        let _ = formats::dimacs_problem(&input);
    }

    #[test]
    fn graph_layouts_return(input in reader_inputs(include_bytes!("fixtures/tiny-snap.txt"))) {
        for suffix in ["txt", "graph", "mtx", "dat"] {
            let _ = formats::read_graph(suffix, &input);
        }
    }

    #[test]
    fn asn_returns(input in reader_inputs(include_bytes!("fixtures/tiny-asn.dimacs"))) {
        let _ = asn::read(&input);
    }

    #[test]
    fn cnf_returns(input in reader_inputs(include_bytes!("fixtures/tiny-cnf.dimacs"))) {
        let _ = cnf::read(&input);
    }

    #[test]
    fn edge_returns(input in reader_inputs(include_bytes!("fixtures/tiny-edge.dimacs"))) {
        let _ = edge::read(&input);
    }

    #[test]
    fn edge_list_returns(input in reader_inputs(include_bytes!("fixtures/tiny-konect.edges"))) {
        let _ = edge_list::read(&input);
    }

    #[test]
    fn matrix_market_returns(input in reader_inputs(include_bytes!("fixtures/tiny-symmetric.mtx"))) {
        let _ = matrix_market::read(&input);
        let _ = matrix_market::read_weighted(&input);
    }

    #[test]
    fn max_returns(input in reader_inputs(include_bytes!("fixtures/tiny-max.dimacs"))) {
        let _ = max::read(&input);
    }

    #[test]
    fn metis_returns(input in reader_inputs(include_bytes!("fixtures/tiny-weighted.metis"))) {
        let _ = metis::read(&input);
    }

    #[test]
    fn min_returns(input in reader_inputs(include_bytes!("fixtures/tiny-min.dimacs"))) {
        let _ = min::read(&input);
    }

    #[test]
    fn pace_gr_returns(input in reader_inputs(include_bytes!("fixtures/tiny.gr"))) {
        let _ = pace_gr::read(&input);
    }

    #[test]
    fn pace_td_returns(input in reader_inputs(include_bytes!("fixtures/tiny.td"))) {
        let _ = pace_td::read(&input);
    }

    #[test]
    fn sp_returns(input in reader_inputs(include_bytes!("fixtures/tiny-sp.dimacs"))) {
        let _ = sp::read(&input);
    }
}
