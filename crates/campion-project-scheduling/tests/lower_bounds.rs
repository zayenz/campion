//! LB0 and LB1 against hand-computed values and the brute-force oracle.

use std::fs;
use std::path::Path;

use campion_core::Limits;
use campion_project_scheduling::formats::project as native;
use campion_project_scheduling::generators::{ResourceConstrained, resource_constrained};
use campion_project_scheduling::{Project, brute_force, cpm, lower_bounds};

const SMALL: ResourceConstrained = ResourceConstrained {
    activities: 8,
    max_duration: 6,
    arc_percent: 20,
    max_extra_lag: 2,
    resources: 2,
    max_capacity: 4,
    demand_percent: 50,
};

fn fixture(name: &str) -> Project {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name);
    native::read(&fs::read(path).unwrap()).unwrap()
}

#[test]
fn the_bounds_match_the_hand_computed_values() {
    let project = fixture("rcpsp.project");

    // The chains 0 then 3 and 1 then 2 both last 4. The energy on the one
    // resource is 3·2 + 2·1 + 2·1 + 1·2 = 12, over a capacity of 2.
    assert_eq!(cpm::solve(&project).unwrap().duration, 4);
    assert_eq!(lower_bounds::lb1(&project), 6);
    assert_eq!(lower_bounds::lower_bound(&project), Ok(6));
}

#[test]
fn lb1_takes_the_largest_resource_and_rounds_up() {
    let mut builder = Project::builder();
    let first = builder.add_resource(4).unwrap();
    let second = builder.add_resource(3).unwrap();
    builder.add_resource(0).unwrap();
    for (duration, first_demand, second_demand) in [(2, 1, 1), (3, 4, 1), (1, 0, 3)] {
        let activity = builder.add_activity(duration).unwrap();
        builder.set_demand(activity, first, first_demand).unwrap();
        builder.set_demand(activity, second, second_demand).unwrap();
    }
    let project = builder.build().unwrap();

    // Energies 14 over 4 and 8 over 3 round up to 4 and 3; the idle resource
    // bounds nothing. The activities may all start at 0, so LB0 is 3.
    assert_eq!(lower_bounds::lb1(&project), 4);
    assert_eq!(lower_bounds::lower_bound(&project), Ok(4));
}

#[test]
fn a_project_without_resources_or_activities_has_bound_zero() {
    let project = Project::builder().build().unwrap();

    assert_eq!(lower_bounds::lb1(&project), 0);
    assert_eq!(lower_bounds::lower_bound(&project), Ok(0));
}

#[test]
fn neither_bound_exceeds_the_oracle_optimum_on_small_projects() {
    for seed in 0..30 {
        let project = resource_constrained(&SMALL, seed).unwrap();
        let report = brute_force::solve(&project, Limits::default()).unwrap();
        let optimum = report.outcome.solution().unwrap().cost();

        assert!(cpm::solve(&project).unwrap().duration <= optimum, "seed {seed}");
        assert!(lower_bounds::lb1(&project) <= optimum, "seed {seed}");
    }
}
