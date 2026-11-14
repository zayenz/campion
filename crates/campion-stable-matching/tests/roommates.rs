//! Irving's stable roommates against the oracle on generated instances, on
//! instances from the literature, and with its proof of non-existence tampered
//! with.

use campion_core::SolutionChecker;
use campion_stable_matching::brute_force::roommates_stable_matchings;
use campion_stable_matching::check::Violation;
use campion_stable_matching::generators::UniformRoommates;
use campion_stable_matching::roommates::{RoommatesOutcome, stable_matching};
use campion_stable_matching::{Agent, AgentId, Roommates};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

fn ids(ids: &[u32]) -> Vec<AgentId> {
    ids.iter().copied().map(AgentId::new).collect()
}

fn roommates(lists: &[&[u32]]) -> Roommates {
    Roommates::new(lists.iter().map(|list| ids(list)).collect()).unwrap()
}

fn pairs(pairs: &[[u32; 2]]) -> Vec<[AgentId; 2]> {
    pairs.iter().map(|pair| pair.map(AgentId::new)).collect()
}

/// Returns the parties of an infeasible outcome, after confirming them.
fn confirmed_parties(instance: &Roommates) -> Vec<Vec<AgentId>> {
    let RoommatesOutcome::Infeasible { parties } = stable_matching(instance) else {
        panic!("the instance has a stable matching");
    };
    assert_eq!(instance.check_no_stable_matching(&parties), Ok(()));
    parties
}

/// Gale and Shapley's roommates without a stable matching: a, b and c rank each
/// other in a cycle, and everyone ranks d last. Phase one empties d's list.
fn cycle_of_three() -> Roommates {
    roommates(&[&[1, 2, 3], &[2, 0, 3], &[0, 1, 3], &[0, 1, 2]])
}

