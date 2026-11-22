//! The fixed-interval model and its checker, activity selection and weighted
//! interval scheduling against subset enumeration and each other.

use campion_core::{CheckError, Solution, SolutionChecker};
use campion_machine_scheduling::activity_selection::{self, NonUnitWeight};
use campion_machine_scheduling::generators::{IntervalParameters, generate_intervals};
use campion_machine_scheduling::intervals::{
    Interval, IntervalError, IntervalId, IntervalInstance, SelectionViolation,
};
use campion_machine_scheduling::weighted_intervals;
use proptest::prelude::*;

fn unit(start: i64, end: i64) -> Interval {
    Interval { start, end, weight: 1 }
}

fn ids(indices: &[usize]) -> Vec<IntervalId> {
    indices.iter().copied().map(IntervalId::new).collect()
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

#[test]
fn weighted_interval_scheduling_prefers_the_heavier_intervals() {
    let weights = [2, 4, 4, 7, 2, 1, 6, 3];
    let unweighted = activities();
    let intervals = unweighted.intervals().iter().zip(weights);
    let weighted = intervals
        .map(|(&interval, weight)| Interval { weight, ..interval })
        .collect();
    let instance = IntervalInstance::new(weighted).unwrap();
    let selection = weighted_intervals::solve(&instance);

    assert_eq!(selection.intervals, ids(&[1, 3, 7]));
    assert_eq!(selection.value, 14);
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

proptest! {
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
    fn with_unit_weights_weighted_intervals_equals_activity_selection(
        intervals in 0..=200_usize,
        seed in any::<u64>(),
    ) {
        let instance = generated(intervals, None, seed);
        let count = activity_selection::solve(&instance).unwrap().intervals.len();

        prop_assert_eq!(weighted_intervals::solve(&instance).value, count as i64);
    }
}
