//! Runs the brute-force, NEH, shifting-bottleneck and tabu-search
//! adapters on shop files.

use std::path::{Path, PathBuf};

use campion_core::{Limits, Status, StopReason};
use campion_runner::{CostValue, RunError, run};
use campion_shop_scheduling::formats::{ReadError, ReadErrorKind};
use campion_shop_scheduling::runner::{BruteForce, Neh, ShiftingBottleneck, TabuSearch};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

#[test]
fn records_the_optimum_of_a_native_file() {
    let record = run(&BruteForce, &fixture("three-routes.shop"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "shop.brute_force");
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(record.solution.unwrap().cost, CostValue::Integer(8));
}

#[test]
fn a_node_limit_stops_short_of_optimal() {
    let limits = Limits {
        nodes: Some(5),
        ..Limits::default()
    };
    let record = run(&BruteForce, &fixture("three-routes.shop"), limits).unwrap();

    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.statistics.nodes, 5);
}

#[test]
fn refuses_a_file_with_two_instances() {
    let error = run(&BruteForce, &fixture("two-flow-shops.taillard"), Limits::default()).unwrap_err();

    let RunError::Read { source, .. } = error else {
        panic!("a file with two instances is a failed read, not {error}")
    };
    assert_eq!(
        source.downcast_ref::<ReadError>(),
        Some(&ReadError {
            line: None,
            kind: ReadErrorKind::SeveralInstances { count: 2 },
        })
    );
}

#[test]
fn neh_proves_optimal_a_makespan_that_meets_the_lower_bound() {
    let record = run(&Neh, &fixture("bottleneck.shop"), Limits::default()).unwrap();

    assert_eq!(record.status, Status::Optimal);
    assert_eq!(record.solution.unwrap().cost, CostValue::Integer(7));
}

#[test]
fn shifting_bottleneck_records_why_a_node_limit_stopped_it() {
    let limits = Limits {
        nodes: Some(0),
        ..Limits::default()
    };
    let record = run(&ShiftingBottleneck, &fixture("reoptimised.shop"), limits).unwrap();

    assert_eq!(record.solver.id, "shop.shifting_bottleneck");
    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.solution.unwrap().cost, CostValue::Integer(16));
    assert_eq!(record.statistics.nodes, 0);
    assert_eq!(record.stop, Some(StopReason::NodeLimit));
}

/// Giffler-Thompson's 8 is optimal, but the lower bound is 7, so the search
/// runs until the node limit stops it.
#[test]
fn tabu_search_records_its_iterations_and_why_it_stopped() {
    let limits = Limits {
        nodes: Some(5),
        ..Limits::default()
    };
    let record = run(&TabuSearch::default(), &fixture("three-routes.shop"), limits).unwrap();

    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.solution.unwrap().cost, CostValue::Integer(8));
    assert_eq!(record.bound, Some(CostValue::Integer(7)));
    assert_eq!(record.statistics.nodes, 5);
    assert_eq!(record.stop, Some(StopReason::NodeLimit));
}
