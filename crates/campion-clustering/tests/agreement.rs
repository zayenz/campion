//! The adjusted Rand index and normalised mutual information of
//! `campion_clustering::agreement` against oracles written from their definitions, under
//! renumbering, in the degenerate cases and on labellings of different lengths.

use std::collections::HashMap;
use std::hash::Hash;

use campion_clustering::agreement::{AgreementError, Ratio, adjusted_rand_index, normalised_mutual_information};
use campion_testkit::property_config;
use proptest::prelude::*;

/// The ARI from counting every pair of items by whether each labelling puts it together,
/// by Hubert and Arabie's pair-count form, with identical labellings scoring 1.
fn pair_counting_ari(first: &[usize], second: &[usize]) -> Ratio {
    let [mut both, mut first_only, mut second_only, mut neither] = [0_i128; 4];
    for i in 0..first.len() {
        for j in i + 1..first.len() {
            match (first[i] == first[j], second[i] == second[j]) {
                (true, true) => both += 1,
                (true, false) => first_only += 1,
                (false, true) => second_only += 1,
                (false, false) => neither += 1,
            }
        }
    }
    let numerator = 2 * (both * neither - first_only * second_only);
    let denominator = (both + first_only) * (first_only + neither) + (both + second_only) * (second_only + neither);
    Ratio::new(numerator, denominator).unwrap_or(Ratio::from_integer(1))
}

/// The NMI from the probabilities of labels and label pairs, with the arithmetic mean of
/// the entropies, and the documented values when an entropy is zero.
fn probability_nmi(first: &[usize], second: &[usize]) -> f64 {
    let first_p = probabilities(first.iter().copied());
    let second_p = probabilities(second.iter().copied());
    let joint_p = probabilities(first.iter().copied().zip(second.iter().copied()));
    let entropy = |p: &HashMap<usize, f64>| -p.values().map(|p| p * p.ln()).sum::<f64>();
    let (first_entropy, second_entropy) = (entropy(&first_p), entropy(&second_p));
    if first_entropy == 0.0 && second_entropy == 0.0 {
        return 1.0;
    }
    if first_entropy == 0.0 || second_entropy == 0.0 {
        return 0.0;
    }
    let mutual_information: f64 = joint_p
        .iter()
        .map(|(&(u, v), &p)| p * (p / (first_p[&u] * second_p[&v])).ln())
        .sum();
    mutual_information / ((first_entropy + second_entropy) / 2.0)
}

/// The share of the items that each key takes.
fn probabilities<K: Hash + Eq>(keys: impl ExactSizeIterator<Item = K>) -> HashMap<K, f64> {
    let items = keys.len() as f64;
    let mut counts: HashMap<K, usize> = HashMap::new();
    for key in keys {
        *counts.entry(key).or_default() += 1;
    }
    counts
        .into_iter()
        .map(|(key, count)| (key, count as f64 / items))
        .collect()
}

/// Two labellings of the same length with labels drawn from a few sparse values.
fn labellings() -> impl Strategy<Value = (Vec<usize>, Vec<usize>)> {
    let label = prop::sample::select(vec![0, 3, 17, 1000, usize::MAX]);
    (0_usize..=40).prop_flat_map(move |items| {
        (
            prop::collection::vec(label.clone(), items),
            prop::collection::vec(label.clone(), items),
        )
    })
}

/// Maps each label to another by a fixed bijection of the sparse values.
fn renumbered(labels: &[usize]) -> Vec<usize> {
    labels
        .iter()
        .map(|&label| label.wrapping_mul(31).wrapping_add(5))
        .collect()
}

fn ari(first: &[usize], second: &[usize]) -> Ratio {
    adjusted_rand_index(first, second).unwrap()
}

fn nmi(first: &[usize], second: &[usize]) -> f64 {
    normalised_mutual_information(first, second).unwrap()
}

#[test]
fn a_hand_checked_pair() {
    // I = 4, A = 6, B = 7, T = 15: 2(60 − 42) / (15·13 − 84) = 36/111.
    let (truth, found) = ([0, 0, 0, 1, 1, 1], [7, 7, 3, 3, 3, 3]);
    assert_eq!(ari(&truth, &found), Ratio::new(12, 37).unwrap());
    // Crossed halves agree on no pair: I = 0, A = B = 2, T = 6, so 2(0 − 4) / (24 − 8).
    assert_eq!(ari(&[0, 0, 1, 1], &[0, 1, 0, 1]), Ratio::new(-1, 2).unwrap());
}

#[test]
fn identical_labellings_score_one() {
    for labels in [vec![], vec![4], vec![0, 0, 0], vec![0, 1, 2, 3], vec![5, 5, 9, 2, 9]] {
        let renumbered = renumbered(&labels);
        assert_eq!(ari(&labels, &labels), Ratio::from_integer(1));
        assert_eq!(ari(&labels, &renumbered), Ratio::from_integer(1));
        assert_eq!(nmi(&labels, &labels), 1.0);
        assert_eq!(nmi(&labels, &renumbered), 1.0);
    }
}

#[test]
fn a_single_cluster_on_one_side_scores_zero() {
    let single = [2, 2, 2, 2];
    for other in [[0, 0, 1, 1], [0, 1, 2, 3], [0, 1, 1, 1]] {
        assert_eq!(ari(&single, &other), Ratio::from_integer(0));
        assert_eq!(ari(&other, &single), Ratio::from_integer(0));
        assert_eq!(nmi(&single, &other), 0.0);
        assert_eq!(nmi(&other, &single), 0.0);
    }
}

#[test]
fn labellings_of_different_lengths_are_an_error() {
    let mismatch = AgreementError::LengthMismatch { first: 3, second: 2 };
    assert_eq!(adjusted_rand_index(&[0, 0, 1], &[0, 1]), Err(mismatch));
    assert_eq!(normalised_mutual_information(&[0, 0, 1], &[0, 1]), Err(mismatch));
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_ari_equals_the_pair_counting_oracle((first, second) in labellings()) {
        prop_assert_eq!(ari(&first, &second), pair_counting_ari(&first, &second));
    }

    #[test]
    fn the_nmi_agrees_with_the_probability_oracle((first, second) in labellings()) {
        let (found, oracle) = (nmi(&first, &second), probability_nmi(&first, &second));
        prop_assert!((found - oracle).abs() <= 1e-12, "{found} differs from the oracle's {oracle}");
    }

    #[test]
    fn renumbering_either_side_changes_neither_value((first, second) in labellings()) {
        let (ari_value, nmi_value) = (ari(&first, &second), nmi(&first, &second));
        prop_assert_eq!(ari(&renumbered(&first), &second), ari_value);
        prop_assert_eq!(ari(&first, &renumbered(&second)), ari_value);
        prop_assert_eq!(nmi(&renumbered(&first), &second), nmi_value);
        prop_assert_eq!(nmi(&first, &renumbered(&second)), nmi_value);
    }
}
