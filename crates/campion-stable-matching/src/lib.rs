//! Matching under preferences for Campion.
//!
//! A [`TwoSided`] instance holds stable marriage and hospitals/residents: each
//! proposer ranks receivers, each receiver ranks proposers, and a receiver takes
//! up to its capacity. A [`Roommates`] instance has one set of agents who rank
//! each other. Agents have dense ids, lists are strict and may be incomplete, and
//! acceptability is mutual.
//!
//! Both models implement [`SolutionChecker`](campion_core::SolutionChecker),
//! which confirms that a claimed matching is stable without trusting the solver
//! that found it. The [`check`] module states the conditions:
//!
//! ```
//! use campion_core::SolutionChecker;
//! use campion_stable_matching::check::{Pair, Violation};
//! use campion_stable_matching::{Agent, AgentId, TwoSided};
//!
//! let [first, second] = [AgentId::new(0), AgentId::new(1)];
//! // Both proposers prefer the first receiver, which prefers the second proposer.
//! let instance = TwoSided::new(
//!     vec![vec![first, second], vec![first, second]],
//!     vec![vec![second, first], vec![first, second]],
//!     vec![1, 1],
//! )?;
//!
//! let stable = vec![Pair { proposer: first, receiver: second }, Pair { proposer: second, receiver: first }];
//! assert_eq!(instance.recompute_cost(&stable), Ok(4));
//!
//! let unstable = vec![Pair { proposer: first, receiver: first }, Pair { proposer: second, receiver: second }];
//! assert_eq!(
//!     instance.recompute_cost(&unstable),
//!     Err(Violation::BlockingPair { first: Agent::Proposer(second), second: Agent::Receiver(first) })
//! );
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! - [`gale_shapley`] finds the proposer-optimal stable matching of a two-sided
//!   instance.
//! - [`roommates`] finds a stable matching of a roommates instance by Irving's
//!   algorithm, or a stable partition that proves that none exists.
//! - [`rotations`] finds the rotation poset of a stable marriage instance, whose
//!   closed sets give its stable matchings.
//! - [`optimal`] finds an egalitarian or a minimum-weight stable marriage from
//!   the rotation poset by a minimum cut, with a certificate that
//!   [`TwoSided::check_optimal`] confirms.
//! - [`formats`] reads and writes both kinds in Campion's text format.
//! - [`brute_force`] holds the oracle that tests compare the algorithms with.
//! - `generators` holds seeded instance generators, behind the `generators`
//!   feature, and `runner` the `campion-runner` adapters, behind the `runner`
//!   feature.

pub mod brute_force;
pub mod check;
#[cfg(feature = "formats")]
pub mod formats;
pub mod gale_shapley;
#[cfg(feature = "generators")]
pub mod generators;
mod model;
pub mod optimal;
pub mod roommates;
pub mod rotations;
#[cfg(feature = "runner")]
pub mod runner;

pub use model::{Agent, AgentId, ModelError, Roommates, TwoSided};
