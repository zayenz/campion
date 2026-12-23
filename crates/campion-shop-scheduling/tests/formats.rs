use std::num::NonZeroU32;

use campion_shop_scheduling::formats::{ReadError, ReadErrorKind, jobshop, shop, taillard};
use campion_shop_scheduling::generators::{Parameters, generate};
use campion_shop_scheduling::{BuildError, Instance, MachineId, Shop, Visit};

/// Builds a `shop` on `machine_count` machines whose jobs make the visits
/// given as (machine, processing time) pairs.
fn instance(shop: Shop, machine_count: usize, jobs: &[&[(usize, i64)]]) -> Instance {
    let mut builder = Instance::builder(shop, machine_count);
    for job in jobs {
        let visits: Vec<Visit> = job
            .iter()
            .map(|&(machine, processing_time)| Visit {
                machine: MachineId::new(machine),
                processing_time,
            })
            .collect();
        builder.add_job(&visits).unwrap();
    }
    builder.build().unwrap()
}

fn assert_layout_error_at(error: ReadError, line: usize) {
    assert_eq!(error.line, Some(line), "{error}");
    assert!(matches!(error.kind, ReadErrorKind::Layout { .. }), "{error}");
}

#[test]
fn a_file_with_two_instances_reads_as_two_and_refuses_one() {
    let file = include_bytes!("fixtures/two-flow-shops.taillard");
    let instances = taillard::read_all(file).unwrap();
    assert_eq!(
        instances,
        [
            instance(
                Shop::Flow,
                2,
                &[&[(0, 5), (1, 6)], &[(0, 8), (1, 3)], &[(0, 2), (1, 9)]]
            ),
            instance(
                Shop::Flow,
                2,
                &[&[(0, 4), (1, 9)], &[(0, 7), (1, 2)], &[(0, 1), (1, 6)]]
            ),
        ]
    );

    let error = taillard::read(file).unwrap_err();
    assert_eq!(
        error,
        ReadError {
            line: None,
            kind: ReadErrorKind::SeveralInstances { count: 2 },
        }
    );

    let two_job_shops = b"2 2\n0 1 1 2\n1 3 0 4\n+++\n1 1\n0 5\n";
    assert_eq!(jobshop::read_all(two_job_shops).unwrap().len(), 2);
    let error = jobshop::read(two_job_shops).unwrap_err();
    assert_eq!(error.kind, ReadErrorKind::SeveralInstances { count: 2 });
}

#[test]
fn the_fixtures_read_into_the_model() {
    let job_shop = jobshop::read(include_bytes!("fixtures/three-jobs.jobshop")).unwrap();
    let expected = instance(
        Shop::Job,
        3,
        &[
            &[(1, 4), (0, 2), (2, 5)],
            &[(2, 3), (1, 1), (0, 6)],
            &[(0, 7), (2, 2), (1, 3)],
        ],
    );
    assert_eq!(job_shop, expected);

    let taillard_job_shop = taillard::read(include_bytes!("fixtures/job-shop.taillard")).unwrap();
    let expected = instance(
        Shop::Job,
        3,
        &[
            &[(0, 3), (1, 4), (2, 2)],
            &[(2, 5), (0, 2), (1, 6)],
            &[(1, 1), (2, 7), (0, 3)],
        ],
    );
    assert_eq!(taillard_job_shop, expected);
}

/// The cases that the README of the `jobshop` spec in the Iris 0.1 format
/// library describes, at revision e32d9f308c9593116505843ef1f3cb432250cd56.
#[test]
fn the_jobshop_spec_reads_its_readme_cases() {
    let or_library = b"Hand-made OR-Library style file
+++++++++++++++++++++++++++++
instance handmade-or
+++++++++++++++++++++++++++++
Three jobs on three machines
3 3
0 2 1 3 2 1
1 1 2 4 0 2
2 3 0 1 1 2
";
    let expected = instance(
        Shop::Job,
        3,
        &[
            &[(0, 2), (1, 3), (2, 1)],
            &[(1, 1), (2, 4), (0, 2)],
            &[(2, 3), (0, 1), (1, 2)],
        ],
    );
    assert_eq!(jobshop::read(or_library).unwrap(), expected);

    let jsplib = b"# Hand-made JSPLIB style file
# Jobs and machines, then machine-duration pairs
3 3
0 3 2 2 1 4
1 2 0 1 2 3
2 4 1 3 0 2
";
    let expected = instance(
        Shop::Job,
        3,
        &[
            &[(0, 3), (2, 2), (1, 4)],
            &[(1, 2), (0, 1), (2, 3)],
            &[(2, 4), (1, 3), (0, 2)],
        ],
    );
    assert_eq!(jobshop::read(jsplib).unwrap(), expected);

    let duplicate_machine = b"instance handmade-invalid
3 3
0 2 0 3 2 1
1 1 2 4 0 2
2 3 0 1 1 2
";
    assert_layout_error_at(jobshop::read(duplicate_machine).unwrap_err(), 3);
}

