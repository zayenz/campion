//! The `campion-runner` adapters of this crate, behind the `runner` feature.
//!
//! ```no_run
//! use std::path::Path;
//!
//! use campion_core::Limits;
//! use campion_stable_matching::runner::BruteForce;
//!
//! let record = campion_runner::run(&BruteForce, Path::new("instance.stable"), Limits::default())?;
//! println!("{:?}", record.status);
//! # Ok::<(), campion_runner::RunError>(())
//! ```
//!
//! The adapters read Campion's [text format](crate::formats), whatever the file's
//! extension; instances use `.stable`. Weights in the file are read and ignored.
//!
//! The certificate gives, per proposer of a two-sided instance or per agent of a
//! roommates instance, its partner counted from one as in the file, or 0 if it is
//! unmatched. The cost is the number of matched agents, which the
//! [checker](crate::check) recomputes, so every stable matching of an instance
//! has the same cost. A roommates instance without a stable matching is
//! infeasible.
//!
//! [`BruteForce`] reports the first matching of the
//! [oracle](crate::brute_force): the proposer-optimal one of a two-sided
//! instance. An instance too large for it is an error, which the runner reports
//! as a failed solve. It runs to completion, so it ignores [`Limits`], and it
//! counts no search nodes, so `statistics.nodes` is zero.

use std::collections::BTreeMap;
use std::time::Instant;

use campion_core::{Limits, Outcome, Report, Solution, SolutionChecker, Statistics};
use campion_runner::{Adapter, FamilyError, SolverInfo};

use crate::brute_force;
use crate::check::{Pair, Violation};
use crate::formats::{self, Instance};
use crate::{AgentId, Roommates, TwoSided};

/// Runs [`brute_force::two_sided_stable_matchings`] or
/// [`brute_force::roommates_stable_matchings`], as the file's kind requires.
#[derive(Debug, Clone, Copy, Default)]
pub struct BruteForce;

impl Adapter for BruteForce {
    type Instance = Instance;
    type Cost = i64;
    type Assignment = Vec<u32>;

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: "stable.brute_force".to_owned(),
            configuration: BTreeMap::new(),
            seed: None,
        }
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Instance, FamilyError> {
        Ok(formats::read(bytes)?)
    }

    fn digits(&self, _instance: &Instance) -> u32 {
        0
    }

    fn solve(&self, instance: &Instance, _limits: Limits) -> Result<Report<i64, Vec<u32>>, FamilyError> {
        let start = Instant::now();
        let outcome = match instance {
            Instance::TwoSided(instance) => {
                let matchings = brute_force::two_sided_stable_matchings(instance)?;
                let first = matchings.first().expect("a two-sided instance has a stable matching");
                optimal(proposer_partners(instance, first), instance.recompute_cost(first))
            }
            Instance::Roommates(instance) => match brute_force::roommates_stable_matchings(instance)?.first() {
                Some(first) => optimal(roommate_partners(instance, first), instance.recompute_cost(first)),
                None => Outcome::Infeasible,
            },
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

/// Returns the matching given by `partners` as optimal, with the cost that the
/// checker recomputed for it.
fn optimal(partners: Vec<u32>, checked_cost: Result<i64, Violation>) -> Outcome<i64, Vec<u32>> {
    let cost = checked_cost.expect("the oracle keeps only stable matchings");
    Outcome::Optimal(Solution::new(partners, cost).expect("a count of agents is finite"))
}

/// Returns each proposer's receiver in `matching`, counted from one, or 0.
fn proposer_partners(instance: &TwoSided, matching: &[Pair]) -> Vec<u32> {
    let mut partners = vec![0; instance.proposer_count() as usize];
    for pair in matching {
        partners[pair.proposer.index()] = file_id(pair.receiver);
    }
    partners
}

/// Returns each agent's partner in `matching`, counted from one, or 0.
fn roommate_partners(instance: &Roommates, matching: &[[AgentId; 2]]) -> Vec<u32> {
    let mut partners = vec![0; instance.agent_count() as usize];
    for &[first, second] in matching {
        partners[first.index()] = file_id(second);
        partners[second.index()] = file_id(first);
    }
    partners
}

/// Returns the id of `agent` in a file, which counts from one.
fn file_id(agent: AgentId) -> u32 {
    agent.index() as u32 + 1
}
