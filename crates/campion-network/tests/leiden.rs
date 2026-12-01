//! Leiden against the exact oracles on small multigraphs with and without weights, for
//! modularity and CPM: the reported quality is recomputed, every community is connected,
//! no single-node move improves it, and a seed repeats its partition. Also the paper's
//! example where Louvain leaves a community disconnected, planted partitions, degenerate
//! graphs and refusals.

use campion_graph::{Graph, Ratio};
use campion_network::brute_force;
use campion_network::generators::planted_partition;
use campion_network::leiden::{self, Communities, LeidenError, LeidenWorkspace, Options};
use campion_network::louvain;
use campion_network::modularity::{Instance, Objective, Quality, adjusted_rand_index};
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

fn objective() -> impl Strategy<Value = Objective> {
    prop::sample::select(vec![Objective::Modularity, Objective::Cpm])
}

/// Non-negative rational resolutions, the default 1 among them.
fn resolution() -> impl Strategy<Value = Ratio> {
    prop::sample::select(vec![(1, 1), (0, 1), (1, 2), (3, 2), (2, 3), (1, 5), (5, 1)])
        .prop_map(|(numerator, denominator)| Ratio::new(numerator, denominator).unwrap())
}

fn graph(nodes: u32, pairs: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
    Graph::from_edges(nodes, &sources, &targets).unwrap()
}

fn instance(graph: &Graph, weights: Option<&[i64]>) -> Instance {
    match weights {
        None => Instance::unweighted(graph.into()).unwrap(),
        Some(weights) => Instance::weighted(graph.into(), weights).unwrap(),
    }
}

fn exact(quality: Quality) -> Ratio {
    if quality.scale == 0 {
        assert_eq!(quality.scaled, 0);
        return Ratio::from_integer(0);
    }
    Ratio::new(quality.scaled, quality.scale).unwrap()
}

/// Solves the graph and checks the post-conditions: the evaluator and the oracle
/// recompute the quality, every community is connected, no single-node move improves
/// it, the communities are numbered in order of their lowest node, and the same seed
/// repeats the partition.
fn assert_post_conditions(graph: &Graph, weights: Option<&[i64]>, options: &Options) -> Result<(), TestCaseError> {
    let instance = instance(graph, weights);
    let found = leiden::solve(&instance, options)?;
    let Options {
        objective, resolution, ..
    } = *options;

    let (evaluated, oracle) = match objective {
        Objective::Modularity => (
            instance.modularity(&found.labels, resolution)?,
            brute_force::modularity(graph, weights, &found.labels, resolution),
        ),
        Objective::Cpm => (
            instance.cpm(&found.labels, resolution)?,
            brute_force::cpm(graph, weights, &found.labels, resolution),
        ),
    };
    prop_assert_eq!(found.quality, evaluated);
    prop_assert_eq!(exact(found.quality), oracle);
    prop_assert_eq!(brute_force::disconnected_block(graph, weights, &found.labels), None);
    prop_assert_eq!(
        brute_force::improving_move(graph, weights, &found.labels, objective, resolution),
        None
    );
    let mut next_label = 0;
    for &label in &found.labels {
        prop_assert!(label <= next_label, "{:?}", found.labels);
        next_label = next_label.max(label + 1);
    }
    prop_assert_eq!(&found, &leiden::solve(&instance, options)?);
    Ok(())
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn unweighted_communities_meet_the_post_conditions(
        (nodes, pairs, _) in weighted_pairs(9),
        objective in objective(),
        resolution in resolution(),
        seed in any::<u64>(),
    ) {
        let options = Options { objective, resolution, seed };
        assert_post_conditions(&graph(nodes, &pairs), None, &options)?;
    }

    #[test]
    fn weighted_communities_meet_the_post_conditions(
        (nodes, pairs, weights) in weighted_pairs(9),
        objective in objective(),
        resolution in resolution(),
        seed in any::<u64>(),
    ) {
        let options = Options { objective, resolution, seed };
        assert_post_conditions(&graph(nodes, &pairs), Some(&weights), &options)?;
    }

    #[test]
    fn a_warm_workspace_finds_what_a_fresh_solve_does(
        (nodes, pairs, weights) in weighted_pairs(12),
        (other_nodes, other_pairs, other_weights) in weighted_pairs(12),
        objective in objective(),
        seed in any::<u64>(),
    ) {
        let options = Options { objective, resolution: Ratio::new(1, 2).unwrap(), seed };
        let (graph, other) = (graph(nodes, &pairs), graph(other_nodes, &other_pairs));
        let instance = Instance::weighted((&graph).into(), &weights).unwrap();
        let other = Instance::weighted((&other).into(), &other_weights).unwrap();

        let mut workspace = LeidenWorkspace::new();
        workspace.solve(&other, &options).unwrap();
        prop_assert_eq!(workspace.solve(&instance, &options).unwrap(), &leiden::solve(&instance, &options).unwrap());
    }
}

/// The paper's Fig. 2, with weights: node 0 bridges the triangles 1-2-3 and 4-5-6 by
/// heavy edges to nodes 1 and 4, and is tied more heavily still to every node of the
/// 5-clique 7 to 11. Once the clique forms, node 0 leaves the triangles' community.
fn bridged_triangles() -> (Graph, Vec<i64>) {
    let mut edges = vec![];
    for pair in [(1, 2), (1, 3), (2, 3), (4, 5), (4, 6), (5, 6)] {
        edges.push((pair, 1));
    }
    edges.extend([((0, 1), 4), ((0, 4), 4)]);
    for first in 7..12 {
        edges.push(((0, first), 4));
        for second in first + 1..12 {
            edges.push(((first, second), 2));
        }
    }
    let (pairs, weights): (Pairs, Vec<i64>) = edges.into_iter().unzip();
    (graph(12, &pairs), weights)
}

