//! The seeded generators: determinism, symmetric acceptability, capacities, small
//! roommates instances without a stable matching, the cultures and the family of
//! Irving and Leather.

use campion_stable_matching::brute_force::roommates_stable_matchings;
use campion_stable_matching::generators::{
    Culture, CultureRoommates, CultureTwoSided, GeneratorError, IrvingLeather, UniformRoommates, UniformTwoSided,
};
use campion_stable_matching::rotations::{RotationId, RotationPoset, rotation_poset};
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

const CULTURES: [Culture; 3] = [
    Culture::Mallows {
        dispersion_per_mille: 500,
    },
    Culture::Euclidean,
    Culture::Attributes { dimensions: 2 },
];

#[test]
fn cultures_give_complete_lists_fixed_by_the_seed() {
    for culture in CULTURES {
        let marriage = CultureTwoSided { size: 9, culture };
        let instance = marriage.generate(3).unwrap();
        assert_eq!(instance, marriage.generate(3).unwrap(), "{culture:?}");
        assert_ne!(instance, marriage.generate(4).unwrap(), "{culture:?}");
        for agent in (0..9).map(AgentId::new) {
            assert_eq!(instance.proposer_list(agent).len(), 9, "{culture:?}");
            assert_eq!(instance.receiver_list(agent).len(), 9, "{culture:?}");
            assert_eq!(instance.capacity(agent), 1, "{culture:?}");
        }

        let roommates = CultureRoommates { agents: 9, culture };
        let instance = roommates.generate(3).unwrap();
        assert_eq!(instance, roommates.generate(3).unwrap(), "{culture:?}");
        assert_ne!(instance, roommates.generate(4).unwrap(), "{culture:?}");
        for agent in (0..9).map(AgentId::new) {
            assert_eq!(instance.list(agent).len(), 8, "{culture:?}");
        }
    }
}

#[test]
fn the_mallows_dispersion_sets_the_expected_swap_distance() {
    let mallows = |dispersion_per_mille| CultureTwoSided {
        size: 20,
        culture: Culture::Mallows { dispersion_per_mille },
    };
    let mean_swaps = |dispersion_per_mille| {
        let lists_per_seed = (0..50).flat_map(|seed| {
            // A seed gives the same central orders at every dispersion.
            let central = mallows(0)
                .generate(seed)
                .unwrap()
                .proposer_list(AgentId::new(0))
                .to_vec();
            let instance = mallows(dispersion_per_mille).generate(seed).unwrap();
            (0..20).map(move |proposer| swap_distance(&central, instance.proposer_list(AgentId::new(proposer))))
        });
        lists_per_seed.sum::<usize>() as f64 / 1000.0
    };

    // An impartial list lies at 20 · 19 / 4 = 95 swaps on average.
    assert_eq!(mean_swaps(0), 0.0);
    assert!((mean_swaps(500) - 47.5).abs() < 2.0, "{}", mean_swaps(500));
    assert!((mean_swaps(1000) - 95.0).abs() < 3.0, "{}", mean_swaps(1000));
}

/// Returns the number of pairs of agents that `order` ranks the other way round
/// from `central`.
fn swap_distance(central: &[AgentId], order: &[AgentId]) -> usize {
    let position = |agent: &AgentId| central.iter().position(|listed| listed == agent).unwrap();
    let positions: Vec<usize> = order.iter().map(position).collect();
    let pairs = positions
        .iter()
        .enumerate()
        .flat_map(|(index, first)| positions[index + 1..].iter().map(move |second| (first, second)));
    pairs.filter(|(first, second)| first > second).count()
}

#[test]
fn euclidean_marriage_has_one_stable_matching() {
    // Both sides rank by the same distance, so the closest pair is matched in every
    // stable matching, and so on down.
    let marriage = CultureTwoSided {
        size: 30,
        culture: Culture::Euclidean,
    };
    for seed in 0..5 {
        let poset = rotation_poset(&marriage.generate(seed).unwrap()).unwrap();
        assert!(poset.rotations().is_empty());
    }
}

#[test]
fn irving_leather_instances_have_the_published_number_of_stable_matchings() {
    // Siala and O'Sullivan give 195,472 stable matchings for size 16.
    let unperturbed = IrvingLeather {
        size: 16,
        swap_percent: 0,
    };
    let poset = rotation_poset(&unperturbed.generate(1).unwrap()).unwrap();
    assert_eq!(closed_set_count(&poset), 195_472);

    let perturbed = IrvingLeather {
        swap_percent: 20,
        ..unperturbed
    };
    assert_eq!(perturbed.generate(1), perturbed.generate(1));
    assert_ne!(perturbed.generate(1), unperturbed.generate(1));
}

/// Returns the number of closed sets of `poset`, which is the number of stable
/// matchings of its instance.
fn closed_set_count(poset: &RotationPoset) -> u64 {
    fn count(poset: &RotationPoset, next: usize, is_member: &mut Vec<bool>) -> u64 {
        if next == poset.rotations().len() {
            return 1;
        }
        let without = count(poset, next + 1, is_member);
        let rotation = RotationId::new(next as u32);
        if !poset
            .predecessors(rotation)
            .iter()
            .all(|predecessor| is_member[predecessor.index()])
        {
            return without;
        }
        is_member[next] = true;
        let with = count(poset, next + 1, is_member);
        is_member[next] = false;
        without + with
    }
    count(poset, 0, &mut vec![false; poset.rotations().len()])
}

#[test]
fn culture_and_irving_leather_parameters_out_of_range_are_refused() {
    let dispersed = CultureTwoSided {
        size: 4,
        culture: Culture::Mallows {
            dispersion_per_mille: 1001,
        },
    };
    let flat = CultureRoommates {
        agents: 4,
        culture: Culture::Attributes { dimensions: 0 },
    };

    assert_eq!(
        dispersed.generate(0),
        Err(GeneratorError::Dispersion { per_mille: 1001 })
    );
    assert_eq!(flat.generate(0), Err(GeneratorError::ZeroDimensions));
    assert_eq!(
        IrvingLeather {
            size: 12,
            swap_percent: 0
        }
        .generate(0),
        Err(GeneratorError::NotPowerOfTwo { size: 12 })
    );
    assert_eq!(
        IrvingLeather {
            size: 16,
            swap_percent: 101
        }
        .generate(0),
        Err(GeneratorError::SwapPercent { percent: 101 })
    );
}
