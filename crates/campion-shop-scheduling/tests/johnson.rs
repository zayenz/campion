//! Johnson's rule against the brute-force oracle, its tie-breaking and its
//! refusals.

use std::num::NonZeroU32;

use campion_core::{Limits, Solution, SolutionChecker};
use campion_shop_scheduling::generators::{Parameters, generate};
use campion_shop_scheduling::{ClassError, Instance, JobId, MachineId, Shop, Visit, brute_force, johnson};
use proptest::prelude::*;

/// Builds a `shop` on `machine_count` machines in which every job visits
/// every machine in id order, with the given processing times.
fn instance(shop: Shop, machine_count: usize, jobs: &[&[i64]]) -> Instance {
    let mut builder = Instance::builder(shop, machine_count);
    for times in jobs {
        let visits: Vec<Visit> = times
            .iter()
            .enumerate()
            .map(|(machine, &processing_time)| Visit {
                machine: MachineId::new(machine),
                processing_time,
            })
            .collect();
        builder.add_job(&visits).unwrap();
    }
    builder.build().unwrap()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// Short times make ties between jobs, and between a job's two times,
    /// common.
    #[test]
    fn agrees_with_the_oracle_on_two_machine_flow_shops(
        jobs in 0_usize..=5,
        max_processing_time in 1_u32..=6,
        seed in any::<u64>(),
    ) {
        let parameters = Parameters {
            shop: Shop::Flow,
            jobs,
            machines: 2,
            max_processing_time: NonZeroU32::new(max_processing_time).unwrap(),
        };
        let instance = generate(&parameters, seed).unwrap();

        let schedule = johnson::solve(&instance).unwrap();
        let solution = Solution::new(schedule.selection, schedule.makespan).unwrap();
        prop_assert_eq!(instance.check(&solution), Ok(()));
        let oracle = brute_force::solve(&instance, Limits::default()).unwrap();
        prop_assert_eq!(Some(schedule.makespan), oracle.outcome.solution().map(|optimum| optimum.cost()));
    }
}

/// Jobs 0 and 2 tie on machine 0 in the first group, and jobs 1 and 3 on
/// machine 1 in the second, so each pair keeps its id order.
#[test]
fn breaks_ties_by_job_id() {
    let flow_shop = instance(Shop::Flow, 2, &[&[2, 2], &[4, 1], &[2, 5], &[3, 1]]);

    let schedule = johnson::solve(&flow_shop).unwrap();

    assert_eq!(schedule.order, [0, 2, 1, 3].map(JobId::new));
}

#[test]
fn refuses_other_shops() {
    for shop in [Shop::Job, Shop::Open] {
        let other = instance(shop, 2, &[&[3, 6], &[5, 2]]);

        assert_eq!(
            johnson::solve(&other),
            Err(ClassError::Shop {
                required: Shop::Flow,
                found: shop,
            })
        );
    }
}

#[test]
fn refuses_other_machine_counts() {
    for machine_count in [1, 3] {
        let times = vec![1; machine_count];
        let flow_shop = instance(Shop::Flow, machine_count, &[&times, &times]);

        assert_eq!(
            johnson::solve(&flow_shop),
            Err(ClassError::MachineCount {
                required: 2,
                found: machine_count,
            })
        );
    }
}
