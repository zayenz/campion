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
//! extension; instances use `.stable`. Only [`Optimal`] in weight mode uses the
//! weights in the file; the other adapters read and ignore them.
//!
//! The certificate gives, per proposer of a two-sided instance or per agent of a
//! roommates instance, its partner counted from one as in the file, or 0 if it is
//! unmatched. Except for [`Optimal`], the cost is the number of matched agents,
//! which the [checker](crate::check) recomputes, so every stable matching of an
//! instance has the same cost. That count is a summary, so these adapters declare
//! the [`CostRole::Summary`] role and their records show a stable matching as
//! feasible, without a bound. A roommates instance without a stable matching is
//! infeasible.
//!
//! [`GaleShapley`] reports the proposer-optimal matching of a two-sided
//! instance, and a roommates file is an error, which the runner reports as a
//! failed read.
//!
//! [`Optimal`] reports the stable marriage of least cost that
//! [`optimal::stable_matching`] finds, and its cost under the objective, which
//! the configuration's `mode` names: `egalitarian` or `weight`. A roommates file
//! is a failed read, and a hospitals file, a file without weights in weight mode
//! or costs past the [range](crate::optimal#range) are a failed solve. The run
//! record has no room for the certificate of optimality;
//! [`TwoSided::check_optimal`] checks the one that the library returns.
//!
//! [`Irving`] reports the stable matching that
//! [`roommates::stable_matching`] finds, and a two-sided file is an error, which
//! the runner reports as a failed read. The run record of an infeasible instance
//! has no room for the stable partition that proves it; the library returns that.
//!
//! [`BruteForce`] reports the first matching of the
//! [oracle](crate::brute_force): the proposer-optimal one of a two-sided
//! instance. An instance too large for it is an error, which the runner reports
//! as a failed solve.
//!
//! The adapters run to completion and count no work, so `statistics.nodes` is zero:
//! a time limit does not stop them, and the runner refuses a node limit.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::time::Instant;

use campion_core::{Direction, Limits, Outcome, Report, Solution, SolutionChecker, Statistics};
use campion_runner::{Adapter, CostRole, FamilyError, SolverInfo};

use crate::check::{Pair, Violation};
use crate::formats::{self, Instance};
use crate::optimal::Objective;
use crate::roommates::RoommatesOutcome;
use crate::{AgentId, Roommates, TwoSided};
use crate::{brute_force, gale_shapley, optimal, roommates};

/// Every solver id that the adapters of this module report. Each one needs an
/// entry in `algorithms.toml`, which `crates/campion/tests/registry.rs` checks.
pub const SOLVER_IDS: &[&str] = &[
    "stable.gale_shapley",
    "stable.optimal",
    "stable.roommates",
    "stable.brute_force",
];

/// Runs [`gale_shapley::stable_matching`] on a two-sided instance.
#[derive(Debug, Clone, Copy, Default)]
pub struct GaleShapley;

impl Adapter for GaleShapley {
    type Instance = TwoSided;
    type Cost = i64;
    type Assignment = Vec<u32>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn cost_role(&self) -> CostRole {
        CostRole::Summary
    }

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: "stable.gale_shapley".to_owned(),
            configuration: BTreeMap::new(),
            seed: None,
        }
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<TwoSided, FamilyError> {
        read_two_sided(bytes)
    }

    fn digits(&self, _instance: &TwoSided) -> u32 {
        0
    }

    fn solve(&self, instance: &TwoSided, _limits: Limits) -> Result<Report<i64, Vec<u32>>, FamilyError> {
        let start = Instant::now();
        let matching = gale_shapley::stable_matching(instance);
        // The number of matched agents, as the checker counts it, without the
        // check's time in the solve's.
        let cost = 2 * matching.len() as i64;
        let solution =
            Solution::new(proposer_partners(instance, &matching), cost).expect("a count of agents is finite");
        Ok(Report {
            outcome: Outcome::Optimal { solution, witness: () },
            statistics: Statistics {
                nodes: 0,
                elapsed: start.elapsed(),
            },
        })
    }
}

/// The error of [`GaleShapley`] and [`Optimal`] on a roommates file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotTwoSided;

impl Display for NotTwoSided {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the solver takes a marriage or hospitals file, not a roommates file"
        )
    }
}

