//! Runs the adapters on native project and RCPSP/max files.

use std::path::{Path, PathBuf};
use std::time::Duration;

use campion_core::{Limits, Outcome, Status};
use campion_project_scheduling::cpm::CpmError;
use campion_project_scheduling::formats::project;
use campion_project_scheduling::runner::{
    BruteForce, Cpm, ForwardBackward, Multipass, ParallelSgs, Sampling, SerialSgs, Stn, StnCertificate,
};
use campion_project_scheduling::sampling;
use campion_project_scheduling::serial_sgs::{Rule, SgsError};
use campion_runner::{Adapter, CostValue, RecordedSolution, RunError, run};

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

#[test]
fn stn_records_the_start_sum_and_earliest_starts() {
    let record = run(&Stn::default(), &fixture("cyclic.project"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "project.stn");
    assert_eq!(record.solver.configuration["minimal_network"], "false");
    assert_eq!(record.status, Status::Feasible);
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(2),
            certificate: StnCertificate {
                earliest_starts: vec![0, 2],
                minimal_network: None,
            },
        })
    );
}

#[test]
fn stn_records_the_minimal_network_on_request() {
    let stn = Stn { minimal_network: true };
    let record = run(&stn, &fixture("cyclic.project"), Limits::default()).unwrap();

    assert_eq!(record.solver.configuration["minimal_network"], "true");
    let certificate = record.solution.unwrap().certificate;
    assert_eq!(
        certificate.minimal_network,
        Some(vec![vec![Some(0), Some(2)], vec![Some(-4), Some(0)]])
    );
}

#[test]
fn stn_reads_rcpsp_max_files() {
    let record = run(&Stn::default(), &fixture("small.sch"), Limits::default()).unwrap();

    assert_eq!(record.status, Status::Feasible);
    let solution = record.solution.unwrap();
    assert_eq!(solution.cost, CostValue::Integer(19));
    assert_eq!(solution.certificate.earliest_starts, [0, 0, 4, 6, 9]);
}

#[test]
fn stn_reports_a_positive_cycle_as_infeasible() {
    let record = run(&Stn::default(), &fixture("inconsistent.project"), Limits::default()).unwrap();

    assert_eq!(record.status, Status::Infeasible);
    assert_eq!(record.solution, None);
}

#[test]
fn serial_sgs_records_a_feasible_schedule_under_its_rule() {
    let record = run(
        &SerialSgs { rule: Rule::Grpw },
        &fixture("rcpsp.project"),
        Limits::default(),
    )
    .unwrap();

    assert_eq!(record.solver.id, "project.serial_sgs");
    assert_eq!(record.solver.configuration["rule"], "grpw");
    assert_eq!(record.status, Status::Feasible);
    let solution = record.solution.unwrap();
    assert_eq!(solution.cost, CostValue::Integer(8));
    assert_eq!(solution.certificate.len(), 4);
}

#[test]
fn serial_sgs_refuses_a_node_limit_and_runs_under_a_time_limit() {
    let adapter = SerialSgs { rule: Rule::Grpw };
    let nodes = Limits {
        nodes: Some(10),
        ..Limits::default()
    };
    let error = run(&adapter, &fixture("rcpsp.project"), nodes).unwrap_err();
    assert_eq!(error.kind(), "unsupported_option");
    assert!(
        error.to_string().contains("project.serial_sgs runs to completion"),
        "{error}"
    );

    let time = Limits {
        time: Some(Duration::from_secs(60)),
        ..Limits::default()
    };
    let record = run(&adapter, &fixture("rcpsp.project"), time).unwrap();
    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.statistics.nodes, 0);
}

/// Returns the outcomes of the serial scheme, the parallel scheme, multipass,
/// forward-backward and sampling on the native project `input`.
fn heuristic_outcomes(input: &str) -> [Outcome<i64, Vec<i64>>; 5] {
    let project = project::read(input.as_bytes()).unwrap();
    let limits = Limits::default();
    [
        SerialSgs::default().solve(&project, limits).unwrap().outcome,
        ParallelSgs::default().solve(&project, limits).unwrap().outcome,
        Multipass.solve(&project, limits).unwrap().outcome,
        ForwardBackward.solve(&project, limits).unwrap().outcome,
        Sampling::default().solve(&project, limits).unwrap().outcome,
    ]
}

