//! The seeded generators: determinism, symmetric acceptability, capacities, and
//! small roommates instances without a stable matching.

use campion_stable_matching::brute_force::roommates_stable_matchings;
use campion_stable_matching::generators::{GeneratorError, UniformRoommates, UniformTwoSided};
use campion_stable_matching::{AgentId, TwoSided};

const HOSPITALS: UniformTwoSided = UniformTwoSided {
    proposers: 8,
    receivers: 4,
    acceptance_percent: 60,
    max_capacity: 3,
};

const ROOMMATES: UniformRoommates = UniformRoommates {
    agents: 7,
    acceptance_percent: 60,
};

#[test]
fn a_seed_fixes_the_instance() {
    assert_eq!(HOSPITALS.generate(3), HOSPITALS.generate(3));
    assert_ne!(HOSPITALS.generate(3), HOSPITALS.generate(4));
    assert_eq!(ROOMMATES.generate(3), ROOMMATES.generate(3));
    assert_ne!(ROOMMATES.generate(3), ROOMMATES.generate(4));
}

#[test]
fn acceptability_is_symmetric() {
    for seed in 0..20 {
        let instance = HOSPITALS.generate(seed).unwrap();
        for proposer in (0..instance.proposer_count()).map(AgentId::new) {
            for &receiver in instance.proposer_list(proposer) {
                assert!(instance.receiver_list(receiver).contains(&proposer));
            }
        }
        let instance = ROOMMATES.generate(seed).unwrap();
        for agent in (0..instance.agent_count()).map(AgentId::new) {
            for &other in instance.list(agent) {
                assert!(instance.list(other).contains(&agent));
            }
        }
    }
}

#[test]
fn lists_are_complete_or_incomplete_as_asked() {
    let complete = UniformTwoSided {
        acceptance_percent: 100,
        ..HOSPITALS
    };
    let list_lengths = |instance: &TwoSided| {
        (0..instance.proposer_count())
            .map(|proposer| instance.proposer_list(AgentId::new(proposer)).len())
            .collect::<Vec<_>>()
    };

    for seed in 0..20 {
        assert!(
            list_lengths(&complete.generate(seed).unwrap())
                .iter()
                .all(|&length| length == 4)
        );
    }
    let incomplete: Vec<usize> = (0..20)
        .flat_map(|seed| list_lengths(&HOSPITALS.generate(seed).unwrap()))
        .collect();
    assert!(incomplete.iter().any(|&length| length < 4));
    assert!(incomplete.iter().any(|&length| length > 0));
}

#[test]
fn capacities_run_from_one_to_the_largest() {
    let capacities: Vec<u32> = (0..20)
        .flat_map(|seed| {
            let instance = HOSPITALS.generate(seed).unwrap();
            (0..instance.receiver_count()).map(move |receiver| instance.capacity(AgentId::new(receiver)))
        })
        .collect();

    for capacity in 1..=3 {
        assert!(capacities.contains(&capacity));
    }
    assert!(capacities.iter().all(|&capacity| (1..=3).contains(&capacity)));
}

#[test]
fn some_small_roommates_have_no_stable_matching() {
    let roommates = UniformRoommates {
        agents: 4,
        acceptance_percent: 100,
    };
    let without = (0..200)
        .filter(|&seed| {
            let instance = roommates.generate(seed).unwrap();
            roommates_stable_matchings(&instance).unwrap().is_empty()
        })
        .count();

    assert!((1..200).contains(&without), "{without} of 200 have none");
}

#[test]
fn parameters_out_of_range_are_refused() {
    let two_sided = UniformTwoSided {
        acceptance_percent: 101,
        ..HOSPITALS
    };
    let without_places = UniformTwoSided {
        max_capacity: 0,
        ..HOSPITALS
    };
    let roommates = UniformRoommates {
        acceptance_percent: 101,
        ..ROOMMATES
    };

    assert_eq!(
        two_sided.generate(0),
        Err(GeneratorError::AcceptancePercent { percent: 101 })
    );
    assert_eq!(without_places.generate(0), Err(GeneratorError::ZeroCapacity));
    assert_eq!(
        roommates.generate(0),
        Err(GeneratorError::AcceptancePercent { percent: 101 })
    );
}
