//! Guards the running time on a system shaped like Advent of Code 2026 day 7
//! part 2: about 750 variables tied together by offsets and midpoints.

mod common;

use std::time::{Duration, Instant};

use campion_linear::{Elimination, System, eliminate};
use campion_random::SplitMix64;
use campion_testkit::shuffled;
use common::{assert_reduced_shape, satisfies};

const VARIABLES: usize = 750;
/// The variables defined by no equation, with a planted value each.
const ROOTS: usize = 100;
/// Every this many roots, one is fixed by an equation `x = v`.
const FIXED_ROOT_STEP: usize = 10;
/// The chance, out of 100, that a variable is a midpoint rather than an
/// offset.
const MIDPOINT_PERCENT: u64 = 30;
const SEED: u64 = 7;

/// Returns a system of offsets `y - x = d` and midpoints `2z - x - y = 0` with
/// a planted integer solution, indexed by column. Each variable after the roots
/// is defined by one equation over earlier ones, so the equations are
/// independent. Columns and rows are shuffled, so that elimination meets them
/// in no helpful order.
fn day7_shaped(seed: u64) -> (System, Vec<i64>) {
    let mut random = SplitMix64::new(seed);
    let mut planted: Vec<i64> = Vec::with_capacity(VARIABLES);
    let mut equations: Vec<(Vec<(usize, i64)>, i64)> = Vec::new();
    for variable in 0..VARIABLES {
        if variable < ROOTS {
            let value = random.below(2001) as i64 - 1000;
            if variable % FIXED_ROOT_STEP == 0 {
                equations.push((vec![(variable, 1)], value));
            }
            planted.push(value);
            continue;
        }
        let first = random.below(variable as u64) as usize;
        let second = random.below(variable as u64) as usize;
        let sum = planted[first] + planted[second];
        if random.below(100) < MIDPOINT_PERCENT && first != second && sum % 2 == 0 {
            equations.push((vec![(first, -1), (second, -1), (variable, 2)], 0));
            planted.push(sum / 2);
        } else {
            let offset = random.below(101) as i64 - 50;
            equations.push((vec![(first, -1), (variable, 1)], offset));
            planted.push(planted[first] + offset);
        }
    }

    let column_of = shuffled(VARIABLES, seed);
    let mut values = vec![0; VARIABLES];
    for (variable, &value) in planted.iter().enumerate() {
        values[column_of[variable]] = value;
    }
    let mut system = System::new();
    for index in shuffled(equations.len(), seed + 1) {
        let (terms, rhs) = &equations[index];
        let mut terms: Vec<(usize, i64)> = terms
            .iter()
            .map(|&(variable, coefficient)| (column_of[variable], coefficient))
            .collect();
        terms.sort_unstable();
        system.add_row(&terms, *rhs).unwrap();
    }
    (system, values)
}

#[test]
fn a_day7_shaped_system_reduces_quickly() {
    let (system, values) = day7_shaped(SEED);
    let equations = VARIABLES - ROOTS + ROOTS / FIXED_ROOT_STEP;
    assert_eq!(system.len(), equations);

    let start = Instant::now();
    let outcome = eliminate(&system);
    let elapsed = start.elapsed();
    println!("eliminated {equations} rows over {VARIABLES} columns in {elapsed:?}");

    let Ok(Elimination::Reduced(reduced)) = outcome else {
        panic!("expected reduced rows, got {outcome:?}")
    };
    assert_eq!(reduced.len(), equations);
    assert_reduced_shape(&reduced);
    assert!(satisfies(&reduced, &values));
    let fixings: Vec<(usize, i64)> = reduced.rows().filter_map(|row| row.fixing()).collect();
    assert!(fixings.len() >= ROOTS / FIXED_ROOT_STEP);
    for (column, value) in fixings {
        assert_eq!(value, values[column], "column {column}");
    }
    assert!(elapsed < Duration::from_secs(1));
}
