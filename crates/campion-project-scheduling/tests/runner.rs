//! Runs the adapters on native project files.

use std::path::{Path, PathBuf};

use campion_core::{Limits, Status};
use campion_project_scheduling::cpm::CpmError;
use campion_project_scheduling::runner::Cpm;
use campion_runner::{CostValue, RecordedSolution, RunError, run};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

#[test]
fn cpm_records_the_duration_and_earliest_starts() {
    let record = run(&Cpm, &fixture("textbook.project"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "project.cpm");
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(9),
            certificate: vec![0, 0, 3, 3, 7, 6],
        })
    );
}

#[test]
fn cpm_reports_a_missed_deadline_as_infeasible() {
    let record = run(&Cpm, &fixture("late-deadline.project"), Limits::default()).unwrap();

    assert_eq!(record.status, Status::Infeasible);
    assert_eq!(record.solution, None);
}

#[test]
fn cpm_reports_a_cyclic_network_as_an_error() {
    let error = run(&Cpm, &fixture("cyclic.project"), Limits::default()).unwrap_err();

    let RunError::Solve { source, .. } = error else {
        panic!("a cyclic network is a failed solve, not {error}")
    };
    assert!(matches!(
        source.downcast_ref::<CpmError>(),
        Some(CpmError::Cyclic { .. })
    ));
}
