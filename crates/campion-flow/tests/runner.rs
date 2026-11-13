//! The adapter through `campion-runner`, on `p min` files with known outcomes.

use std::path::{Path, PathBuf};

use campion_core::{Limits, Status};
use campion_flow::runner::{BruteForce, NetworkSimplex, Ssp, Unbounded};
use campion_runner::{CostValue, RecordedSolution, RunError, run};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

#[test]
fn brute_force_finds_the_optimal_flow() {
    let record = run(&BruteForce, &fixture("tiny.dimacs"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "flow.brute_force");
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(8),
            certificate: vec![3, 3, 1],
        })
    );
}

#[test]
fn brute_force_reports_an_infeasible_network() {
    let record = run(&BruteForce, &fixture("infeasible.dimacs"), Limits::default()).unwrap();

    assert_eq!(record.status, Status::Infeasible);
    assert_eq!(record.solution, None);
}

#[test]
fn brute_force_reports_an_unbounded_network_as_an_error() {
    let error = run(&BruteForce, &fixture("unbounded.dimacs"), Limits::default()).unwrap_err();

    let RunError::Solve { source, .. } = error else {
        panic!("an unbounded network is a failed solve, not {error}")
    };
    assert!(source.downcast_ref::<Unbounded>().is_some());
    assert!(source.to_string().starts_with("unbounded"));
}

#[test]
fn ssp_finds_the_optimal_flow() {
    let record = run(&Ssp, &fixture("tiny.dimacs"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "flow.ssp");
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(8),
            certificate: vec![3, 3, 1],
        })
    );
}

#[test]
fn ssp_reports_an_infeasible_network() {
    let record = run(&Ssp, &fixture("infeasible.dimacs"), Limits::default()).unwrap();

    assert_eq!(record.status, Status::Infeasible);
    assert_eq!(record.solution, None);
}

#[test]
fn ssp_reports_an_unbounded_network_as_an_error() {
    let error = run(&Ssp, &fixture("unbounded.dimacs"), Limits::default()).unwrap_err();

    let RunError::Solve { source, .. } = error else {
        panic!("an unbounded network is a failed solve, not {error}")
    };
    assert!(source.downcast_ref::<Unbounded>().is_some());
}

#[test]
fn network_simplex_finds_the_optimal_flow() {
    let record = run(&NetworkSimplex, &fixture("tiny.dimacs"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "flow.network_simplex");
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(8),
            certificate: vec![3, 3, 1],
        })
    );
}

#[test]
fn network_simplex_reports_an_infeasible_network() {
    let record = run(&NetworkSimplex, &fixture("infeasible.dimacs"), Limits::default()).unwrap();

    assert_eq!(record.status, Status::Infeasible);
    assert_eq!(record.solution, None);
}

#[test]
fn network_simplex_reports_an_unbounded_network_as_an_error() {
    let error = run(&NetworkSimplex, &fixture("unbounded.dimacs"), Limits::default()).unwrap_err();

    let RunError::Solve { source, .. } = error else {
        panic!("an unbounded network is a failed solve, not {error}")
    };
    assert!(source.downcast_ref::<Unbounded>().is_some());
}
