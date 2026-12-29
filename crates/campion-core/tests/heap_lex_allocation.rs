//! Shows that [`HeapLex`] updates a value that has a width in its own
//! storage. This binary installs the counting allocator, so it holds only what
//! needs it.

use campion_core::{Cost, HeapLex};
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

#[test]
fn in_place_updates_of_a_cost_with_a_width_allocate_nothing() {
    let mut cost = HeapLex::new(vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
    let other = HeapLex::new(vec![3; 12]);

    let allocations = allocations_in(|| {
        cost.clone_from(&other);
        cost.plus_assign(&other);
        cost.minus_assign(&other);
        cost.plus_assign(&HeapLex::ZERO);
        cost.clone_from(&HeapLex::ZERO);
        cost.plus_assign(&HeapLex::INFINITY);
        cost.minus_assign(&other);
        cost.clone_from(&HeapLex::INFINITY);
        cost.clone_from(&other);
    });

    assert_eq!(allocations, 0);
    assert_eq!(cost, other);
}

#[test]
fn zero_and_infinity_allocate_nothing() {
    let allocations = allocations_in(|| {
        let mut cost = HeapLex::ZERO;
        cost.plus_assign(&HeapLex::ZERO);
        cost.plus_assign(&HeapLex::INFINITY);
        assert!(cost.is_infinite());
    });

    assert_eq!(allocations, 0);
}