#[test]
fn leiden_connects_the_community_that_louvain_leaves_disconnected() {
    let (graph, weights) = bridged_triangles();
    let instance = Instance::weighted((&graph).into(), &weights).unwrap();
    let seed = 0;

    let louvain_options = louvain::Options {
        seed,
        ..louvain::Options::default()
    };
    let louvain_found = louvain::solve(&instance, &louvain_options).unwrap();
    assert_eq!(louvain_found.labels, [0, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0]);
    assert_eq!(
        brute_force::disconnected_block(&graph, Some(&weights), &louvain_found.labels),
        Some(1)
    );

    let found = leiden::solve(
        &instance,
        &Options {
            seed,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(found.labels, [0, 1, 1, 1, 2, 2, 2, 0, 0, 0, 0, 0]);
    assert_eq!(
        brute_force::disconnected_block(&graph, Some(&weights), &found.labels),
        None
    );
    assert!(found.quality.to_f64() > louvain_found.modularity.to_f64());
}

#[test]
fn clear_planted_blocks_are_found() {
    let within = Ratio::new(1, 2).unwrap();
    let between = Ratio::new(1, 100).unwrap();
    let planted = planted_partition(&[30, 30, 30, 30], within, between, 3).unwrap();
    let instance = Instance::unweighted((&planted.graph).into()).unwrap();

    for (objective, resolution) in [
        (Objective::Modularity, Ratio::from_integer(1)),
        (Objective::Cpm, Ratio::new(1, 10).unwrap()),
    ] {
        for seed in 0..5 {
            let options = Options {
                objective,
                resolution,
                seed,
            };
            let found = leiden::solve(&instance, &options).unwrap();
            let agreement = adjusted_rand_index(&found.labels, &planted.blocks).unwrap();
            assert_eq!(agreement, Ratio::from_integer(1), "{objective:?} seed {seed}");
        }
    }
}

#[test]
fn graphs_without_weight_keep_every_node_apart() {
    let empty = graph(0, &[]);
    for objective in [Objective::Modularity, Objective::Cpm] {
        let options = Options {
            objective,
            ..Options::default()
        };
        let found = leiden::solve(&Instance::unweighted((&empty).into()).unwrap(), &options).unwrap();
        assert_eq!(found.labels, Vec::<usize>::new());
        assert_eq!(found.quality.scaled, 0);
    }
    assert_eq!(
        leiden::solve(&Instance::unweighted((&empty).into()).unwrap(), &Options::default()).unwrap(),
        Communities::default()
    );

    // Self-loops are dropped without weights, and the weight here is zero.
    let loops = graph(3, &[(0, 0), (1, 1)]);
    let found = leiden::solve(&Instance::unweighted((&loops).into()).unwrap(), &Options::default()).unwrap();
    assert_eq!(found.labels, [0, 1, 2]);
    assert_eq!(found.quality, Quality { scaled: 0, scale: 0 });

    // An edge of weight zero joins nothing, even at resolution 0 where joining is free.
    let zero_weights = graph(2, &[(0, 1)]);
    let instance = Instance::weighted((&zero_weights).into(), &[0]).unwrap();
    for objective in [Objective::Modularity, Objective::Cpm] {
        let options = Options {
            objective,
            resolution: Ratio::from_integer(0),
            seed: 0,
        };
        assert_eq!(leiden::solve(&instance, &options).unwrap().labels, [0, 1]);
    }
}

#[test]
fn cpm_at_resolution_one_keeps_an_unweighted_graph_apart() {
    // Joining two nodes gains at most their one edge and costs one pair, so no move
    // gains strictly.
    let triangle = graph(3, &[(0, 1), (1, 2), (2, 0)]);
    let instance = Instance::unweighted((&triangle).into()).unwrap();
    let options = Options {
        objective: Objective::Cpm,
        ..Options::default()
    };
    let found = leiden::solve(&instance, &options).unwrap();
    assert_eq!(found.labels, [0, 1, 2]);
    assert_eq!(found.quality, Quality { scaled: 0, scale: 1 });
}

#[test]
fn a_negative_resolution_and_an_overflow_are_refused() {
    let graph = graph(2, &[(0, 1), (0, 1)]);
    let unweighted = Instance::unweighted((&graph).into()).unwrap();
    let resolution = Ratio::new(-1, 2).unwrap();
    for objective in [Objective::Modularity, Objective::Cpm] {
        let options = Options {
            objective,
            resolution,
            seed: 0,
        };
        assert_eq!(
            leiden::solve(&unweighted, &options),
            Err(LeidenError::NegativeResolution { resolution })
        );
    }

    // W is about 2⁶⁴, so q·4W² is about 2¹³⁰.
    let heavy = Instance::weighted((&graph).into(), &[i64::MAX, i64::MAX]).unwrap();
    assert_eq!(leiden::solve(&heavy, &Options::default()), Err(LeidenError::Overflow));
    // CPM scales by q alone, but q = 2¹⁰⁰ makes q·W about 2¹⁶⁴.
    let cpm = Options {
        objective: Objective::Cpm,
        resolution: Ratio::new(1, 1 << 100).unwrap(),
        seed: 0,
    };
    assert_eq!(leiden::solve(&heavy, &cpm), Err(LeidenError::Overflow));
    let cpm_default = Options {
        objective: Objective::Cpm,
        ..Options::default()
    };
    assert!(leiden::solve(&heavy, &cpm_default).is_ok());
}
