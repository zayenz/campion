use campion_machine_scheduling::{
    BuildError, CostFunction, Instance, JobId, MachineId, Machines, Objective, Precedence, Step,
};

const OBJECTIVES: [Objective; 7] = [
    Objective::Makespan,
    Objective::MaxLateness,
    Objective::WeightedCompletion,
    Objective::LateJobs,
    Objective::WeightedLateJobs,
    Objective::WeightedTardiness,
    Objective::MaxCost,
];

#[test]
fn a_single_machine_instance_reads_back() {
    let mut builder = Instance::builder(Machines::Single, Objective::WeightedTardiness);
    let first = builder.add_job(3).unwrap();
    let second = builder.add_job(0).unwrap();
    builder.set_release_date(second, 4).unwrap();
    builder.set_due_date(first, 5).unwrap();
    builder.set_due_date(second, 6).unwrap();
    builder.set_weight(second, 7).unwrap();
    builder.add_precedence(first, second).unwrap();
    builder.allow_preemption();
    let instance = builder.build().unwrap();

    assert_eq!(instance.job_count(), 2);
    assert_eq!(instance.machines(), &Machines::Single);
    assert_eq!(instance.machine_count(), 1);
    assert_eq!(instance.objective(), Objective::WeightedTardiness);
    assert_eq!(instance.processing_time(first), Some(3));
    assert_eq!(instance.duration(first, MachineId::new(0)), 3);
    assert_eq!([first, second].map(|job| instance.release_date(job)), [0, 4]);
    assert_eq!([first, second].map(|job| instance.due_date(job)), [Some(5), Some(6)]);
    assert_eq!([first, second].map(|job| instance.weight(job)), [1, 7]);
    assert_eq!(
        instance.precedences(),
        [Precedence {
            before: first,
            after: second
        }]
    );
    assert!(instance.has_release_dates());
    assert!(instance.has_precedences());
    assert!(instance.allows_preemption());
}

#[test]
fn a_plain_instance_answers_its_preconditions() {
    let mut builder = Instance::builder(Machines::Identical { count: 3 }, Objective::Makespan);
    let job = builder.add_job(4).unwrap();
    let instance = builder.build().unwrap();

    assert_eq!(instance.machine_count(), 3);
    assert_eq!(instance.duration(job, MachineId::new(2)), 4);
    assert_eq!(instance.due_date(job), None);
    assert_eq!(instance.cost_function(job), None);
    assert!(!instance.has_release_dates());
    assert!(!instance.has_precedences());
    assert!(!instance.allows_preemption());
}

#[test]
fn uniform_machines_round_durations_up() {
    let mut builder = Instance::builder(Machines::Uniform { speeds: vec![1, 2, 5] }, Objective::Makespan);
    let job = builder.add_job(5).unwrap();
    let instance = builder.build().unwrap();

    assert_eq!(instance.machine_count(), 3);
    assert_eq!(instance.processing_time(job), Some(5));
    assert_eq!(
        [0, 1, 2].map(|machine| instance.duration(job, MachineId::new(machine))),
        [5, 3, 1]
    );
}

#[test]
fn unrelated_machines_have_a_time_per_job_and_machine() {
    let mut builder = Instance::builder(Machines::Unrelated { count: 2 }, Objective::Makespan);
    let first = builder.add_unrelated_job(&[3, 7]).unwrap();
    let second = builder.add_unrelated_job(&[6, 1]).unwrap();
    let instance = builder.build().unwrap();

    assert_eq!(instance.machine_count(), 2);
    assert_eq!(instance.processing_time(first), None);
    let (left, right) = (MachineId::new(0), MachineId::new(1));
    assert_eq!(instance.duration(first, left), 3);
    assert_eq!(instance.duration(first, right), 7);
    assert_eq!(instance.duration(second, left), 6);
    assert_eq!(instance.duration(second, right), 1);
}

#[test]
fn every_objective_builds_with_due_dates() {
    for objective in OBJECTIVES {
        let mut builder = Instance::builder(Machines::Identical { count: 2 }, objective);
        let job = builder.add_job(2).unwrap();
        builder.set_due_date(job, 1).unwrap();
        let instance = builder.build().unwrap();
        assert_eq!(instance.objective(), objective);
    }
}

