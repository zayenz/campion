//! The public behaviour of the four-ary heap and the bucket queue.

use campion_graph::{BucketQueue, FourAryHeap};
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

#[test]
fn a_bucket_queue_pops_the_last_item_to_reach_a_priority_first() {
    let mut queue = BucketQueue::new(4, 3);
    for item in 0..4 {
        queue.push(item, 2);
    }
    queue.set_priority(1, 3);
    queue.set_priority(1, 2);

    let popped: Vec<_> = std::iter::from_fn(|| queue.pop_min()).collect();

    assert_eq!(popped, [(1, 2), (3, 2), (2, 2), (0, 2)]);
    assert!(queue.is_empty());
}

/// An operation on a bucket queue of [`ITEMS`] items and priorities up to [`MAX_PRIORITY`].
#[derive(Debug, Clone)]
enum Operation {
    Push { item: u32, priority: u32 },
    Remove { item: u32 },
    PopMin,
    PopMax,
}

const ITEMS: u32 = 12;
const MAX_PRIORITY: u32 = 8;

fn operations() -> impl Strategy<Value = Vec<Operation>> {
    let operation = prop_oneof![
        3 => (0..ITEMS, 0..=MAX_PRIORITY).prop_map(|(item, priority)| Operation::Push { item, priority }),
        1 => (0..ITEMS).prop_map(|item| Operation::Remove { item }),
        1 => Just(Operation::PopMin),
        1 => Just(Operation::PopMax),
    ];
    vec(operation, 0..300)
}

/// Removes the last arrival at `priority` and returns it as (item, priority).
fn take_last_arrival(arrivals: &mut Vec<(u32, u32)>, priority: u32) -> (u32, u32) {
    let position = arrivals
        .iter()
        .rposition(|&(arrived, _)| arrived == priority)
        .expect("the priority comes from an arrival");
    let (_, item) = arrivals.remove(position);
    (item, priority)
}

proptest! {
    #![proptest_config(property_config())]

    /// A push of a queued item moves it instead, and a removal of an item outside the
    /// queue does nothing. A list of (priority, item) pairs in the
    /// order they reached their priority predicts every result: a pop takes the last pair
    /// of the end's priority.
    #[test]
    fn the_bucket_queue_matches_a_list(operations in operations()) {
        let mut queue = BucketQueue::new(ITEMS, MAX_PRIORITY);
        let mut arrivals: Vec<(u32, u32)> = Vec::new();

        for operation in operations {
            match operation {
                Operation::Push { item, priority } => {
                    if queue.priority(item).is_some() {
                        queue.set_priority(item, priority);
                    } else {
                        queue.push(item, priority);
                    }
                    arrivals.retain(|&(_, other)| other != item);
                    arrivals.push((priority, item));
                }
                Operation::Remove { item } => {
                    if queue.priority(item).is_some() {
                        queue.remove(item);
                    }
                    arrivals.retain(|&(_, other)| other != item);
                    prop_assert_eq!(queue.priority(item), None);
                }
                Operation::PopMin => {
                    let lowest = arrivals.iter().map(|&(priority, _)| priority).min();
                    let expected = lowest.map(|priority| take_last_arrival(&mut arrivals, priority));
                    prop_assert_eq!(queue.pop_min(), expected);
                }
                Operation::PopMax => {
                    let highest = arrivals.iter().map(|&(priority, _)| priority).max();
                    let expected = highest.map(|priority| take_last_arrival(&mut arrivals, priority));
                    prop_assert_eq!(queue.pop_max(), expected);
                }
            }
            prop_assert_eq!(queue.len(), arrivals.len());
            for &(priority, item) in &arrivals {
                prop_assert_eq!(queue.priority(item), Some(priority));
            }
        }
    }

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
