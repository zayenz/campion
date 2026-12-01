//! Louvain against the exact oracles on small multigraphs with and without weights: the
//! reported modularity is recomputed, no single-node move improves it, and a seed
//! repeats its partition. Also planted partitions, degenerate graphs and refusals.

use campion_graph::{Graph, Ratio};
use campion_network::brute_force;
use campion_network::generators::planted_partition;
use campion_network::louvain::{self, Communities, LouvainError, LouvainWorkspace, Options};
use campion_network::modularity::{DEFAULT_RESOLUTION, Instance, Objective, Quality, adjusted_rand_index};
use campion_testkit::property_config;
use proptest::prelude::*;

type Pairs = Vec<(u32, u32)>;

/// A multigraph on up to `max_nodes` nodes with self-loops and parallel edges likely,
/// and weights from 0 to 5 for its edges.
fn weighted_pairs(max_nodes: u32) -> impl Strategy<Value = (u32, Pairs, Vec<i64>)> {
    (1..=max_nodes).prop_flat_map(|nodes| {
        let pairs = prop::collection::vec((0..nodes, 0..nodes), 0..=3 * nodes as usize);
        (Just(nodes), pairs).prop_flat_map(|(nodes, pairs)| {
            let weights = prop::collection::vec(0..=5_i64, pairs.len());
            (Just(nodes), Just(pairs), weights)
        })
    })
}

/// Non-negative rational resolutions, the default 1 among them.
fn resolution() -> impl Strategy<Value = Ratio> {
    prop::sample::select(vec![(1, 1), (0, 1), (1, 2), (3, 2), (2, 3), (5, 1)])
        .prop_map(|(numerator, denominator)| Ratio::new(numerator, denominator).unwrap())
}

fn graph(nodes: u32, pairs: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
    Graph::from_edges(nodes, &sources, &targets).unwrap()
}

fn exact(quality: Quality) -> Ratio {
    if quality.scale == 0 {
        assert_eq!(quality.scaled, 0);
        return Ratio::from_integer(0);
    }
    Ratio::new(quality.scaled, quality.scale).unwrap()
}

/// Solves the graph and checks the post-conditions: the evaluator and the oracle
/// recompute the modularity, no single-node move improves it, the communities are
/// numbered in order of their lowest node, and the same seed repeats the partition.
fn assert_post_conditions(graph: &Graph, weights: Option<&[i64]>, options: &Options) -> Result<(), TestCaseError> {
    let instance = match weights {
        None => Instance::unweighted(graph.into())?,
        Some(weights) => Instance::weighted(graph.into(), weights)?,
    };
    let found = louvain::solve(&instance, options)?;
    let resolution = options.resolution;

    prop_assert_eq!(found.modularity, instance.modularity(&found.labels, resolution)?);
    prop_assert_eq!(
        exact(found.modularity),
        brute_force::modularity(graph, weights, &found.labels, resolution)
    );
    prop_assert_eq!(
        brute_force::improving_move(graph, weights, &found.labels, Objective::Modularity, resolution),
        None
    );
    let mut next_label = 0;
    for &label in &found.labels {
        prop_assert!(label <= next_label, "{:?}", found.labels);
        next_label = next_label.max(label + 1);
    }
    prop_assert_eq!(&found, &louvain::solve(&instance, options)?);
    Ok(())
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn unweighted_communities_meet_the_post_conditions(
        (nodes, pairs, _) in weighted_pairs(9),
        resolution in resolution(),
        seed in any::<u64>(),
    ) {
        assert_post_conditions(&graph(nodes, &pairs), None, &Options { resolution, seed })?;
    }

    #[test]
    fn weighted_communities_meet_the_post_conditions(
        (nodes, pairs, weights) in weighted_pairs(9),
        resolution in resolution(),
        seed in any::<u64>(),
    ) {
        assert_post_conditions(&graph(nodes, &pairs), Some(&weights), &Options { resolution, seed })?;
    }

    #[test]
    fn a_warm_workspace_finds_what_a_fresh_solve_does(
        (nodes, pairs, weights) in weighted_pairs(12),
        (other_nodes, other_pairs, other_weights) in weighted_pairs(12),
        seed in any::<u64>(),
    ) {
        let options = Options { seed, ..Options::default() };
        let (graph, other) = (graph(nodes, &pairs), graph(other_nodes, &other_pairs));
        let instance = Instance::weighted((&graph).into(), &weights).unwrap();
        let other = Instance::weighted((&other).into(), &other_weights).unwrap();

        let mut workspace = LouvainWorkspace::new();
        workspace.solve(&other, &options).unwrap();
        prop_assert_eq!(workspace.solve(&instance, &options).unwrap(), &louvain::solve(&instance, &options).unwrap());
    }
}

