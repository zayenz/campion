//! LB0, LB1 and the interval-energy bound against hand-computed values and the
//! brute-force oracle, and the energy witness checker against tampering.

use std::fs;
use std::path::Path;

use campion_core::Limits;
use campion_project_scheduling::formats::project as native;
use campion_project_scheduling::generators::{ResourceConstrained, resource_constrained};
use campion_project_scheduling::lower_bounds::{Contribution, EnergyBound, EnergyWitness, Violation};
use campion_project_scheduling::serial_sgs::SgsError;
use campion_project_scheduling::{ActivityId, PrecedenceId, Project, ResourceId, brute_force, cpm, lower_bounds};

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
fn no_bound_exceeds_the_oracle_optimum_on_small_projects() {
    let mut rises = 0;
    for seed in 0..30 {
        let project = resource_constrained(&SMALL, seed).unwrap();
        let report = brute_force::solve(&project, Limits::default()).unwrap();
        let optimum = report.outcome.solution().unwrap().cost();

        assert!(cpm::solve(&project).unwrap().duration <= optimum, "seed {seed}");
        assert!(lower_bounds::lb1(&project) <= optimum, "seed {seed}");
        let bound = lower_bounds::interval_energy(&project).unwrap();
        assert!(bound.value <= optimum, "seed {seed}");
        assert!(
            bound.value >= lower_bounds::lower_bound(&project).unwrap(),
            "seed {seed}"
        );
        if let Some(witness) = &bound.witness {
            assert_eq!(witness.horizon, bound.value - 1, "seed {seed}");
            assert_eq!(project.check_energy_witness(witness), Ok(()), "seed {seed}");
            rises += 1;
        }
    }
    assert!(rises > 0, "no seed raised the bound, so no rejection was tested");
}

/// One unit resource, three activities of duration 2 that demand it, a fourth
/// that starts 2 after each of them ends, and an unrelated one of duration 7.
fn three_parts_then_pack() -> Project {
    let mut builder = Project::builder();
    let machine = builder.add_resource(1).unwrap();
    let parts: Vec<_> = (0..3).map(|_| builder.add_activity(2).unwrap()).collect();
    let pack = builder.add_activity(2).unwrap();
    builder.add_activity(7).unwrap();
    for part in parts {
        builder.set_demand(part, machine, 1).unwrap();
        builder.add_precedence(part, pack, 2).unwrap();
    }
    builder.build().unwrap()
}

fn three_parts_witness() -> EnergyWitness {
    EnergyWitness {
        horizon: 7,
        resource: ResourceId::new(0),
        start: 0,
        end: 5,
        contributions: (0..3)
            .map(|index| Contribution {
                activity: ActivityId::new(index),
                work: 2,
            })
            .collect(),
    }
}

#[test]
fn interval_energy_rejects_a_horizon_that_lb0_and_lb1_allow() {
    let project = three_parts_then_pack();

    // LB0 is 7 and LB1 is 6. At horizon 7 each part must start by 3 and so
    // runs 2 inside [0, 5), which needs 6 of the 5 available.
    assert_eq!(lower_bounds::lower_bound(&project), Ok(7));
    assert_eq!(
        lower_bounds::interval_energy(&project),
        Ok(EnergyBound {
            value: 8,
            witness: Some(three_parts_witness()),
        })
    );
}

#[test]
fn the_checker_rejects_tampered_witnesses() {
    let project = three_parts_then_pack();
    assert_eq!(project.check_energy_witness(&three_parts_witness()), Ok(()));
    let first = ActivityId::new(0);
    let tampered = |change: fn(&mut EnergyWitness)| {
        let mut witness = three_parts_witness();
        change(&mut witness);
        project.check_energy_witness(&witness)
    };

    assert_eq!(
        tampered(|witness| witness.contributions[0].work += 1),
        Err(Violation::WorkOutOfRange { activity: first })
    );
    assert_eq!(
        tampered(|witness| witness.contributions[1].activity = ActivityId::new(0)),
        Err(Violation::RepeatedActivity { activity: first })
    );
    assert_eq!(
        tampered(|witness| witness.contributions.clear()),
        Err(Violation::EnergyWithinCapacity {
            energy: 0,
            available: 5
        })
    );
    // At horizon 8 each part may start at 4 and run only 1 inside the window.
    assert_eq!(
        tampered(|witness| witness.horizon = 8),
        Err(Violation::WorkOutOfRange { activity: first })
    );
    assert_eq!(
        tampered(|witness| witness.horizon = 6),
        Err(Violation::HorizonBelowCriticalPath { length: 7 })
    );
    assert_eq!(
        tampered(|witness| witness.resource = ResourceId::new(5)),
        Err(Violation::UnknownResource {
            resource: ResourceId::new(5)
        })
    );
}

#[test]
fn interval_energy_refuses_non_classical_projects_and_bounds_an_empty_one_by_zero() {
    let mut builder = Project::builder();
    let first = builder.add_activity(3).unwrap();
    let second = builder.add_activity(1).unwrap();
    builder.add_precedence(first, second, 2).unwrap();
    let overlapping = builder.build().unwrap();
    let empty = Project::builder().build().unwrap();

    assert_eq!(
        lower_bounds::interval_energy(&overlapping),
        Err(SgsError::LagBelowDuration {
            precedence: PrecedenceId::new(0)
        })
    );
    assert_eq!(
        lower_bounds::interval_energy(&empty),
        Ok(EnergyBound {
            value: 0,
            witness: None
        })
    );
}
