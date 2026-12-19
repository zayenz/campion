//! Machine scheduling for Campion: jobs on one, identical, uniform or
//! unrelated machines, and fixed intervals.
//!
//! An [`Instance`] has jobs with processing times, release dates, due dates,
//! weights and precedences on a [`Machines`] environment, an [`Objective`] to
//! minimise and a preemption flag. [`InstanceBuilder`] checks an instance as it
//! grows. There is no α|β|γ dispatcher: each algorithm checks its own
//! preconditions with queries such as [`Instance::has_release_dates`].
//!
//! The model's semantics are:
//!
//! - A schedule is a list of [`Piece`]s, each the half-open interval
//!   [start, end) in which a machine works on a job. Without preemption each
//!   job has exactly one piece.
//! - Job j takes p_j on one or identical machines, ⌈p_j / s_i⌉ on a uniform
//!   machine of integer speed s_i ≥ 1, and its own p_ij on unrelated machines.
//! - Preemption is allowed only on one or identical machines. A preempted job
//!   has positive pieces that do p_j work in total and never run at once.
//! - A job starts S_j at its first piece, no earlier than its release date,
//!   and completes C_j at the end of its last piece. A [`Precedence`] means
//!   that S_after ≥ C_before.
//! - The objectives are Cmax = max C_j, Lmax = max (C_j − d_j),
//!   ΣwC = Σ w_j·C_j, ΣU = |{j : C_j > d_j}|, ΣwU = Σ_{C_j > d_j} w_j,
//!   ΣwT = Σ w_j·max(0, C_j − d_j) and fmax = max f_j(C_j). An instance
//!   without jobs costs 0 under every objective. Weights default to 1 and are
//!   non-negative, so every objective is regular.
//! - Under fmax, a job's cost f_j is its weighted lateness w_j·(C_j − d_j), or
//!   in its place a non-decreasing step function of integer (time, cost)
//!   [`Step`]s. f_j(C) is the cost of the last step whose time is at most C,
//!   and the first cost applies before the first time.
//!
//! `Instance` implements [`SolutionChecker`](campion_core::SolutionChecker),
//! which recomputes the objective of a [`Schedule`] from the model alone and
//! reports each problem as a [`Violation`]:
//!
//! ```
//! use campion_core::{Solution, SolutionChecker};
//! use campion_machine_scheduling::{Instance, MachineId, Machines, Objective, Piece};
//!
//! let mut builder = Instance::builder(Machines::Uniform { speeds: vec![1, 2] }, Objective::Makespan);
//! let short = builder.add_job(2)?;
//! let long = builder.add_job(5)?;
//! let instance = builder.build()?;
//!
//! // The long job takes ⌈5 / 2⌉ = 3 on the machine of speed 2.
//! let (slow, fast) = (MachineId::new(0), MachineId::new(1));
//! let schedule = vec![
//!     Piece { machine: slow, job: short, start: 0, end: 2 },
//!     Piece { machine: fast, job: long, start: 0, end: 3 },
//! ];
//! assert_eq!(instance.check(&Solution::new(schedule, 3).unwrap()), Ok(()));
//! # Ok::<(), campion_machine_scheduling::BuildError>(())
//! ```
//!
//! [`brute_force`] holds the oracle that tests compare the exact algorithms
//! with on small instances.
//!
//! The single-machine sequencing rules return a [`Sequence`], or a
//! [`ClassError`] for an instance outside their class:
//!
//! - [`smith`], Smith's rule for 1‖ΣwjCj;
//! - [`edd`], Jackson's earliest due date rule for 1‖Lmax;
//! - [`moore_hodgson`], Moore and Hodgson's algorithm for 1‖ΣUj;
//! - [`lawler_moore`], Lawler and Moore's dynamic program for 1‖ΣwjUj, which
//!   also refuses an instance whose table would be too large with a
//!   [`LawlerMooreError`](lawler_moore::LawlerMooreError);
//! - [`lawler`], Lawler's backward algorithm for 1|prec|fmax, which alone
//!   accepts precedences.
//!
//! [`jps`] solves 1|rj,pmtn|Lmax, with release dates, by Jackson's
//! preemptive schedule. It returns a
//! [`PreemptiveSchedule`](jps::PreemptiveSchedule) with a set of jobs that
//! proves it optimal, or a [`ClassError`]. The [`unary`] module holds the
//! schedule as a workspace over plain slices, which a solver embeds in its own
//! loop without allocating.
//!
//! [`carlier`] solves 1|rj|Lmax, without preemption, by Carlier's branch and
//! bound. It honours [`Limits`](campion_core::Limits) and returns a
//! [`Report`](campion_core::Report) whose schedule is optimal unless the
//! limits stopped the search, or a
//! [`SolveError`](carlier::SolveError). The [`unary`] module holds the search
//! as a workspace over heads, processing times and tails.
//!
//! The [`unary`] module also holds Vilím's Θ-tree and Θ-Λ tree over earliest
//! starts and processing times, and the overload check built on the Θ-tree,
//! which a constraint solver embeds in its propagation of one machine.
//!
//! [`subset_dp`] solves 1‖ΣwjTj on small instances by a dynamic program over
//! the subsets of the jobs. It honours [`Limits`](campion_core::Limits) and
//! returns a [`Report`](campion_core::Report) whose schedule is optimal, or an
//! unknown outcome if the limits stopped it. It returns a
//! [`SubsetDpError`](subset_dp::SubsetDpError) for an instance outside its
//! class or whose table would take more than
//! [`MAX_TABLE_BYTES`](subset_dp::MAX_TABLE_BYTES).
//!
//! The identical-machine rules also accept one machine. The exact ones return
//! a [`ParallelSchedule`], the heuristics an [`Approximation`] with a lower
//! bound, and each a [`ClassError`] for an instance outside its class:
//!
//! - [`mcnaughton`], McNaughton's wrap-around rule for P|pmtn|Cmax;
//! - [`list`], Graham's list scheduling for P‖Cmax, within 2 − 1/m of the
//!   optimum;
//! - [`lpt`], the longest processing time rule for P‖Cmax, within
//!   4/3 − 1/(3m) of the optimum;
//! - [`spt`], the shortest processing time rule for P‖ΣCj.
//!
//! [`assignment`] solves R‖ΣCj on any machine environment by reducing it to an
//! assignment, and returns an
//! [`AssignmentSchedule`](assignment::AssignmentSchedule) whose potentials prove
//! it optimal, or an [`AssignmentError`](assignment::AssignmentError).
//!
//! The [`intervals`] module holds the fixed-interval model, an
//! [`IntervalInstance`](intervals::IntervalInstance) of half-open intervals
//! with weights, of which a solver selects pairwise disjoint ones or which it
//! partitions over machines:
//!
//! - [`activity_selection`], the greedy algorithm for the most disjoint
//!   intervals, which proves its selection optimal with as many stabbing
//!   points;
//! - [`weighted_intervals`], the dynamic program for disjoint intervals of the
//!   largest total weight, which proves the weight optimal with weighted
//!   points;
//! - [`interval_partitioning`], the greedy algorithm that puts every interval
//!   on one of the fewest machines, which proves the number optimal with a
//!   point that lies in that many intervals.
//!
//! The default `formats` feature adds the [`formats`] module, which reads and
//! writes Campion's native machine-scheduling and fixed-interval formats. The `generators` feature
//! adds the `generators` module of seeded instance generators, the `proof`
//! feature adds `weighted_intervals::proof`, which writes VeriPB proofs of
//! weighted interval scheduling, and the `runner` feature adds the `runner`
//! module of `campion-runner` adapters.

pub mod activity_selection;
pub mod assignment;
pub mod brute_force;
mod builder;
pub mod carlier;
mod check;
mod class;
pub mod edd;
#[cfg(feature = "formats")]
pub mod formats;
#[cfg(feature = "generators")]
pub mod generators;
pub mod interval_partitioning;
pub mod intervals;
pub mod jps;
pub mod lawler;
pub mod lawler_moore;
pub mod list;
pub mod lpt;
pub mod mcnaughton;
mod model;
pub mod moore_hodgson;
mod parallel;
#[cfg(feature = "runner")]
pub mod runner;
mod sequence;
pub mod smith;
pub mod spt;
pub mod subset_dp;
pub mod unary;
pub mod weighted_intervals;

pub use builder::{BuildError, InstanceBuilder};
pub use check::Violation;
pub use class::ClassError;
pub use model::{CostFunction, Instance, JobId, MachineId, Machines, Objective, Piece, Precedence, Schedule, Step};
pub use parallel::{Approximation, ParallelSchedule};
pub use sequence::Sequence;
