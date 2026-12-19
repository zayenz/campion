//! The fixed-interval model and its checkers, activity selection and weighted
//! interval scheduling against subset enumeration and each other, and interval
//! partitioning against its depth witness.

use campion_core::{CheckError, Solution, SolutionChecker};
use campion_machine_scheduling::activity_selection::{self, NonUnitWeight};
use campion_machine_scheduling::generators::{IntervalParameters, generate_intervals};
use campion_machine_scheduling::intervals::{
    Interval, IntervalError, IntervalId, IntervalInstance, PartitionViolation, SelectionViolation, WeightedPoint,
};
use campion_machine_scheduling::{MachineId, interval_partitioning, weighted_intervals};
use proptest::prelude::*;

fn unit(start: i64, end: i64) -> Interval {
    Interval { start, end, weight: 1 }
}

fn ids(indices: &[usize]) -> Vec<IntervalId> {
    indices.iter().copied().map(IntervalId::new).collect()
}

fn machines(indices: &[usize]) -> Vec<MachineId> {
    indices.iter().copied().map(MachineId::new).collect()
}

/// Three disjoint intervals at most, stabbed by 3, 6 and 10.
fn activities() -> IntervalInstance {
    IntervalInstance::new(vec![
        unit(1, 4),
        unit(3, 5),
        unit(0, 6),
        unit(5, 7),
        unit(3, 9),
        unit(5, 9),
        unit(6, 10),
        unit(8, 11),
    ])
    .unwrap()
}

/// A small generated instance, with weights unless `max_weight` is `None`.
fn generated(intervals: usize, max_weight: Option<u32>, seed: u64) -> IntervalInstance {
    let parameters = IntervalParameters {
        intervals,
        max_start: 20,
        max_length: 8,
        max_weight,
    };
    generate_intervals(&parameters, seed).unwrap()
}

/// The largest value of any selection, by trying every subset of the
/// intervals with the instance's checker.
fn oracle_value(instance: &IntervalInstance) -> i64 {
    let count = instance.interval_count();
    let subset = |mask: u32| {
        (0..count)
            .filter(|bit| mask & (1 << bit) != 0)
            .map(IntervalId::new)
            .collect()
    };
    (0..1_u32 << count)
        .filter_map(|mask| instance.recompute_cost(&subset(mask)).ok())
        .max()
        .expect("the empty selection is a solution")
}

#[test]
fn activity_selection_proves_its_selection_with_stabbing_points() {
    let instance = activities();
    let selection = activity_selection::solve(&instance).unwrap();

    assert_eq!(selection.intervals, ids(&[0, 3, 7]));
    assert_eq!(selection.points, [3, 6, 10]);
    assert_eq!(
        instance.check_maximum_selection(&selection.intervals, &selection.points),
        Ok(())
    );
}

#[test]
fn intervals_that_share_an_endpoint_are_disjoint() {
    let instance = IntervalInstance::new(vec![unit(0, 2), unit(2, 4), unit(4, 6)]).unwrap();
    let selection = activity_selection::solve(&instance).unwrap();

    assert_eq!(selection.intervals, ids(&[0, 1, 2]));
    assert_eq!(selection.points, [1, 3, 5]);
}

#[test]
fn the_checker_rejects_tampered_selections() {
    let instance = activities();
    let check = |selection: &[usize], value| instance.check(&Solution::new(ids(selection), value).unwrap());

    assert_eq!(check(&[0, 3, 7], 3), Ok(()));
    assert_eq!(
        check(&[0, 3, 8], 3),
        Err(CheckError::Violation(SelectionViolation::UnknownInterval {
            position: 2
        }))
    );
    assert_eq!(
        check(&[0, 3, 0], 3),
        Err(CheckError::Violation(SelectionViolation::RepeatedInterval {
            interval: IntervalId::new(0)
        }))
    );
    assert_eq!(
        check(&[0, 3, 6], 3),
        Err(CheckError::Violation(SelectionViolation::Overlap {
            earlier: IntervalId::new(3),
            later: IntervalId::new(6),
        }))
    );
    assert_eq!(
        check(&[0, 3, 7], 4),
        Err(CheckError::WrongCost {
            claimed: 4,
            recomputed: 3
        })
    );
}

#[test]
fn the_checker_rejects_tampered_points() {
    let instance = activities();
    let selection = ids(&[0, 3, 7]);

    assert_eq!(
        instance.check_maximum_selection(&selection, &[3, 6]),
        Err(SelectionViolation::PointCount { selected: 3, points: 2 })
    );
    // Interval 7, [8, 11), holds no point once 10 moves to 11, its end.
    assert_eq!(
        instance.check_maximum_selection(&selection, &[3, 6, 11]),
        Err(SelectionViolation::Unstabbed {
            interval: IntervalId::new(7)
        })
    );
    // Two disjoint intervals cannot prove that none of three are.
    assert_eq!(
        instance.check_maximum_selection(&ids(&[0, 7]), &[3, 10]),
        Err(SelectionViolation::Unstabbed {
            interval: IntervalId::new(3)
        })
    );
    assert_eq!(
        instance.check_maximum_selection(&ids(&[0, 3, 6]), &[3, 6, 10]),
        Err(SelectionViolation::Overlap {
            earlier: IntervalId::new(3),
            later: IntervalId::new(6),
        })
    );
}

