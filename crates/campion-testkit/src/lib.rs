//! Test helpers shared by the Campion families. This crate is unpublished and
//! only for development.
//!
//! Each family keeps its own instance generators and oracle. This crate holds
//! what does not depend on a family: the proptest configuration, the
//! differential checks between a solver, its oracle and its checker, the
//! salted permutations of metamorphic tests, an allocator that counts, and
//! the inputs that check a reader never panics.
//!
//! # Replaying a property test
//!
//! Start every `proptest!` block with
//! `#![proptest_config(campion_testkit::property_config())]`. A failing test
//! then prints a line such as `cc 11e57c75…` and saves it in a
//! `.proptest-regressions` file beside the test's source file. That line is
//! the seed of the failing case, and the next run tries the seeds in the file
//! first, so running the test again replays the failure. To replay a failure
//! from CI, add its line to that file. Commit the file only to keep a defect
//! that you have fixed from coming back.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::fmt::Debug;

use campion_core::{Outcome, SolutionChecker, Status};
use campion_random::SplitMix64;
use proptest::test_runner::{Config, FileFailurePersistence};

mod reader_inputs;

pub use reader_inputs::reader_inputs;

/// Returns the configuration of a property test, which saves failures beside
/// the test's source file.
///
/// Proptest's default looks for a `lib.rs` above the source file, which a
/// crate's `tests` directory does not have, so it warns on every failure.
pub fn property_config() -> Config {
    Config {
        failure_persistence: Some(Box::new(FileFailurePersistence::WithSource("proptest-regressions"))),
        ..Config::default()
    }
}

/// Returns the optimum that a complete solve proved, or `None` if it proved
/// the model infeasible.
///
/// Panics if `model` rejects the solution, or if the solve ended without a
/// proof.
pub fn proven_optimum<M, W>(model: &M, outcome: &Outcome<M::Cost, M::Assignment, W>) -> Option<M::Cost>
where
    M: SolutionChecker,
    M::Violation: Debug,
{
    match outcome {
        Outcome::Optimal { solution, .. } => {
            model.check(solution).unwrap();
            Some(solution.cost())
        }
        Outcome::Infeasible => None,
        outcome => panic!("a complete solve ended with {:?}", outcome.status()),
    }
}

/// Returns the best cost, in the model's direction, that `model` gives any of
/// `assignments`, or `None` if it rejects them all. Given every assignment,
/// this is an optimum that no solver took part in.
pub fn best_accepted_cost<M: SolutionChecker>(model: &M, assignments: &[M::Assignment]) -> Option<M::Cost> {
    let direction = model.direction();
    assignments
        .iter()
        .filter_map(|assignment| model.recompute_cost(assignment).ok())
        .reduce(|best, cost| {
            if direction.is_better(cost.clone(), best.clone()) {
                cost
            } else {
                best
            }
        })
}

/// Asserts that a possibly limited solve claims nothing that contradicts the
/// known `optimum`, in the model's direction: `model` accepts its solution,
/// which is no better than the optimum; a claim of optimality has the
/// optimum's cost; a claim of infeasibility means there is no optimum; and
/// every bound, whatever the outcome, is no better than the optimum. A
/// witness is family-specific, so this leaves it to the family's checks.
pub fn assert_claims_hold<M, W>(model: &M, outcome: &Outcome<M::Cost, M::Assignment, W>, optimum: Option<M::Cost>)
where
    M: SolutionChecker,
    M::Violation: Debug,
{
    let direction = model.direction();
    if let Some(solution) = outcome.solution() {
        model.check(solution).unwrap();
        let optimum = optimum.as_ref().expect("a model with a solution has an optimum");
        assert!(
            !direction.is_better(solution.cost(), optimum.clone()),
            "solution {:?} beats the optimum {optimum:?}",
            solution.cost()
        );
    }
    match outcome.status() {
        Status::Optimal => assert_eq!(outcome.bound(), optimum.clone()),
        Status::Infeasible => assert!(optimum.is_none(), "a model with an optimum is claimed infeasible"),
        Status::Feasible | Status::Unknown => {}
    }
    if let (Some(bound), Some(optimum)) = (outcome.bound(), optimum) {
        assert!(
            !direction.is_better(optimum.clone(), bound.clone()),
            "bound {bound:?} passes the optimum {optimum:?}"
        );
    }
}

/// Returns `0..len` in an order that depends on `salt`.
pub fn shuffled(len: usize, salt: u64) -> Vec<usize> {
    let mut order: Vec<usize> = (0..len).collect();
    order.sort_by_key(|&index| scrambled(salt, index));
    order
}

/// Returns the number at `index` in the SplitMix64 stream seeded with `salt`,
/// the generator of the families' instance generators. A test can derive any
/// number of choices from the one salt that proptest shrinks and prints.
pub fn scrambled(salt: u64, index: usize) -> u64 {
    let mut random = SplitMix64::new(salt);
    random.skip(index as u64);
    random.next_u64()
}

thread_local! {
    // A constant initialiser and a type without a destructor keep this free of
    // allocation, which the allocator below depends on.
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

/// A global allocator that counts the allocations of each thread, so that
/// parallel tests do not disturb each other. It leaves the work to [`System`].
///
/// A test binary installs it with `#[global_allocator]` on a static of this
/// type, and measures with [`allocations_in`].
pub struct CountingAllocator;

// SAFETY: Each method passes its arguments on to `System` unchanged, so it
// keeps the contract of `System`. Counting neither allocates nor panics.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count_allocation();
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count_allocation();
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count_allocation();
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

/// Adds one to this thread's count, or does nothing if the thread is being
/// torn down and its count is gone.
fn count_allocation() {
    let _ = ALLOCATIONS.try_with(|count| count.set(count.get().wrapping_add(1)));
}

/// Returns how many times `block` allocated or reallocated on this thread.
///
/// The answer is always zero unless the test binary installed
/// [`CountingAllocator`].
pub fn allocations_in(block: impl FnOnce()) -> usize {
    let before = ALLOCATIONS.get();
    block();
    ALLOCATIONS.get().wrapping_sub(before)
}
