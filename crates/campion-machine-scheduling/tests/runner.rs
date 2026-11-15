//! Runs the brute-force adapter on native machine-scheduling files.

use std::path::{Path, PathBuf};

use campion_core::{Limits, Status};
use campion_machine_scheduling::brute_force::BruteForceError;
use campion_machine_scheduling::runner::{BruteForce, Placement};
use campion_runner::{CostValue, RecordedSolution, RunError, run};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

#[test]
fn records_the_optimum_and_the_placements() {
    let record = run(&BruteForce, &fixture("tardiness.machine"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "machine.brute_force");
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(record.statistics.nodes, 6);
    // The order 2, 1, 0 runs job 2 over [0, 1), job 1 over [1, 4) and job 0
    // over [4, 6).
    let certificate = [4, 1, 0].map(|start| Placement { machine: 0, start }).to_vec();
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(4),
            certificate,
        })
    );
}

#[test]
fn a_node_limit_stops_short_of_optimal() {
    let limits = Limits {
        nodes: Some(5),
        ..Limits::default()
    };
    let record = run(&BruteForce, &fixture("tardiness.machine"), limits).unwrap();

    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.solution.unwrap().cost, CostValue::Integer(5));
}

#[test]
fn reports_a_preemptive_instance_as_an_error() {
    let error = run(&BruteForce, &fixture("preemptive.machine"), Limits::default()).unwrap_err();

    let RunError::Solve { source, .. } = error else {
        panic!("a preemptive instance is a failed solve, not {error}")
    };
    assert_eq!(
        source.downcast_ref::<BruteForceError>(),
        Some(&BruteForceError::PreemptionAllowed)
    );
}