#[test]
fn max_cost_takes_weighted_lateness_or_a_step_table() {
    let mut builder = Instance::builder(Machines::Single, Objective::MaxCost);
    let lateness = builder.add_job(2).unwrap();
    let stepped = builder.add_job(3).unwrap();
    builder.set_due_date(lateness, 4).unwrap();
    builder.set_weight(lateness, 3).unwrap();
    let steps = [Step { time: 2, cost: 5 }, Step { time: 6, cost: 9 }];
    builder.set_step_cost(stepped, &steps).unwrap();
    let instance = builder.build().unwrap();

    let weighted = instance.cost_function(lateness).unwrap();
    assert_eq!(weighted, CostFunction::WeightedLateness { weight: 3, due_date: 4 });
    assert_eq!(weighted.at(1), Some(-9));
    assert_eq!(weighted.at(6), Some(6));

    let step = instance.cost_function(stepped).unwrap();
    assert_eq!(step, CostFunction::Steps(&steps));
    // The first cost applies before the first breakpoint.
    assert_eq!(
        [0, 2, 5, 6, 100].map(|completion| step.at(completion)),
        [5, 5, 5, 9, 9].map(Some)
    );
}

#[test]
fn unknown_jobs_are_refused() {
    let mut builder = Instance::builder(Machines::Single, Objective::MaxCost);
    let known = builder.add_job(1).unwrap();
    let unknown = JobId::new(1);
    let refused = Err(BuildError::UnknownJob(unknown));
    assert_eq!(builder.set_release_date(unknown, 0), refused);
    assert_eq!(builder.set_due_date(unknown, 0), refused);
    assert_eq!(builder.set_weight(unknown, 0), refused);
    assert_eq!(builder.set_step_cost(unknown, &[Step { time: 0, cost: 0 }]), refused);
    assert_eq!(builder.add_precedence(known, unknown), refused);
    assert_eq!(builder.add_precedence(unknown, known), refused);
}

#[test]
fn processing_times_must_suit_the_machines() {
    let mut unrelated = Instance::builder(Machines::Unrelated { count: 2 }, Objective::Makespan);
    assert_eq!(
        unrelated.add_job(1),
        Err(BuildError::WrongProcessingTimes { expected: 2, found: 1 })
    );
    assert_eq!(
        unrelated.add_unrelated_job(&[1, 2, 3]),
        Err(BuildError::WrongProcessingTimes { expected: 2, found: 3 })
    );
    let mut identical = Instance::builder(Machines::Identical { count: 2 }, Objective::Makespan);
    assert_eq!(
        identical.add_unrelated_job(&[1, 2]),
        Err(BuildError::WrongProcessingTimes { expected: 1, found: 2 })
    );
}

#[test]
fn negative_values_are_refused() {
    let mut builder = Instance::builder(Machines::Unrelated { count: 2 }, Objective::WeightedTardiness);
    assert_eq!(
        builder.add_unrelated_job(&[2, -3]),
        Err(BuildError::NegativeProcessingTime(-3))
    );
    let job = builder.add_unrelated_job(&[2, 3]).unwrap();
    assert_eq!(
        builder.set_release_date(job, -1),
        Err(BuildError::NegativeReleaseDate { job, release_date: -1 })
    );
    assert_eq!(
        builder.set_due_date(job, -2),
        Err(BuildError::NegativeDueDate { job, due_date: -2 })
    );
    assert_eq!(
        builder.set_weight(job, -3),
        Err(BuildError::NegativeWeight { job, weight: -3 })
    );

    let mut single = Instance::builder(Machines::Single, Objective::Makespan);
    assert_eq!(single.add_job(-4), Err(BuildError::NegativeProcessingTime(-4)));
}

#[test]
fn malformed_step_tables_are_refused() {
    let mut builder = Instance::builder(Machines::Single, Objective::MaxCost);
    let job = builder.add_job(1).unwrap();
    assert_eq!(builder.set_step_cost(job, &[]), Err(BuildError::EmptySteps(job)));
    assert_eq!(
        builder.set_step_cost(job, &[Step { time: -1, cost: 0 }]),
        Err(BuildError::NegativeStepTime { job, time: -1 })
    );
    assert_eq!(
        builder.set_step_cost(job, &[Step { time: 3, cost: 0 }, Step { time: 3, cost: 1 }]),
        Err(BuildError::StepTimesNotIncreasing { job, time: 3 })
    );
    assert_eq!(
        builder.set_step_cost(job, &[Step { time: 1, cost: 4 }, Step { time: 2, cost: 3 }]),
        Err(BuildError::StepCostsDecrease { job, cost: 3 })
    );

    let mut makespan = Instance::builder(Machines::Single, Objective::Makespan);
    let job = makespan.add_job(1).unwrap();
    assert_eq!(
        makespan.set_step_cost(job, &[Step { time: 0, cost: 0 }]),
        Err(BuildError::StepCostWithoutMaxCost(job))
    );
}

