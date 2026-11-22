//! The helpers against a model of a few priced choices.

use std::cell::RefCell;
use std::fs;
use std::hint::{black_box, spin_loop};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use campion_core::{Bound, Direction, Outcome, Solution, SolutionChecker};
use campion_testkit::{
    CountingAllocator, allocations_in, assert_claims_hold, best_accepted_cost, property_config, proven_optimum,
    scrambled, shuffled,
};
use proptest::prelude::*;
use proptest::test_runner::{TestCaseError, TestRunner};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

/// A model of priced choices, which picks one choice and runs in `direction`.
struct Choices {
    /// The cost of each choice, or `None` if it is forbidden.
    costs: Vec<Option<i64>>,
    direction: Direction,
}

impl SolutionChecker for Choices {
    type Cost = i64;
    type Assignment = usize;
    type Violation = &'static str;

    fn direction(&self) -> Direction {
        self.direction
    }

    fn recompute_cost(&self, assignment: &usize) -> Result<i64, &'static str> {
        self.costs[*assignment].ok_or("forbidden")
    }
}

/// Choices of cost 5, forbidden and 2, whose optimum is 2 when minimising and 5
/// when maximising.
fn choices() -> Choices {
    Choices {
        costs: vec![Some(5), None, Some(2)],
        direction: Direction::Minimise,
    }
}

fn maximised_choices() -> Choices {
    Choices {
        direction: Direction::Maximise,
        ..choices()
    }
}

fn optimal(assignment: usize, cost: i64) -> Outcome<i64, usize> {
    Outcome::Optimal {
        solution: Solution::new(assignment, cost).unwrap(),
        witness: (),
    }
}

fn feasible(assignment: usize, cost: i64, bound: Option<i64>) -> Outcome<i64, usize> {
    Outcome::Feasible {
        solution: Solution::new(assignment, cost).unwrap(),
        bound: bound.map(Bound::from),
    }
}

fn unknown(bound: Option<i64>) -> Outcome<i64, usize> {
    Outcome::Unknown {
        bound: bound.map(Bound::from),
    }
}

fn infeasible() -> Outcome<i64, usize> {
    Outcome::Infeasible
}

#[test]
fn proven_optimum_is_the_checked_cost() {
    assert_eq!(proven_optimum(&choices(), &optimal(2, 2)), Some(2));
    assert_eq!(proven_optimum(&choices(), &infeasible()), None);
}

#[test]
#[should_panic(expected = "WrongCost")]
fn proven_optimum_refuses_a_wrong_cost() {
    proven_optimum(&choices(), &optimal(2, 1));
}

#[test]
#[should_panic(expected = "ended with Feasible")]
fn proven_optimum_refuses_a_solve_without_a_proof() {
    proven_optimum(&choices(), &feasible(2, 2, None));
}

#[test]
fn best_accepted_cost_skips_rejected_assignments_in_either_direction() {
    assert_eq!(best_accepted_cost(&choices(), &[0, 1, 2]), Some(2));
    assert_eq!(best_accepted_cost(&maximised_choices(), &[0, 1, 2]), Some(5));
    assert_eq!(best_accepted_cost(&choices(), &[1]), None);
}

#[test]
fn claims_no_better_than_the_optimum_hold() {
    assert_claims_hold(&choices(), &feasible(0, 5, Some(1)), Some(2));
    assert_claims_hold(&choices(), &optimal(2, 2), Some(2));
    assert_claims_hold(&choices(), &unknown(Some(2)), Some(2));
    assert_claims_hold(&choices(), &unknown(None), None);
    assert_claims_hold(&maximised_choices(), &feasible(2, 2, Some(7)), Some(5));
    assert_claims_hold(&maximised_choices(), &optimal(0, 5), Some(5));
}

#[test]
#[should_panic(expected = "beats the optimum")]
fn a_solution_better_than_the_optimum_fails() {
    assert_claims_hold(&choices(), &feasible(2, 2, None), Some(3));
}