#[test]
fn activity_selection_refuses_weights() {
    let instance = IntervalInstance::new(vec![
        unit(0, 2),
        Interval {
            start: 1,
            end: 3,
            weight: 2,
        },
    ])
    .unwrap();

    assert_eq!(
        activity_selection::solve(&instance),
        Err(NonUnitWeight {
            interval: IntervalId::new(1),
            weight: 2
        })
    );
}

/// The intervals of [`activities`] with weights, of which [3, 5), [5, 7) and
/// [8, 11) weigh the most, 14.
fn weighted_activities() -> IntervalInstance {
    let weights = [2, 4, 4, 7, 2, 1, 6, 3];
    let unweighted = activities();
    let intervals = unweighted.intervals().iter().zip(weights);
    let weighted = intervals
        .map(|(&interval, weight)| Interval { weight, ..interval })
        .collect();
    IntervalInstance::new(weighted).unwrap()
}

fn points(pairs: &[(i64, i64)]) -> Vec<WeightedPoint> {
    pairs
        .iter()
        .map(|&(time, weight)| WeightedPoint { time, weight })
        .collect()
}

#[test]
fn weighted_interval_scheduling_prefers_the_heavier_intervals() {
    let instance = weighted_activities();
    let selection = weighted_intervals::solve(&instance);

    assert_eq!(selection.intervals, ids(&[1, 3, 7]));
    assert_eq!(selection.value, 14);
    assert_eq!(selection.points, points(&[(3, 2), (4, 2), (6, 7), (10, 3)]));
    assert_eq!(
        instance.check_weighted_points(&selection.intervals, &selection.points),
        Ok(())
    );
}

#[test]
fn weighted_points_lie_before_the_ends_of_touching_intervals() {
    let weighted = |start, end, weight| Interval { start, end, weight };
    let instance = IntervalInstance::new(vec![weighted(0, 3, 2), weighted(3, 5, 3), weighted(1, 5, 4)]).unwrap();
    let selection = weighted_intervals::solve(&instance);

    // The point 2 lies only in [0, 3), and the two intervals that end at 5
    // share the point 4.
    assert_eq!(selection.intervals, ids(&[0, 1]));
    assert_eq!(selection.points, points(&[(2, 2), (4, 3)]));
    assert_eq!(
        instance.check_weighted_points(&selection.intervals, &selection.points),
        Ok(())
    );
}

#[test]
fn the_weighted_points_check_rejects_tampered_points() {
    let instance = weighted_activities();
    let selection = ids(&[1, 3, 7]);
    let check = |pairs: &[(i64, i64)]| instance.check_weighted_points(&selection, &points(pairs));

    assert_eq!(
        check(&[(3, 2), (4, -2), (6, 11), (10, 3)]),
        Err(SelectionViolation::NegativePointWeight {
            position: 1,
            weight: -2
        })
    );
    assert_eq!(
        check(&[(3, 2), (4, 2), (6, 7), (10, 4)]),
        Err(SelectionViolation::PointTotal { total: 15, value: 14 })
    );
    // Interval 0, [1, 4), weighs 2 but holds no point once 3 moves to 0.
    assert_eq!(
        check(&[(0, 2), (4, 2), (6, 7), (10, 3)]),
        Err(SelectionViolation::Undercovered {
            interval: IntervalId::new(0),
            covered: 0
        })
    );
    // [3, 5) and [6, 10) weigh 10, which is not the most, so points that
    // weigh 10 leave the heavier [5, 7) short.
    assert_eq!(
        instance.check_weighted_points(&ids(&[1, 6]), &points(&[(3, 2), (4, 2), (6, 3), (10, 3)])),
        Err(SelectionViolation::Undercovered {
            interval: IntervalId::new(3),
            covered: 3
        })
    );
}

#[test]
fn an_instance_refuses_bad_intervals() {
    let refusal = |intervals| IntervalInstance::new(intervals).unwrap_err();
    let second = IntervalId::new(1);

    assert_eq!(
        refusal(vec![unit(0, 1), unit(-1, 2)]),
        IntervalError::NegativeStart {
            interval: second,
            start: -1
        }
    );
    assert_eq!(
        refusal(vec![unit(0, 1), unit(2, 2)]),
        IntervalError::Empty {
            interval: second,
            start: 2,
            end: 2
        }
    );
    let negative = Interval {
        start: 0,
        end: 1,
        weight: -3,
    };
    assert_eq!(
        refusal(vec![unit(0, 1), negative]),
        IntervalError::NegativeWeight {
            interval: second,
            weight: -3
        }
    );
    let heavy = Interval {
        start: 0,
        end: 1,
        weight: i64::MAX,
    };
    assert_eq!(refusal(vec![unit(0, 1), heavy]), IntervalError::WeightRange);
}