#[test]
fn generated_shops_round_trip_through_the_native_format() {
    for shop_type in [Shop::Flow, Shop::Job, Shop::Open] {
        let parameters = Parameters {
            shop: shop_type,
            jobs: 6,
            machines: 4,
            max_processing_time: NonZeroU32::new(99).unwrap(),
        };
        for seed in 1..=3 {
            let generated = generate(&parameters, seed).unwrap();
            let mut written = Vec::new();
            shop::write(&generated, &mut written).unwrap();
            assert_eq!(shop::read(&written).unwrap(), generated);
        }
    }

    // A job shop whose jobs skip machines, and a shop without jobs.
    let partial = instance(Shop::Job, 3, &[&[(2, 0)], &[(1, 5), (0, 4)]]);
    let empty = instance(Shop::Open, 1, &[]);
    for instance in [partial, empty] {
        let mut written = Vec::new();
        shop::write(&instance, &mut written).unwrap();
        assert_eq!(shop::read(&written).unwrap(), instance);
    }
}

#[test]
fn a_malformed_file_names_its_line() {
    let negative_time = b"Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, Lower bound
2 2 1 2 9 7
Times
3 4
5 -2
Machines
1 2
2 1
";
    assert_layout_error_at(taillard::read(negative_time).unwrap_err(), 5);

    let repeated_machine = b"Nb of jobs, Nb of Machines, Time seed, Machine seed, Upper bound, Lower bound
2 2 1 2 9 7
Times
3 4
5 2
Machines
1 2
2 2
";
    assert_layout_error_at(taillard::read(repeated_machine).unwrap_err(), 8);

    let unknown_label = b"number of jobs, number of machines, initial seed, upper bound and lower bound :
2 1 1 3 3
processing times :
1 2
processing time :
";
    assert_layout_error_at(taillard::read_all(unknown_label).unwrap_err(), 5);

    let machine_out_of_range = b"# A second instance on two machines uses machine 2.
2 2
0 1 1 2
1 3 0 4
+++
1 2
2 5 0 1
";
    assert_layout_error_at(jobshop::read_all(machine_out_of_range).unwrap_err(), 7);

    let unknown_shop = b"shop-scheduling 0 1\n\nshop flowing\n";
    assert_layout_error_at(shop::read(unknown_shop).unwrap_err(), 3);

    let not_a_flow_route = b"shop-scheduling 2 2
shop flow
job 0 2 0 3 1 2
# Machine 1 before machine 0.
job 1 2 1 4 0 1
";
    assert_eq!(
        shop::read(not_a_flow_route).unwrap_err(),
        ReadError {
            line: Some(5),
            kind: ReadErrorKind::Build(BuildError::NotFlowRoute),
        }
    );

    let repeated_machine_on_a_shared_line = b"shop-scheduling 3 2
shop job
# job job
job 0 1 0 5 job 1 2 1 5
1 6 job 2 2 0 5 0 6
";
    let refusal = shop::read(repeated_machine_on_a_shared_line).unwrap_err();
    assert_eq!(refusal.line, Some(4));

    let repeated_machine_after_a_shared_line = b"shop-scheduling 3 2
shop open
job 0 1 0 5 job 1 1 1 5
job 2 2 0 5 0 6
";
    let refusal = shop::read(repeated_machine_after_a_shared_line).unwrap_err();
    assert_eq!(refusal.line, Some(4));
}
