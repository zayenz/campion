//! The rotation poset of stable marriage: its closed sets against the oracle's
//! stable matchings, hand-made instances with known rotations, relabelling and
//! the refusal of capacities above one.

use std::collections::HashSet;

use campion_core::SolutionChecker;
use campion_stable_matching::brute_force::two_sided_stable_matchings;
use campion_stable_matching::check::Pair;
use campion_stable_matching::generators::UniformTwoSided;
use campion_stable_matching::rotations::{CapacityAboveOne, ClosedSetError, RotationId, RotationPoset, rotation_poset};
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

/// Returns every closed set of `poset`, each in id order.
fn closed_sets(poset: &RotationPoset) -> Vec<Vec<RotationId>> {
    fn extend(poset: &RotationPoset, next: u32, set: &mut Vec<RotationId>, sets: &mut Vec<Vec<RotationId>>) {
        if next as usize == poset.rotations().len() {
            sets.push(set.clone());
            return;
        }
        extend(poset, next + 1, set, sets);
        let rotation = RotationId::new(next);
        let predecessors = poset.predecessors(rotation);
        assert!(predecessors.iter().all(|&predecessor| predecessor < rotation));
        if predecessors.iter().all(|predecessor| set.contains(predecessor)) {
            set.push(rotation);
            extend(poset, next + 1, set, sets);
            set.pop();
        }
    }
    let mut sets = Vec::new();
    extend(poset, 0, &mut Vec::new(), &mut sets);
    sets
}

/// Returns the precedence relation of `poset`, the transitive closure of its
/// arcs, as pairs of the earlier and the later rotation.
fn precedence_closure(poset: &RotationPoset) -> HashSet<(RotationId, RotationId)> {
    let mut closure = HashSet::new();
    // Predecessors have lower ids, so each rotation's ancestors are known before
    // its own.
    let mut ancestors: Vec<HashSet<RotationId>> = Vec::new();
    for later in 0..poset.rotations().len() as u32 {
        let later = RotationId::new(later);
        let mut own = HashSet::new();
        for &predecessor in poset.predecessors(later) {
            own.insert(predecessor);
            own.extend(ancestors[predecessor.index()].iter().copied());
        }
        closure.extend(own.iter().map(|&earlier| (earlier, later)));
        ancestors.push(own);
    }
    closure
}

/// Returns the id of the rotation with exactly `expected` as its pairs.
fn id_of(poset: &RotationPoset, expected: &[(u32, u32)]) -> RotationId {
    let expected = pairs(expected);
    let index = poset
        .rotations()
        .iter()
        .position(|rotation| rotation.pairs() == expected)
        .unwrap_or_else(|| panic!("no rotation {expected:?}"));
    RotationId::new(index as u32)
}

