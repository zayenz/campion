use campion_stable_matching::formats::{self, Instance, ReadError, ReadErrorKind};
use campion_stable_matching::{Agent, AgentId, ModelError, Roommates, TwoSided};

const HOSPITALS: &[u8] = include_bytes!("fixtures/hospitals.stable");
const ROOMMATES: &[u8] = include_bytes!("fixtures/roommates.stable");

fn ids(ids: &[u32]) -> Vec<AgentId> {
    ids.iter().copied().map(AgentId::new).collect()
}

fn id(id: u32) -> AgentId {
    AgentId::new(id)
}

fn read_error(input: &str) -> ReadError {
    formats::read(input.as_bytes()).unwrap_err()
}

#[test]
fn the_hospitals_fixture_reads_to_its_instance() {
    let expected = TwoSided::new(
        vec![ids(&[0, 1]), ids(&[1, 0]), ids(&[1])],
        vec![ids(&[1, 0]), ids(&[0, 2, 1])],
        vec![2, 1],
    )
    .unwrap();
    assert_eq!(formats::read(HOSPITALS), Ok(Instance::TwoSided(expected)));
}

#[test]
fn the_roommates_fixture_reads_to_its_instance() {
    let expected = Roommates::new(vec![ids(&[1, 3, 2]), ids(&[2, 0]), ids(&[0, 1]), ids(&[0])])
        .unwrap()
        .with_weights(vec![vec![5, 2, -1], vec![7, 5], vec![-1, 7], vec![2]])
        .unwrap();
    assert_eq!(formats::read(ROOMMATES), Ok(Instance::Roommates(expected)));
}

#[test]
fn a_marriage_file_has_capacities_of_one() {
    let file = "marriage 2 1\nproposer 1 0\nproposer 2 1 0\nreceiver 1 2 0\n";
    let expected = TwoSided::new(vec![ids(&[]), ids(&[0])], vec![ids(&[1])], vec![1]).unwrap();
    assert_eq!(formats::read(file.as_bytes()), Ok(Instance::TwoSided(expected)));
}

#[test]
fn writing_then_reading_gives_the_same_instance() {
    for fixture in [HOSPITALS, ROOMMATES] {
        let read = formats::read(fixture).unwrap();
        let mut written = Vec::new();
        match &read {
            Instance::TwoSided(instance) => formats::write_two_sided(instance, &mut written).unwrap(),
            Instance::Roommates(instance) => formats::write_roommates(instance, &mut written).unwrap(),
        }
        assert_eq!(formats::read(&written), Ok(read));
    }

    let weighted_marriage = TwoSided::new(vec![ids(&[0, 1])], vec![ids(&[0]), ids(&[0])], vec![1, 1])
        .unwrap()
        .with_weights(vec![vec![-3, 4]])
        .unwrap();
    let mut written = Vec::new();
    formats::write_two_sided(&weighted_marriage, &mut written).unwrap();
    assert_eq!(
        String::from_utf8(written.clone()).unwrap(),
        "marriage 1 2\nproposer 1 1 2 0\nreceiver 1 1 0\nreceiver 2 1 0\nweight 1 1 -3\nweight 1 2 4\n"
    );
    assert_eq!(formats::read(&written), Ok(Instance::TwoSided(weighted_marriage)));
}

#[test]
fn layout_errors_have_their_line_numbers() {
    let out_of_range = read_error("marriage 1 1\n# A comment.\nproposer 1 2 0\nreceiver 1 1 0\n");
    assert_eq!(out_of_range.line, Some(3));
    assert!(matches!(out_of_range.kind, ReadErrorKind::Layout { .. }));

    let out_of_order = read_error("roommates 2\nagent 2 1 0\nagent 1 2 0\n");
    assert_eq!(out_of_order.line, Some(2));

    let no_header = read_error("proposer 1 0\n");
    assert_eq!(no_header.line, Some(1));

    let zero_capacity = read_error("hospitals 1 1\nproposer 1 1 0\n\nreceiver 1 0 1 0\n");
    assert_eq!(zero_capacity.line, Some(4));
}

#[test]
fn refused_lists_are_reported_at_the_record_of_their_agent() {
    let asymmetric = read_error("marriage 2 1\n# A comment.\nproposer 1 1 0\nproposer 2 0\nreceiver 1 1 2 0\n");
    assert_eq!(
        asymmetric,
        ReadError {
            line: Some(5),
            kind: ReadErrorKind::Model(ModelError::Asymmetric {
                lister: Agent::Receiver(id(0)),
                listed: Agent::Proposer(id(1)),
            }),
        }
    );

    let repeated = read_error("roommates 2\nagent 1 2 0\nagent 2 1 1 0\n");
    assert_eq!(
        repeated,
        ReadError {
            line: Some(3),
            kind: ReadErrorKind::Model(ModelError::RepeatedAgent {
                lister: Agent::Roommate(id(1)),
                listed: id(0),
            }),
        }
    );
}

#[test]
fn weight_errors_have_their_line_numbers() {
    let header = "roommates 3\nagent 1 2 0\nagent 2 1 0\nagent 3 0\n";

    let unlisted = read_error(&format!("{header}weight 1 2 4\nweight 1 3 4\n"));
    assert_eq!(
        unlisted,
        ReadError {
            line: Some(6),
            kind: ReadErrorKind::UnlistedWeight {
                first: Agent::Roommate(id(0)),
                second: Agent::Roommate(id(2)),
            },
        }
    );

    let repeated = read_error(&format!("{header}weight 1 2 4\nweight 2 1 4\n"));
    assert_eq!(repeated.line, Some(6));
    assert!(matches!(repeated.kind, ReadErrorKind::RepeatedWeight { .. }));

    let missing = read_error("marriage 1 2\nproposer 1 1 2 0\nreceiver 1 1 0\nreceiver 2 1 0\nweight 1 2 4\n");
    assert_eq!(
        missing,
        ReadError {
            line: Some(2),
            kind: ReadErrorKind::MissingWeight {
                first: Agent::Proposer(id(0)),
                second: Agent::Receiver(id(0)),
            },
        }
    );
}
