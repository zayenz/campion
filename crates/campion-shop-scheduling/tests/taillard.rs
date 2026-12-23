use campion_shop_scheduling::formats::shop;
use campion_shop_scheduling::generators::taillard::{FLOW_SHOPS, FlowShop, JOB_SHOPS, JobShop};
use campion_shop_scheduling::{BuildError, Instance, JobId};

fn digest(instance: &Instance) -> String {
    let mut file = Vec::new();
    shop::write(instance, &mut file).unwrap();
    campion_runner::sha256_hex(&file)
}

/// Each job's visits as (machine, processing time) pairs, machines from 1 as
/// in Taillard's files.
fn jobs(instance: &Instance) -> Vec<Vec<(usize, i64)>> {
    (0..instance.job_count())
        .map(|job| {
            instance
                .job_operations(JobId::new(job))
                .map(|operation| {
                    let operation = instance.operation(operation);
                    (operation.machine.index() + 1, operation.processing_time)
                })
                .collect()
        })
        .collect()
}

#[test]
fn the_papers_verification_job_shop_is_reproduced() {
    // The example that Taillard gives for checking an implementation, as
    // OR-Library's jobshop2.txt lists it. It is none of the benchmarks.
    let example = JobShop {
        jobs: 4,
        machines: 4,
        time_seed: 1_166_510_396,
        machine_seed: 164_000_672,
    };
    let expected = [
        [(3, 54), (1, 34), (4, 61), (2, 2)],
        [(4, 9), (1, 15), (2, 89), (3, 70)],
        [(1, 38), (2, 19), (3, 28), (4, 87)],
        [(1, 95), (3, 34), (2, 7), (4, 29)],
    ];
    assert_eq!(jobs(&example.generate().unwrap()), expected);
}

/// The digests of the native files of instances that `just crosscheck-taillard`
/// found equal to Taillard's, so that a change to the stream fails here without
/// his files.
#[test]
fn generated_instances_keep_their_digests() {
    let flow_shops = [
        (1, "59ead15b1ce172f4044a56e33f462825631ee51c5cf71cc5bd9e43b8820f9a0b"),
        (61, "cac12b67d7ae42276adbaf2292d4ab83bf7a564bf8ae1f083e57e83dd0246161"),
        (120, "a14f8ce8291e1930bae560c3649d4a35a0e7b1475a001f328dd0c75355f3a6fd"),
    ];
    for (number, expected) in flow_shops {
        let instance = FLOW_SHOPS[number - 1].generate().unwrap();
        assert_eq!(digest(&instance), expected, "ta{number:03}");
    }
    let job_shops = [
        (1, "cb4b943963d032672b9c37af592715565c701fa624dd4b5ded87901313150493"),
        (41, "a009cc5e546438c373accfff7aa98203dbc11a30804e072d2318b4eaff21fc0c"),
        (80, "e3ab5d49aa9b663fee2716757f4599af0656aad07e919bd46cd137171698d57c"),
    ];
    for (number, expected) in job_shops {
        let instance = JOB_SHOPS[number - 1].generate().unwrap();
        assert_eq!(digest(&instance), expected, "ta{number:02}");
    }
}

#[test]
fn a_shop_without_machines_is_refused() {
    let flow_shop = FlowShop {
        jobs: 1,
        machines: 0,
        time_seed: 1,
    };
    let job_shop = JobShop {
        jobs: 1,
        machines: 0,
        time_seed: 1,
        machine_seed: 1,
    };
    assert_eq!(flow_shop.generate(), Err(BuildError::NoMachines));
    assert_eq!(job_shop.generate(), Err(BuildError::NoMachines));
}