/// Small marriage instances with complete and incomplete lists, and more
/// proposers or receivers on either side.
fn small_instances() -> impl Iterator<Item = (String, TwoSided)> {
    let shapes = [(5, 5), (4, 6), (6, 4)];
    let acceptances = [100, 70, 40];
    shapes.into_iter().flat_map(move |(proposers, receivers)| {
        acceptances.into_iter().flat_map(move |acceptance_percent| {
            let parameters = UniformTwoSided {
                proposers,
                receivers,
                acceptance_percent,
                max_capacity: 1,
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
fn closed_sets_give_the_oracles_stable_matchings_once_each() {
    for (name, instance) in small_instances() {
        let poset = rotation_poset(&instance).unwrap();
        let oracle = two_sided_stable_matchings(&instance).unwrap();

        let matchings: Vec<Vec<Pair>> = closed_sets(&poset)
            .iter()
            .map(|set| poset.matching(set).unwrap())
            .collect();
        for matching in &matchings {
            assert_eq!(
                instance.recompute_cost(matching),
                Ok(2 * matching.len() as i64),
                "{name}"
            );
        }
        let distinct: HashSet<&Vec<Pair>> = matchings.iter().collect();
        assert_eq!(distinct.len(), matchings.len(), "{name}");
        assert_eq!(distinct, oracle.iter().collect(), "{name}");
        assert_eq!(poset.proposer_optimal(), oracle[0], "{name}");
    }
}

/// Knuth's instance of four men and four women with ten stable matchings (Knuth
/// 1976), the size-four member of Irving and Leather's family. Men A to D are
/// proposers 0 to 3 and women a to d receivers 0 to 3. The men's lists are abcd,
/// badc, cdab and dcba, and the women's DCBA, CDAB, BADC and ABCD.
fn knuth() -> TwoSided {
    TwoSided::new(
        vec![
            ids(&[0, 1, 2, 3]),
            ids(&[1, 0, 3, 2]),
            ids(&[2, 3, 0, 1]),
            ids(&[3, 2, 1, 0]),
        ],
        vec![
            ids(&[3, 2, 1, 0]),
            ids(&[2, 3, 0, 1]),
            ids(&[1, 0, 3, 2]),
            ids(&[0, 1, 2, 3]),
        ],
        vec![1; 4],
    )
    .unwrap()
}

#[test]
fn knuths_instance_has_six_rotations_in_three_layers() {
    let poset = rotation_poset(&knuth()).unwrap();

    // Each rotation swaps the partners of two men. The first layer is exposed in
    // the men-optimal matching, and each later rotation needs both of the layer
    // before it.
    let first_layer = [id_of(&poset, &[(0, 0), (1, 1)]), id_of(&poset, &[(2, 2), (3, 3)])];
    let second_layer = [id_of(&poset, &[(0, 1), (3, 2)]), id_of(&poset, &[(1, 0), (2, 3)])];
    let third_layer = [id_of(&poset, &[(0, 2), (1, 3)]), id_of(&poset, &[(2, 0), (3, 1)])];
    let mut expected = HashSet::new();
    for later in second_layer {
        expected.extend(first_layer.map(|earlier| (earlier, later)));
    }
    for later in third_layer {
        expected.extend(
            first_layer
                .into_iter()
                .chain(second_layer)
                .map(|earlier| (earlier, later)),
        );
    }

    assert_eq!(poset.rotations().len(), 6);
    assert_eq!(precedence_closure(&poset), expected);
    assert_eq!(closed_sets(&poset).len(), 10);
    assert_eq!(
        poset.matching(&(0..6).map(RotationId::new).collect::<Vec<_>>()),
        Ok(pairs(&[(0, 3), (1, 2), (2, 1), (3, 0)]))
    );
}

#[test]
fn the_cyclic_instance_has_two_rotations_in_a_chain() {
    // Three men and three women whose lists are rows of a cyclic Latin square,
    // with each woman ranking last the man who ranks her first. Its stable
    // matchings give everyone their first, second or third choice on one side.
    let instance = TwoSided::new(
        vec![ids(&[0, 1, 2]), ids(&[1, 2, 0]), ids(&[2, 0, 1])],
        vec![ids(&[1, 2, 0]), ids(&[2, 0, 1]), ids(&[0, 1, 2])],
        vec![1; 3],
    )
    .unwrap();
    let poset = rotation_poset(&instance).unwrap();

    let first = id_of(&poset, &[(0, 0), (1, 1), (2, 2)]);
    let second = id_of(&poset, &[(0, 1), (1, 2), (2, 0)]);
    assert_eq!(poset.rotations().len(), 2);
    assert_eq!(precedence_closure(&poset), HashSet::from([(first, second)]));
    assert_eq!(closed_sets(&poset).len(), 3);
}

#[test]
fn a_set_that_is_not_closed_or_names_an_unknown_rotation_is_refused() {
    let poset = rotation_poset(&knuth()).unwrap();
    let later = id_of(&poset, &[(0, 1), (3, 2)]);

    assert_eq!(
        poset.matching(&[later]),
        Err(ClosedSetError::MissingPredecessor {
            rotation: later,
            predecessor: poset.predecessors(later)[0],
        })
    );
    assert_eq!(
        poset.matching(&[RotationId::new(6)]),
        Err(ClosedSetError::UnknownRotation {
            rotation: RotationId::new(6)
        })
    );
}

#[test]
fn an_instance_with_one_stable_matching_has_no_rotations() {
    // Proposer 0 accepts nobody, and receiver 0 prefers proposer 2 to proposer 1.
    let unique = TwoSided::new(vec![ids(&[]), ids(&[0]), ids(&[0])], vec![ids(&[2, 1])], vec![1]).unwrap();
    let empty = TwoSided::new(Vec::new(), Vec::new(), Vec::new()).unwrap();

    for instance in [unique, empty] {
        let poset = rotation_poset(&instance).unwrap();
        assert_eq!(poset.rotations(), []);
        assert_eq!(poset.matching(&[]).unwrap(), poset.proposer_optimal());
    }
}

#[test]
fn a_receiver_with_capacity_above_one_is_refused() {
    let hospitals = TwoSided::new(
        vec![ids(&[0, 1]), ids(&[1, 0]), ids(&[1])],
        vec![ids(&[1, 0]), ids(&[0, 2, 1])],
        vec![1, 2],
    )
    .unwrap();

    assert_eq!(
        rotation_poset(&hospitals),
        Err(CapacityAboveOne {
            receiver: AgentId::new(1),
            capacity: 2
        })
    );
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
    for (receiver, &name) in receiver_names.iter().enumerate() {
        receiver_lists[name] = rename(proposer_names, instance.receiver_list(AgentId::new(receiver as u32)));
    }
    TwoSided::new(proposer_lists, receiver_lists, vec![1; receiver_names.len()]).unwrap()
}

/// Returns the rotations of `poset` as sorted lists of (proposer, receiver)
/// pairs, each renamed by `name` and started at its lowest proposer.
fn canonical_rotations(poset: &RotationPoset, name: impl Fn(Pair) -> (u32, u32)) -> Vec<Vec<(u32, u32)>> {
    let mut rotations: Vec<Vec<(u32, u32)>> = poset
        .rotations()
        .iter()
        .map(|rotation| {
            let mut pairs: Vec<(u32, u32)> = rotation.pairs().iter().map(|&pair| name(pair)).collect();
            let lowest = (0..pairs.len()).min_by_key(|&index| pairs[index].0).unwrap();
            pairs.rotate_left(lowest);
            pairs
        })
        .collect();
    rotations.sort();
    rotations
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn relabelling_the_agents_relabels_the_rotations(
        seed: u64,
        salt: u64,
        proposers in 0_u32..8,
        receivers in 0_u32..8,
        acceptance_percent in 0_u32..=100,
    ) {
        let parameters = UniformTwoSided { proposers, receivers, acceptance_percent, max_capacity: 1 };
        let instance = parameters.generate(seed).unwrap();
        let proposer_names = shuffled(proposers as usize, salt);
        let receiver_names = shuffled(receivers as usize, salt.rotate_left(32));

        let poset = rotation_poset(&instance).unwrap();
        let renamed = rotation_poset(&relabelled(&instance, &proposer_names, &receiver_names)).unwrap();

        let rename = |pair: Pair| {
            (proposer_names[pair.proposer.index()] as u32, receiver_names[pair.receiver.index()] as u32)
        };
        let keep = |pair: Pair| (pair.proposer.index() as u32, pair.receiver.index() as u32);
        prop_assert_eq!(canonical_rotations(&renamed, keep), canonical_rotations(&poset, rename));
        prop_assert_eq!(closed_sets(&renamed).len(), closed_sets(&poset).len());
    }
}
