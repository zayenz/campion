//! A lower bound on the makespan of any shop.

use crate::model::Instance;

/// Returns the larger of the largest machine load and the longest job, or 0
/// without operations.
///
/// No schedule of a flow, job or open shop completes sooner, since a machine
/// runs one operation at a time and a job is on one machine at a time. The
/// bound takes O(nm) time for n jobs on m machines.
pub fn makespan_lower_bound(instance: &Instance) -> i64 {
    let mut machine_loads = vec![0_i64; instance.machine_count()];
    let mut job_lengths = vec![0_i64; instance.job_count()];
    // The builder keeps the sum of all processing times below i64::MAX, so no
    // partial sum overflows.
    for operation in &instance.operations {
        machine_loads[operation.machine.index()] += operation.processing_time;
        job_lengths[operation.job.index()] += operation.processing_time;
    }
    machine_loads.into_iter().chain(job_lengths).max().unwrap_or(0)
}
