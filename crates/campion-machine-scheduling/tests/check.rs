use campion_core::{CheckError, Solution, SolutionChecker};
use campion_machine_scheduling::{Instance, JobId, MachineId, Machines, Objective, Piece, Schedule, Step, Violation};

const FIRST: MachineId = MachineId::new(0);
const SECOND: MachineId = MachineId::new(1);

fn piece(machine: MachineId, job: usize, start: i64, end: i64) -> Piece {
    Piece {
        machine,
        job: JobId::new(job),
        start,
        end,
    }
}

/// Four jobs on two identical machines, minimising `objective`:
///
/// | Job | p | r | d | w |
/// |---|---|---|---|---|
/// | 0 | 3 | 0 | 4 | 2 |
/// | 1 | 2 | 1 | 2 | 2 |
/// | 2 | 4 | 0 | 5 | 3 |
/// | 3 | 1 | 0 | 9 | 1 |
///
/// Job 3 starts no earlier than job 0 completes.
fn identical(objective: Objective) -> Instance {
    let mut builder = Instance::builder(Machines::Identical { count: 2 }, objective);
    for (time, release_date, due_date, weight) in [(3, 0, 4, 2), (2, 1, 2, 2), (4, 0, 5, 3), (1, 0, 9, 1)] {
        let job = builder.add_job(time).unwrap();
        builder.set_release_date(job, release_date).unwrap();
        builder.set_due_date(job, due_date).unwrap();
        builder.set_weight(job, weight).unwrap();
    }
    builder.add_precedence(JobId::new(0), JobId::new(3)).unwrap();
    builder.build().unwrap()
}

/// Completes the jobs at 3, 6, 4 and 4, so only job 1 is late, by 4.
fn identical_schedule() -> Schedule {
    vec![
        piece(FIRST, 0, 0, 3),
        piece(FIRST, 3, 3, 4),
        piece(SECOND, 2, 0, 4),
        piece(SECOND, 1, 4, 6),
    ]
}

#[test]
fn a_feasible_schedule_has_each_objective() {
    let schedule = identical_schedule();
    let expected = [
        (Objective::Makespan, 6),
        (Objective::MaxLateness, 4),
        // 2·3 + 2·6 + 3·4 + 1·4
        (Objective::WeightedCompletion, 34),
        (Objective::LateJobs, 1),
        (Objective::WeightedLateJobs, 2),
        (Objective::WeightedTardiness, 8),
        // The weighted latenesses are −2, 8, −3 and −5.
        (Objective::MaxCost, 8),
    ];
    for (objective, cost) in expected {
        let instance = identical(objective);
        assert_eq!(instance.recompute_cost(&schedule), Ok(cost), "{objective:?}");
        assert_eq!(instance.check(&Solution::new(schedule.clone(), cost).unwrap()), Ok(()));
    }
}

#[test]
fn max_cost_reads_step_tables() {
    let mut builder = Instance::builder(Machines::Single, Objective::MaxCost);
    let early = builder.add_job(2).unwrap();
    let late = builder.add_job(3).unwrap();
    builder.set_step_cost(early, &[Step { time: 4, cost: 1 }]).unwrap();
    builder
        .set_step_cost(late, &[Step { time: 4, cost: 10 }, Step { time: 6, cost: 20 }])
        .unwrap();
    let instance = builder.build().unwrap();

    // The early job completes at 2, before its only breakpoint, and the late
    // job at 5, between its breakpoints.
    let schedule = vec![piece(FIRST, 0, 0, 2), piece(FIRST, 1, 2, 5)];
    assert_eq!(instance.recompute_cost(&schedule), Ok(10));
    let later = vec![piece(FIRST, 0, 0, 2), piece(FIRST, 1, 3, 6)];
    assert_eq!(instance.recompute_cost(&later), Ok(20));
}

#[test]
fn uniform_machines_take_the_rounded_up_duration() {
    // p = 5 takes 5 at speed 1 and ⌈5 / 2⌉ = 3 at speed 2.
    let mut builder = Instance::builder(Machines::Uniform { speeds: vec![1, 2] }, Objective::Makespan);
    builder.add_job(5).unwrap();
    builder.add_job(4).unwrap();
    let instance = builder.build().unwrap();

    let fast_long = vec![piece(SECOND, 0, 0, 3), piece(FIRST, 1, 0, 4)];
    assert_eq!(instance.recompute_cost(&fast_long), Ok(4));
    let slow_long = vec![piece(FIRST, 0, 0, 5), piece(SECOND, 1, 0, 2)];
    assert_eq!(instance.recompute_cost(&slow_long), Ok(5));
    let unrounded = vec![piece(SECOND, 0, 0, 2), piece(FIRST, 1, 0, 4)];
    assert_eq!(
        instance.recompute_cost(&unrounded),
        Err(Violation::WrongWork {
            job: JobId::new(0),
            required: 3,
            done: 2
        })
    );
}

