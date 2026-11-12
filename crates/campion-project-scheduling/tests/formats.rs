use campion_project_scheduling::formats::project;
use campion_project_scheduling::formats::{ReadError, ReadErrorKind};
use campion_project_scheduling::generators::{
    MaximumLags, Network, ResourceConstrained, maximum_lags, precedence_only, resource_constrained,
};
use campion_project_scheduling::{ActivityId, BuildError, Project, ResourceId};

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
