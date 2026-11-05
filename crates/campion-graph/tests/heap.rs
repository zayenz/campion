//! The public behaviour of the four-ary heap.

use campion_graph::FourAryHeap;
use campion_testkit::property_config;
use proptest::collection::vec;
use proptest::prelude::*;

#[test]
fn an_empty_heap_has_nothing_to_pop() {
    assert_eq!(FourAryHeap::<i32>::new().pop(), None);
    assert_eq!(FourAryHeap::<i32>::default().pop(), None);
}

#[test]
fn a_cost_and_an_id_order_as_a_tuple() {
    let mut heap = FourAryHeap::new();
    for item in [(0.0, 2), (-0.0, 1), (-1.5, 3), (f64::INFINITY, 0)] {
        heap.push(item);
    }

    let popped: Vec<_> = std::iter::from_fn(|| heap.pop()).map(|(_, id)| id).collect();

    assert_eq!(popped, [3, 1, 2, 0]);
}

proptest! {
    #![proptest_config(property_config())]

    /// `None` pops and `Some` pushes, and a sorted list predicts every result. The
    /// values are few, so duplicates are common.
    #[test]
    fn the_heap_matches_a_sorted_list(operations in vec(prop::option::weighted(0.7, -20..20_i32), 0..300)) {
        let mut heap = FourAryHeap::new();
        let mut sorted = Vec::new();

        for operation in operations {
            match operation {
                Some(item) => {
                    heap.push(item);
                    let position = sorted.partition_point(|&other| other < item);
                    sorted.insert(position, item);
                }
                None => {
                    let least = (!sorted.is_empty()).then(|| sorted.remove(0));
                    prop_assert_eq!(heap.pop(), least);
                }
            }
        }

        for item in sorted {
            prop_assert_eq!(heap.pop(), Some(item));
        }
        prop_assert_eq!(heap.pop(), None);
    }
}
