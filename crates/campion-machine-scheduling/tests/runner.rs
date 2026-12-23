//! Runs the brute-force, Smith, EDD, McNaughton, JPS, Carlier, subset dynamic
//! program, list scheduling, SPT and assignment adapters on native machine-scheduling files, and the activity
//! selection, weighted interval and interval partitioning adapters on native
//! fixed-interval files.

use std::path::{Path, PathBuf};
use std::time::Duration;

use campion_core::{Direction, Limits, Status};
use campion_machine_scheduling::activity_selection::NonUnitWeight;
use campion_machine_scheduling::brute_force::BruteForceError;
use campion_machine_scheduling::intervals::{IntervalId, WeightedPoint};
use campion_machine_scheduling::runner::{
    ActivitySelection, Assignment, BruteForce, Carlier, Edd, IntervalPartitioning, Jps, List, McNaughton, Placement,
    Smith, Spt, Stretch, SubsetDp, WeightedIntervals,
};
use campion_machine_scheduling::subset_dp::SubsetDpError;
use campion_machine_scheduling::{ClassError, Objective};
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

#[test]
fn smith_records_the_optimum_and_the_placements() {
    let record = run(&Smith, &fixture("weighted-completion.machine"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "machine.smith");
    assert_eq!(record.status, Status::Optimal);
    let certificate = [1, 5, 0, 7].map(|start| Placement { machine: 0, start }).to_vec();
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(59),
            certificate,
        })
    );
}

#[test]
fn a_rule_refuses_a_node_limit_and_runs_under_a_time_limit() {
    let path = fixture("weighted-completion.machine");
    let nodes = Limits {
        nodes: Some(10),
        ..Limits::default()
    };
    let error = run(&Smith, &path, nodes).unwrap_err();
    assert_eq!(error.kind(), "unsupported_option");
    assert!(
        error.to_string().contains("machine.smith runs to completion"),
        "{error}"
    );

    // A rule runs to completion, so even an expired time limit gives its optimum.
    let expired = Limits {
        time: Some(Duration::ZERO),
        ..Limits::default()
    };
    let record = run(&Smith, &path, expired).unwrap();
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(record.statistics.nodes, 0);
}

#[test]
fn edd_records_the_optimum_and_the_placements() {
    let record = run(&Edd, &fixture("lateness.machine"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "machine.edd");
    assert_eq!(record.status, Status::Optimal);
    let certificate = [2, 0, 5].map(|start| Placement { machine: 0, start }).to_vec();
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(1),
            certificate,
        })
    );
}

#[test]
fn reports_an_instance_outside_the_class_as_an_error() {
    let error = run(&Smith, &fixture("lateness.machine"), Limits::default()).unwrap_err();

    let RunError::Solve { source, .. } = error else {
        panic!("an instance outside the class is a failed solve, not {error}")
    };
    assert_eq!(
        source.downcast_ref::<ClassError>(),
        Some(&ClassError::Objective {
            required: Objective::WeightedCompletion,
            found: Objective::MaxLateness,
        })
    );
}

#[test]
fn mcnaughton_records_the_optimum_and_one_stretch_per_piece() {
    let record = run(&McNaughton, &fixture("identical-preemptive.machine"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "machine.mcnaughton");
    assert_eq!(record.status, Status::Optimal);
    let stretch = |job, machine, start, end| Stretch {
        job,
        machine,
        start,
        end,
    };
    let certificate = vec![
        stretch(0, 0, 0, 3),
        stretch(1, 1, 0, 1),
        stretch(1, 0, 3, 4),
        stretch(2, 1, 1, 4),
    ];
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(4),
            certificate,
        })
    );
}

#[test]
fn jps_records_the_optimum_the_pieces_in_time_order_and_the_witness() {
    let record = run(&Jps, &fixture("preemptive-lateness.machine"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "machine.jps");
    assert_eq!(record.status, Status::Optimal);
    let stretch = |job, start, end| Stretch {
        job,
        machine: 0,
        start,
        end,
    };
    let certificate = vec![
        stretch(0, 0, 1),
        stretch(1, 1, 3),
        stretch(0, 3, 6),
        stretch(2, 6, 8),
        stretch(0, 8, 9),
    ];
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(1),
            certificate,
        })
    );
    assert_eq!(record.witness, Some(vec![2]));
}

#[test]
fn carlier_records_the_optimum_the_placements_and_its_nodes() {
    let record = run(&Carlier, &fixture("release-lateness.machine"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "machine.carlier");
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(record.statistics.nodes, 3);
    let certificate = [5, 1, 3].map(|start| Placement { machine: 0, start }).to_vec();
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(2),
            certificate,
        })
    );
}

