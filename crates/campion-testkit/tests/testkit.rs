//! The helpers against a model of a few priced choices.

use std::cell::RefCell;
use std::fs;
use std::hint::{black_box, spin_loop};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use campion_core::{Outcome, Solution, SolutionChecker};
use campion_testkit::{
    CountingAllocator, allocations_in, assert_claims_hold, lowest_accepted_cost, property_config, proven_optimum,
    scrambled, shuffled,
};
use proptest::prelude::*;
use proptest::test_runner::{TestCaseError, TestRunner};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

/// The cost of each choice, or `None` if it is forbidden.
struct Choices(Vec<Option<i64>>);

impl SolutionChecker for Choices {
    type Cost = i64;
    type Assignment = usize;
    type Violation = &'static str;

    fn recompute_cost(&self, assignment: &usize) -> Result<i64, &'static str> {
        self.0[*assignment].ok_or("forbidden")
    }
}

fn choices() -> Choices {
    Choices(vec![Some(5), None, Some(2)])
}

fn optimal(assignment: usize, cost: i64) -> Outcome<i64, usize> {
    Outcome::Optimal(Solution::new(assignment, cost).unwrap())
}

fn feasible(assignment: usize, cost: i64) -> Outcome<i64, usize> {
    Outcome::Feasible {
        solution: Solution::new(assignment, cost).unwrap(),
        lower_bound: None,
    }
}

#[test]
fn proven_optimum_is_the_checked_cost() {
    assert_eq!(proven_optimum(&choices(), &optimal(2, 2)), Some(2));
    assert_eq!(proven_optimum(&choices(), &Outcome::Infeasible), None);
}

#[test]
#[should_panic(expected = "WrongCost")]
fn proven_optimum_refuses_a_wrong_cost() {
    proven_optimum(&choices(), &optimal(2, 1));
}

#[test]
#[should_panic(expected = "ended with Feasible")]
fn proven_optimum_refuses_a_solve_without_a_proof() {
    proven_optimum(&choices(), &feasible(2, 2));
}

#[test]
fn lowest_accepted_cost_skips_rejected_assignments() {
    assert_eq!(lowest_accepted_cost(&choices(), &[0, 1, 2]), Some(2));
    assert_eq!(lowest_accepted_cost(&choices(), &[1]), None);
}

#[test]
fn claims_at_or_above_the_optimum_hold() {
    assert_claims_hold(&choices(), &feasible(0, 5), Some(2));
    assert_claims_hold(&choices(), &optimal(2, 2), Some(2));
    assert_claims_hold(&choices(), &Outcome::Unknown { lower_bound: None }, None);
}

#[test]
#[should_panic(expected = "optimum.unwrap() <= solution.cost()")]
fn a_solution_below_the_optimum_fails() {
    assert_claims_hold(&choices(), &feasible(2, 2), Some(3));
}

#[test]
#[should_panic(expected = "left == right")]
fn a_false_claim_of_optimality_fails() {
    assert_claims_hold(&choices(), &optimal(0, 5), Some(2));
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
