use std::path::Path;

use campion_project_scheduling::formats::{ReadError, ReadErrorKind};
use campion_project_scheduling::formats::{project, psplib, rcpsp_max};
use campion_project_scheduling::generators::{
    MaximumLags, Network, ResourceConstrained, maximum_lags, precedence_only, resource_constrained,
};
use campion_project_scheduling::{ActivityId, BuildError, Precedence, Project, ResourceId};

const NETWORK: Network = Network {
    activities: 10,
    max_duration: 6,
    arc_percent: 40,
    max_lag_offset: 8,
};

fn round_trip(project: &Project) -> Project {
    let mut written = Vec::new();
    project::write(project, &mut written).unwrap();
    project::read(&written).unwrap()
}

#[test]
fn generated_projects_of_every_kind_round_trip() {
    let maximum_lag_parameters = MaximumLags {
        network: NETWORK,
        maximum_lag_percent: 40,
        max_slack: 3,
    };
    let resource_parameters = ResourceConstrained {
        activities: 10,
        max_duration: 6,
        arc_percent: 30,
        max_extra_lag: 2,
        resources: 3,
        max_capacity: 5,
        demand_percent: 60,
    };
    for seed in 0..5 {
        let projects = [
            precedence_only(&NETWORK, seed).unwrap(),
            maximum_lags(&maximum_lag_parameters, seed).unwrap(),
            resource_constrained(&resource_parameters, seed).unwrap(),
        ];
        for generated in projects {
            assert_eq!(round_trip(&generated), generated);
        }
    }
}

#[test]
fn a_deadline_and_an_empty_project_round_trip() {
    let mut builder = Project::builder();
    builder.add_activity(4).unwrap();
    builder.set_deadline(9).unwrap();
    let with_deadline = builder.build().unwrap();
    assert_eq!(round_trip(&with_deadline), with_deadline);

    let empty = Project::builder().build().unwrap();
    assert_eq!(round_trip(&empty), empty);
}

#[test]
fn a_malformed_file_names_its_line() {
    let file = b"project 2 0 1
deadline none
activity 0 3
activity 1 2
precedence 0 2 3
";
    let error = project::read(file).unwrap_err();
    assert_eq!(error.line, Some(5));
    assert!(matches!(error.kind, ReadErrorKind::Layout { .. }));

    let out_of_order = b"project 2 0 0\ndeadline none\nactivity 1 3\nactivity 0 2\n";
    let error = project::read(out_of_order).unwrap_err();
    assert_eq!(error.line, Some(3));
    assert!(matches!(error.kind, ReadErrorKind::Layout { .. }));
}

#[test]
fn a_refused_value_gives_the_builders_error_at_its_record() {
    let file = b"project 2 1 1
# The second activity demands more than the resource has.
deadline 10
resource 0 2
activity 0 3 1
activity 1 2 3
precedence 0 1 3
";
    let error = project::read(file).unwrap_err();
    let expected = BuildError::DemandAboveCapacity {
        activity: ActivityId::new(1),
        resource: ResourceId::new(0),
        demand: 3,
        capacity: 2,
    };
    assert_eq!(
        error,
        ReadError {
            line: Some(6),
            kind: ReadErrorKind::Build(expected),
        }
    );

    let self_precedence = b"project 1 0 1\ndeadline none\nactivity 0 3\nprecedence 0 0 1\n";
    let error = project::read(self_precedence).unwrap_err();
    assert_eq!(error.line, Some(4));
    assert_eq!(
        error.kind,
        ReadErrorKind::Build(BuildError::SelfPrecedence(ActivityId::new(0)))
    );
}

#[test]
fn a_project_too_large_to_add_up_has_no_line() {
    let file = format!(
        "project 2 0 0\ndeadline none\nactivity 0 {max}\nactivity 1 {max}\n",
        max = i64::MAX
    );
    let error = project::read(file.as_bytes()).unwrap_err();
    assert_eq!(
        error,
        ReadError {
            line: None,
            kind: ReadErrorKind::Build(BuildError::TimeRange),
        }
    );
}

fn read_fixture(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name);
    std::fs::read(path).unwrap()
}

fn precedence(from: usize, to: usize, lag: i64) -> Precedence {
    Precedence {
        from: ActivityId::new(from),
        to: ActivityId::new(to),
        lag,
    }
}