/// Small instances with complete lists and with each pair acceptable with a
/// chance of 70% or 40%.
fn small_instances() -> impl Iterator<Item = (String, Roommates)> {
    (4..=9).flat_map(|agents| {
        [100, 70, 40].into_iter().flat_map(move |acceptance_percent| {
            let parameters = UniformRoommates {
                agents,
                acceptance_percent,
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
fn irving_finds_a_stable_matching_exactly_when_the_oracle_does() {
    let mut infeasible = 0;
    for (name, instance) in small_instances() {
        let oracle = roommates_stable_matchings(&instance).unwrap();
        match stable_matching(&instance) {
            RoommatesOutcome::Stable(matching) => {
                assert_eq!(
                    instance.recompute_cost(&matching),
                    Ok(2 * matching.len() as i64),
                    "{name}"
                );
                assert!(oracle.contains(&matching), "{name}");
            }
            RoommatesOutcome::Infeasible { parties } => {
                assert_eq!(oracle, Vec::<Vec<[AgentId; 2]>>::new(), "{name}");
                assert_eq!(instance.check_no_stable_matching(&parties), Ok(()), "{name}");
                infeasible += 1;
            }
        }
    }
    assert!(infeasible > 0);
}

#[test]
fn an_agent_with_an_empty_list_stays_unmatched() {
    // Agent 2 accepts nobody; agents 0 and 1 accept each other.
    let instance = roommates(&[&[1], &[0], &[]]);

    let RoommatesOutcome::Stable(matching) = stable_matching(&instance) else {
        panic!("the instance has a stable matching");
    };
    assert_eq!(matching, pairs(&[[0, 1]]));
    assert_eq!(instance.recompute_cost(&matching), Ok(2));
}

#[test]
fn the_cycle_of_three_has_no_stable_matching() {
    let instance = cycle_of_three();

    assert_eq!(confirmed_parties(&instance), [ids(&[0, 1, 2])]);
}

#[test]
fn a_tampered_partition_is_refused() {
    let instance = cycle_of_three();
    let roommate = |id| Agent::Roommate(AgentId::new(id));

    // Reversed, each agent's successor is its predecessor before.
    assert_eq!(
        instance.check_no_stable_matching(&[ids(&[0, 2, 1])]),
        Err(Violation::PrefersPredecessor { agent: roommate(0) })
    );
    // Without the odd party, a, b and c are alone and block.
    assert_eq!(
        instance.check_no_stable_matching(&[]),
        Err(Violation::BlockingPair {
            first: roommate(0),
            second: roommate(1)
        })
    );
    // As a pair and two singles nobody blocks, but no party is odd: a stable
    // partition, though not one of this instance.
    let stable_pairs = roommates(&[&[1], &[0], &[3], &[2]]);
    assert_eq!(
        stable_pairs.check_no_stable_matching(&[ids(&[0, 1]), ids(&[2, 3])]),
        Err(Violation::NoOddParty)
    );
    // d does not accept itself, so it cannot be its own successor.
    assert_eq!(
        instance.check_no_stable_matching(&[ids(&[0, 1, 2]), ids(&[3])]),
        Err(Violation::Unacceptable {
            first: roommate(3),
            second: roommate(3)
        })
    );
    assert_eq!(
        instance.check_no_stable_matching(&[ids(&[0, 1, 2]), ids(&[2, 3])]),
        Err(Violation::MatchedTwice { agent: roommate(2) })
    );
    assert_eq!(
        instance.check_no_stable_matching(&[ids(&[0, 1, 4])]),
        Err(Violation::UnknownAgent { agent: roommate(4) })
    );
}

#[test]
fn a_party_without_an_odd_cycle_proves_nothing() {
    // Four agents in a cycle of preferences have stable matchings, so the cycle as
    // one party is stable but even.
    let instance = roommates(&[&[1, 3], &[2, 0], &[3, 1], &[0, 2]]);

    assert_eq!(
        instance.check_no_stable_matching(&[ids(&[0, 1, 2, 3])]),
        Err(Violation::NoOddParty)
    );
    assert!(matches!(stable_matching(&instance), RoommatesOutcome::Stable(_)));
}

#[test]
fn examples_from_the_literature_give_the_expected_answers() {
    // The worked example of six agents in the English Wikipedia article on the
    // stable roommates problem, numbered from zero. It has two stable matchings,
    // and Irving's algorithm finds the one that the article derives.
    let six = roommates(&[
        &[2, 3, 1, 5, 4],
        &[5, 4, 3, 0, 2],
        &[1, 3, 4, 0, 5],
        &[4, 1, 2, 5, 0],
        &[2, 0, 1, 3, 5],
        &[4, 0, 2, 3, 1],
    ]);
    assert_eq!(
        stable_matching(&six),
        RoommatesOutcome::Stable(pairs(&[[0, 5], [1, 3], [2, 4]]))
    );
    assert_eq!(roommates_stable_matchings(&six).unwrap().len(), 2);

    // Gale and Shapley (1962), four agents without a stable matching.
    assert_eq!(confirmed_parties(&cycle_of_three()), [ids(&[0, 1, 2])]);
}

#[test]
fn a_rotation_over_every_agent_that_is_even_is_eliminated() {
    // Phase one deletes nothing. The rotation through 0, 1, 3 and 2 has its
    // x-agents as its y-agents, but it is not singular, and eliminating it leaves
    // a stable matching.
    let instance = roommates(&[&[1, 3, 2], &[3, 2, 0], &[0, 1, 3], &[2, 0, 1]]);

    assert_eq!(
        stable_matching(&instance),
        RoommatesOutcome::Stable(pairs(&[[0, 3], [1, 2]]))
    );
}

#[test]
fn an_odd_cycle_of_five_has_no_stable_matching() {
    // Each agent ranks the next agent around the cycle first and the one before it
    // second, so the lists form one odd party.
    let instance = roommates(&[&[1, 4], &[2, 0], &[3, 1], &[4, 2], &[0, 3]]);

    assert_eq!(confirmed_parties(&instance), [ids(&[0, 1, 2, 3, 4])]);
}

#[test]
fn an_odd_party_comes_with_the_pairs_of_the_other_agents() {
    // The cycle of three, and two more agents who accept only each other.
    let instance = roommates(&[&[1, 2], &[2, 0], &[0, 1], &[4], &[3]]);

    assert_eq!(confirmed_parties(&instance), [ids(&[0, 1, 2]), ids(&[3, 4])]);
}

/// Returns `instance` with agent `a` renamed `names[a]`.
fn relabelled(instance: &Roommates, names: &[usize]) -> Roommates {
    let mut lists = vec![Vec::new(); names.len()];
    for (agent, &name) in names.iter().enumerate() {
        let list = instance.list(AgentId::new(agent as u32));
        lists[name] = list
            .iter()
            .map(|other| AgentId::new(names[other.index()] as u32))
            .collect();
    }
    Roommates::new(lists).unwrap()
}

/// Returns the number of matched agents of a stable outcome, or `None` for an
/// infeasible one, after confirming either with the checker.
fn checked_size(instance: &Roommates) -> Option<i64> {
    match stable_matching(instance) {
        RoommatesOutcome::Stable(matching) => Some(instance.recompute_cost(&matching).unwrap()),
        RoommatesOutcome::Infeasible { parties } => {
            instance.check_no_stable_matching(&parties).unwrap();
            None
        }
    }
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn relabelling_the_agents_keeps_existence_and_size(
        seed: u64,
        salt: u64,
        agents in 0_u32..40,
        acceptance_percent in 0_u32..=100,
    ) {
        let instance = UniformRoommates { agents, acceptance_percent }.generate(seed).unwrap();
        let names = shuffled(agents as usize, salt);

        prop_assert_eq!(checked_size(&relabelled(&instance, &names)), checked_size(&instance));
    }
}
