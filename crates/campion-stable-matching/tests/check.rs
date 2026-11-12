use campion_core::{CheckError, Solution, SolutionChecker};
use campion_stable_matching::check::{Pair, Violation};
use campion_stable_matching::{Agent, AgentId, Roommates, TwoSided};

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

fn proposer(id: u32) -> Agent {
    Agent::Proposer(AgentId::new(id))
}

fn receiver(id: u32) -> Agent {
    Agent::Receiver(AgentId::new(id))
}

fn roommate(id: u32) -> Agent {
    Agent::Roommate(AgentId::new(id))
}

/// Three proposers and two receivers with incomplete lists. In the stable
/// matching proposer 2 stays unmatched.
fn incomplete_marriage() -> TwoSided {
    TwoSided::new(
        vec![ids(&[0, 1]), ids(&[0]), ids(&[1])],
        vec![ids(&[1, 0]), ids(&[0, 2])],
        vec![1, 1],
    )
    .unwrap()
}

/// The hospitals fixture: hospital 0 has two places and hospital 1 one.
fn hospitals() -> TwoSided {
    TwoSided::new(
        vec![ids(&[0, 1]), ids(&[1, 0]), ids(&[1])],
        vec![ids(&[1, 0]), ids(&[0, 2, 1])],
        vec![2, 1],
    )
    .unwrap()
}

/// The roommates fixture without its weights.
fn roommates() -> Roommates {
    Roommates::new(vec![ids(&[1, 3, 2]), ids(&[2, 0]), ids(&[0, 1]), ids(&[0])]).unwrap()
}

#[test]
fn stable_marriages_are_accepted() {
    let complete = TwoSided::new(
        vec![ids(&[0, 1]), ids(&[0, 1])],
        vec![ids(&[1, 0]), ids(&[0, 1])],
        vec![1, 1],
    )
    .unwrap();
    assert_eq!(complete.recompute_cost(&pairs(&[(1, 0), (0, 1)])), Ok(4));

    let claimed = Solution::new(pairs(&[(1, 0), (0, 1)]), 4).unwrap();
    assert_eq!(incomplete_marriage().check(&claimed), Ok(()));
}

#[test]
fn stable_hospital_assignments_are_accepted() {
    let matching = pairs(&[(0, 0), (1, 0), (2, 1)]);
    assert_eq!(hospitals().recompute_cost(&matching), Ok(6));
}

#[test]
fn stable_roommate_matchings_are_accepted() {
    assert_eq!(roommates().recompute_cost(&roommate_pairs(&[[0, 3], [2, 1]])), Ok(4));

    let with_unmatched = Roommates::new(vec![ids(&[1, 2]), ids(&[0]), ids(&[0])]).unwrap();
    assert_eq!(with_unmatched.recompute_cost(&roommate_pairs(&[[1, 0]])), Ok(2));
}

#[test]
fn a_blocking_pair_of_matched_agents_is_named() {
    let complete = TwoSided::new(
        vec![ids(&[0, 1]), ids(&[0, 1])],
        vec![ids(&[1, 0]), ids(&[0, 1])],
        vec![1, 1],
    )
    .unwrap();
    assert_eq!(
        complete.recompute_cost(&pairs(&[(0, 0), (1, 1)])),
        Err(Violation::BlockingPair {
            first: proposer(1),
            second: receiver(0),
        })
    );

    // Hospital 1 is full, but prefers resident 2 to resident 1.
    assert_eq!(
        hospitals().recompute_cost(&pairs(&[(0, 0), (1, 1)])),
        Err(Violation::BlockingPair {
            first: proposer(2),
            second: receiver(1),
        })
    );
}

#[test]
fn a_blocking_pair_with_unmatched_agents_is_named() {
    let marriage = incomplete_marriage();
    assert_eq!(
        marriage.recompute_cost(&pairs(&[(0, 0), (2, 1)])),
        Err(Violation::BlockingPair {
            first: proposer(1),
            second: receiver(0),
        })
    );
    assert_eq!(
        marriage.recompute_cost(&[].into()),
        Err(Violation::BlockingPair {
            first: proposer(0),
            second: receiver(0),
        })
    );

    // Hospital 0 has a free place, which resident 1 prefers to being unmatched.
    assert_eq!(
        hospitals().recompute_cost(&pairs(&[(0, 0), (2, 1)])),
        Err(Violation::BlockingPair {
            first: proposer(1),
            second: receiver(0),
        })
    );

    assert_eq!(
        roommates().recompute_cost(&roommate_pairs(&[[0, 2]])),
        Err(Violation::BlockingPair {
            first: roommate(0),
            second: roommate(1),
        })
    );
    assert_eq!(
        roommates().recompute_cost(&[].into()),
        Err(Violation::BlockingPair {
            first: roommate(0),
            second: roommate(1),
        })
    );
}

#[test]
fn unacceptable_pairs_are_refused() {
    assert_eq!(
        hospitals().recompute_cost(&pairs(&[(2, 0)])),
        Err(Violation::Unacceptable {
            first: proposer(2),
            second: receiver(0),
        })
    );
    assert_eq!(
        roommates().recompute_cost(&roommate_pairs(&[[2, 3]])),
        Err(Violation::Unacceptable {
            first: roommate(2),
            second: roommate(3),
        })
    );
    assert_eq!(
        roommates().recompute_cost(&roommate_pairs(&[[1, 1]])),
        Err(Violation::Unacceptable {
            first: roommate(1),
            second: roommate(1),
        })
    );
}

#[test]
fn agents_matched_twice_are_refused() {
    assert_eq!(
        hospitals().recompute_cost(&pairs(&[(0, 0), (0, 1)])),
        Err(Violation::MatchedTwice { agent: proposer(0) })
    );
    assert_eq!(
        hospitals().recompute_cost(&pairs(&[(0, 0), (0, 0)])),
        Err(Violation::MatchedTwice { agent: proposer(0) })
    );
    assert_eq!(
        roommates().recompute_cost(&roommate_pairs(&[[0, 1], [1, 2]])),
        Err(Violation::MatchedTwice { agent: roommate(1) })
    );
}

#[test]
fn a_hospital_over_capacity_is_refused() {
    assert_eq!(
        hospitals().recompute_cost(&pairs(&[(0, 1), (2, 1)])),
        Err(Violation::OverCapacity {
            receiver: AgentId::new(1)
        })
    );
    assert_eq!(
        incomplete_marriage().recompute_cost(&pairs(&[(0, 0), (1, 0)])),
        Err(Violation::OverCapacity {
            receiver: AgentId::new(0)
        })
    );
}

#[test]
fn unknown_agents_and_wrong_costs_are_refused() {
    assert_eq!(
        hospitals().recompute_cost(&pairs(&[(0, 2)])),
        Err(Violation::UnknownAgent { agent: receiver(2) })
    );
    assert_eq!(
        roommates().recompute_cost(&roommate_pairs(&[[4, 0]])),
        Err(Violation::UnknownAgent { agent: roommate(4) })
    );

    let claimed = Solution::new(roommate_pairs(&[[0, 3], [2, 1]]), 2).unwrap();
    assert_eq!(
        roommates().check(&claimed),
        Err(CheckError::WrongCost {
            claimed: 2,
            recomputed: 4
        })
    );
}