#[test]
#[should_panic(expected = "beats the optimum")]
fn a_maximised_solution_above_the_optimum_fails() {
    assert_claims_hold(&maximised_choices(), &feasible(0, 5, None), Some(2));
}

#[test]
#[should_panic(expected = "left == right")]
fn a_false_claim_of_optimality_fails() {
    assert_claims_hold(&choices(), &optimal(0, 5), Some(2));
}

#[test]
#[should_panic(expected = "claimed infeasible")]
fn a_false_claim_of_infeasibility_fails() {
    assert_claims_hold(&choices(), &infeasible(), Some(2));
}

#[test]
#[should_panic(expected = "passes the optimum")]
fn a_feasible_lower_bound_above_the_optimum_fails() {
    assert_claims_hold(&choices(), &feasible(0, 5, Some(3)), Some(2));
}

#[test]
#[should_panic(expected = "passes the optimum")]
fn an_unknown_upper_bound_below_the_optimum_fails() {
    assert_claims_hold(&maximised_choices(), &unknown(Some(4)), Some(5));
}

#[test]
fn a_salt_repeats_its_permutation() {
    let mut order = shuffled(20, 7);
    assert_eq!(order, shuffled(20, 7));
    assert_ne!(order, shuffled(20, 8));
    order.sort();
    assert_eq!(order, (0..20).collect::<Vec<_>>());
}

#[test]
fn scrambled_follows_the_random_stream_of_the_generators() {
    assert_eq!(scrambled(1234567, 0), 6457827717110365317);
    assert_eq!(scrambled(1234567, 1), 3203168211198807973);
}

/// Runs a property that fails on odd numbers and returns the values it tried.
fn values_tried(source_file: &'static str) -> Vec<u64> {
    let config = ProptestConfig {
        source_file: Some(source_file),
        ..property_config()
    };
    let tried = RefCell::new(vec![]);
    let result = TestRunner::new(config).run(&any::<u64>(), |value| {
        tried.borrow_mut().push(value);
        if value % 2 == 1 {
            return Err(TestCaseError::fail("odd"));
        }
        Ok(())
    });
    assert!(result.is_err());
    tried.into_inner()
}

#[test]
fn a_saved_failure_is_tried_first_on_the_next_run() {
    const SOURCE: &str = concat!(env!("CARGO_TARGET_TMPDIR"), "/saved_failure.rs");
    let saved = Path::new(SOURCE).with_extension("proptest-regressions");
    let _ = fs::remove_file(&saved);

    let first_failure = *values_tried(SOURCE).iter().find(|value| *value % 2 == 1).unwrap();

    assert!(saved.is_file());
    assert_eq!(values_tried(SOURCE)[0], first_failure);
}

#[test]
fn a_block_that_allocates_is_counted() {
    let allocations = allocations_in(|| {
        let mut values = black_box(vec![0_u8; 8]);
        values.reserve(64);
        black_box(values);
    });
    assert_eq!(allocations, 2);
}

#[test]
fn a_block_that_only_reads_counts_nothing() {
    let values: Vec<i32> = (1..=3).collect();
    let allocations = allocations_in(|| {
        black_box(values.iter().sum::<i32>());
    });
    assert_eq!(allocations, 0);
}

#[test]
fn another_threads_allocations_do_not_count() {
    let started = AtomicBool::new(false);
    let finished = AtomicBool::new(false);
    thread::scope(|scope| {
        // The thread exists before the measurement, as spawning allocates. The
        // flags are atomics because a lock may allocate on first use.
        let worker = scope.spawn(|| {
            while !started.load(Ordering::Acquire) {
                spin_loop();
            }
            let allocations = allocations_in(|| drop(black_box(Box::new(1))));
            finished.store(true, Ordering::Release);
            allocations
        });
        let allocations = allocations_in(|| {
            started.store(true, Ordering::Release);
            while !finished.load(Ordering::Acquire) {
                spin_loop();
            }
        });
        assert_eq!(allocations, 0);
        assert_eq!(worker.join().unwrap(), 1);
    });
}
