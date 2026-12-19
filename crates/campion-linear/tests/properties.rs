//! Property tests on small random systems, checked against an exact rational
//! rank and against every integer point of a small box.

mod common;

use campion_linear::{Elimination, EliminationWorkspace, System, eliminate, explain};
use campion_testkit::shuffled;
use common::{assert_reduced_shape, satisfies};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::Zero;
use proptest::collection::vec;
use proptest::prelude::*;

/// The box of integer points checked in each column: `-BOX..=BOX`.
const BOX: i64 = 3;

/// A system's dense rows: the coefficient of each column, then the
/// right-hand side.
type DenseRows = Vec<(Vec<i64>, i64)>;

fn dense_rows() -> impl Strategy<Value = DenseRows> {
    (1usize..=4).prop_flat_map(|columns| vec((vec(-3i64..=3, columns), -6i64..=6), 0..=5))
}

/// Returns dense rows that have no rational solution: random rows followed by
/// a combination of them with small integer weights, whose right-hand side is
/// shifted away from the combination's.
fn inconsistent_rows() -> impl Strategy<Value = DenseRows> {
    dense_rows().prop_flat_map(|rows| {
        let weights = vec(-3i64..=3, rows.len());
        let shift = prop_oneof![-5i64..=-1, 1i64..=5];
        (Just(rows), weights, shift).prop_map(|(mut rows, weights, shift)| {
            let columns = rows.first().map_or(0, |(coefficients, _)| coefficients.len());
            let mut combined = (vec![0; columns], shift);
            for ((coefficients, rhs), weight) in rows.iter().zip(&weights) {
                for (sum, coefficient) in combined.0.iter_mut().zip(coefficients) {
                    *sum += weight * coefficient;
                }
                combined.1 += weight * rhs;
            }
            rows.push(combined);
            rows
        })
    })
}

fn system(rows: &[(Vec<i64>, i64)]) -> System {
    let mut system = System::new();
    for (coefficients, rhs) in rows {
        let terms: Vec<(usize, i64)> = coefficients
            .iter()
            .copied()
            .enumerate()
            .filter(|&(_, coefficient)| coefficient != 0)
            .collect();
        system.add_row(&terms, *rhs).unwrap();
    }
    system
}

/// Returns the rank over the rationals of `rows`, each a list of entries.
fn rank(rows: impl IntoIterator<Item = Vec<i64>>) -> usize {
    let mut rows: Vec<Vec<BigRational>> = rows
        .into_iter()
        .map(|row| {
            row.into_iter()
                .map(|entry| BigRational::from(BigInt::from(entry)))
                .collect()
        })
        .collect();
    let width = rows.first().map_or(0, Vec::len);
    let mut rank = 0;
    for column in 0..width {
        let Some(found) = (rank..rows.len()).find(|&row| !rows[row][column].is_zero()) else {
            continue;
        };
        rows.swap(rank, found);
        let pivot = rows[rank].clone();
        for row in rows.iter_mut().skip(rank + 1) {
            let factor = &row[column] / &pivot[column];
            for (entry, pivot_entry) in row.iter_mut().zip(&pivot) {
                *entry -= &factor * pivot_entry;
            }
        }
        rank += 1;
    }
    rank
}

/// Returns every point of the box in `columns` dimensions.
fn box_points(columns: usize) -> Vec<Vec<i64>> {
    (0..columns).fold(vec![Vec::new()], |points, _| {
        points
            .iter()
            .flat_map(|point| {
                (-BOX..=BOX).map(move |value| {
                    let mut extended = point.clone();
                    extended.push(value);
                    extended
                })
            })
            .collect()
    })
}

/// Asserts that the explanation of `input`, which has no rational solution,
/// passes the check and has strictly increasing rows and nonzero multipliers.
fn assert_explained(input: &System) {
    let multipliers = explain(input)
        .expect("small systems do not overflow")
        .expect("the system has no rational solution");
    assert!(multipliers.windows(2).all(|pair| pair[0].0 < pair[1].0));
    assert!(multipliers.iter().all(|&(_, multiplier)| multiplier != 0));
    assert_eq!(input.check_multipliers(&multipliers), Ok(()));
}

/// Returns `outcome` with its reduced rows owned, as `eliminate` returns them.
fn owned(outcome: Elimination<&System>) -> Elimination {
    match outcome {
        Elimination::Reduced(reduced) => Elimination::Reduced(reduced.clone()),
        Elimination::NoRationalSolution => Elimination::NoRationalSolution,
        Elimination::NoIntegerSolution => Elimination::NoIntegerSolution,
    }
}

proptest! {
    #![proptest_config(campion_testkit::property_config())]

    #[test]
    fn outcomes_agree_with_ranks_and_box_solutions(rows in dense_rows()) {
        let columns = rows.first().map_or(0, |(coefficients, _)| coefficients.len());
        let input = system(&rows);
        let coefficient_rank = rank(rows.iter().map(|(coefficients, _)| coefficients.clone()));
        let augmented_rank = rank(rows.iter().map(|(coefficients, rhs)| {
            let mut augmented = coefficients.clone();
            augmented.push(*rhs);
            augmented
        }));
        match eliminate(&input).expect("small systems do not overflow") {
            Elimination::Reduced(reduced) => {
                assert_reduced_shape(&reduced);
                prop_assert_eq!(reduced.len(), coefficient_rank);
                prop_assert_eq!(coefficient_rank, augmented_rank);
                for point in box_points(columns) {
                    prop_assert_eq!(satisfies(&input, &point), satisfies(&reduced, &point), "at {:?}", point);
                }
                prop_assert_eq!(explain(&input), Ok(None));
            }
            Elimination::NoRationalSolution => {
                prop_assert!(coefficient_rank < augmented_rank);
                assert_explained(&input);
            }
            Elimination::NoIntegerSolution => {
                prop_assert_eq!(coefficient_rank, augmented_rank);
                prop_assert!(box_points(columns).iter().all(|point| !satisfies(&input, point)));
                prop_assert_eq!(explain(&input), Ok(None));
            }
        }
    }

    #[test]
    fn multipliers_of_an_inconsistent_system_pass_the_check(rows in inconsistent_rows()) {
        let input = system(&rows);
        prop_assert_eq!(eliminate(&input), Ok(Elimination::NoRationalSolution));
        assert_explained(&input);
    }

    #[test]
    fn row_order_does_not_change_the_outcome(rows in dense_rows(), salt in any::<u64>()) {
        let permuted: DenseRows = shuffled(rows.len(), salt).into_iter().map(|index| rows[index].clone()).collect();
        prop_assert_eq!(eliminate(&system(&permuted)), eliminate(&system(&rows)));
    }

    #[test]
    fn a_reused_workspace_agrees_with_the_free_function(systems in vec(dense_rows(), 1..=4)) {
        let mut workspace = EliminationWorkspace::new();
        for rows in &systems {
            let input = system(rows);
            prop_assert_eq!(workspace.eliminate(&input).map(owned), eliminate(&input));
        }
    }
}
