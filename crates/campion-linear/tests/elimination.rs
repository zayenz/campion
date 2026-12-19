mod common;

use campion_linear::{
    CertificateOverflow, Elimination, EliminationWorkspace, Overflow, RowError, System, Violation, eliminate, explain,
};
use common::{assert_reduced_shape, satisfies};

type Rows<'a> = &'a [(&'a [(usize, i64)], i64)];

fn system(rows: Rows) -> System {
    let mut system = System::new();
    for &(terms, rhs) in rows {
        system.add_row(terms, rhs).unwrap();
    }
    system
}

/// Eliminates `rows` and returns the reduced rows, after checking their shape.
fn reduced(rows: Rows) -> System {
    match eliminate(&system(rows)) {
        Ok(Elimination::Reduced(reduced)) => {
            assert_reduced_shape(&reduced);
            reduced
        }
        other => panic!("expected reduced rows, got {other:?}"),
    }
}

fn outcome(rows: Rows) -> Result<Elimination, Overflow> {
    eliminate(&system(rows))
}

#[test]
fn offsets_and_a_midpoint_reduce_to_rows_over_the_free_column() {
    let rows = reduced(&[(&[(0, -1), (1, 1)], 4), (&[(0, -1), (1, -1), (2, 2)], 0)]);
    assert_eq!(rows, system(&[(&[(0, 1), (2, -1)], -2), (&[(1, 1), (2, -1)], 2)]));
    assert!(rows.rows().all(|row| row.fixing().is_none()));
    assert!(satisfies(&rows, &[1, 5, 3]));
}

#[test]
fn a_determined_system_fixes_every_column() {
    let rows = reduced(&[
        (&[(0, -1), (1, 1)], 4),
        (&[(0, -1), (1, -1), (2, 2)], 0),
        (&[(0, 1), (2, 1)], 8),
    ]);
    let fixings: Vec<_> = rows.rows().map(|row| row.fixing()).collect();
    assert_eq!(fixings, [Some((0, 3)), Some((1, 7)), Some((2, 5))]);
    assert!(satisfies(&rows, &[3, 7, 5]));
}

#[test]
fn an_empty_system_reduces_to_no_rows() {
    assert!(reduced(&[]).is_empty());
}

#[test]
fn a_row_of_no_terms_is_dropped_or_contradicts() {
    assert_eq!(reduced(&[(&[(0, 1)], 2), (&[], 0)]), system(&[(&[(0, 1)], 2)]));
    assert_eq!(
        outcome(&[(&[(0, 1)], 2), (&[], 5)]),
        Ok(Elimination::NoRationalSolution)
    );
}

#[test]
fn a_repeated_row_reduces_to_one_row() {
    let rows = reduced(&[(&[(0, 1), (1, 1)], 1), (&[(0, 1), (1, 1)], 1)]);
    assert_eq!(rows, system(&[(&[(0, 1), (1, 1)], 1)]));
}

#[test]
fn contradictory_rows_have_no_rational_solution() {
    assert_eq!(
        outcome(&[(&[(0, 1), (1, 1)], 1), (&[(0, 1), (1, 1)], 2)]),
        Ok(Elimination::NoRationalSolution)
    );
    assert_eq!(
        outcome(&[(&[(0, 1), (1, 1)], 1), (&[(0, 2), (1, 2)], 3)]),
        Ok(Elimination::NoRationalSolution)
    );
}

#[test]
fn a_coefficient_gcd_that_does_not_divide_the_rhs_has_no_integer_solution() {
    assert_eq!(outcome(&[(&[(0, 2), (1, 4)], 3)]), Ok(Elimination::NoIntegerSolution));
    // x + y = 0 and x − y = 1 combine into 2x = 1.
    assert_eq!(
        outcome(&[(&[(0, 1), (1, 1)], 0), (&[(0, 1), (1, -1)], 1)]),
        Ok(Elimination::NoIntegerSolution)
    );
}

#[test]
fn rows_are_divided_by_their_gcd_with_a_positive_pivot() {
    assert_eq!(reduced(&[(&[(0, 2), (1, 4)], 6)]), system(&[(&[(0, 1), (1, 2)], 3)]));
    assert_eq!(reduced(&[(&[(0, -2), (1, 4)], -6)]), system(&[(&[(0, 1), (1, -2)], 3)]));
}

#[test]
fn reduced_rows_keep_the_input_columns() {
    let rows = reduced(&[(&[(5, 1), (1000, 1)], 3), (&[(1000, 1), (70000, -1)], 1)]);
    assert_eq!(
        rows,
        system(&[(&[(5, 1), (70000, 1)], 2), (&[(1000, 1), (70000, -1)], 1)])
    );
}

#[test]
fn congruences_beyond_elimination_are_not_found() {
    // 2x + z = 0 needs z even and 2y + z = 1 needs z odd, but each row's
    // coefficients have gcd one.
    let rows = reduced(&[(&[(0, 2), (2, 1)], 0), (&[(1, 2), (2, 1)], 1)]);
    assert_eq!(rows.len(), 2);
}

#[test]
fn no_rational_solution_takes_precedence_over_no_integer_solution() {
    assert_eq!(
        outcome(&[(&[(0, 2)], 1), (&[], 1)]),
        Ok(Elimination::NoRationalSolution)
    );
}

#[test]
fn a_reduced_row_beyond_i64_overflows() {
    // x = 2^32 y and y = 2^32 z reduce to x = 2^64 z.
    let shift = 1 << 32;
    assert_eq!(
        outcome(&[(&[(0, 1), (1, -shift)], 0), (&[(1, 1), (2, -shift)], 0)]),
        Err(Overflow)
    );
}

#[test]
fn an_entry_beyond_i128_overflows() {
    // Three links of x[i] = 2^62 x[i + 1] reach 2^186 during elimination.
    let shift = 1 << 62;
    assert_eq!(
        outcome(&[
            (&[(0, 1), (1, -shift)], 0),
            (&[(1, 1), (2, -shift)], 0),
            (&[(2, 1), (3, -shift)], 0),
        ]),
        Err(Overflow)
    );
}

#[test]
fn invalid_rows_are_refused_without_changing_the_system() {
    let mut system = system(&[(&[(0, 1)], 1)]);
    let before = system.clone();
    assert_eq!(system.add_row(&[(1, 1), (0, 1)], 0), Err(RowError::UnsortedColumns));
    assert_eq!(system.add_row(&[(0, 1), (0, 1)], 0), Err(RowError::UnsortedColumns));
    assert_eq!(system.add_row(&[(0, 1), (1, 0)], 0), Err(RowError::ZeroCoefficient));
    assert_eq!(system, before);
}

#[test]
fn a_reused_workspace_agrees_with_the_free_function() {
    let large = system(&[
        (&[(0, -1), (1, 1)], 4),
        (&[(0, -1), (1, -1), (2, 2)], 0),
        (&[(2, 1), (3, 3)], 7),
        (&[(3, 2), (4, -1)], 1),
    ]);
    let small = system(&[(&[(0, 2), (1, 4)], 6)]);
    let mut workspace = EliminationWorkspace::new();
    for system in [&large, &small, &large] {
        assert_eq!(workspace.eliminate(system).map(owned), eliminate(system));
    }
}

/// Asserts that `rows` have no rational solution and returns the multipliers
/// that explain it, after checking them and their shape.
fn explained(rows: Rows) -> Vec<(usize, i64)> {
    let system = system(rows);
    assert_eq!(eliminate(&system), Ok(Elimination::NoRationalSolution));
    let multipliers = explain(&system)
        .expect("small systems do not overflow")
        .expect("the rows contradict");
    assert!(multipliers.windows(2).all(|pair| pair[0].0 < pair[1].0));
    assert!(multipliers.iter().all(|&(_, multiplier)| multiplier != 0));
    assert_eq!(system.check_multipliers(&multipliers), Ok(()));
    multipliers
}

#[test]
fn a_row_of_no_terms_is_its_own_explanation() {
    assert_eq!(explained(&[(&[], 2)]), [(0, 1)]);
}

#[test]
fn repeated_and_contradictory_rows_are_explained() {
    explained(&[(&[(0, 1), (1, 1)], 1), (&[(0, 1), (1, 1)], 1), (&[(0, 1), (1, 1)], 2)]);
    explained(&[(&[(0, 1), (1, 1)], 1), (&[(0, 2), (1, 2)], 3)]);
}

#[test]
fn a_contradiction_after_gcd_divisions_is_explained() {
    // The pivot row 2x + 4y = 6 is divided by two.
    explained(&[(&[(0, 2), (1, 4)], 6), (&[(0, 1), (1, 2)], 4)]);
    // Clearing x from 3x + 3y = 3 scales it by two, then divides 3y = 6 by
    // three; x + y = 7 contradicts the solution x = −1, y = 2.
    explained(&[(&[(0, 2), (1, 1)], 0), (&[(0, 3), (1, 3)], 3), (&[(0, 1), (1, 1)], 7)]);
}

#[test]
fn multipliers_beyond_i64_overflow_but_the_answer_stands() {
    // x = 2^40 y, y = 2^40 z and z = 0 force x = 0, so x = 1 contradicts them,
    // but only with the multiplier 2^80 on z = 0. The rows stay within i128.
    let shift = 1 << 40;
    let system = system(&[
        (&[(0, 1), (1, -shift)], 0),
        (&[(1, 1), (2, -shift)], 0),
        (&[(2, 1)], 0),
        (&[(0, 1)], 1),
    ]);
    let mut workspace = EliminationWorkspace::new();
    assert_eq!(workspace.eliminate(&system), Ok(Elimination::NoRationalSolution));
    assert_eq!(workspace.explain(&system), Err(CertificateOverflow));
    assert_eq!(workspace.eliminate(&system), Ok(Elimination::NoRationalSolution));
}

#[test]
fn a_consistent_system_has_no_explanation() {
    assert_eq!(explain(&system(&[(&[(0, 1), (1, 1)], 1)])), Ok(None));
    assert_eq!(explain(&system(&[(&[(0, 2), (1, 4)], 3)])), Ok(None));
}

#[test]
fn tampered_multipliers_are_refused() {
    let contradiction = system(&[(&[(0, 1), (1, 1)], 1), (&[(0, 1), (1, 1)], 2)]);
    assert_eq!(contradiction.check_multipliers(&[(0, -1), (1, 1)]), Ok(()));
    assert_eq!(
        contradiction.check_multipliers(&[(0, -2), (1, 1)]),
        Err(Violation::NonzeroCoefficient { column: 0 })
    );
    assert_eq!(
        contradiction.check_multipliers(&[(0, -1), (2, 1)]),
        Err(Violation::UnknownRow { row: 2 })
    );
    let repeated = system(&[(&[(0, 1), (1, 1)], 1), (&[(0, 1), (1, 1)], 1)]);
    assert_eq!(repeated.check_multipliers(&[(0, 1), (1, -1)]), Err(Violation::ZeroRhs));
    let large = system(&[(&[(0, i64::MAX)], 0), (&[(0, i64::MAX)], 0), (&[(0, i64::MAX)], 0)]);
    assert_eq!(
        large.check_multipliers(&[(0, i64::MAX), (1, i64::MAX), (2, i64::MAX)]),
        Err(Violation::Range)
    );
}

#[test]
fn a_reused_workspace_explains_as_the_free_function_does() {
    let large = system(&[
        (&[(0, -1), (1, 1)], 4),
        (&[(0, -1), (1, -1), (2, 2)], 0),
        (&[(2, 1), (3, 3)], 7),
        (&[(3, 2), (4, -1)], 1),
        (&[(0, 1), (4, 1)], 1),
        (&[(0, 1), (4, 1)], 2),
    ]);
    let small = system(&[(&[(0, 2), (1, 4)], 6), (&[(0, 1), (1, 2)], 4)]);
    let consistent = system(&[(&[(0, 2), (1, 4)], 6)]);
    let mut workspace = EliminationWorkspace::new();
    for system in [&large, &small, &consistent, &large] {
        assert_eq!(
            workspace.explain(system).map(|found| found.map(<[_]>::to_vec)),
            explain(system)
        );
    }
}

/// Returns `outcome` with its reduced rows owned, as `eliminate` returns them.
fn owned(outcome: Elimination<&System>) -> Elimination {
    match outcome {
        Elimination::Reduced(reduced) => Elimination::Reduced(reduced.clone()),
        Elimination::NoRationalSolution => Elimination::NoRationalSolution,
        Elimination::NoIntegerSolution => Elimination::NoIntegerSolution,
    }
}
