//! NEH against the brute-force oracle and a direct evaluation of every
//! insertion, its tie-breaking and its refusals.

use std::num::NonZeroU32;

use campion_core::{Limits, Solution, SolutionChecker};
use campion_shop_scheduling::generators::{Parameters, generate};
use campion_shop_scheduling::{
    ClassError, Instance, JobId, MachineId, Shop, Visit, brute_force, makespan_lower_bound, neh,
};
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

fn flow_shop(jobs: usize, machines: usize, max_processing_time: u32, seed: u64) -> Instance {
    let parameters = Parameters {
        shop: Shop::Flow,
        jobs,
        machines,
        max_processing_time: NonZeroU32::new(max_processing_time).unwrap(),
    };
    generate(&parameters, seed).unwrap()
}

/// Returns each job's processing times on the machines in id order.
fn times(instance: &Instance) -> Vec<Vec<i64>> {
    (0..instance.job_count())
        .map(|job| {
            instance
                .job_operations(JobId::new(job))
                .map(|operation| instance.operation(operation).processing_time)
                .collect()
        })
        .collect()
}

/// Returns the makespan of running `sequence` on every machine, computed
/// directly from the completion recurrence.
fn makespan(times: &[Vec<i64>], sequence: &[usize]) -> i64 {
    let Some(&first) = sequence.first() else {
        return 0;
    };
    let mut machine_completions = vec![0; times[first].len()];
    for &job in sequence {
        let mut completion = 0;
        for (machine, &time) in times[job].iter().enumerate() {
            completion = completion.max(machine_completions[machine]) + time;
            machine_completions[machine] = completion;
        }
    }
    machine_completions.into_iter().max().unwrap()
}

/// NEH without Taillard's acceleration: each insertion evaluates the makespan
/// of every position from scratch and takes the first smallest.
fn direct_neh(times: &[Vec<i64>]) -> Vec<JobId> {
    let mut jobs: Vec<usize> = (0..times.len()).collect();
    jobs.sort_by_key(|&job| (std::cmp::Reverse(times[job].iter().sum::<i64>()), job));
    let mut sequence = Vec::new();
    for job in jobs {
        let position = (0..=sequence.len())
            .min_by_key(|&position| {
                let mut candidate = sequence.clone();
                candidate.insert(position, job);
                makespan(times, &candidate)
            })
            .unwrap();
        sequence.insert(position, job);
    }
    sequence.into_iter().map(JobId::new).collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// Short times make ties between insertion positions common.
    #[test]
    fn is_never_shorter_than_the_oracles_optimum(
        jobs in 0_usize..=4,
        machines in 1_usize..=3,
        max_processing_time in 1_u32..=6,
        seed in any::<u64>(),
    ) {
        let instance = flow_shop(jobs, machines, max_processing_time, seed);

        let schedule = neh::solve(&instance).unwrap();
        let solution = Solution::new(schedule.selection, schedule.makespan).unwrap();
        prop_assert_eq!(instance.check(&solution), Ok(()));
        let oracle = brute_force::solve(&instance, Limits::default()).unwrap();
        let optimum = oracle.outcome.solution().unwrap().cost();
        prop_assert!(makespan_lower_bound(&instance) <= optimum);
        prop_assert!(optimum <= schedule.makespan);
    }

    #[test]
    fn inserts_where_a_direct_evaluation_does(
        jobs in 0_usize..=12,
        machines in 1_usize..=6,
        max_processing_time in 1_u32..=9,
        seed in any::<u64>(),
    ) {
        let instance = flow_shop(jobs, machines, max_processing_time, seed);
        let times = times(&instance);

        let schedule = neh::solve(&instance).unwrap();

        let sequence: Vec<usize> = schedule.order.iter().map(|job| job.index()).collect();
        prop_assert_eq!(schedule.makespan, makespan(&times, &sequence));
        prop_assert_eq!(schedule.order, direct_neh(&times));
    }
}

/// Identical jobs tie on total time, so they arrive in id order, and every
/// insertion position ties, so each job goes first.
#[test]
fn breaks_ties_by_job_id_and_first_position() {
    let identical = instance(Shop::Flow, 2, &[&[2, 3], &[2, 3], &[2, 3]]);

    let schedule = neh::solve(&identical).unwrap();

    assert_eq!(schedule.order, [2, 1, 0].map(JobId::new));
}

#[test]
fn refuses_other_shops() {
    for shop in [Shop::Job, Shop::Open] {
        let other = instance(shop, 2, &[&[3, 6], &[5, 2]]);

        assert_eq!(
            neh::solve(&other),
            Err(ClassError::Shop {
                required: Shop::Flow,
                found: shop,
            })
        );
    }
}