#[test]
fn clear_planted_blocks_are_found() {
    let within = Ratio::new(1, 2).unwrap();
    let between = Ratio::new(1, 100).unwrap();
    let planted = planted_partition(&[30, 30, 30, 30], within, between, 3).unwrap();
    let instance = Instance::unweighted((&planted.graph).into()).unwrap();

    for seed in 0..5 {
        let found = louvain::solve(
            &instance,
            &Options {
                seed,
                ..Options::default()
            },
        )
        .unwrap();
        let agreement = adjusted_rand_index(&found.labels, &planted.blocks).unwrap();
        assert_eq!(agreement, Ratio::from_integer(1), "seed {seed}");
        assert!(found.modularity.to_f64() > 0.6, "seed {seed}");
    }
}

#[test]
fn the_seed_orders_the_nodes() {
    // A ring of 24 nodes ties many partitions, so the visiting order decides between them.
    let pairs: Pairs = (0..24).map(|node| (node, (node + 1) % 24)).collect();
    let graph = graph(24, &pairs);
    let instance = Instance::unweighted((&graph).into()).unwrap();

    let partitions: Vec<Vec<usize>> = (0..8)
        .map(|seed| {
            louvain::solve(
                &instance,
                &Options {
                    seed,
                    ..Options::default()
                },
            )
            .unwrap()
            .labels
        })
        .collect();
    assert!(partitions.iter().any(|labels| labels != &partitions[0]));
}

#[test]
fn graphs_without_weight_keep_every_node_apart() {
    let empty = graph(0, &[]);
    let found = louvain::solve(&Instance::unweighted((&empty).into()).unwrap(), &Options::default()).unwrap();
    assert_eq!(found, Communities::default());

    // Self-loops are dropped without weights, and the weight here is zero.
    let loops = graph(3, &[(0, 0), (1, 1)]);
    let found = louvain::solve(&Instance::unweighted((&loops).into()).unwrap(), &Options::default()).unwrap();
    assert_eq!(found.labels, [0, 1, 2]);
    assert_eq!(found.modularity, Quality { scaled: 0, scale: 0 });

    let zero_weights = graph(2, &[(0, 1)]);
    let instance = Instance::weighted((&zero_weights).into(), &[0]).unwrap();
    assert_eq!(louvain::solve(&instance, &Options::default()).unwrap().labels, [0, 1]);
}

#[test]
fn resolution_zero_merges_each_component() {
    let graph = graph(5, &[(0, 1), (1, 2), (3, 4)]);
    let instance = Instance::unweighted((&graph).into()).unwrap();
    let options = Options {
        resolution: Ratio::from_integer(0),
        seed: 1,
    };
    assert_eq!(louvain::solve(&instance, &options).unwrap().labels, [0, 0, 0, 1, 1]);
}

#[test]
fn a_negative_resolution_and_an_overflow_are_refused() {
    let graph = graph(2, &[(0, 1), (0, 1)]);
    let unweighted = Instance::unweighted((&graph).into()).unwrap();
    let resolution = Ratio::new(-1, 2).unwrap();
    assert_eq!(
        louvain::solve(&unweighted, &Options { resolution, seed: 0 }),
        Err(LouvainError::NegativeResolution { resolution })
    );

    // W is about 2⁶⁴, so q·4W² is about 2¹³⁰.
    let heavy = Instance::weighted((&graph).into(), &[i64::MAX, i64::MAX]).unwrap();
    assert_eq!(louvain::solve(&heavy, &Options::default()), Err(LouvainError::Overflow));
    assert!(
        louvain::solve(
            &unweighted,
            &Options {
                resolution: DEFAULT_RESOLUTION,
                seed: 0
            }
        )
        .is_ok()
    );
}
