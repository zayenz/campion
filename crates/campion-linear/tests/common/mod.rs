//! Checks shared by the test binaries.

use campion_linear::System;

/// Asserts that `reduced` has the shape of reduced rows: each row starts with
/// a positive pivot that no other row mentions, the rows are ordered by pivot,
/// and each row's coefficients have no common divisor.
pub fn assert_reduced_shape(reduced: &System) {
    let pivots: Vec<usize> = reduced
        .rows()
        .map(|row| {
            let &(pivot, coefficient) = row.terms.first().expect("a reduced row has a term");
            assert!(coefficient > 0, "the pivot of {row:?} is not positive");
            pivot
        })
        .collect();
    assert!(
        pivots.windows(2).all(|pair| pair[0] < pair[1]),
        "the rows are not ordered by distinct pivots: {pivots:?}"
    );
    for (index, row) in reduced.rows().enumerate() {
        assert!(row.terms.windows(2).all(|pair| pair[0].0 < pair[1].0));
        for &(column, _) in &row.terms[1..] {
            assert!(!pivots.contains(&column), "row {index} mentions the pivot {column}");
        }
        let divisor = row
            .terms
            .iter()
            .fold(0, |divisor, &(_, coefficient)| gcd(divisor, coefficient.unsigned_abs()));
        assert_eq!(divisor, 1, "the coefficients of row {index} have a common divisor");
    }
}

/// Returns whether `values`, indexed by column, satisfy every row of `system`.
pub fn satisfies(system: &System, values: &[i64]) -> bool {
    system.rows().all(|row| {
        let sum: i128 = row
            .terms
            .iter()
            .map(|&(column, coefficient)| i128::from(coefficient) * i128::from(values[column]))
            .sum();
        sum == i128::from(row.rhs)
    })
}

fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}
