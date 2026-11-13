//! The `campion-runner` adapters of this crate, behind the `runner` feature.
//!
//! ```no_run
//! use std::path::Path;
//!
//! use campion_core::Limits;
//! use campion_project_scheduling::runner::Cpm;
//!
//! let record = campion_runner::run(&Cpm, Path::new("instance.project"), Limits::default())?;
//! println!("{:?}", record.status);
//! # Ok::<(), campion_runner::RunError>(())
//! ```
//!
//! The adapters read Campion's native project format, whatever the file's
//! extension. The runner still needs an extension to exist, so generated
//! instances use `.project`. Times are `i64`, so results are exact.
//!
//! [`Cpm`] records the project duration as its cost and the earliest starts,
//! in activity order, as its certificate. They meet every lag and the deadline,
//! but not the resources, which the critical path method ignores. The run
//! record has no place for the latest starts, the slacks or the critical path.
//! A deadline below the duration makes the project infeasible. A cyclic lag
//! network, or times beyond the range of the search, are errors, which the
//! runner reports as failed solves.
//!
//! These algorithms run to completion, so they ignore [`Limits`], and they
//! count no search nodes, so `statistics.nodes` is zero.

use std::collections::BTreeMap;
use std::time::Instant;

use campion_core::{Limits, Outcome, Report, Solution, Statistics};
use campion_runner::{Adapter, FamilyError, SolverInfo};

use crate::Project;
use crate::cpm::{self, CpmError};
use crate::formats::project;

/// Runs [`cpm::solve`] on native project files.
#[derive(Debug, Clone, Copy, Default)]
pub struct Cpm;

impl Adapter for Cpm {
    type Instance = Project;
    type Cost = i64;
    type Assignment = Vec<i64>;

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: "project.cpm".to_owned(),
            configuration: BTreeMap::new(),
            seed: None,
        }
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Project, FamilyError> {
        Ok(project::read(bytes)?)
    }

    fn digits(&self, _project: &Project) -> u32 {
        0
    }

    fn solve(&self, project: &Project, _limits: Limits) -> Result<Report<i64, Vec<i64>>, FamilyError> {
        let start = Instant::now();
        let outcome = match cpm::solve(project) {
            Ok(analysis) => Outcome::Optimal(
                Solution::new(analysis.earliest_starts, analysis.duration).expect("a project duration is finite"),
            ),
            Err(CpmError::DeadlineBelowDuration { .. }) => Outcome::Infeasible,
            Err(error) => return Err(error.into()),
        };
        Ok(Report {
            outcome,
            statistics: Statistics {
                nodes: 0,
                elapsed: start.elapsed(),
            },
        })
    }
}
