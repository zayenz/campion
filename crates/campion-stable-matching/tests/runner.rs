//! The adapter through `campion-runner`, on files with known stable matchings.

use std::path::{Path, PathBuf};

use campion_core::{Limits, Status};
use campion_runner::{Adapter, CostValue, RecordedSolution, run};
use campion_stable_matching::optimal::Objective;
use campion_stable_matching::runner::{BruteForce, GaleShapley, Irving, Optimal};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

#[test]
fn brute_force_finds_the_stable_hospital_assignment() {
    let record = run(&BruteForce, &fixture("hospitals.stable"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "stable.brute_force");
    assert_eq!(record.status, Status::Feasible);
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(6),
            certificate: vec![1, 1, 2],
        })
    );
}

#[test]
fn brute_force_finds_a_stable_roommates_matching() {
    let record = run(&BruteForce, &fixture("roommates.stable"), Limits::default()).unwrap();

    assert_eq!(record.status, Status::Feasible);
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(4),
            certificate: vec![4, 3, 2, 1],
        })
    );
}

#[test]
fn brute_force_reports_roommates_without_a_stable_matching_as_infeasible() {
    let record = run(&BruteForce, &fixture("unstable-roommates.stable"), Limits::default()).unwrap();

    assert_eq!(record.status, Status::Infeasible);
    assert_eq!(record.solution, None);
}

#[test]
fn gale_shapley_finds_the_stable_hospital_assignment() {
    let record = run(&GaleShapley, &fixture("hospitals.stable"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "stable.gale_shapley");
    assert_eq!(record.status, Status::Feasible);
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(6),
            certificate: vec![1, 1, 2],
        })
    );
}

#[test]
fn gale_shapley_refuses_a_roommates_file() {
    let error = run(&GaleShapley, &fixture("roommates.stable"), Limits::default()).unwrap_err();

    assert!(error.to_string().contains("not a roommates file"), "{error}");
}

#[test]
fn irving_finds_a_stable_roommates_matching() {
    let record = run(&Irving, &fixture("roommates.stable"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "stable.roommates");
    assert_eq!(record.status, Status::Feasible);
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(4),
            certificate: vec![4, 3, 2, 1],
        })
    );
}

#[test]
fn irving_reports_roommates_without_a_stable_matching_as_infeasible() {
    let record = run(&Irving, &fixture("unstable-roommates.stable"), Limits::default()).unwrap();

    assert_eq!(record.status, Status::Infeasible);
    assert_eq!(record.solution, None);
}

#[test]
fn irving_refuses_a_two_sided_file() {
    let error = run(&Irving, &fixture("hospitals.stable"), Limits::default()).unwrap_err();

    assert!(
        error.to_string().contains("not a marriage or hospitals file"),
        "{error}"
    );
}

#[test]
fn optimal_finds_the_egalitarian_marriage_by_default() {
    let record = run(&Optimal::default(), &fixture("marriage.stable"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "stable.optimal");
    assert_eq!(record.solver.configuration["mode"], "egalitarian");
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(15),
            certificate: vec![1, 4, 3, 2],
        })
    );
}

#[test]
fn optimal_finds_the_lightest_marriage_in_weight_mode() {
    let adapter = Optimal {
        objective: Objective::Weight,
    };
    let record = run(&adapter, &fixture("marriage.stable"), Limits::default()).unwrap();

    assert_eq!(record.solver.configuration["mode"], "weight");
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(8),
            certificate: vec![1, 4, 2, 3],
        })
    );
}

#[test]
fn optimal_refuses_hospitals_roommates_and_missing_weights() {
    let hospitals = run(&Optimal::default(), &fixture("hospitals.stable"), Limits::default()).unwrap_err();
    let roommates = run(&Optimal::default(), &fixture("roommates.stable"), Limits::default()).unwrap_err();
    let weight = Optimal {
        objective: Objective::Weight,
    };
    let unweighted = weight
        .read("stable", b"marriage 1 1\nproposer 1 1 0\nreceiver 1 1 0\n")
        .unwrap();

    assert!(hospitals.to_string().contains("capacity 2"), "{hospitals}");
    assert!(roommates.to_string().contains("not a roommates file"), "{roommates}");
    let error = weight.solve(&unweighted, Limits::default()).unwrap_err();
    assert!(error.to_string().contains("needs an instance with weights"), "{error}");
}
