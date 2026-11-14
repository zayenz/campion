//! Egalitarian and minimum-weight stable marriage: the optimum against the
//! oracle's stable matchings, the certificate check against tampered
//! certificates, the refusals, and relabelling.

use campion_core::SolutionChecker;
use campion_stable_matching::brute_force::two_sided_stable_matchings;
use campion_stable_matching::check::{Pair, Violation};
use campion_stable_matching::generators::UniformTwoSided;
use campion_stable_matching::optimal::{
    CertificateViolation, Objective, OptimalError, OptimalMatching, stable_matching,
};
use campion_stable_matching::rotations::{CapacityAboveOne, RotationId};
use campion_stable_matching::{Agent, AgentId, TwoSided};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

const OBJECTIVES: [Objective; 2] = [Objective::Egalitarian, Objective::Weight];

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

/// Returns `instance` with a weight from -15 to 25 on every pair, which follows
/// from `seed` and the pair's agents.
fn weighted(instance: TwoSided, seed: u64) -> TwoSided {
    let weights = (0..instance.proposer_count())
        .map(|proposer| {
            let list = instance.proposer_list(AgentId::new(proposer));
            list.iter()
                .map(|receiver| {
                    let mix = seed
                        .wrapping_mul(7919)
                        .wrapping_add(u64::from(proposer) * 104_729)
                        .wrapping_add(receiver.index() as u64 * 1_299_709);
                    (mix % 41) as i64 - 15
                })
                .collect()
        })
        .collect();
    instance.with_weights(weights).unwrap()
}

/// Returns the cost of `matching` under `objective`, read from the lists.
fn cost_of(instance: &TwoSided, objective: Objective, matching: &[Pair]) -> i64 {
    let position = |list: &[AgentId], agent: AgentId| list.iter().position(|&listed| listed == agent).unwrap();
    matching
        .iter()
        .map(|pair| {
            let proposer_rank = position(instance.proposer_list(pair.proposer), pair.receiver);
            match objective {
                Objective::Egalitarian => {
                    let receiver_rank = position(instance.receiver_list(pair.receiver), pair.proposer);
                    (proposer_rank + receiver_rank + 2) as i64
                }
                Objective::Weight => instance.proposer_weights(pair.proposer).unwrap()[proposer_rank],
            }
        })
        .sum()
}

/// Small weighted marriage instances with complete and incomplete lists, and more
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
                let instance = weighted(parameters.generate(seed).unwrap(), seed);
                (format!("{parameters:?} seed {seed}"), instance)
            })
        })
    })
}

#[test]
fn the_optimum_is_the_oracles_cheapest_stable_matching() {
    for (name, instance) in small_instances() {
        let oracle = two_sided_stable_matchings(&instance).unwrap();
        for objective in OBJECTIVES {
            let result = stable_matching(&instance, objective).unwrap();
            let cheapest = oracle
                .iter()
                .map(|matching| cost_of(&instance, objective, matching))
                .min()
                .unwrap();

            assert_eq!(result.cost, cheapest, "{name} {objective:?}");
            assert_eq!(
                cost_of(&instance, objective, &result.matching),
                cheapest,
                "{name} {objective:?}"
            );
            assert!(
                instance.recompute_cost(&result.matching).is_ok(),
                "{name} {objective:?}"
            );
            assert_eq!(
                instance.check_optimal(objective, &result),
                Ok(()),
                "{name} {objective:?}"
            );
        }
    }
}

/// The cyclic instance of the rotations tests, whose three stable matchings give
/// everyone a first, second or third choice on one side, with weights that make
/// the middle one the lightest. It has two rotations and an arc between them.
fn cyclic() -> TwoSided {
    TwoSided::new(
        vec![ids(&[0, 1, 2]), ids(&[1, 2, 0]), ids(&[2, 0, 1])],
        vec![ids(&[1, 2, 0]), ids(&[2, 0, 1]), ids(&[0, 1, 2])],
        vec![1; 3],
    )
    .unwrap()
    .with_weights(vec![vec![0, -2, 1], vec![0, -2, 1], vec![0, -1, 1]])
    .unwrap()
}

