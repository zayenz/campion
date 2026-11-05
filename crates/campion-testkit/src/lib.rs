//! Test helpers shared by the Campion families. This crate is unpublished and
//! only for development.
//!
//! Each family keeps its own instance generators and oracle. This crate holds
//! what does not depend on a family: the proptest configuration, the
//! differential checks between a solver, its oracle and its checker, and the
//! salted permutations of metamorphic tests.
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

use std::fmt::Debug;

use campion_core::{Outcome, SolutionChecker, Status};
use proptest::test_runner::{Config, FileFailurePersistence};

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
pub fn proven_optimum<M>(model: &M, outcome: &Outcome<M::Cost, M::Assignment>) -> Option<M::Cost>
where
    M: SolutionChecker,
    M::Violation: Debug,
{
    match outcome {
        Outcome::Optimal(solution) => {
            model.check(solution).unwrap();
            Some(solution.cost())
        }
        Outcome::Infeasible => None,
        outcome => panic!("a complete solve ended with {:?}", outcome.status()),
    }
}

/// Returns the lowest cost that `model` gives any of `assignments`, or `None`
/// if it rejects them all. Given every assignment, this is an optimum that no
/// solver took part in.
pub fn lowest_accepted_cost<M: SolutionChecker>(model: &M, assignments: &[M::Assignment]) -> Option<M::Cost> {
    assignments
        .iter()
        .filter_map(|assignment| model.recompute_cost(assignment).ok())
        .reduce(|lowest, cost| if cost < lowest { cost } else { lowest })
}

/// Asserts that a possibly limited solve claims nothing that contradicts the
/// known `optimum`: `model` accepts its solution, which costs no less than the
/// optimum, and a claim of optimality has the optimum as its bound.
pub fn assert_claims_hold<M>(model: &M, outcome: &Outcome<M::Cost, M::Assignment>, optimum: Option<M::Cost>)
where
    M: SolutionChecker,
    M::Violation: Debug,
{
    if let Some(solution) = outcome.solution() {
        model.check(solution).unwrap();
        assert!(optimum.unwrap() <= solution.cost());
    }
    if outcome.status() == Status::Optimal {
        assert_eq!(outcome.lower_bound(), optimum);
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
    let mut mixed = salt.wrapping_add((index as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    mixed ^ (mixed >> 31)
}
