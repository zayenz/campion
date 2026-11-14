use campion_machine_scheduling::generators::{Environment, Parameters, generate};
use campion_machine_scheduling::{BuildError, CostFunction, Instance, JobId, MachineId, Machines, Objective};

const ENVIRONMENTS: [Environment; 4] = [
    Environment::Single,
    Environment::Identical { machines: 3 },
    Environment::Uniform {
        machines: 3,
        max_speed: 4,
    },
    Environment::Unrelated { machines: 3 },
];

const PLAIN: Parameters = Parameters {
    jobs: 10,
    environment: Environment::Single,
    objective: Objective::Makespan,
    max_processing_time: 9,
    max_release_date: None,
    max_due_date: None,
    max_weight: None,
    max_steps: None,
    precedence_percent: 0,
    preemptive: false,
};

const FULL: Parameters = Parameters {
    objective: Objective::WeightedTardiness,
    max_release_date: Some(20),
    max_due_date: Some(40),
    max_weight: Some(5),
    precedence_percent: 30,
    ..PLAIN
};

fn jobs(instance: &Instance) -> impl Iterator<Item = JobId> {
    (0..instance.job_count()).map(JobId::new)
}

#[test]
fn plain_instances_have_only_processing_times() {
    for environment in ENVIRONMENTS {
        let instance = generate(&Parameters { environment, ..PLAIN }, 1).unwrap();
        assert_eq!(instance.job_count(), 10);
        assert_eq!(
            instance.machine_count(),
            if environment == Environment::Single { 1 } else { 3 }
        );
        assert!(!instance.has_release_dates());
        assert!(!instance.has_precedences());
        for job in jobs(&instance) {
            assert_eq!(instance.due_date(job), None);
            assert_eq!(instance.weight(job), 1);
            for machine in (0..instance.machine_count()).map(MachineId::new) {
                assert!((0..=9).contains(&instance.duration(job, machine)));
            }
        }
    }
}

#[test]
fn full_instances_draw_every_attribute() {
    for environment in ENVIRONMENTS {
        let instance = generate(&Parameters { environment, ..FULL }, 1).unwrap();
        assert!(instance.has_release_dates());
        assert!(instance.has_precedences());
        for job in jobs(&instance) {
            assert!((0..=20).contains(&instance.release_date(job)));
            assert!(
                instance
                    .due_date(job)
                    .is_some_and(|due_date| (0..=40).contains(&due_date))
            );
            assert!((0..=5).contains(&instance.weight(job)));
        }
        assert!(jobs(&instance).any(|job| instance.weight(job) != 1));
    }
}

#[test]
fn uniform_speeds_and_unrelated_times_vary() {
    let uniform = generate(
        &Parameters {
            environment: ENVIRONMENTS[2],
            ..PLAIN
        },
        3,
    )
    .unwrap();
    let Machines::Uniform { speeds } = uniform.machines() else {
        panic!("expected uniform machines");
    };
    assert!(speeds.iter().all(|speed| (1..=4).contains(speed)));

    let unrelated = generate(
        &Parameters {
            environment: ENVIRONMENTS[3],
            ..PLAIN
        },
        3,
    )
    .unwrap();
    let differs = jobs(&unrelated).any(|job| {
        let first = unrelated.duration(job, MachineId::new(0));
        (1..3).any(|machine| unrelated.duration(job, MachineId::new(machine)) != first)
    });
    assert!(differs);
}

#[test]
fn max_cost_instances_can_draw_step_tables() {
    let parameters = Parameters {
        objective: Objective::MaxCost,
        max_steps: Some(4),
        ..PLAIN
    };
    let instance = generate(&parameters, 5).unwrap();
    for job in jobs(&instance) {
        let Some(CostFunction::Steps(steps)) = instance.cost_function(job) else {
            panic!("expected a step table");
        };
        assert!((1..=4).contains(&steps.len()));
    }
}

#[test]
fn a_seed_repeats_its_instance() {
    for environment in ENVIRONMENTS {
        let parameters = Parameters { environment, ..FULL };
        assert_eq!(generate(&parameters, 7), generate(&parameters, 7));
        assert_ne!(generate(&parameters, 7), generate(&parameters, 8));
    }
}

#[test]
fn generated_precedences_are_acyclic() {
    let parameters = Parameters {
        jobs: 20,
        precedence_percent: 50,
        ..PLAIN
    };
    let instance = generate(&parameters, 11).unwrap();
    assert!(instance.has_precedences());
    assert!(
        instance
            .precedences()
            .iter()
            .all(|precedence| precedence.before < precedence.after)
    );
}

#[test]
fn preemption_is_generated_where_the_builder_allows_it() {
    let identical = Parameters {
        environment: ENVIRONMENTS[1],
        preemptive: true,
        ..PLAIN
    };
    assert!(generate(&identical, 1).unwrap().allows_preemption());

    let uniform = Parameters {
        environment: ENVIRONMENTS[2],
        ..identical
    };
    assert_eq!(generate(&uniform, 1), Err(BuildError::PreemptionOnUnequalMachines));
}