fn tampered(result: &OptimalMatching, change: impl FnOnce(&mut OptimalMatching)) -> OptimalMatching {
    let mut tampered = result.clone();
    change(&mut tampered);
    tampered
}

#[test]
fn a_tampered_certificate_is_refused() {
    let instance = cyclic();
    let result = stable_matching(&instance, Objective::Weight).unwrap();
    assert_eq!(result.matching, pairs(&[(0, 1), (1, 2), (2, 0)]));
    assert_eq!(result.cost, -5);
    assert_eq!(result.certificate.predecessors, [vec![], vec![RotationId::new(0)]]);
    let [first, second] = [0, 1].map(RotationId::new);
    let check =
        |change: fn(&mut OptimalMatching)| instance.check_optimal(Objective::Weight, &tampered(&result, change));

    // The cut. The first rotation lowers the weight, so leaving it out costs a
    // cut edge, and no flow can enter it without leaving.
    assert!(matches!(
        check(|result| result.certificate.source_side[0] = false),
        Err(CertificateViolation::Cut(_))
    ));
    assert!(matches!(
        check(|result| result.certificate.flows[1] = 1),
        Err(CertificateViolation::Cut(_))
    ));

    // The rotations.
    assert_eq!(
        check(|result| result.certificate.rotations[0][0].receiver = AgentId::new(1)),
        Err(CertificateViolation::NotExposed { rotation: first })
    );
    assert_eq!(
        check(|result| result.certificate.rotations[0] = pairs(&[(0, 0), (1, 1)])),
        Err(CertificateViolation::NotExposed { rotation: first })
    );
    assert_eq!(
        check(|result| result.certificate.rotations[0] = pairs(&[(0, 0), (1, 1), (2, 2), (0, 0), (1, 1), (2, 2)])),
        Err(CertificateViolation::NotExposed { rotation: first })
    );
    assert_eq!(
        check(|result| {
            result.certificate.rotations.pop();
            result.certificate.predecessors.pop();
        }),
        Err(CertificateViolation::NotReceiverOptimal)
    );
    assert_eq!(
        check(|result| {
            result.certificate.proposer_optimal = pairs(&[(0, 1), (1, 2), (2, 0)]);
            result.certificate.rotations.remove(0);
            result.certificate.predecessors = vec![vec![]];
        }),
        Err(CertificateViolation::NotProposerOptimal)
    );
    assert_eq!(
        check(|result| result.certificate.proposer_optimal.clear()),
        Err(CertificateViolation::UnstableStart(Violation::BlockingPair {
            first: Agent::Proposer(AgentId::new(0)),
            second: Agent::Receiver(AgentId::new(0)),
        }))
    );

    // The precedence arcs.
    assert_eq!(
        check(|result| result.certificate.predecessors[1].clear()),
        Err(CertificateViolation::Precedence { rotation: second })
    );
    assert_eq!(
        check(|result| result.certificate.predecessors[0].push(RotationId::new(1))),
        Err(CertificateViolation::Precedence { rotation: first })
    );
    assert_eq!(
        check(|result| {
            result.certificate.predecessors.pop();
        }),
        Err(CertificateViolation::PredecessorCount { rotations: 2, lists: 1 })
    );

    // The matching and its cost.
    assert_eq!(
        check(|result| result.matching = pairs(&[(0, 0), (1, 1), (2, 2)])),
        Err(CertificateViolation::MatchingMismatch)
    );
    assert_eq!(
        check(|result| result.cost = -4),
        Err(CertificateViolation::Cost {
            expected: -5,
            claimed: -4
        })
    );
}

#[test]
fn egalitarian_ties_give_the_smallest_closed_set() {
    // All three stable matchings of the cyclic instance have rank sum 12.
    let result = stable_matching(&cyclic(), Objective::Egalitarian).unwrap();

    assert_eq!(result.matching, pairs(&[(0, 0), (1, 1), (2, 2)]));
    assert_eq!(result.cost, 12);
}