#[test]
fn an_rcpsp_max_file_reads_its_activities_and_resources() {
    let read = rcpsp_max::read(&read_fixture("small.sch")).unwrap();

    let activities = (0..read.activity_count()).map(ActivityId::new);
    let durations: Vec<_> = activities.clone().map(|activity| read.duration(activity)).collect();
    assert_eq!(durations, [0, 5, 2, 3, 0]);
    let resources = [ResourceId::new(0), ResourceId::new(1)];
    assert_eq!(read.resource_count(), 2);
    assert_eq!(resources.map(|resource| read.capacity(resource)), [3, 4]);
    let demands: Vec<_> = activities
        .map(|activity| resources.map(|resource| read.demand(activity, resource)))
        .collect();
    assert_eq!(demands, [[0, 0], [2, 1], [1, 4], [3, 0], [0, 0]]);
    assert_eq!(read.deadline(), None);
}

#[test]
fn rcpsp_max_lags_become_precedences_of_either_sign() {
    let read = rcpsp_max::read(&read_fixture("small.sch")).unwrap();

    // The lag -6 from 2 to 1 is a maximum lag of 6 from 1 to 2.
    let expected = [
        precedence(0, 1, 0),
        precedence(0, 2, 0),
        precedence(0, 3, 0),
        precedence(1, 2, 4),
        precedence(1, 4, 5),
        precedence(2, 3, 2),
        precedence(2, 1, -6),
        precedence(3, 4, 3),
    ];
    assert_eq!(read.precedences(), expected);
}

#[test]
fn an_rcpsp_max_file_with_crlf_and_spaces_reads() {
    let file = b"0 1 0 0\r\n0 1 1 1 [0]\r\n1 1 0\r\n0 1 0 0\r\n1 1 0 0\r\n5\r\n";
    let read = rcpsp_max::read(file).unwrap();
    assert_eq!(read.activity_count(), 2);
    assert_eq!(read.precedences(), [precedence(0, 1, 0)]);
    assert_eq!(read.capacity(ResourceId::new(0)), 5);
}

#[test]
fn a_malformed_rcpsp_max_file_names_its_line() {
    // The successor 3 of the source does not exist.
    let unknown_successor = b"1\t0\t0\t0\n0\t1\t1\t3\t[0]\n1\t1\t0\n2\t1\t0\n0\t1\t0\n1\t1\t2\n2\t1\t0\n";
    let error = rcpsp_max::read(unknown_successor).unwrap_err();
    assert_eq!(error.line, Some(2));
    assert!(matches!(error.kind, ReadErrorKind::Layout { .. }));

    // The lag of the second activity has lost its brackets.
    let bare_lag = b"0\t0\t0\t0\n0\t1\t1\t1\t[0]\n1\t1\t0\t7\n0\t1\t0\n1\t1\t0\n";
    let error = rcpsp_max::read(bare_lag).unwrap_err();
    assert_eq!(error.line, Some(3));
    assert!(matches!(error.kind, ReadErrorKind::Layout { .. }));

    // Non-renewable resources are not RCPSP/max.
    let error = rcpsp_max::read(b"0\t0\t1\t0\n").unwrap_err();
    assert_eq!(error.line, Some(1));
    assert!(matches!(error.kind, ReadErrorKind::Layout { .. }));
}

#[test]
fn a_refused_rcpsp_max_value_gives_the_builders_error_at_its_record() {
    // Activity 1 demands 3 of a resource with capacity 2.
    let demand_above_capacity = b"1\t1\t0\t0
0\t1\t1\t1\t[0]
1\t1\t1\t2\t[4]
2\t1\t0

0\t1\t0\t0
1\t1\t4\t3
2\t1\t0\t0
2
";
    let error = rcpsp_max::read(demand_above_capacity).unwrap_err();
    let expected = BuildError::DemandAboveCapacity {
        activity: ActivityId::new(1),
        resource: ResourceId::new(0),
        demand: 3,
        capacity: 2,
    };
    assert_eq!(
        error,
        ReadError {
            line: Some(7),
            kind: ReadErrorKind::Build(expected),
        }
    );

    let self_precedence = b"0\t0\t0\t0\n0\t1\t1\t1\t[0]\n1\t1\t1\t1\t[0]\n0\t1\t0\n1\t1\t0\n";
    let error = rcpsp_max::read(self_precedence).unwrap_err();
    assert_eq!(error.line, Some(3));
    assert_eq!(
        error.kind,
        ReadErrorKind::Build(BuildError::SelfPrecedence(ActivityId::new(1)))
    );

    let negative_capacity = b"0\t1\t0\t0\n0\t1\t0\n1\t1\t0\n0\t1\t0\t0\n1\t1\t0\t0\n-1\n";
    let error = rcpsp_max::read(negative_capacity).unwrap_err();
    assert_eq!(error.line, Some(6));
    assert_eq!(error.kind, ReadErrorKind::Build(BuildError::NegativeCapacity(-1)));
}