impl Error for NotTwoSided {}

/// Runs [`optimal::stable_matching`] on a marriage instance under `objective`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Optimal {
    /// What to minimise. The default is the egalitarian cost.
    pub objective: Objective,
}

impl Adapter for Optimal {
    type Instance = TwoSided;
    type Cost = i64;
    type Assignment = Vec<u32>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        let mode = match self.objective {
            Objective::Egalitarian => "egalitarian",
            Objective::Weight => "weight",
        };
        SolverInfo {
            id: "stable.optimal".to_owned(),
            configuration: BTreeMap::from([("mode".to_owned(), mode.to_owned())]),
            seed: None,
        }
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<TwoSided, FamilyError> {
        read_two_sided(bytes)
    }

    fn digits(&self, _instance: &TwoSided) -> u32 {
        0
    }

    fn solve(&self, instance: &TwoSided, _limits: Limits) -> Result<Report<i64, Vec<u32>>, FamilyError> {
        let start = Instant::now();
        let result = optimal::stable_matching(instance, self.objective)?;
        let solution = Solution::new(proposer_partners(instance, &result.matching), result.cost)
            .expect("the range of optimal costs keeps them finite");
        Ok(Report {
            outcome: Outcome::Optimal { solution, witness: () },
            statistics: Statistics {
                nodes: 0,
                elapsed: start.elapsed(),
            },
        })
    }
}

/// Runs [`roommates::stable_matching`] on a roommates instance.
#[derive(Debug, Clone, Copy, Default)]
pub struct Irving;

impl Adapter for Irving {
    type Instance = Roommates;
    type Cost = i64;
    type Assignment = Vec<u32>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn cost_role(&self) -> CostRole {
        CostRole::Summary
    }

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: "stable.roommates".to_owned(),
            configuration: BTreeMap::new(),
            seed: None,
        }
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Roommates, FamilyError> {
        match formats::read(bytes)? {
            Instance::Roommates(instance) => Ok(instance),
            Instance::TwoSided(_) => Err(Box::new(NotRoommates)),
        }
    }

    fn digits(&self, _instance: &Roommates) -> u32 {
        0
    }

    fn solve(&self, instance: &Roommates, _limits: Limits) -> Result<Report<i64, Vec<u32>>, FamilyError> {
        let start = Instant::now();
        let outcome = match roommates::stable_matching(instance) {
            RoommatesOutcome::Stable(matching) => {
                // The number of matched agents, as the checker counts it, without
                // the check's time in the solve's.
                let cost = 2 * matching.len() as i64;
                let solution =
                    Solution::new(roommate_partners(instance, &matching), cost).expect("a count of agents is finite");
                Outcome::Optimal { solution, witness: () }
            }
            RoommatesOutcome::Infeasible { .. } => Outcome::Infeasible,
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

/// The error of [`Irving`] on a two-sided file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotRoommates;

impl Display for NotRoommates {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "Irving's algorithm takes a roommates file, not a marriage or hospitals file"
        )
    }
}

impl Error for NotRoommates {}

/// Runs [`brute_force::two_sided_stable_matchings`] or
/// [`brute_force::roommates_stable_matchings`], as the file's kind requires.
#[derive(Debug, Clone, Copy, Default)]
pub struct BruteForce;

impl Adapter for BruteForce {
    type Instance = Instance;
    type Cost = i64;
    type Assignment = Vec<u32>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn cost_role(&self) -> CostRole {
        CostRole::Summary
    }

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

/// Reads a two-sided file, refusing a roommates file with [`NotTwoSided`].
fn read_two_sided(bytes: &[u8]) -> Result<TwoSided, FamilyError> {
    match formats::read(bytes)? {
        Instance::TwoSided(instance) => Ok(instance),
        Instance::Roommates(_) => Err(Box::new(NotTwoSided)),
    }
}

/// Returns the matching given by `partners` as optimal, with the cost that the
/// checker recomputed for it.
fn optimal(partners: Vec<u32>, checked_cost: Result<i64, Violation>) -> Outcome<i64, Vec<u32>> {
    let cost = checked_cost.expect("the oracle keeps only stable matchings");
    Outcome::Optimal {
        solution: Solution::new(partners, cost).expect("a count of agents is finite"),
        witness: (),
    }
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
