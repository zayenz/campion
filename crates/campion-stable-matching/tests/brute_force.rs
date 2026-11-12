//! The oracle on instances with known sets of stable matchings, and on generated
//! ones, where the checker must accept everything it returns.

use campion_core::SolutionChecker;
use campion_stable_matching::brute_force::{BruteForceError, roommates_stable_matchings, two_sided_stable_matchings};
use campion_stable_matching::check::Pair;
use campion_stable_matching::generators::{UniformRoommates, UniformTwoSided};
use campion_stable_matching::{AgentId, Roommates, TwoSided};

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

fn roommate_pairs(pairs: &[[u32; 2]]) -> Vec<[AgentId; 2]> {
    pairs.iter().map(|pair| pair.map(AgentId::new)).collect()
}

#[test]
fn the_cyclic_marriage_has_three_stable_matchings() {
    // Each proposer ranks the receivers in a rotation, and each receiver in the
    // opposite rotation, so everyone gets its first, second or third choice.
    let instance = TwoSided::new(
        vec![ids(&[0, 1, 2]), ids(&[1, 2, 0]), ids(&[2, 0, 1])],
        vec![ids(&[1, 2, 0]), ids(&[2, 0, 1]), ids(&[0, 1, 2])],
        vec![1, 1, 1],
    )
    .unwrap();

    assert_eq!(
        two_sided_stable_matchings(&instance).unwrap(),
        [
            pairs(&[(0, 0), (1, 1), (2, 2)]),
            pairs(&[(0, 1), (1, 2), (2, 0)]),
            pairs(&[(0, 2), (1, 0), (2, 1)]),
        ]
    );
}

#[test]
fn opposed_preferences_give_both_perfect_matchings() {
    let instance = TwoSided::new(
        vec![ids(&[0, 1]), ids(&[1, 0])],
        vec![ids(&[1, 0]), ids(&[0, 1])],
        vec![1, 1],
    )
    .unwrap();

    assert_eq!(
        two_sided_stable_matchings(&instance).unwrap(),
        [pairs(&[(0, 0), (1, 1)]), pairs(&[(0, 1), (1, 0)])]
    );
}

#[test]
fn incomplete_lists_may_leave_an_agent_unmatched() {
    // Proposer 2 accepts only receiver 1, which prefers proposer 0.
    let instance = TwoSided::new(
        vec![ids(&[0, 1]), ids(&[0]), ids(&[1])],
        vec![ids(&[1, 0]), ids(&[0, 2])],
        vec![1, 1],
    )
    .unwrap();

    assert_eq!(
        two_sided_stable_matchings(&instance).unwrap(),
        [pairs(&[(0, 1), (1, 0)])]
    );
}

#[test]
fn a_hospital_fills_its_places() {
    // The hospitals fixture: hospital 0 has two places and hospital 1 one.
    let instance = TwoSided::new(
        vec![ids(&[0, 1]), ids(&[1, 0]), ids(&[1])],
        vec![ids(&[1, 0]), ids(&[0, 2, 1])],
        vec![2, 1],
    )
    .unwrap();

    assert_eq!(
        two_sided_stable_matchings(&instance).unwrap(),
        [pairs(&[(0, 0), (1, 0), (2, 1)])]
    );
}

#[test]
fn gale_and_shapleys_roommates_have_no_stable_matching() {
    let instance = Roommates::new(vec![ids(&[1, 2, 3]), ids(&[2, 0, 3]), ids(&[0, 1, 3]), ids(&[0, 1, 2])]).unwrap();

    assert_eq!(
        roommates_stable_matchings(&instance).unwrap(),
        Vec::<Vec<[AgentId; 2]>>::new()
    );
}

#[test]
fn roommates_find_every_stable_matching() {
    // A marriage of agents 0 and 1 to agents 2 and 3 with opposed preferences.
    let marriage = Roommates::new(vec![ids(&[2, 3]), ids(&[3, 2]), ids(&[1, 0]), ids(&[0, 1])]).unwrap();
    // The roommates fixture without its weights, where agent 3 accepts only agent 0.
    let incomplete = Roommates::new(vec![ids(&[1, 3, 2]), ids(&[2, 0]), ids(&[0, 1]), ids(&[0])]).unwrap();

    assert_eq!(
        roommates_stable_matchings(&marriage).unwrap(),
        [roommate_pairs(&[[0, 2], [1, 3]]), roommate_pairs(&[[0, 3], [1, 2]])]
    );
    assert_eq!(
        roommates_stable_matchings(&incomplete).unwrap(),
        [roommate_pairs(&[[0, 3], [1, 2]])]
    );
}

#[test]
fn large_instances_are_refused() {
    let marriage = UniformTwoSided {
        proposers: 9,
        receivers: 9,
        acceptance_percent: 100,
        max_capacity: 1,
    };
    let roommates = UniformRoommates {
        agents: 12,
        acceptance_percent: 100,
    };

    assert_eq!(
        two_sided_stable_matchings(&marriage.generate(0).unwrap()),
        Err(BruteForceError::TooManyCandidates)
    );
    assert_eq!(
        roommates_stable_matchings(&roommates.generate(0).unwrap()),
        Err(BruteForceError::TooManyCandidates)
    );
}

#[test]
fn every_matching_of_a_generated_instance_is_stable() {
    for seed in 0..100 {
        let hospitals = UniformTwoSided {
            proposers: 5,
            receivers: 3,
            acceptance_percent: 70,
            max_capacity: 2,
        };
        let instance = hospitals.generate(seed).unwrap();
        let matchings = two_sided_stable_matchings(&instance).unwrap();
        assert!(!matchings.is_empty(), "seed {seed} has no stable matching");
        for matching in &matchings {
            assert!(instance.recompute_cost(matching).is_ok(), "seed {seed}");
        }

        let roommates = UniformRoommates {
            agents: 6,
            acceptance_percent: 70,
        };
        let instance = roommates.generate(seed).unwrap();
        for matching in roommates_stable_matchings(&instance).unwrap() {
            assert!(instance.recompute_cost(&matching).is_ok(), "seed {seed}");
        }
    }
}

#[test]
fn the_first_two_sided_matching_is_proposer_optimal() {
    for seed in 0..100 {
        let marriage = UniformTwoSided {
            proposers: 5,
            receivers: 5,
            acceptance_percent: 80,
            max_capacity: 1,
        };
        let instance = marriage.generate(seed).unwrap();
        let matchings = two_sided_stable_matchings(&instance).unwrap();
        let ranks = |matching: &[Pair]| -> Vec<usize> {
            (0..instance.proposer_count())
                .map(|proposer| {
                    let proposer = AgentId::new(proposer);
                    let receiver = matching.iter().find(|pair| pair.proposer == proposer);
                    let list = instance.proposer_list(proposer);
                    receiver.map_or(list.len(), |pair| {
                        list.iter().position(|&listed| listed == pair.receiver).unwrap()
                    })
                })
                .collect()
        };
        let first = ranks(&matchings[0]);
        for matching in &matchings {
            let ranks = ranks(matching);
            assert!(first.iter().zip(&ranks).all(|(best, rank)| best <= rank), "seed {seed}");
        }
    }
}
