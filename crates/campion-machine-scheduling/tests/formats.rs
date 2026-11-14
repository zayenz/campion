use campion_machine_scheduling::formats::machine;
use campion_machine_scheduling::formats::{ReadError, ReadErrorKind};
use campion_machine_scheduling::generators::{Environment, Parameters, generate};
use campion_machine_scheduling::{BuildError, Instance, JobId, MachineId, Machines, Objective};

const ENVIRONMENTS: [Environment; 4] = [
    Environment::Single,
    Environment::Identical { machines: 3 },
    Environment::Uniform {
        machines: 3,
        max_speed: 4,
    },
    Environment::Unrelated { machines: 3 },
];

const OBJECTIVES: [Objective; 7] = [
    Objective::Makespan,
    Objective::MaxLateness,
    Objective::WeightedCompletion,
    Objective::LateJobs,
    Objective::WeightedLateJobs,
    Objective::WeightedTardiness,
    Objective::MaxCost,
];

const FULL: Parameters = Parameters {
    jobs: 8,
    environment: Environment::Single,
    objective: Objective::Makespan,
    max_processing_time: 9,
    max_release_date: Some(20),
    max_due_date: Some(40),
    max_weight: Some(5),
    max_steps: None,
    precedence_percent: 30,
    preemptive: false,
};

fn round_trip(instance: &Instance) -> Instance {
    let mut written = Vec::new();
    machine::write(instance, &mut written).unwrap();
    machine::read(&written).unwrap()
}

#[test]
fn generated_instances_of_every_environment_and_objective_round_trip() {
    for environment in ENVIRONMENTS {
        for objective in OBJECTIVES {
            let preemptive = matches!(environment, Environment::Single | Environment::Identical { .. });
            let max_steps = (objective == Objective::MaxCost).then_some(3);
            for (seed, max_steps) in [(1, None), (2, max_steps)] {
                let parameters = Parameters {
                    environment,
                    objective,
                    max_steps,
                    preemptive,
                    ..FULL
                };
                let generated = generate(&parameters, seed).unwrap();
                assert_eq!(round_trip(&generated), generated);
            }
        }
    }
}

#[test]
fn default_attributes_and_an_empty_instance_round_trip() {
    let mut builder = Instance::builder(Machines::Identical { count: 2 }, Objective::Makespan);
    let job = builder.add_job(4).unwrap();
    builder.set_due_date(job, 7).unwrap();
    builder.add_job(3).unwrap();
    let partial = builder.build().unwrap();
    assert_eq!(round_trip(&partial), partial);

    let empty = Instance::builder(Machines::Single, Objective::Makespan)
        .build()
        .unwrap();
    assert_eq!(round_trip(&empty), empty);
}

#[test]
fn a_malformed_file_names_its_line() {
    let out_of_range = b"machine-scheduling 2 0 0 1
machines single
objective cmax
preemption no
job 0 0 1 3
job 1 0 1 2
precedence 0 2
";
    let error = machine::read(out_of_range).unwrap_err();
    assert_eq!(error.line, Some(7));
    assert!(matches!(error.kind, ReadErrorKind::Layout { .. }));

    let unknown_objective = b"machine-scheduling 0 0 0 0\nmachines single\n\nobjective cmin\npreemption no\n";
    let error = machine::read(unknown_objective).unwrap_err();
    assert_eq!(error.line, Some(4));
    assert!(matches!(error.kind, ReadErrorKind::Layout { .. }));

    let two_due_dates = b"machine-scheduling 1 2 0 0
machines single
objective lmax
preemption no
job 0 0 1 3
due 0 4
due 0 5
";
    let error = machine::read(two_due_dates).unwrap_err();
    assert_eq!(error.line, Some(7));
    assert!(matches!(error.kind, ReadErrorKind::Layout { .. }));
}

#[test]
fn a_refused_value_gives_the_builders_error_at_its_record() {
    let file = b"machine-scheduling 2 2 1 0
machines identical 2
objective lmax
preemption no
job 0 0 1 3
job 1 0 1 2
due 0 4
# A due date cannot be negative.
due 1 -5
steps 0 1 0 0
";
    let error = machine::read(file).unwrap_err();
    let expected = BuildError::NegativeDueDate {
        job: JobId::new(1),
        due_date: -5,
    };
    assert_eq!(
        error,
        ReadError {
            line: Some(9),
            kind: ReadErrorKind::Build(expected),
        }
    );

    let steps_without_fmax = b"machine-scheduling 1 1 1 0
machines single
objective lmax
preemption no
job 0 0 1 3
due 0 4
steps 0 1 0 0
";
    let error = machine::read(steps_without_fmax).unwrap_err();
    assert_eq!(
        error,
        ReadError {
            line: Some(7),
            kind: ReadErrorKind::Build(BuildError::StepCostWithoutMaxCost(JobId::new(0))),
        }
    );
}

#[test]
fn a_refusal_of_the_whole_instance_has_no_line() {
    let file = b"machine-scheduling 2 0 0 2
machines uniform 2 1 0
objective cmax
preemption no
job 0 0 1 3
job 1 0 1 2
precedence 0 1
precedence 1 0
";
    let error = machine::read(file).unwrap_err();
    let expected = BuildError::SpeedBelowOne {
        machine: MachineId::new(1),
        speed: 0,
    };
    assert_eq!(
        error,
        ReadError {
            line: None,
            kind: ReadErrorKind::Build(expected),
        }
    );
}