/// Two independent activities of duration 3 that each need the whole machine,
/// so the critical path lasts 3 and the machine's energy needs 6.
fn competing_pair(deadline: i64) -> String {
    format!("project 2 1 0\ndeadline {deadline}\nresource 0 1\nactivity 0 3 1\nactivity 1 3 1\n")
}

#[test]
fn every_heuristic_reports_a_deadline_below_the_resource_bound_as_infeasible() {
    for outcome in heuristic_outcomes(&competing_pair(4)) {
        assert_eq!(outcome, Outcome::Infeasible);
    }
}

#[test]
fn every_heuristic_reports_a_makespan_at_the_resource_bound_as_optimal() {
    for outcome in heuristic_outcomes(&competing_pair(6)) {
        assert_eq!(outcome.status(), Status::Optimal);
        assert_eq!(outcome.solution().unwrap().cost(), 6);
    }
}

#[test]
fn every_heuristic_reports_a_missed_deadline_above_the_bound_as_unknown() {
    // Every heuristic schedules the fixture in 8, above the deadline of 7 and
    // the bound of 6.
    let input = std::fs::read_to_string(fixture("rcpsp.project"))
        .unwrap()
        .replace("deadline none", "deadline 7");
    for outcome in heuristic_outcomes(&input) {
        assert_eq!(outcome, Outcome::Unknown { bound: Some(6.into()) });
    }
}

#[test]
fn serial_sgs_reports_a_maximum_lag_as_an_error() {
    let error = run(
        &SerialSgs::default(),
        &fixture("maximum-lag.project"),
        Limits::default(),
    )
    .unwrap_err();

    let RunError::Solve { source, .. } = error else {
        panic!("a maximum lag is a failed solve, not {error}")
    };
    assert!(matches!(
        source.downcast_ref::<SgsError>(),
        Some(SgsError::LagBelowDuration { .. })
    ));
}

#[test]
fn serial_sgs_reports_a_deadline_below_the_duration_as_infeasible() {
    let record = run(
        &SerialSgs::default(),
        &fixture("late-deadline.project"),
        Limits::default(),
    )
    .unwrap();

    assert_eq!(record.status, Status::Infeasible);
}

#[test]
fn brute_force_records_the_least_makespan_as_optimal() {
    let record = run(&BruteForce, &fixture("rcpsp.project"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "project.brute_force");
    assert_eq!(record.status, Status::Optimal);
    let solution = record.solution.unwrap();
    assert_eq!(solution.cost, CostValue::Integer(8));
    assert_eq!(solution.certificate.len(), 4);
}

#[test]
fn brute_force_stopped_by_a_limit_reports_a_feasible_schedule() {
    let limits = Limits {
        nodes: Some(1),
        ..Limits::default()
    };
    let record = run(&BruteForce, &fixture("rcpsp.project"), limits).unwrap();

    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.statistics.nodes, 1);
}

#[test]
fn brute_force_with_a_zero_budget_decodes_nothing_and_reports_unknown() {
    let limits = Limits {
        nodes: Some(0),
        ..Limits::default()
    };
    let record = run(&BruteForce, &fixture("rcpsp.project"), limits).unwrap();

    assert_eq!(record.status, Status::Unknown);
    assert_eq!(record.statistics.nodes, 0);
}

#[test]
fn parallel_sgs_records_a_feasible_schedule_under_its_rule() {
    let record = run(
        &ParallelSgs { rule: Rule::Lst },
        &fixture("rcpsp.project"),
        Limits::default(),
    )
    .unwrap();

    assert_eq!(record.solver.id, "project.parallel_sgs");
    assert_eq!(record.solver.configuration["rule"], "lst");
    assert_eq!(record.status, Status::Feasible);
    let solution = record.solution.unwrap();
    assert_eq!(solution.cost, CostValue::Integer(8));
    assert_eq!(solution.certificate.len(), 4);
}

