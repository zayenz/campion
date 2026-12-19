//! Shows that a warm workspace eliminates without allocating. This binary
//! installs the counting allocator, so it holds only what needs it.

use campion_linear::{Elimination, EliminationWorkspace, System};
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

/// Returns `columns - 1` rows over columns `0..columns`: offsets
/// `x[i] - x[i - 1] = 2i`, with every third row the midpoint
/// `2 x[i] - x[i - 1] - x[i - 2] = 0` instead.
fn chain(columns: usize) -> System {
    let mut system = System::new();
    for column in 1..columns {
        if column % 3 == 0 {
            system.add_row(&[(column - 2, -1), (column - 1, -1), (column, 2)], 0)
        } else {
            system.add_row(&[(column - 1, -1), (column, 1)], 2 * column as i64)
        }
        .unwrap();
    }
    system
}

/// Returns `chain(columns)` followed by the contradictory rows `x[0] = 0` and
/// `x[0] = 1`.
fn contradictory_chain(columns: usize) -> System {
    let mut system = chain(columns);
    system.add_row(&[(0, 1)], 0).unwrap();
    system.add_row(&[(0, 1)], 1).unwrap();
    system
}

#[test]
fn a_warm_workspace_does_not_allocate() {
    let large = chain(40);
    let small = chain(20);
    let mut workspace = EliminationWorkspace::new();
    assert!(matches!(workspace.eliminate(&large), Ok(Elimination::Reduced(_))));

    let allocations = allocations_in(|| {
        for system in [&large, &small] {
            assert!(matches!(workspace.eliminate(system), Ok(Elimination::Reduced(_))));
        }
    });

    assert_eq!(allocations, 0);
}

#[test]
fn a_workspace_warmed_on_a_larger_system_does_not_allocate_whatever_the_outcome() {
    let system = |rows: &[(&[(usize, i64)], i64)]| {
        let mut system = System::new();
        for &(terms, rhs) in rows {
            system.add_row(terms, rhs).unwrap();
        }
        system
    };
    let units: Vec<(&[(usize, i64)], i64)> = (0..16).map(|i| (&UNITS[i % 8..i % 8 + 1], 0)).collect();
    let wide_and_units: Vec<(&[(usize, i64)], i64)> = std::iter::once((&UNITS[..], 0))
        .chain((1..8).map(|i| (&UNITS[i..i + 1], 0)))
        .collect();
    // Warmed on 16 unit rows over 8 columns, a system with an eight-term pivot
    // row needs a wider pivot than any it saw.
    let cases = [
        (system(&units), system(&wide_and_units)),
        // Warmed on a contradiction, which returns before writing rows.
        (system(&[(&[(0, 1)], 0), (&[(0, 1)], 1)]), system(&[(&[(0, 1)], 0)])),
    ];
    for (warm, then) in cases {
        let mut workspace = EliminationWorkspace::new();
        workspace.eliminate(&warm).unwrap();
        let allocations = allocations_in(|| {
            assert!(matches!(workspace.eliminate(&then), Ok(Elimination::Reduced(_))));
        });
        assert_eq!(allocations, 0);
    }
}

#[test]
fn a_warm_explanation_does_not_allocate() {
    let large = contradictory_chain(40);
    let small = contradictory_chain(20);
    let mut workspace = EliminationWorkspace::new();
    assert_eq!(workspace.eliminate(&large), Ok(Elimination::NoRationalSolution));
    assert!(matches!(workspace.explain(&large), Ok(Some(_))));

    let allocations = allocations_in(|| {
        for system in [&large, &small] {
            assert!(matches!(workspace.explain(system), Ok(Some(_))));
            assert_eq!(workspace.eliminate(system), Ok(Elimination::NoRationalSolution));
        }
    });

    assert_eq!(allocations, 0);
}

/// Unit coefficients over columns 0 to 7.
const UNITS: [(usize, i64); 8] = [(0, 1), (1, 1), (2, 1), (3, 1), (4, 1), (5, 1), (6, 1), (7, 1)];
