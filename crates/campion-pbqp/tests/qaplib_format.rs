//! The QAPLIB format through its public API. The expected costs come from the
//! QAPLIB objective, the sum over all i and j of `a_ij·b_p(i)p(j)`, worked out
//! here from the fixture's matrices.

use campion_core::{Limits, Outcome, SolutionChecker};
use campion_pbqp::formats::ReadErrorKind;
use campion_pbqp::formats::qaplib::{read, read_solution};
use campion_pbqp::{Instance, brute_force};

const FIXTURE: &[u8] = include_bytes!("fixtures/tiny.dat");
const FIXTURE_SOLUTION: &[u8] = include_bytes!("fixtures/tiny.sln");

/// The fixture's flow A and distance B. Both are asymmetric and have nonzero
/// diagonal entries, so a swapped matrix or index changes some cost.
const FLOW: [[i64; 3]; 3] = [[0, 2, 1], [4, 1, 0], [3, 0, 0]];
const DISTANCE: [[i64; 3]; 3] = [[0, 5, 2], [5, 3, 7], [1, 7, 0]];

fn objective(locations: &[usize]) -> i64 {
    let mut sum = 0;
    for (i, &k) in locations.iter().enumerate() {
        for (j, &l) in locations.iter().enumerate() {
            sum += FLOW[i][j] * DISTANCE[k][l];
        }
    }
    sum
}

#[test]
fn the_solution_file_checks_and_is_optimal() {
    let instance: Instance<i64> = read(FIXTURE).unwrap();
    let solution = read_solution::<i64>(FIXTURE_SOLUTION).unwrap();

    assert_eq!(solution.assignment(), &vec![0, 2, 1]);
    assert_eq!(solution.cost(), 28);
    assert_eq!(instance.check(&solution), Ok(()));
    let Outcome::Optimal { solution: optimum, .. } = brute_force::solve(&instance, Limits::default()).unwrap().outcome
    else {
        panic!("the fixture has a solution");
    };
    assert_eq!(optimum.cost(), 28);
}

#[test]
fn every_permutation_costs_its_objective() {
    let instance: Instance<i64> = read(FIXTURE).unwrap();
    for permutation in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
        let expected = objective(&permutation);
        assert_eq!(
            instance.recompute_cost(&permutation.to_vec()),
            Ok(expected),
            "{permutation:?}"
        );
    }
}

#[test]
fn two_facilities_cannot_share_a_location() {
    let instance: Instance<i64> = read(FIXTURE).unwrap();
    for assignment in [[0, 0, 1], [2, 1, 2], [1, 1, 1]] {
        assert!(instance.recompute_cost(&assignment.to_vec()).is_err(), "{assignment:?}");
    }
}

#[test]
fn rows_may_wrap_across_lines() {
    let wrapped = b"3 0 2\n1 4 1 0 3 0 0\n0 5 2 5 3 7 1 7\n0";
    let instance: Instance<i64> = read(wrapped).unwrap();
    assert_eq!(instance.recompute_cost(&vec![0, 2, 1]), Ok(28));
}

#[test]
fn costs_beyond_i64_are_refused() {
    let large = i64::MAX / 2;
    let file = format!("2\n0 {large}\n0 0\n0 3\n3 0\n");
    let error = read::<i64>(file.as_bytes()).unwrap_err();
    assert!(matches!(error.kind, ReadErrorKind::CostOutOfRange { .. }), "{error:?}");
}

#[test]
fn a_wrong_solution_cost_fails_the_check() {
    let instance: Instance<i64> = read(FIXTURE).unwrap();
    let solution = read_solution::<i64>(b"3 29\n1 3 2\n").unwrap();
    assert!(instance.check(&solution).is_err());
}
