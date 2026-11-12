//! Union-find against plain labels, and rollback union-find against rebuilding.

use campion_graph::{Mark, NodeId, RollbackUnionFind, UnionFind};
use campion_testkit::property_config;
use proptest::collection::vec;
use proptest::prelude::*;

const NODES: u32 = 12;

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn unions_agree_with_relabelling(merges in vec((0..NODES, 0..NODES), 0..24)) {
        let mut sets = UnionFind::new(NODES);
        let mut labels: Vec<u32> = (0..NODES).collect();

        for (first, second) in merges {
            let (first_label, second_label) = (labels[first as usize], labels[second as usize]);

            let merged = sets.union(NodeId::new(first), NodeId::new(second));

            prop_assert_eq!(merged, first_label != second_label);
            for label in &mut labels {
                if *label == second_label {
                    *label = first_label;
                }
            }
            for node in 0..NODES {
                let is_with_first = sets.find(NodeId::new(node)) == sets.find(NodeId::new(first));
                prop_assert_eq!(is_with_first, labels[node as usize] == first_label);
            }
        }
    }
}

#[derive(Debug, Clone)]
enum Step {
    Union(u32, u32),
    Mark,
    Rollback,
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        3 => (0..NODES, 0..NODES).prop_map(|(first, second)| Step::Union(first, second)),
        1 => Just(Step::Mark),
        1 => Just(Step::Rollback),
    ]
}

proptest! {
    #![proptest_config(property_config())]

    /// Rollback pops the latest open mark, so marks nest. After every step the
    /// sets must match a fresh `UnionFind` built from the surviving unions.
    #[test]
    fn rollback_agrees_with_rebuilding(steps in vec(step(), 0..40)) {
        let mut sets = RollbackUnionFind::new(NODES);
        let mut surviving: Vec<(u32, u32)> = Vec::new();
        let mut marks: Vec<(Mark, usize)> = Vec::new();

        for step in steps {
            match step {
                Step::Union(first, second) => {
                    sets.union(NodeId::new(first), NodeId::new(second));
                    surviving.push((first, second));
                }
                Step::Mark => marks.push((sets.mark(), surviving.len())),
                Step::Rollback => {
                    if let Some((mark, survivor_count)) = marks.pop() {
                        sets.rollback(mark);
                        surviving.truncate(survivor_count);
                    }
                }
            }

            let mut rebuilt = UnionFind::new(NODES);
            for &(first, second) in &surviving {
                rebuilt.union(NodeId::new(first), NodeId::new(second));
            }
            for first in 0..NODES {
                for second in 0..NODES {
                    let (first, second) = (NodeId::new(first), NodeId::new(second));
                    prop_assert_eq!(
                        sets.find(first) == sets.find(second),
                        rebuilt.find(first) == rebuilt.find(second)
                    );
                }
            }
        }
    }
}
