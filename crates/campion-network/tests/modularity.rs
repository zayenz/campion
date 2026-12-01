//! Modularity and CPM against the exact-rational oracle on multigraphs with and without
//! weights, their errors and degenerate graphs, relabelling, and partition agreement.

use campion_graph::{Digraph, EdgeId, Graph, Ratio};
use campion_network::brute_force;
use campion_network::modularity::{
    DEFAULT_RESOLUTION, Instance, ModularityError, Quality, adjusted_rand_index, normalised_mutual_information,
};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

type Pairs = Vec<(u32, u32)>;

/// How far the NMI of two relabelled partitions may be from the original's. Relabelling
/// reorders its floating-point sums over the blocks, and nothing else.
const NMI_TOLERANCE: f64 = 1e-12;

/// A multigraph on up to `max_nodes` nodes with self-loops and parallel edges likely,
/// weights from 0 to 5 for its edges, and a partition into at most three blocks with
/// arbitrary labels.
fn weighted_partitioned_pairs(max_nodes: u32) -> impl Strategy<Value = (u32, Pairs, Vec<i64>, Vec<usize>)> {
    (1..=max_nodes).prop_flat_map(|nodes| {
        let pairs = prop::collection::vec((0..nodes, 0..nodes), 0..=3 * nodes as usize);
        let partition = prop::collection::vec(prop::sample::select(vec![0, 7, 42]), nodes as usize);
        (Just(nodes), pairs, partition).prop_flat_map(|(nodes, pairs, partition)| {
            let weights = prop::collection::vec(0..=5_i64, pairs.len());
            (Just(nodes), Just(pairs), weights, Just(partition))
        })
    })
}

/// Rational resolutions, the default 1 among them.
fn resolution() -> impl Strategy<Value = Ratio> {
    prop::sample::select(vec![(1, 1), (0, 1), (1, 2), (3, 2), (2, 3), (5, 1)])
        .prop_map(|(numerator, denominator)| Ratio::new(numerator, denominator).unwrap())
}

fn graph(nodes: u32, pairs: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
    Graph::from_edges(nodes, &sources, &targets).unwrap()
}

/// Gives node `v` the new id `new_ids[v]`, keeping the edges in order.
fn relabelled(pairs: &[(u32, u32)], new_ids: &[usize]) -> Pairs {
    let new_id = |node: u32| new_ids[node as usize] as u32;
    pairs
        .iter()
        .map(|&(first, second)| (new_id(first), new_id(second)))
        .collect()
}

/// Moves each node's label to its new id.
fn moved(partition: &[usize], new_ids: &[usize]) -> Vec<usize> {
    let mut moved = vec![0; partition.len()];
    for (&label, &new_id) in partition.iter().zip(new_ids) {
        moved[new_id] = label;
    }
    moved
}

/// Returns the exact value of `quality`, 0 when its scale is zero.
fn exact(quality: Quality) -> Ratio {
    if quality.scale == 0 {
        assert_eq!(quality.scaled, 0);
        return Ratio::from_integer(0);
    }
    Ratio::new(quality.scaled, quality.scale).unwrap()
}

fn assert_agrees_with_oracle(
    graph: &Graph,
    weights: Option<&[i64]>,
    partition: &[usize],
    resolution: Ratio,
) -> Result<(), TestCaseError> {
    let instance = match weights {
        None => Instance::unweighted(graph.into())?,
        Some(weights) => Instance::weighted(graph.into(), weights)?,
    };
    let modularity = instance.modularity(partition, resolution)?;
    let cpm = instance.cpm(partition, resolution)?;
    prop_assert_eq!(
        exact(modularity),
        brute_force::modularity(graph, weights, partition, resolution)
    );
    prop_assert_eq!(exact(cpm), brute_force::cpm(graph, weights, partition, resolution));
    prop_assert_eq!(cpm.scale, resolution.denominator());
    Ok(())
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn unweighted_quality_is_the_oracles(
        (nodes, pairs, _, partition) in weighted_partitioned_pairs(8),
        resolution in resolution(),
    ) {
        assert_agrees_with_oracle(&graph(nodes, &pairs), None, &partition, resolution)?;
    }

    #[test]
    fn weighted_quality_is_the_oracles(
        (nodes, pairs, weights, partition) in weighted_partitioned_pairs(8),
        resolution in resolution(),
    ) {
        assert_agrees_with_oracle(&graph(nodes, &pairs), Some(&weights), &partition, resolution)?;
    }

    #[test]
    fn relabelling_nodes_and_partitions_keeps_modularity_and_nmi(
        (nodes, pairs, weights, partition) in weighted_partitioned_pairs(10),
        resolution in resolution(),
        salt in any::<u64>(),
    ) {
        let new_ids = shuffled(nodes as usize, salt);
        let modularity = |pairs: &[(u32, u32)], partition: &[usize]| {
            let graph = graph(nodes, pairs);
            Instance::weighted((&graph).into(), &weights).unwrap().modularity(partition, resolution).unwrap()
        };
        let moved_partition = moved(&partition, &new_ids);
        prop_assert_eq!(
            modularity(&pairs, &partition),
            modularity(&relabelled(&pairs, &new_ids), &moved_partition)
        );

        let paired_nodes: Vec<usize> = (0..nodes as usize).map(|node| node / 2).collect();
        let original = normalised_mutual_information(&partition, &paired_nodes).unwrap();
        let relabelled_nmi = normalised_mutual_information(&moved_partition, &moved(&paired_nodes, &new_ids)).unwrap();
        prop_assert!((original - relabelled_nmi).abs() <= NMI_TOLERANCE);
    }
}