#[test]
fn machine_environments_are_checked() {
    for machines in [
        Machines::Identical { count: 0 },
        Machines::Uniform { speeds: vec![] },
        Machines::Unrelated { count: 0 },
    ] {
        assert_eq!(
            Instance::builder(machines, Objective::Makespan).build(),
            Err(BuildError::NoMachines)
        );
    }

    let slow = Instance::builder(Machines::Uniform { speeds: vec![2, 0] }, Objective::Makespan);
    assert_eq!(
        slow.build(),
        Err(BuildError::SpeedBelowOne {
            machine: MachineId::new(1),
            speed: 0
        })
    );

    for machines in [Machines::Uniform { speeds: vec![1] }, Machines::Unrelated { count: 1 }] {
        let mut builder = Instance::builder(machines, Objective::Makespan);
        builder.allow_preemption();
        assert_eq!(builder.build(), Err(BuildError::PreemptionOnUnequalMachines));
    }
}

#[test]
fn objectives_need_their_due_dates() {
    for objective in [
        Objective::MaxLateness,
        Objective::LateJobs,
        Objective::WeightedLateJobs,
        Objective::WeightedTardiness,
        Objective::MaxCost,
    ] {
        let mut builder = Instance::builder(Machines::Single, objective);
        let job = builder.add_job(1).unwrap();
        assert_eq!(builder.build(), Err(BuildError::MissingDueDate(job)));
    }
}

#[test]
fn precedence_cycles_are_refused() {
    let mut builder = Instance::builder(Machines::Single, Objective::Makespan);
    let jobs = [1, 2, 3].map(|time| builder.add_job(time).unwrap());
    builder.add_precedence(jobs[0], jobs[1]).unwrap();
    builder.add_precedence(jobs[1], jobs[2]).unwrap();
    builder.add_precedence(jobs[2], jobs[1]).unwrap();
    assert_eq!(builder.build(), Err(BuildError::PrecedenceCycle));

    let mut itself = Instance::builder(Machines::Single, Objective::Makespan);
    let job = itself.add_job(1).unwrap();
    itself.add_precedence(job, job).unwrap();
    assert_eq!(itself.build(), Err(BuildError::PrecedenceCycle));
}

#[test]
fn horizons_that_could_overflow_are_refused() {
    let mut durations = Instance::builder(Machines::Identical { count: 2 }, Objective::Makespan);
    durations.add_job(i64::MAX / 2 + 1).unwrap();
    durations.add_job(i64::MAX / 2 + 1).unwrap();
    assert_eq!(durations.build(), Err(BuildError::TimeRange));

    let mut release = Instance::builder(Machines::Single, Objective::Makespan);
    let job = release.add_job(1).unwrap();
    release.set_release_date(job, i64::MAX - 1).unwrap();
    assert_eq!(release.build(), Err(BuildError::TimeRange));

    // The slowest machine sets each job's share of the horizon.
    let mut unrelated = Instance::builder(Machines::Unrelated { count: 2 }, Objective::Makespan);
    unrelated.add_unrelated_job(&[1, i64::MAX]).unwrap();
    assert_eq!(unrelated.build(), Err(BuildError::TimeRange));
}

#[test]
fn objectives_that_could_overflow_are_refused() {
    let mut weighted = Instance::builder(Machines::Single, Objective::WeightedCompletion);
    let job = weighted.add_job(4).unwrap();
    weighted.set_weight(job, i64::MAX / 4 + 1).unwrap();
    assert_eq!(weighted.build(), Err(BuildError::ObjectiveRange));

    let mut late_jobs = Instance::builder(Machines::Single, Objective::WeightedLateJobs);
    for _ in 0..2 {
        let job = late_jobs.add_job(0).unwrap();
        late_jobs.set_due_date(job, 0).unwrap();
        late_jobs.set_weight(job, i64::MAX / 2 + 1).unwrap();
    }
    assert_eq!(late_jobs.build(), Err(BuildError::ObjectiveRange));

    // A job that completes at 0 is late by as much as its due date in magnitude.
    let mut lateness = Instance::builder(Machines::Single, Objective::MaxCost);
    let job = lateness.add_job(1).unwrap();
    lateness.set_due_date(job, i64::MAX / 2 + 1).unwrap();
    lateness.set_weight(job, 2).unwrap();
    assert_eq!(lateness.build(), Err(BuildError::ObjectiveRange));

    let mut steps = Instance::builder(Machines::Single, Objective::MaxCost);
    let job = steps.add_job(1).unwrap();
    steps
        .set_step_cost(
            job,
            &[Step {
                time: 0,
                cost: i64::MAX,
            }],
        )
        .unwrap();
    assert_eq!(steps.build(), Err(BuildError::ObjectiveRange));
}
