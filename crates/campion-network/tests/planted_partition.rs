//! The planted-partition generator: determinism for a seed, the frequency of edges
//! within and between blocks over many seeds, and its refusals.

use campion_graph::Ratio;
use campion_network::generators::{GeneratorError, planted_partition};

const SIZES: [u32; 3] = [5, 5, 6];

/// Pairs of nodes in one block: C(5, 2) + C(5, 2) + C(6, 2).
const PAIRS_WITHIN: u64 = 10 + 10 + 15;

/// Pairs of nodes in different blocks: 5·5 + 5·6 + 5·6.
const PAIRS_BETWEEN: u64 = 25 + 30 + 30;

const SEEDS: u64 = 200;

fn ratio(numerator: i128, denominator: i128) -> Ratio {
    Ratio::new(numerator, denominator).unwrap()
}

#[test]
fn a_seed_gives_the_same_graph_and_another_seed_a_different_one() {
    let (within, between) = (ratio(1, 2), ratio(1, 4));
    let planted = planted_partition(&SIZES, within, between, 7).unwrap();
    assert_eq!(planted, planted_partition(&SIZES, within, between, 7).unwrap());
    assert_ne!(
        planted.graph,
        planted_partition(&SIZES, within, between, 8).unwrap().graph
    );
    assert_eq!(planted.blocks, [[0; 5].as_slice(), &[1; 5], &[2; 6]].concat());
}

/// Each count is a sum of independent draws, so it lies within five standard deviations
/// of its mean, √(n·p·(1 − p)), except with negligible probability for a fixed seed set.
#[test]
fn edges_within_and_between_blocks_follow_their_probabilities() {
    let (within, between) = ((3, 4), (1, 10));
    let mut counts = [0u64; 2];
    for seed in 0..SEEDS {
        let planted = planted_partition(&SIZES, ratio(within.0, within.1), ratio(between.0, between.1), seed).unwrap();
        for &[first, second] in planted.graph.edges() {
            assert!(first < second, "the graph is simple, with its lower end first");
            let shares_block = planted.blocks[first.index()] == planted.blocks[second.index()];
            counts[usize::from(!shares_block)] += 1;
        }
    }
    let draws = [PAIRS_WITHIN * SEEDS, PAIRS_BETWEEN * SEEDS];
    for ((count, draws), (numerator, denominator)) in counts.into_iter().zip(draws).zip([within, between]) {
        let probability = numerator as f64 / denominator as f64;
        let mean = draws as f64 * probability;
        let deviation = (draws as f64 * probability * (1.0 - probability)).sqrt();
        assert!(
            (count as f64 - mean).abs() <= 5.0 * deviation,
            "{count} edges of {draws} draws at {probability}"
        );
    }
}

#[test]
fn certain_probabilities_give_disjoint_cliques() {
    let planted = planted_partition(&SIZES, ratio(1, 1), ratio(0, 1), 3).unwrap();
    assert_eq!(planted.graph.edge_count() as u64, PAIRS_WITHIN);
    let all_within = (planted.graph.edges().iter())
        .all(|&[first, second]| planted.blocks[first.index()] == planted.blocks[second.index()]);
    assert!(all_within);
}

#[test]
fn a_value_outside_zero_to_one_is_not_a_probability() {
    for refused in [ratio(3, 2), ratio(-1, 2), ratio(1, i128::from(u64::MAX) + 1)] {
        assert_eq!(
            planted_partition(&SIZES, refused, ratio(0, 1), 0),
            Err(GeneratorError::NotAProbability { probability: refused })
        );
    }
    assert_eq!(
        planted_partition(&[u32::MAX, 1], ratio(0, 1), ratio(0, 1), 0),
        Err(GeneratorError::TooManyNodes {
            requested: u64::from(u32::MAX) + 1
        })
    );
}