#[test]
fn a_self_loop_counts_once_inside_and_twice_in_the_degree_with_weights() {
    // Edge 0-1 of weight 2, its parallel copy of weight 1, and a loop of weight 3 on 2.
    let graph = graph(3, &[(0, 1), (0, 1), (2, 2)]);
    let instance = Instance::weighted((&graph).into(), &[2, 1, 3]).unwrap();

    // W = 6, d = (3, 3, 6): with every node apart, Q = 3/6 − (9 + 9 + 36)/144.
    let modularity = instance.modularity(&[0, 1, 2], DEFAULT_RESOLUTION).unwrap();
    assert_eq!(exact(modularity), Ratio::new(1, 8).unwrap());
    assert_eq!(modularity.scale, 4 * 36);

    // Without weights the loop is dropped and the parallel pair is one edge: m = 1.
    let unweighted = Instance::unweighted((&graph).into()).unwrap();
    let modularity = unweighted.modularity(&[0, 0, 1], DEFAULT_RESOLUTION).unwrap();
    assert_eq!((modularity.scaled, modularity.scale), (0, 4));
}

#[test]
fn a_graph_without_weight_has_modularity_zero_but_keeps_its_cpm_penalty() {
    let edgeless = graph(3, &[]);
    let instance = Instance::unweighted((&edgeless).into()).unwrap();
    let modularity = instance.modularity(&[0, 0, 1], DEFAULT_RESOLUTION).unwrap();
    assert_eq!(modularity, Quality { scaled: 0, scale: 0 });
    assert_eq!(modularity.to_f64(), 0.0);
    assert_eq!(
        exact(instance.cpm(&[0, 0, 1], DEFAULT_RESOLUTION).unwrap()),
        Ratio::from_integer(-1)
    );

    let zero_weights = graph(2, &[(0, 1)]);
    let instance = Instance::weighted((&zero_weights).into(), &[0]).unwrap();
    assert_eq!(instance.modularity(&[0, 0], DEFAULT_RESOLUTION).unwrap().scaled, 0);

    let empty = graph(0, &[]);
    let instance = Instance::unweighted((&empty).into()).unwrap();
    assert_eq!(instance.modularity(&[], DEFAULT_RESOLUTION).unwrap().to_f64(), 0.0);
    assert_eq!(instance.cpm(&[], DEFAULT_RESOLUTION).unwrap().scaled, 0);
}

#[test]
fn a_digraph_and_bad_weights_are_refused() {
    let digraph = Digraph::from_edges(2, &[0], &[1]).unwrap();
    assert_eq!(Instance::unweighted((&digraph).into()), Err(ModularityError::Directed));
    assert_eq!(
        Instance::weighted((&digraph).into(), &[1]),
        Err(ModularityError::Directed)
    );

    let graph = graph(3, &[(0, 1), (1, 2)]);
    assert_eq!(
        Instance::weighted((&graph).into(), &[1, -1]),
        Err(ModularityError::NegativeWeight { edge: EdgeId::new(1) })
    );
    assert_eq!(
        Instance::weighted((&graph).into(), &[1]),
        Err(ModularityError::WeightCount { edges: 2, weights: 1 })
    );
}

#[test]
fn a_partition_of_the_wrong_length_is_refused() {
    let graph = graph(3, &[(0, 1), (1, 2)]);
    let instance = Instance::unweighted((&graph).into()).unwrap();
    let wrong_length = Err(ModularityError::PartitionLength { nodes: 3, labels: 2 });
    assert_eq!(instance.modularity(&[0, 1], DEFAULT_RESOLUTION), wrong_length);
    assert_eq!(instance.cpm(&[0, 1], DEFAULT_RESOLUTION), wrong_length);
}

#[test]
fn a_sum_past_i128_is_an_overflow() {
    // W is about 2⁶⁴, so q·4W² is about 2¹³⁰.
    let graph = graph(2, &[(0, 1), (0, 1)]);
    let instance = Instance::weighted((&graph).into(), &[i64::MAX, i64::MAX]).unwrap();
    assert_eq!(
        instance.modularity(&[0, 1], DEFAULT_RESOLUTION),
        Err(ModularityError::Overflow)
    );

    // q·ΣLc is about 2⁶⁴ · 2⁶⁴.
    let resolution = Ratio::new(1, i128::from(u64::MAX)).unwrap();
    assert_eq!(instance.cpm(&[0, 0], resolution), Err(ModularityError::Overflow));
}

#[test]
fn identical_partitions_agree_fully_and_renumbering_changes_nothing() {
    let partition = [0, 0, 1, 1, 1, 2];
    let renumbered = [5, 5, 3, 3, 3, 9];
    let other = [0, 1, 1, 1, 2, 2];

    assert_eq!(
        adjusted_rand_index(&partition, &partition).unwrap(),
        Ratio::from_integer(1)
    );
    assert_eq!(normalised_mutual_information(&partition, &partition).unwrap(), 1.0);
    assert_eq!(
        adjusted_rand_index(&partition, &renumbered).unwrap(),
        Ratio::from_integer(1)
    );
    assert_eq!(
        adjusted_rand_index(&renumbered, &other).unwrap(),
        adjusted_rand_index(&partition, &other).unwrap()
    );
    assert_eq!(
        normalised_mutual_information(&renumbered, &other).unwrap(),
        normalised_mutual_information(&partition, &other).unwrap()
    );
}
