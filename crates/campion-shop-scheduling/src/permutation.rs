//! Permutation schedules of flow shops, in which every machine runs the jobs
//! in one common order.

use crate::model::{Instance, JobId, Operation, Selection, Shop};

/// A permutation schedule of a flow shop: every machine runs the jobs in
/// `order`, each operation as early as its job and machine allow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermutationSchedule {
    /// The jobs in the order that every machine runs them.
    pub order: Vec<JobId>,
    /// The machine orders of `order`, as a solution that the instance's
    /// checker takes.
    pub selection: Selection,
    /// The makespan of the semi-active schedule of `selection`.
    pub makespan: i64,
}

/// Returns the permutation schedule of `order`, which names every job of the
/// flow shop `instance` once.
///
/// It takes O(nm) time for n jobs on m machines.
pub(crate) fn schedule_permutation(instance: &Instance, order: Vec<JobId>) -> PermutationSchedule {
    debug_assert_eq!(instance.shop(), Shop::Flow);
    let mut machine_orders = vec![Vec::with_capacity(order.len()); instance.machine_count()];
    let mut machine_completions = vec![0_i64; instance.machine_count()];
    for &job in &order {
        // A flow-shop job visits the machines in id order, so it reaches each
        // machine when both its previous operation and the machine's previous
        // job have completed.
        let mut job_completion = 0;
        for operation in instance.job_operations(job) {
            let Operation {
                machine,
                processing_time,
                ..
            } = instance.operation(operation);
            // A completion is the length of a path that passes each operation
            // at most once, and the builder keeps the sum of all processing
            // times below i64::MAX.
            job_completion = job_completion.max(machine_completions[machine.index()]) + processing_time;
            machine_completions[machine.index()] = job_completion;
            machine_orders[machine.index()].push(operation);
        }
    }
    PermutationSchedule {
        order,
        selection: Selection {
            machine_orders,
            job_orders: None,
        },
        makespan: machine_completions.into_iter().max().unwrap_or(0),
    }
}