#[test]
fn multipass_records_its_best_schedule() {
    let record = run(&Multipass, &fixture("rcpsp.project"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "project.multipass");
    assert!(record.solver.configuration.is_empty());
    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.solution.unwrap().cost, CostValue::Integer(8));
}

#[test]
fn multipass_reads_psplib_files() {
    let record = run(&Multipass, &fixture("small.sm"), Limits::default()).unwrap();

    assert_eq!(record.instance.format, "sm");
    let solution = record.solution.unwrap();
    assert_eq!(solution.cost, CostValue::Integer(9));
    assert_eq!(solution.certificate, [0, 2, 0, 6, 2, 9]);
}

#[test]
fn multipass_reports_a_deadline_below_the_duration_as_infeasible() {
    let record = run(&Multipass, &fixture("late-deadline.project"), Limits::default()).unwrap();

    assert_eq!(record.status, Status::Infeasible);
}

#[test]
fn forward_backward_records_its_improved_schedule() {
    let record = run(&ForwardBackward, &fixture("rcpsp.project"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "project.forward_backward");
    assert!(record.solver.configuration.is_empty());
    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.solution.unwrap().cost, CostValue::Integer(8));
}

#[test]
fn forward_backward_reads_psplib_files() {
    let record = run(&ForwardBackward, &fixture("small.sm"), Limits::default()).unwrap();

    assert_eq!(record.instance.format, "sm");
    assert_eq!(record.solution.unwrap().cost, CostValue::Integer(9));
}

#[test]
fn forward_backward_reports_a_deadline_below_the_duration_as_infeasible() {
    let record = run(&ForwardBackward, &fixture("late-deadline.project"), Limits::default()).unwrap();

    assert_eq!(record.status, Status::Infeasible);
}

#[test]
fn sampling_records_its_rule_budget_and_seed() {
    let adapter = Sampling {
        options: sampling::Options {
            rule: Rule::Mts,
            max_schedules: 20,
            seed: 3,
        },
    };
    let record = run(&adapter, &fixture("rcpsp.project"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "project.sampling");
    assert_eq!(record.solver.configuration["rule"], "mts");
    assert_eq!(record.solver.configuration["max_schedules"], "20");
    assert_eq!(record.solver.seed, Some(3));
    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.solution.unwrap().cost, CostValue::Integer(8));
}

#[test]
fn sampling_accepts_a_node_limit_on_its_decodes() {
    let record = run(&Sampling::default(), &fixture("rcpsp.project"), node_limit(5)).unwrap();

    assert_eq!(record.status, Status::Feasible);
    assert!(record.statistics.nodes <= 5);
}

#[test]
fn sampling_decodes_nothing_when_the_bound_proves_infeasibility() {
    let project = project::read(competing_pair(4).as_bytes()).unwrap();

    let report = Sampling::default().solve(&project, Limits::default()).unwrap();

    assert_eq!(report.outcome, Outcome::Infeasible);
    assert_eq!(report.statistics.nodes, 0);
}

fn node_limit(nodes: u64) -> Limits {
    Limits {
        nodes: Some(nodes),
        ..Limits::default()
    }
}

#[test]
fn every_heuristic_reports_the_larger_of_lb0_and_lb1() {
    // The critical path lasts 4 and the resource's energy needs 6.
    let path = fixture("rcpsp.project");
    let bounds = [
        run(&SerialSgs::default(), &path, Limits::default()).unwrap().bound,
        run(&ParallelSgs::default(), &path, Limits::default()).unwrap().bound,
        run(&Multipass, &path, Limits::default()).unwrap().bound,
        run(&ForwardBackward, &path, Limits::default()).unwrap().bound,
    ];

    assert_eq!(bounds, [const { Some(CostValue::Integer(6)) }; 4]);
}