#[test]
fn a_psplib_file_reads_its_jobs_and_resources() {
    let read = psplib::read(&read_fixture("small.sm")).unwrap();

    let activities = (0..read.activity_count()).map(ActivityId::new);
    let durations: Vec<_> = activities.clone().map(|activity| read.duration(activity)).collect();
    assert_eq!(durations, [0, 4, 2, 3, 5, 0]);
    let resources = [ResourceId::new(0), ResourceId::new(1)];
    assert_eq!(read.resource_count(), 2);
    assert_eq!(resources.map(|resource| read.capacity(resource)), [4, 3]);
    let demands: Vec<_> = activities
        .map(|activity| resources.map(|resource| read.demand(activity, resource)))
        .collect();
    assert_eq!(demands, [[0, 0], [2, 1], [3, 2], [1, 3], [2, 0], [0, 0]]);
    // The due date is not a deadline.
    assert_eq!(read.deadline(), None);
}

#[test]
fn psplib_successors_become_precedences_lagged_by_the_first_duration() {
    let read = psplib::read(&read_fixture("small.sm")).unwrap();

    let expected = [
        precedence(0, 1, 0),
        precedence(0, 2, 0),
        precedence(1, 3, 4),
        precedence(2, 3, 2),
        precedence(2, 4, 2),
        precedence(3, 5, 3),
        precedence(4, 5, 5),
    ];
    assert_eq!(read.precedences(), expected);
}

/// Returns the fixture `small.sm` with `from` replaced by `to`, which must occur once.
fn edited_psplib_fixture(from: &str, to: &str) -> Vec<u8> {
    let fixture = String::from_utf8(read_fixture("small.sm")).unwrap();
    assert_eq!(fixture.matches(from).count(), 1, "{from}");
    fixture.replace(from, to).into_bytes()
}

#[test]
fn a_malformed_psplib_file_names_its_line() {
    // Job 3 lists the unknown job 7 as a successor.
    let unknown_successor = edited_psplib_fixture(
        "   3        1          2           4   5",
        "   3        1          2           4   7",
    );
    let error = psplib::read(&unknown_successor).unwrap_err();
    assert_eq!(error.line, Some(21));
    assert!(matches!(error.kind, ReadErrorKind::Layout { .. }));

    // A non-renewable resource, with its column of requests and its
    // availability, is not part of the model.
    let fixture = String::from_utf8(read_fixture("small.sm")).unwrap();
    let nonrenewable: String = fixture
        .lines()
        .enumerate()
        .map(|(index, line)| match index + 1 {
            10 => line.replace('0', "1") + "\n",
            29..=34 | 38 => format!("{line}    0\n"),
            _ => format!("{line}\n"),
        })
        .collect();
    let error = psplib::read(nonrenewable.as_bytes()).unwrap_err();
    assert_eq!(error.line, Some(10));
    assert!(matches!(error.kind, ReadErrorKind::Layout { .. }));
}

#[test]
fn a_refused_psplib_value_gives_the_builders_error_at_its_row() {
    // Job 3 requests 5 of the first resource, which has capacity 4.
    let request_above_capacity =
        edited_psplib_fixture("  3      1     2       3    2", "  3      1     2       5    2");
    let error = psplib::read(&request_above_capacity).unwrap_err();
    let expected = BuildError::DemandAboveCapacity {
        activity: ActivityId::new(2),
        resource: ResourceId::new(0),
        demand: 5,
        capacity: 4,
    };
    assert_eq!(
        error,
        ReadError {
            line: Some(31),
            kind: ReadErrorKind::Build(expected),
        }
    );

    // Job 4 lists itself as a successor.
    let self_precedence = edited_psplib_fixture(
        "   4        1          1           6",
        "   4        1          1           4",
    );
    let error = psplib::read(&self_precedence).unwrap_err();
    assert_eq!(error.line, Some(22));
    assert_eq!(
        error.kind,
        ReadErrorKind::Build(BuildError::SelfPrecedence(ActivityId::new(3)))
    );
}
