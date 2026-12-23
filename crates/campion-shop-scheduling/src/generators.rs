//! Seeded instance generators, shared by tests and benchmarks.
//!
//! [`generate`] draws flow, job and open shops in which every job visits every
//! machine once, with processing times uniform from 1 to a maximum. This is
//! the distribution of Taillard's benchmarks (European Journal of Operational
//! Research 64, 1993), not his generator. [`taillard`] generates his
//! instances themselves, from his random number generator and published
//! seeds.
//!
//! The same parameters and seed give the same instance on every platform and
//! in every release, because the generator draws from `campion-random`'s seeded
//! generator rather than depend on a library's stream.
//!
//! ```
//! use std::num::NonZeroU32;
//!
//! use campion_shop_scheduling::Shop;
//! use campion_shop_scheduling::generators::{Parameters, generate};
//!
//! let parameters = Parameters {
//!     shop: Shop::Job,
//!     jobs: 15,
//!     machines: 15,
//!     max_processing_time: NonZeroU32::new(99).unwrap(),
//! };
//! let instance = generate(&parameters, 42)?;
//! assert_eq!(instance.operation_count(), 225);
//! assert_eq!(instance, generate(&parameters, 42)?);
//! # Ok::<(), campion_shop_scheduling::BuildError>(())
//! ```

use std::num::NonZeroU32;

use campion_random::SplitMix64;

use crate::builder::BuildError;
use crate::model::{Instance, MachineId, Shop, Visit};

pub mod taillard;

/// The parameters of [`generate`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parameters {
    pub shop: Shop,
    /// The number of jobs.
    pub jobs: usize,
    /// The number of machines, each of which every job visits once.
    pub machines: usize,
    /// The longest processing time. Each operation draws its time from one to
    /// this.
    pub max_processing_time: NonZeroU32,
}

/// Generates an instance in which every job visits every machine once.
///
/// - A flow-shop job visits the machines in id order.
/// - A job-shop job visits them in a uniformly random order, which a
///   Fisher-Yates shuffle of the machine ids draws.
/// - An open-shop job lists them in id order, which means nothing in an open
///   shop.
///
/// The draws, which the instances depend on: for each job in id order, the
/// shuffle of its route in a job shop, then its processing times in visit
/// order.
///
/// Returns [`BuildError::NoMachines`] without machines, and
/// [`BuildError::TimeRange`] for times too large to add up safely.
pub fn generate(parameters: &Parameters, seed: u64) -> Result<Instance, BuildError> {
    if parameters.machines == 0 {
        return Err(BuildError::NoMachines);
    }
    let mut random = SplitMix64::new(seed);
    let mut builder = Instance::builder(parameters.shop, parameters.machines);
    let max_processing_time = u64::from(parameters.max_processing_time.get());
    for _ in 0..parameters.jobs {
        let mut route: Vec<MachineId> = (0..parameters.machines).map(MachineId).collect();
        if parameters.shop == Shop::Job {
            shuffle(&mut random, &mut route);
        }
        let visits: Vec<Visit> = route
            .into_iter()
            .map(|machine| Visit {
                machine,
                processing_time: 1 + random.below(max_processing_time) as i64,
            })
            .collect();
        builder.add_job(&visits)?;
    }
    builder.build()
}

/// Puts `route` in a uniformly random order: each position in turn swaps with
/// itself or a later one.
fn shuffle(random: &mut SplitMix64, route: &mut [MachineId]) {
    for position in 0..route.len() {
        let remaining = (route.len() - position) as u64;
        let chosen = position + random.below(remaining) as usize;
        route.swap(position, chosen);
    }
}
