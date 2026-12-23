//! Project scheduling for Campion: the critical path method, simple temporal
//! networks and the resource-constrained project scheduling problem (RCPSP).
//! RCPSP/max projects get temporal analysis only: the simple temporal network
//! solver, `stn`, analyses their lag networks, including the cycles that
//! maximum lags create. The critical path method takes lags of either sign but
//! refuses a cyclic network, and the schedule-generation schemes, bounds and
//! oracle handle classical RCPSP.
//!
//! A [`Project`] has activities with durations, generalised precedences, and
//! renewable resources that the activities demand. [`ProjectBuilder`] checks a
//! project as it grows. The model's semantics are:
//!
//! - A [`Precedence`] (i, j, l) means S_j ≥ S_i + l for start times S and a
//!   lag l of either sign, so l = p_i is a plain finish-to-start precedence
//!   for an activity i of duration p_i. A maximum lag d from i to j is stored
//!   as the precedence (j, i, −d).
//! - Start times are at least 0, the time origin.
//! - An activity holds its demands over the half-open interval [S, S + p), so
//!   an activity may start exactly when another finishes on the same resource,
//!   and an activity of duration zero holds nothing.
//! - An optional deadline bounds every finish.
//! - The makespan is the largest finish, or 0 for a project without
//!   activities.
//!
//! `Project` implements [`SolutionChecker`](campion_core::SolutionChecker),
//! which recomputes the makespan of a [`Schedule`] of start times from the
//! model alone and reports each problem as a [`Violation`]:
//!
//! ```
//! use campion_core::{Solution, SolutionChecker};
//! use campion_project_scheduling::Project;
//!
//! let mut builder = Project::builder();
//! let machine = builder.add_resource(1)?;
//! let first = builder.add_activity(3)?;
//! let second = builder.add_activity(2)?;
//! builder.set_demand(first, machine, 1)?;
//! builder.set_demand(second, machine, 1)?;
//! // The second activity starts at most 4 after the first starts.
//! builder.add_maximum_lag(first, second, 4)?;
//! let project = builder.build()?;
//!
//! let schedule = Solution::new(vec![0, 3], 5).unwrap();
//! assert_eq!(project.check(&schedule), Ok(()));
//! # Ok::<(), campion_project_scheduling::BuildError>(())
//! ```
//!
//! [`cpm`] finds the earliest and latest starts, the slacks and a critical path
//! of a project's lag network, ignoring resources. [`stn`] decides whether a
//! lag network with cycles, as maximum lags make, admits a schedule, with the
//! earliest starts or a cycle of lags with a positive total as the witness, and
//! finds its minimal network on request.
//!
//! [`serial_sgs`] schedules classical RCPSP projects with the serial
//! schedule-generation scheme under a priority rule, or decodes a caller's
//! activity list, on the timetable [`cumulative::Profile`] of each resource.
//! [`parallel_sgs`] schedules them with the parallel scheme under the same
//! rules, and [`multipass`] keeps the best schedule of both schemes under every
//! rule. [`forward_backward`] improves a schedule, by default that of
//! multipass, by repeated double justification, and [`lower_bounds`] gives the
//! LB0 and LB1 bounds that the heuristics report beside their schedules, and
//! an interval-energy bound whose witness [`Project::check_energy_witness`]
//! replays.
//! [`Heuristic`] runs any of these heuristics and concludes from the bound and
//! the deadline whether the project is infeasible or the schedule optimal.
//! [`sampling`] goes on from the forward-backward schedule with seeded random
//! activity lists, biased by a priority rule and each justified in turn, within
//! a budget of decoded schedules, and draws the same conclusions.
//! [`brute_force`] finds an optimal makespan for small classical RCPSP projects
//! by decoding every precedence-feasible activity list with the serial scheme.
//!
//! The default `formats` feature adds the [`formats`] module, which reads and
//! writes Campion's native project format and reads RCPSP/max files in the
//! ProGen/max layout and PSPLIB single-mode `.sm` files. The `generators` feature adds the
//! `generators` module of seeded project generators, and the `runner` feature
//! the `runner` module of `campion-runner` adapters.

pub mod brute_force;
mod builder;
mod check;
pub mod cpm;
pub mod cumulative;
#[cfg(feature = "formats")]
pub mod formats;
pub mod forward_backward;
#[cfg(feature = "generators")]
pub mod generators;
mod heuristic;
mod lag_checks;
pub mod lower_bounds;
mod model;
pub mod multipass;
pub mod parallel_sgs;
mod precedence_groups;
#[cfg(feature = "runner")]
pub mod runner;
pub mod sampling;
pub mod serial_sgs;
pub mod stn;

pub use builder::{BuildError, ProjectBuilder};
pub use check::Violation;
pub use heuristic::Heuristic;
pub use model::{ActivityId, Precedence, PrecedenceId, Project, ResourceId, Schedule};