#[test]
fn carlier_stopped_by_a_node_limit_records_schrage_s_schedule_with_a_bound() {
    // The root is always evaluated, so a zero budget stops where a budget of one does.
    for nodes in [0, 1] {
        let limits = Limits {
            nodes: Some(nodes),
            ..Limits::default()
        };
        let record = run(&Carlier, &fixture("release-lateness.machine"), limits).unwrap();

        assert_eq!(record.status, Status::Feasible, "{nodes}");
        assert_eq!(record.statistics.nodes, 1, "{nodes}");
        assert_eq!(record.solution.unwrap().cost, CostValue::Integer(11), "{nodes}");
        assert_eq!(record.bound, Some(CostValue::Integer(2)), "{nodes}");
    }
}

#[test]
fn subset_dp_records_the_optimum_the_placements_and_its_nodes() {
    let record = run(&SubsetDp, &fixture("tardiness.machine"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "machine.subset_dp");
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(record.statistics.nodes, 7);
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
fn subset_dp_reports_a_refused_table_apart_from_a_solve_that_limits_stopped() {
    let error = run(
        &SubsetDp,
        &fixture("twenty-four-jobs-tardiness.machine"),
        Limits::default(),
    )
    .unwrap_err();
    let RunError::Solve { source, .. } = error else {
        panic!("a refused table is a failed solve, not {error}")
    };
    assert_eq!(
        source.downcast_ref::<SubsetDpError>(),
        Some(&SubsetDpError::TableTooLarge { jobs: 24 })
    );

    let nodes = Limits {
        nodes: Some(2),
        ..Limits::default()
    };
    let time = Limits {
        time: Some(Duration::ZERO),
        ..Limits::default()
    };
    for limits in [nodes, time] {
        let record = run(&SubsetDp, &fixture("tardiness.machine"), limits).unwrap();
        assert_eq!(record.status, Status::Unknown);
        assert_eq!(record.solution, None);
    }
}

#[test]
fn list_scheduling_records_a_feasible_schedule_with_its_lower_bound() {
    let record = run(&List, &fixture("identical-makespan.machine"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "machine.list");
    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.bound, Some(CostValue::Integer(6)));
    let placement = |machine, start| Placement { machine, start };
    let certificate = vec![
        placement(0, 0),
        placement(1, 0),
        placement(0, 2),
        placement(1, 2),
        placement(0, 5),
    ];
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(7),
            certificate,
        })
    );
}

#[test]
fn spt_records_the_optimum_and_the_placements() {
    let record = run(&Spt, &fixture("identical-completion.machine"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "machine.spt");
    assert_eq!(record.status, Status::Optimal);
    let certificate = vec![
        Placement { machine: 0, start: 1 },
        Placement { machine: 0, start: 0 },
        Placement { machine: 1, start: 0 },
    ];
    assert_eq!(record.solution.unwrap().certificate, certificate);
}

#[test]
fn assignment_records_the_optimum_and_the_potentials_as_the_witness() {
    let record = run(&Assignment, &fixture("unrelated-completion.machine"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "machine.assignment");
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(record.bound, Some(CostValue::Integer(6)));
    let witness = record.witness.unwrap();
    // The potentials sum to the optimum, which the free slots do not change.
    let total: i64 = witness.jobs.iter().chain(&witness.slots).sum();
    assert_eq!(total, 6);
    assert_eq!(witness.slots.len(), 6);
}

#[test]
fn activity_selection_records_the_selection_and_the_points_as_the_witness() {
    let record = run(&ActivitySelection, &fixture("activities.intervals"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "machine.activity_selection");
    assert_eq!(record.direction, Direction::Maximise);
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(3),
            certificate: vec![0, 3, 7],
        })
    );
    assert_eq!(record.witness, Some(vec![3, 6, 10]));
}

#[test]
fn activity_selection_reports_a_weighted_instance_as_an_error() {
    let error = run(&ActivitySelection, &fixture("weighted.intervals"), Limits::default()).unwrap_err();

    let RunError::Solve { source, .. } = error else {
        panic!("a weighted instance is a failed solve, not {error}")
    };
    let expected = NonUnitWeight {
        interval: IntervalId::new(0),
        weight: 2,
    };
    assert_eq!(source.downcast_ref::<NonUnitWeight>(), Some(&expected));
}

#[test]
fn interval_partitioning_records_the_machines_and_the_point_as_the_witness() {
    let record = run(
        &IntervalPartitioning,
        &fixture("activities.intervals"),
        Limits::default(),
    )
    .unwrap();

    assert_eq!(record.solver.id, "machine.interval_partitioning");
    assert_eq!(record.direction, Direction::Minimise);
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(4),
            certificate: vec![1, 2, 0, 1, 3, 2, 0, 1],
        })
    );
    assert_eq!(record.witness, Some(Some(3)));
}

#[test]
fn weighted_intervals_records_the_heaviest_selection_and_the_points_as_the_witness() {
    let record = run(&WeightedIntervals, &fixture("weighted.intervals"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "machine.weighted_intervals");
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(14),
            certificate: vec![1, 3, 7],
        })
    );
    let points = [(3, 2), (4, 2), (6, 7), (10, 3)].map(|(time, weight)| WeightedPoint { time, weight });
    assert_eq!(record.witness, Some(points.to_vec()));
}
