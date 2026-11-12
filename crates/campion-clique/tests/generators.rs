//! The seeded generator of `campion_clique::generators`, pinned so that its output never
//! changes.

use campion_clique::generators::{GeneratorError, gnp};
use campion_graph::NodeId;

fn ends(pairs: &[[u32; 2]]) -> Vec<[NodeId; 2]> {
    pairs
        .iter()
        .map(|&[first, second]| [NodeId::new(first), NodeId::new(second)])
        .collect()
}

#[test]
fn gnp_is_pinned() {
    let graph = gnp(6, 50, 42).unwrap();

    assert_eq!(graph.node_count(), 6);
    assert_eq!(graph.edges(), ends(&[[0, 1], [0, 4], [1, 4], [2, 4], [0, 5], [1, 5]]));
    assert_eq!(gnp(5, 20, 7).unwrap().edges(), ends(&[[0, 2], [0, 3], [2, 3]]));
}

#[test]
fn gnp_reaches_both_extremes() {
    assert_eq!(gnp(7, 0, 3).unwrap().edge_count(), 0);
    assert_eq!(
        gnp(4, 100, 3).unwrap().edges(),
        ends(&[[0, 1], [0, 2], [1, 2], [0, 3], [1, 3], [2, 3]])
    );
}

#[test]
fn gnp_refuses_a_chance_above_100_percent() {
    assert_eq!(gnp(4, 101, 3), Err(GeneratorError::PercentAbove100 { percent: 101 }));
}
