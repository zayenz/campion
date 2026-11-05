//! Union-find against plain labels.

use campion_graph::{NodeId, UnionFind};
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