#[test]
fn costs_that_could_overflow_capacities_above_one_and_missing_weights_are_refused() {
    let square = TwoSided::new(
        vec![ids(&[0, 1]), ids(&[1, 0])],
        vec![ids(&[1, 0]), ids(&[0, 1])],
        vec![1, 1],
    )
    .unwrap();
    let heavy = square
        .clone()
        .with_weights(vec![vec![i64::MAX / 4, 0], vec![0, -i64::MAX / 4]])
        .unwrap();
    let hospitals = TwoSided::new(
        vec![ids(&[0, 1]), ids(&[1, 0]), ids(&[1])],
        vec![ids(&[1, 0]), ids(&[0, 2, 1])],
        vec![1, 2],
    )
    .unwrap();
    let capacity = CapacityAboveOne {
        receiver: AgentId::new(1),
        capacity: 2,
    };

    assert_eq!(stable_matching(&heavy, Objective::Weight), Err(OptimalError::Overflow));
    assert!(stable_matching(&heavy, Objective::Egalitarian).is_ok());
    for objective in OBJECTIVES {
        assert_eq!(
            stable_matching(&hospitals, objective),
            Err(OptimalError::CapacityAboveOne(capacity.clone()))
        );
    }
    assert_eq!(
        stable_matching(&square, Objective::Weight),
        Err(OptimalError::NoWeights)
    );

    let result = stable_matching(&square, Objective::Egalitarian).unwrap();
    assert_eq!(
        square.check_optimal(Objective::Weight, &result),
        Err(CertificateViolation::Refused(OptimalError::NoWeights))
    );
}

/// Returns `instance` with proposer `p` renamed `proposer_names[p]` and receiver
/// `r` renamed `receiver_names[r]`, each pair keeping its weight.
fn relabelled(instance: &TwoSided, proposer_names: &[usize], receiver_names: &[usize]) -> TwoSided {
    let rename = |names: &[usize], list: &[AgentId]| -> Vec<AgentId> {
        list.iter()
            .map(|agent| AgentId::new(names[agent.index()] as u32))
            .collect()
    };
    let mut proposer_lists = vec![Vec::new(); proposer_names.len()];
    let mut weights = vec![Vec::new(); proposer_names.len()];
    for (proposer, &name) in proposer_names.iter().enumerate() {
        let proposer = AgentId::new(proposer as u32);
        proposer_lists[name] = rename(receiver_names, instance.proposer_list(proposer));
        weights[name] = instance.proposer_weights(proposer).unwrap().to_vec();
    }
    let mut receiver_lists = vec![Vec::new(); receiver_names.len()];
    for (receiver, &name) in receiver_names.iter().enumerate() {
        receiver_lists[name] = rename(proposer_names, instance.receiver_list(AgentId::new(receiver as u32)));
    }
    TwoSided::new(proposer_lists, receiver_lists, vec![1; receiver_names.len()])
        .unwrap()
        .with_weights(weights)
        .unwrap()
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn relabelling_the_agents_keeps_the_optimal_cost(
        seed: u64,
        salt: u64,
        proposers in 0_u32..8,
        receivers in 0_u32..8,
        acceptance_percent in 0_u32..=100,
    ) {
        let parameters = UniformTwoSided { proposers, receivers, acceptance_percent, max_capacity: 1 };
        let instance = weighted(parameters.generate(seed).unwrap(), seed);
        let proposer_names = shuffled(proposers as usize, salt);
        let receiver_names = shuffled(receivers as usize, salt.rotate_left(32));
        let renamed = relabelled(&instance, &proposer_names, &receiver_names);

        for objective in OBJECTIVES {
            let original = stable_matching(&instance, objective).unwrap();
            let relabelled = stable_matching(&renamed, objective).unwrap();
            prop_assert_eq!(relabelled.cost, original.cost);
            prop_assert_eq!(renamed.check_optimal(objective, &relabelled), Ok(()));
        }
    }
}