#[test]
fn interval_partitioning_proves_its_machine_count_with_a_point() {
    let instance = activities();
    let partition = interval_partitioning::solve(&instance);

    assert_eq!(partition.machines, machines(&[1, 2, 0, 1, 3, 2, 0, 1]));
    assert_eq!(partition.machine_count, 4);
    // [1, 4), [3, 5), [0, 6) and [3, 9) all hold the time 3.
    assert_eq!(partition.point, Some(3));
    assert_eq!(
        instance.check_minimum_partition(&partition.machines, partition.point),
        Ok(4)
    );
}

#[test]
fn an_instance_without_intervals_needs_no_machine() {
    let instance = IntervalInstance::new(Vec::new()).unwrap();
    let partition = interval_partitioning::solve(&instance);

    assert_eq!(partition.machine_count, 0);
    assert_eq!(partition.point, None);
    assert_eq!(instance.check_minimum_partition(&[], None), Ok(0));
}

#[test]
fn the_checker_rejects_tampered_partitions() {
    let instance = activities();
    let partition = [1, 2, 0, 1, 3, 2, 0, 1];
    let check = |assignment: &[usize], point| instance.check_minimum_partition(&machines(assignment), point);

    assert_eq!(
        check(&partition[..7], Some(3)),
        Err(PartitionViolation::AssignmentLength {
            intervals: 8,
            assigned: 7
        })
    );
    // Interval 4, [3, 9), moved to machine 0, overlaps interval 2, [0, 6).
    assert_eq!(
        check(&[1, 2, 0, 1, 0, 2, 0, 1], Some(3)),
        Err(PartitionViolation::Overlap {
            machine: MachineId::new(0),
            earlier: IntervalId::new(2),
            later: IntervalId::new(4),
        })
    );
    // The time 9 lies only in [6, 10) and [8, 11).
    assert_eq!(
        check(&partition, Some(9)),
        Err(PartitionViolation::ShallowPoint {
            depth: 2,
            machine_count: 4
        })
    );
    assert_eq!(
        check(&partition, None),
        Err(PartitionViolation::ShallowPoint {
            depth: 0,
            machine_count: 4
        })
    );
    // A fifth machine is never needed, so no point proves it.
    assert_eq!(
        check(&[1, 2, 0, 1, 4, 2, 0, 1], Some(3)),
        Err(PartitionViolation::ShallowPoint {
            depth: 4,
            machine_count: 5
        })
    );
}

proptest! {
    #[test]
    fn interval_partitioning_passes_its_checker(intervals in 0..=200_usize, seed in any::<u64>()) {
        let instance = generated(intervals, Some(9), seed);
        let partition = interval_partitioning::solve(&instance);

        let checked = instance.check_minimum_partition(&partition.machines, partition.point);
        prop_assert_eq!(checked, Ok(partition.machine_count));
    }

    #[test]
    fn activity_selection_agrees_with_subset_enumeration(intervals in 0..=10_usize, seed in any::<u64>()) {
        let instance = generated(intervals, None, seed);
        let selection = activity_selection::solve(&instance).unwrap();

        prop_assert_eq!(instance.check_maximum_selection(&selection.intervals, &selection.points), Ok(()));
        prop_assert_eq!(selection.intervals.len() as i64, oracle_value(&instance));
    }

    #[test]
    fn weighted_intervals_agrees_with_subset_enumeration(intervals in 0..=10_usize, seed in any::<u64>()) {
        let instance = generated(intervals, Some(9), seed);
        let selection = weighted_intervals::solve(&instance);

        let solution = Solution::new(selection.intervals, selection.value).unwrap();
        prop_assert_eq!(instance.check(&solution), Ok(()));
        prop_assert_eq!(selection.value, oracle_value(&instance));
    }

    #[test]
    fn weighted_points_prove_the_optimum(intervals in 0..=10_usize, seed in any::<u64>()) {
        // Short intervals in a narrow range share ends and touch often.
        let parameters = IntervalParameters {
            intervals,
            max_start: 6,
            max_length: 4,
            max_weight: Some(9),
        };
        let instance = generate_intervals(&parameters, seed).unwrap();
        let selection = weighted_intervals::solve(&instance);

        let total: i64 = selection.points.iter().map(|point| point.weight).sum();
        prop_assert_eq!(total, selection.value);
        prop_assert_eq!(selection.value, oracle_value(&instance));
        prop_assert_eq!(instance.check_weighted_points(&selection.intervals, &selection.points), Ok(()));
    }

    #[test]
    fn with_unit_weights_weighted_intervals_equals_activity_selection(
        intervals in 0..=200_usize,
        seed in any::<u64>(),
    ) {
        let instance = generated(intervals, None, seed);
        let count = activity_selection::solve(&instance).unwrap().intervals.len();

        prop_assert_eq!(weighted_intervals::solve(&instance).value, count as i64);
    }
}
