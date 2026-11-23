//! Helpers that several test files share.

use campion_project_scheduling::{ActivityId, Project, ResourceId};

/// Returns `project` with each capacity raised to the sum of its demands, so that no
/// resource ever delays an activity.
pub fn unlimited(project: &Project) -> Project {
    let mut builder = Project::builder();
    let resources: Vec<ResourceId> = (0..project.resource_count())
        .map(|index| {
            let resource = ResourceId::new(index);
            let total = (0..project.activity_count())
                .map(|activity| project.demand(ActivityId::new(activity), resource))
                .sum();
            builder.add_resource(total).unwrap()
        })
        .collect();
    for activity in (0..project.activity_count()).map(ActivityId::new) {
        builder.add_activity(project.duration(activity)).unwrap();
        for &resource in &resources {
            builder
                .set_demand(activity, resource, project.demand(activity, resource))
                .unwrap();
        }
    }
    for precedence in project.precedences() {
        builder
            .add_precedence(precedence.from, precedence.to, precedence.lag)
            .unwrap();
    }
    builder.build().unwrap()
}