#[test]
fn unrelated_machines_take_their_own_times() {
    let mut builder = Instance::builder(Machines::Unrelated { count: 2 }, Objective::WeightedCompletion);
    builder.add_unrelated_job(&[3, 1]).unwrap();
    builder.add_unrelated_job(&[2, 6]).unwrap();
    let instance = builder.build().unwrap();
    let schedule = vec![piece(SECOND, 0, 0, 1), piece(FIRST, 1, 0, 2)];
    assert_eq!(instance.recompute_cost(&schedule), Ok(3));
}

#[test]
fn preemptive_identical_machines_accept_split_jobs() {
    // McNaughton's wrap-around schedule of three jobs of length 2.
    let mut builder = Instance::builder(Machines::Identical { count: 2 }, Objective::WeightedCompletion);
    for _ in 0..3 {
        builder.add_job(2).unwrap();
    }
    builder.allow_preemption();
    let instance = builder.build().unwrap();
    let schedule = vec![
        piece(FIRST, 0, 0, 2),
        piece(FIRST, 1, 2, 3),
        piece(SECOND, 1, 0, 1),
        piece(SECOND, 2, 1, 3),
    ];
    assert_eq!(instance.recompute_cost(&schedule), Ok(8));
}

#[test]
fn a_preemptive_single_machine_resumes_after_a_release() {
    let mut builder = Instance::builder(Machines::Single, Objective::Makespan);
    builder.add_job(4).unwrap();
    let urgent = builder.add_job(1).unwrap();
    builder.set_release_date(urgent, 1).unwrap();
    builder.allow_preemption();
    let instance = builder.build().unwrap();
    let schedule = vec![piece(FIRST, 0, 0, 1), piece(FIRST, 1, 1, 2), piece(FIRST, 0, 2, 5)];
    assert_eq!(instance.recompute_cost(&schedule), Ok(5));
}

#[test]
fn an_instance_without_jobs_costs_nothing() {
    for objective in [Objective::Makespan, Objective::MaxLateness, Objective::MaxCost] {
        let instance = Instance::builder(Machines::Single, objective).build().unwrap();
        assert_eq!(instance.recompute_cost(&vec![]), Ok(0));
    }
}

#[test]
fn malformed_pieces_are_rejected() {
    let instance = identical(Objective::Makespan);
    let mut schedule = identical_schedule();
    schedule[1] = piece(FIRST, 4, 3, 4);
    assert_eq!(
        instance.recompute_cost(&schedule),
        Err(Violation::UnknownJob { piece: 1 })
    );
    schedule[1] = piece(MachineId::new(2), 3, 3, 4);
    assert_eq!(
        instance.recompute_cost(&schedule),
        Err(Violation::UnknownMachine { piece: 1 })
    );
    schedule[1] = piece(FIRST, 3, -1, 0);
    assert_eq!(
        instance.recompute_cost(&schedule),
        Err(Violation::NegativeStart { piece: 1, start: -1 })
    );
    schedule[1] = piece(FIRST, 3, 4, 3);
    assert_eq!(
        instance.recompute_cost(&schedule),
        Err(Violation::ReversedPiece {
            piece: 1,
            start: 4,
            end: 3
        })
    );
}

#[test]
fn an_unscheduled_job_is_rejected() {
    let instance = identical(Objective::Makespan);
    let mut schedule = identical_schedule();
    schedule.remove(1);
    assert_eq!(
        instance.recompute_cost(&schedule),
        Err(Violation::UnscheduledJob { job: JobId::new(3) })
    );
}

#[test]
fn overlapping_pieces_on_a_machine_are_rejected() {
    let instance = identical(Objective::Makespan);
    let mut schedule = identical_schedule();
    schedule[1] = piece(FIRST, 3, 2, 3);
    assert_eq!(
        instance.recompute_cost(&schedule),
        Err(Violation::MachineOverlap {
            machine: FIRST,
            first: JobId::new(0),
            second: JobId::new(3),
            time: 2
        })
    );
}

