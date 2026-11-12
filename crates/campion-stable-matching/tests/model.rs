use campion_stable_matching::{Agent, AgentId, ModelError, Roommates, TwoSided};

fn ids(ids: &[u32]) -> Vec<AgentId> {
    ids.iter().copied().map(AgentId::new).collect()
}

fn id(id: u32) -> AgentId {
    AgentId::new(id)
}

#[test]
fn two_sided_instances_keep_their_lists_and_capacities() {
    let instance = TwoSided::new(vec![ids(&[1, 0]), ids(&[0])], vec![ids(&[1, 0]), ids(&[0])], vec![2, 1]).unwrap();
    assert_eq!((instance.proposer_count(), instance.receiver_count()), (2, 2));
    assert_eq!(instance.proposer_list(id(0)), ids(&[1, 0]));
    assert_eq!(instance.receiver_list(id(0)), ids(&[1, 0]));
    assert_eq!(instance.capacity(id(0)), 2);
    assert_eq!(instance.proposer_weights(id(0)), None);

    let weighted = instance.with_weights(vec![vec![3, 4], vec![5]]).unwrap();
    assert_eq!(weighted.proposer_weights(id(0)), Some(&[3, 4][..]));
}

#[test]
fn asymmetric_acceptability_is_refused_on_either_side() {
    let unreturned = TwoSided::new(vec![ids(&[0, 1])], vec![ids(&[0]), ids(&[])], vec![1, 1]);
    assert_eq!(
        unreturned,
        Err(ModelError::Asymmetric {
            lister: Agent::Proposer(id(0)),
            listed: Agent::Receiver(id(1)),
        })
    );

    let unlisted = TwoSided::new(vec![ids(&[]), ids(&[0])], vec![ids(&[0, 1])], vec![1]);
    assert_eq!(
        unlisted,
        Err(ModelError::Asymmetric {
            lister: Agent::Receiver(id(0)),
            listed: Agent::Proposer(id(0)),
        })
    );

    let roommates = Roommates::new(vec![ids(&[1, 2]), ids(&[0]), ids(&[])]);
    assert_eq!(
        roommates,
        Err(ModelError::Asymmetric {
            lister: Agent::Roommate(id(0)),
            listed: Agent::Roommate(id(2)),
        })
    );
}

#[test]
fn an_agent_listed_twice_is_refused() {
    let two_sided = TwoSided::new(vec![ids(&[0, 0])], vec![ids(&[0])], vec![1]);
    assert_eq!(
        two_sided,
        Err(ModelError::RepeatedAgent {
            lister: Agent::Proposer(id(0)),
            listed: id(0),
        })
    );

    let roommates = Roommates::new(vec![ids(&[1]), ids(&[0, 0])]);
    assert_eq!(
        roommates,
        Err(ModelError::RepeatedAgent {
            lister: Agent::Roommate(id(1)),
            listed: id(0),
        })
    );
}

#[test]
fn an_id_out_of_range_is_refused() {
    let two_sided = TwoSided::new(vec![ids(&[0])], vec![ids(&[0, 1])], vec![1]);
    assert_eq!(
        two_sided,
        Err(ModelError::UnknownAgent {
            lister: Agent::Receiver(id(0)),
            listed: id(1),
        })
    );

    let roommates = Roommates::new(vec![ids(&[1]), ids(&[0, 2])]);
    assert_eq!(
        roommates,
        Err(ModelError::UnknownAgent {
            lister: Agent::Roommate(id(1)),
            listed: id(2),
        })
    );
}

#[test]
fn invalid_capacities_are_refused() {
    let zero = TwoSided::new(vec![ids(&[0])], vec![ids(&[0])], vec![0]);
    assert_eq!(zero, Err(ModelError::ZeroCapacity { receiver: id(0) }));

    let missing = TwoSided::new(vec![ids(&[0])], vec![ids(&[0])], vec![]);
    assert_eq!(
        missing,
        Err(ModelError::CapacityCount {
            receivers: 1,
            capacities: 0,
        })
    );
}

#[test]
fn a_roommate_listing_itself_is_refused() {
    let instance = Roommates::new(vec![ids(&[0])]);
    assert_eq!(instance, Err(ModelError::SelfListed { agent: id(0) }));
}

#[test]
fn weights_must_fit_the_lists() {
    let two_sided = TwoSided::new(vec![ids(&[0])], vec![ids(&[0])], vec![1]).unwrap();
    assert_eq!(
        two_sided.clone().with_weights(vec![]),
        Err(ModelError::WeightRowCount { lists: 1, rows: 0 })
    );
    assert_eq!(
        two_sided.with_weights(vec![vec![1, 2]]),
        Err(ModelError::WeightCount {
            agent: Agent::Proposer(id(0)),
            listed: 1,
            weights: 2,
        })
    );

    let roommates = Roommates::new(vec![ids(&[1]), ids(&[0])]).unwrap();
    assert_eq!(
        roommates.clone().with_weights(vec![vec![1], vec![2]]),
        Err(ModelError::AsymmetricWeight {
            first: id(0),
            second: id(1),
        })
    );
    let weighted = roommates.with_weights(vec![vec![3], vec![3]]).unwrap();
    assert_eq!(weighted.weights(id(1)), Some(&[3][..]));
}
