use campion_shop_scheduling::{BuildError, Instance, JobId, MachineId, Operation, OperationId, Shop, Visit};

fn visit(machine: usize, processing_time: i64) -> Visit {
    Visit {
        machine: MachineId::new(machine),
        processing_time,
    }
}

fn operation(job: usize, machine: usize, processing_time: i64) -> Operation {
    Operation {
        job: JobId::new(job),
        machine: MachineId::new(machine),
        processing_time,
    }
}

fn job_operations(instance: &Instance, job: usize) -> Vec<usize> {
    instance
        .job_operations(JobId::new(job))
        .map(OperationId::index)
        .collect()
}

#[test]
fn builds_a_flow_shop() {
    let mut builder = Instance::builder(Shop::Flow, 3);
    assert_eq!(
        builder.add_job(&[visit(0, 4), visit(1, 0), visit(2, 2)]),
        Ok(JobId::new(0))
    );
    assert_eq!(
        builder.add_job(&[visit(0, 1), visit(1, 5), visit(2, 3)]),
        Ok(JobId::new(1))
    );
    let instance = builder.build().unwrap();

    assert_eq!(instance.shop(), Shop::Flow);
    assert_eq!(instance.machine_count(), 3);
    assert_eq!(instance.job_count(), 2);
    assert_eq!(instance.operation_count(), 6);
    assert_eq!(instance.operation(OperationId::new(1)), operation(0, 1, 0));
    assert_eq!(instance.operation(OperationId::new(4)), operation(1, 1, 5));
    assert_eq!(job_operations(&instance, 0), [0, 1, 2]);
    assert_eq!(job_operations(&instance, 1), [3, 4, 5]);
}

#[test]
fn builds_a_job_shop_whose_routes_may_skip_machines() {
    let mut builder = Instance::builder(Shop::Job, 3);
    builder.add_job(&[visit(2, 3), visit(0, 1), visit(1, 2)]).unwrap();
    builder.add_job(&[visit(1, 6)]).unwrap();
    let instance = builder.build().unwrap();

    assert_eq!(instance.shop(), Shop::Job);
    assert_eq!(instance.job_count(), 2);
    assert_eq!(instance.operation_count(), 4);
    assert_eq!(instance.operation(OperationId::new(0)), operation(0, 2, 3));
    assert_eq!(instance.operation(OperationId::new(3)), operation(1, 1, 6));
    assert_eq!(job_operations(&instance, 0), [0, 1, 2]);
    assert_eq!(job_operations(&instance, 1), [3]);
}

#[test]
fn builds_an_open_shop() {
    let mut builder = Instance::builder(Shop::Open, 2);
    builder.add_job(&[visit(1, 2), visit(0, 7)]).unwrap();
    builder.add_job(&[visit(0, 3), visit(1, 1)]).unwrap();
    let instance = builder.build().unwrap();

    assert_eq!(instance.shop(), Shop::Open);
    assert_eq!(instance.operation_count(), 4);
    assert_eq!(instance.operation(OperationId::new(1)), operation(0, 0, 7));
    assert_eq!(job_operations(&instance, 1), [2, 3]);
}

#[test]
fn builds_an_instance_without_jobs() {
    let instance = Instance::builder(Shop::Job, 2).build().unwrap();
    assert_eq!(instance.job_count(), 0);
    assert_eq!(instance.operation_count(), 0);
}

#[test]
fn refuses_an_unknown_machine() {
    let mut builder = Instance::builder(Shop::Job, 2);
    assert_eq!(
        builder.add_job(&[visit(0, 1), visit(2, 1)]),
        Err(BuildError::UnknownMachine(MachineId::new(2)))
    );
}

#[test]
fn refuses_a_negative_processing_time() {
    let mut builder = Instance::builder(Shop::Open, 2);
    assert_eq!(
        builder.add_job(&[visit(0, 1), visit(1, -3)]),
        Err(BuildError::NegativeProcessingTime {
            machine: MachineId::new(1),
            time: -3
        })
    );
}

#[test]
fn refuses_an_empty_job() {
    for shop in [Shop::Job, Shop::Open] {
        let mut builder = Instance::builder(shop, 2);
        assert_eq!(builder.add_job(&[]), Err(BuildError::EmptyJob), "{shop:?}");
    }
}

#[test]
fn refuses_a_second_visit_to_a_machine() {
    for shop in [Shop::Job, Shop::Open] {
        let mut builder = Instance::builder(shop, 3);
        assert_eq!(
            builder.add_job(&[visit(1, 1), visit(0, 1), visit(1, 1)]),
            Err(BuildError::RepeatedMachine(MachineId::new(1))),
            "{shop:?}"
        );
    }
}

#[test]
fn refuses_a_flow_job_off_the_machine_order() {
    let mut builder = Instance::builder(Shop::Flow, 3);
    let reordered = [visit(0, 1), visit(2, 1), visit(1, 1)];
    let missing_machine = [visit(0, 1), visit(1, 1)];
    let repeated_machine = [visit(0, 1), visit(1, 1), visit(1, 1)];
    for visits in [&reordered[..], &missing_machine, &repeated_machine, &[]] {
        assert_eq!(builder.add_job(visits), Err(BuildError::NotFlowRoute), "{visits:?}");
    }
}

#[test]
fn a_refused_job_is_not_added() {
    let mut builder = Instance::builder(Shop::Job, 2);
    builder.add_job(&[visit(0, 1), visit(0, 1)]).unwrap_err();
    assert_eq!(builder.add_job(&[visit(1, 1)]), Ok(JobId::new(0)));
    assert_eq!(builder.build().unwrap().operation_count(), 1);
}

#[test]
fn refuses_an_instance_without_machines() {
    assert_eq!(Instance::builder(Shop::Flow, 0).build(), Err(BuildError::NoMachines));
}

#[test]
fn refuses_times_that_could_reach_the_largest_value() {
    let build_with_times = |first: i64, second: i64| {
        let mut builder = Instance::builder(Shop::Job, 1);
        builder.add_job(&[visit(0, first)]).unwrap();
        builder.add_job(&[visit(0, second)]).unwrap();
        builder.build()
    };
    assert_eq!(build_with_times(i64::MAX - 5, 5), Err(BuildError::TimeRange));
    assert_eq!(build_with_times(i64::MAX, i64::MAX), Err(BuildError::TimeRange));
    assert!(build_with_times(i64::MAX - 5, 4).is_ok());
}
