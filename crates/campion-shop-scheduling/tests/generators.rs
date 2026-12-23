use std::num::NonZeroU32;

use campion_core::SolutionChecker;
use campion_shop_scheduling::generators::{Parameters, generate};
use campion_shop_scheduling::{BuildError, Instance, JobId, MachineId, OperationId, Selection, Shop};

const SHOPS: [Shop; 3] = [Shop::Flow, Shop::Job, Shop::Open];

fn parameters(shop: Shop) -> Parameters {
    Parameters {
        shop,
        jobs: 6,
        machines: 4,
        max_processing_time: NonZeroU32::new(9).unwrap(),
    }
}

fn route(instance: &Instance, job: usize) -> Vec<MachineId> {
    instance
        .job_operations(JobId::new(job))
        .map(|operation| instance.operation(operation).machine)
        .collect()
}

/// Orders every machine's operations by job id and, in an open shop, each
/// job's operations by id. Every arc then leads to a higher operation id, so
/// the selection has no cycle.
fn ascending_selection(instance: &Instance) -> Selection {
    let mut machine_orders = vec![Vec::new(); instance.machine_count()];
    for index in 0..instance.operation_count() {
        let operation = OperationId::new(index);
        machine_orders[instance.operation(operation).machine.index()].push(operation);
    }
    let job_orders = (instance.shop() == Shop::Open).then(|| {
        (0..instance.job_count())
            .map(|job| instance.job_operations(JobId::new(job)).collect())
            .collect()
    });
    Selection {
        machine_orders,
        job_orders,
    }
}

#[test]
fn the_same_seed_gives_the_same_instance() {
    for shop in SHOPS {
        let parameters = parameters(shop);
        assert_eq!(generate(&parameters, 7), generate(&parameters, 7), "{shop:?}");
        assert_ne!(generate(&parameters, 7), generate(&parameters, 8), "{shop:?}");
    }
}

#[test]
fn every_job_visits_every_machine_once() {
    for shop in SHOPS {
        for seed in 0..20 {
            let instance = generate(&parameters(shop), seed).unwrap();
            assert_eq!(instance.shop(), shop);
            assert_eq!(instance.job_count(), 6);
            assert_eq!(instance.machine_count(), 4);
            assert_eq!(instance.operation_count(), 24);
            let in_id_order: Vec<MachineId> = (0..4).map(MachineId::new).collect();
            for job in 0..instance.job_count() {
                let route = route(&instance, job);
                if shop == Shop::Job {
                    let mut machines = route.clone();
                    machines.sort();
                    assert_eq!(machines, in_id_order, "{shop:?} seed {seed}");
                } else {
                    assert_eq!(route, in_id_order, "{shop:?} seed {seed}");
                }
            }
            for index in 0..instance.operation_count() {
                let time = instance.operation(OperationId::new(index)).processing_time;
                assert!((1..=9).contains(&time), "{shop:?} seed {seed}: {time}");
            }
        }
    }
}

#[test]
fn job_shop_routes_vary() {
    let instance = generate(&parameters(Shop::Job), 3).unwrap();
    let routes: Vec<Vec<MachineId>> = (0..instance.job_count()).map(|job| route(&instance, job)).collect();
    assert!(routes.iter().any(|route| route != &routes[0]));
}

#[test]
fn the_checker_accepts_generated_instances_within_their_lower_bounds() {
    for shop in SHOPS {
        for seed in 0..20 {
            let instance = generate(&parameters(shop), seed).unwrap();
            let makespan = instance.recompute_cost(&ascending_selection(&instance)).unwrap();

            let mut job_lengths = vec![0; instance.job_count()];
            let mut machine_loads = vec![0; instance.machine_count()];
            for index in 0..instance.operation_count() {
                let operation = instance.operation(OperationId::new(index));
                job_lengths[operation.job.index()] += operation.processing_time;
                machine_loads[operation.machine.index()] += operation.processing_time;
            }
            let lower_bound = job_lengths.into_iter().chain(machine_loads).max().unwrap();
            assert!(makespan >= lower_bound, "{shop:?} seed {seed}");
        }
    }
}

#[test]
fn refuses_parameters_without_machines() {
    let parameters = Parameters {
        machines: 0,
        ..parameters(Shop::Job)
    };
    assert_eq!(generate(&parameters, 1), Err(BuildError::NoMachines));
}
