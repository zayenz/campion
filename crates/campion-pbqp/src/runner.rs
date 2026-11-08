//! The `campion-runner` adapter for this family, behind the `runner` feature.
//!
//! ```no_run
//! use std::path::Path;
//!
//! use campion_core::Limits;
//! use campion_pbqp::runner::BruteForce;
//!
//! let adapter = BruteForce::<i64>::default();
//! let record = campion_runner::run(&adapter, Path::new("instance.pbqp.gz"), Limits::default())?;
//! println!("{:?}", record.status);
//! # Ok::<(), campion_runner::RunError>(())
//! ```

use std::collections::BTreeMap;
use std::marker::PhantomData;

use campion_core::{Limits, Report};
use campion_runner::{Adapter, FamilyError, RecordedCost, SolverInfo};

use crate::formats::{self, FileCost};
use crate::{Assignment, Instance, brute_force};

/// Runs [`brute_force::solve`] with cost type `C` on every format the crate
/// reads: `pbqp`, `pbqpgraph`, pbqp-papa `json`, `wcsp`, `cfn` and `uai`.
/// Each reader keeps its default digits.
#[derive(Debug, Clone, Copy)]
pub struct BruteForce<C>(PhantomData<C>);

impl<C> Default for BruteForce<C> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<C: FileCost + RecordedCost> Adapter for BruteForce<C> {
    type Instance = Instance<C>;
    type Cost = C;
    type Assignment = Assignment;

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: "pbqp.brute_force".to_owned(),
            configuration: BTreeMap::new(),
            seed: None,
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Instance<C>, FamilyError> {
        match format {
            "pbqp" => Ok(formats::pbqp::read(bytes)?),
            "pbqpgraph" => Ok(formats::pbqpgraph::read(bytes)?),
            "json" => Ok(formats::papa::read(bytes)?),
            "wcsp" => Ok(formats::wcsp::read(bytes)?),
            "cfn" => Ok(formats::cfn::read(bytes)?),
            "uai" => Ok(formats::uai::read(bytes)?),
            other => Err(format!("the PBQP adapter cannot read the format '{other}'").into()),
        }
    }

    fn digits(&self, instance: &Instance<C>) -> u32 {
        instance.digits()
    }

    fn solve(&self, instance: &Instance<C>, limits: Limits) -> Result<Report<C, Assignment>, FamilyError> {
        Ok(brute_force::solve(instance, limits)?)
    }
}