#[test]
fn a_job_on_two_machines_at_once_is_rejected() {
    let mut builder = Instance::builder(Machines::Identical { count: 2 }, Objective::Makespan);
    for _ in 0..3 {
        builder.add_job(2).unwrap();
    }
    builder.allow_preemption();
    let instance = builder.build().unwrap();
    let schedule = vec![
        piece(FIRST, 0, 0, 2),
        piece(FIRST, 1, 2, 3),
        piece(SECOND, 2, 0, 2),
        piece(SECOND, 1, 2, 3),
    ];
    assert_eq!(
        instance.recompute_cost(&schedule),
        Err(Violation::JobOverlap {
            job: JobId::new(1),
            time: 2
        })
    );
}

#[test]
fn a_start_before_the_release_date_is_rejected() {
    let instance = identical(Objective::Makespan);
    let schedule = vec![
        piece(FIRST, 0, 0, 3),
        piece(FIRST, 3, 3, 4),
        piece(SECOND, 1, 0, 2),
        piece(SECOND, 2, 2, 6),
    ];
    assert_eq!(
        instance.recompute_cost(&schedule),
        Err(Violation::StartBeforeRelease {
            job: JobId::new(1),
            start: 0,
            release_date: 1
        })
    );
}

#[test]
fn a_broken_precedence_is_rejected() {
    let instance = identical(Objective::Makespan);
    let schedule = vec![
        piece(FIRST, 0, 0, 3),
        piece(SECOND, 3, 0, 1),
        piece(SECOND, 2, 1, 5),
        piece(SECOND, 1, 5, 7),
    ];
    assert_eq!(
        instance.recompute_cost(&schedule),
        Err(Violation::BrokenPrecedence {
            before: JobId::new(0),
            after: JobId::new(3)
        })
    );
}

#[test]
fn missing_work_is_rejected() {
    let instance = identical(Objective::Makespan);
    let mut schedule = identical_schedule();
    schedule[2] = piece(SECOND, 2, 0, 3);
    assert_eq!(
        instance.recompute_cost(&schedule),
        Err(Violation::WrongWork {
            job: JobId::new(2),
            required: 4,
            done: 3
        })
    );

    let mut builder = Instance::builder(Machines::Single, Objective::Makespan);
    builder.add_job(3).unwrap();
    builder.allow_preemption();
    let preemptive = builder.build().unwrap();
    let split = vec![piece(FIRST, 0, 0, 1), piece(FIRST, 0, 2, 3)];
    assert_eq!(
        preemptive.recompute_cost(&split),
        Err(Violation::WrongWork {
            job: JobId::new(0),
            required: 3,
            done: 2
        })
    );
}

#[test]
fn preemption_where_it_is_off_is_rejected() {
    let instance = identical(Objective::Makespan);
    let mut schedule = identical_schedule();
    schedule[2] = piece(SECOND, 2, 0, 2);
    schedule.push(piece(SECOND, 2, 2, 4));
    assert_eq!(
        instance.recompute_cost(&schedule),
        Err(Violation::PreemptionNotAllowed { job: JobId::new(2) })
    );
}

#[test]
fn an_empty_piece_of_a_split_job_is_rejected() {
    let mut builder = Instance::builder(Machines::Single, Objective::Makespan);
    builder.add_job(2).unwrap();
    builder.allow_preemption();
    let instance = builder.build().unwrap();
    let schedule = vec![piece(FIRST, 0, 0, 2), piece(FIRST, 0, 5, 5)];
    assert_eq!(
        instance.recompute_cost(&schedule),
        Err(Violation::EmptyPiece { job: JobId::new(0) })
    );
}

#[test]
fn an_objective_beyond_the_range_is_rejected() {
    // The builder only guarantees the range up to the horizon of 1.
    let mut builder = Instance::builder(Machines::Single, Objective::WeightedCompletion);
    let job = builder.add_job(1).unwrap();
    builder.set_weight(job, 2).unwrap();
    let instance = builder.build().unwrap();
    let late = vec![piece(FIRST, 0, i64::MAX - 1, i64::MAX)];
    assert_eq!(instance.recompute_cost(&late), Err(Violation::CostOutOfRange));
}

#[test]
fn a_wrong_objective_is_rejected() {
    let instance = identical(Objective::WeightedCompletion);
    let claimed = Solution::new(identical_schedule(), 33).unwrap();
    assert_eq!(
        instance.check(&claimed),
        Err(CheckError::WrongCost {
            claimed: 33,
            recomputed: 34
        })
    );
}
