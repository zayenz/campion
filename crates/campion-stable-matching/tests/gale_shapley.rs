//! Gale-Shapley against the oracle's proposer-optimal matching, on generated
//! marriage and hospitals/residents instances.

use campion_core::SolutionChecker;
use campion_stable_matching::brute_force::two_sided_stable_matchings;
use campion_stable_matching::check::Pair;
use campion_stable_matching::gale_shapley::stable_matching;
use campion_stable_matching::generators::UniformTwoSided;
use campion_stable_matching::{AgentId, TwoSided};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

fn ids(ids: &[u32]) -> Vec<AgentId> {
    ids.iter().copied().map(AgentId::new).collect()
}

fn pairs(pairs: &[(u32, u32)]) -> Vec<Pair> {
    let pair = |&(proposer, receiver): &(u32, u32)| Pair {
        proposer: AgentId::new(proposer),
        receiver: AgentId::new(receiver),
    };
    pairs.iter().map(pair).collect()
}

/// Small instances of every kind: marriage and hospitals/residents, with complete
/// and incomplete lists, and more proposers or receivers on either side.
fn small_instances() -> impl Iterator<Item = (String, TwoSided)> {
    let shapes = [(5, 5, 1), (4, 6, 1), (6, 4, 1), (6, 3, 3), (5, 2, 4)];
    let acceptances = [100, 70, 40];
    shapes
        .into_iter()
        .flat_map(move |(proposers, receivers, max_capacity)| {
            acceptances.into_iter().flat_map(move |acceptance_percent| {
                let parameters = UniformTwoSided {
                    proposers,
                    receivers,
                    acceptance_percent,
                    max_capacity,
                };
                (0..40).map(move |seed| {
                    (
                        format!("{parameters:?} seed {seed}"),
                        parameters.generate(seed).unwrap(),
                    )
                })
            })
        })
}

#[test]
fn gale_shapley_gives_the_oracles_proposer_optimal_matching() {
    for (name, instance) in small_instances() {
        let matching = stable_matching(&instance);
        let oracle = two_sided_stable_matchings(&instance).unwrap();

        assert_eq!(
            instance.recompute_cost(&matching),
            Ok(2 * matching.len() as i64),
            "{name}"
        );
        assert_eq!(matching, oracle[0], "{name}");
    }
}

#[test]
fn a_hospital_takes_its_best_residents() {
    // The hospitals fixture: hospital 0 has two places and hospital 1 one.
    let instance = TwoSided::new(
        vec![ids(&[0, 1]), ids(&[1, 0]), ids(&[1])],
        vec![ids(&[1, 0]), ids(&[0, 2, 1])],
        vec![2, 1],
    )
    .unwrap();

    assert_eq!(stable_matching(&instance), pairs(&[(0, 0), (1, 0), (2, 1)]));
}

#[test]
fn proposers_with_empty_or_rejected_lists_stay_unmatched() {
    // Proposer 0 accepts nobody, and receiver 0 prefers proposer 2 to proposer 1.
    let instance = TwoSided::new(vec![ids(&[]), ids(&[0]), ids(&[0])], vec![ids(&[2, 1])], vec![1]).unwrap();
    let empty = TwoSided::new(Vec::new(), Vec::new(), Vec::new()).unwrap();

    assert_eq!(stable_matching(&instance), pairs(&[(2, 0)]));
    assert_eq!(stable_matching(&empty), []);
}

/// Returns `instance` with proposer `p` renamed `proposer_names[p]` and receiver
/// `r` renamed `receiver_names[r]`.
fn relabelled(instance: &TwoSided, proposer_names: &[usize], receiver_names: &[usize]) -> TwoSided {
    let rename = |names: &[usize], list: &[AgentId]| -> Vec<AgentId> {
        list.iter()
            .map(|agent| AgentId::new(names[agent.index()] as u32))
            .collect()
    };
    let mut proposer_lists = vec![Vec::new(); proposer_names.len()];
    for (proposer, &name) in proposer_names.iter().enumerate() {
        proposer_lists[name] = rename(receiver_names, instance.proposer_list(AgentId::new(proposer as u32)));
    }
    let mut receiver_lists = vec![Vec::new(); receiver_names.len()];
    let mut capacities = vec![0; receiver_names.len()];
    for (receiver, &name) in receiver_names.iter().enumerate() {
        let receiver = AgentId::new(receiver as u32);
        receiver_lists[name] = rename(proposer_names, instance.receiver_list(receiver));
        capacities[name] = instance.capacity(receiver);
    }
    TwoSided::new(proposer_lists, receiver_lists, capacities).unwrap()
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn relabelling_the_agents_relabels_the_matching(
        seed: u64,
        salt: u64,
        proposers in 0_u32..12,
        receivers in 0_u32..8,
        acceptance_percent in 0_u32..=100,
        max_capacity in 1_u32..4,
    ) {
        let parameters = UniformTwoSided { proposers, receivers, acceptance_percent, max_capacity };
        let instance = parameters.generate(seed).unwrap();
        let proposer_names = shuffled(proposers as usize, salt);
        let receiver_names = shuffled(receivers as usize, salt.rotate_left(32));

        let matching = stable_matching(&instance);
        let renamed = stable_matching(&relabelled(&instance, &proposer_names, &receiver_names));

        let name = |names: &[usize], agent: AgentId| AgentId::new(names[agent.index()] as u32);
        let mut expected: Vec<Pair> = matching
            .iter()
            .map(|pair| Pair {
                proposer: name(&proposer_names, pair.proposer),
                receiver: name(&receiver_names, pair.receiver),
            })
            .collect();
        expected.sort_by_key(|pair| pair.proposer);
        prop_assert_eq!(renamed.len(), matching.len());
        prop_assert_eq!(renamed, expected);
    }
}
