//! Shop scheduling for Campion: flow, job and open shops.
//!
//! An [`Instance`] has jobs, each a set of [`Operation`]s on machines, in a
//! [`Shop`]. [`InstanceBuilder`] checks each job as it arrives. Each operation
//! has its own [`OperationId`], so a solution names operations, not jobs.
//!
//! The model's semantics are:
//!
//! - A job visits each machine at most once. In a flow shop it visits every
//!   machine in machine id order, in a job shop its own route, and in an open
//!   shop its machines in any order.
//! - A machine processes one operation at a time, and a job is on one machine
//!   at a time, without preemption. Processing times are non-negative.
//! - A [`Selection`] is a solution: one order of operations per machine and, in
//!   an open shop only, one order of operations per job. Each operation starts
//!   at the earliest time its job and machine predecessors allow, from time 0,
//!   so the schedule is semi-active. The selection is feasible exactly when
//!   the job and machine orders together form no cycle.
//! - The objective is the makespan, the largest completion, or 0 without
//!   operations.
//!
//! `Instance` implements [`SolutionChecker`](campion_core::SolutionChecker),
//! which recomputes the makespan of a selection from the model alone and
//! reports each problem as a [`Violation`]:
//!
//! ```
//! use campion_core::{Solution, SolutionChecker};
//! use campion_shop_scheduling::{Instance, MachineId, OperationId, Selection, Shop, Visit};
//!
//! let visit = |machine, processing_time| Visit { machine: MachineId::new(machine), processing_time };
//! let mut builder = Instance::builder(Shop::Job, 2);
//! builder.add_job(&[visit(0, 3), visit(1, 2)])?; // operations 0 and 1
//! builder.add_job(&[visit(1, 4), visit(0, 1)])?; // operations 2 and 3
//! let instance = builder.build()?;
//!
//! // Machine 0 runs operation 0 then 3, and machine 1 runs 2 then 1.
//! let selection = Selection {
//!     machine_orders: vec![
//!         vec![OperationId::new(0), OperationId::new(3)],
//!         vec![OperationId::new(2), OperationId::new(1)],
//!     ],
//!     job_orders: None,
//! };
//! assert_eq!(instance.start_times(&selection), Ok(vec![0, 4, 0, 4]));
//! assert_eq!(instance.check(&Solution::new(selection, 6).unwrap()), Ok(()));
//! # Ok::<(), campion_shop_scheduling::BuildError>(())
//! ```
//!
//! [`DisjunctiveGraph`] evaluates complete or partial machine orders of a flow
//! or job shop: heads, tails, the makespan, a critical path and its blocks. It
//! swaps adjacent operations and rejects a swap that closes a cycle.
//!
//! [`brute_force`] holds the oracle that tests compare the shop algorithms
//! with on small instances.
//!
//! [`johnson`] solves F2‖Cmax with Johnson's rule and returns a
//! [`PermutationSchedule`]. [`neh`] builds permutation schedules of flow
//! shops with the NEH heuristic and Taillard's acceleration.
//! [`giffler_thompson`] builds schedules of flow and job shops with Giffler
//! and Thompson's algorithm under a dispatching rule, and two algorithms
//! improve on its schedule: [`shifting_bottleneck`] sequences one machine at
//! a time with Carlier's algorithm, and [`tabu_search`] searches the N5
//! neighbourhood. Each algorithm checks its own class and refuses an instance
//! outside it with a [`ClassError`].
//! [`makespan_lower_bound`] bounds the makespan of any shop from below.
//!
//! The `generators` feature adds the `generators` module of seeded instance
//! generators. The default `formats` feature adds the `formats` module, which
//! reads job-shop, Taillard and native shop files and writes native ones. The
//! `runner` feature adds the `runner` module of `campion-runner` adapters.

mod bound;
pub mod brute_force;
mod builder;
mod check;
mod class;
mod disjunctive_graph;
#[cfg(feature = "formats")]
pub mod formats;
#[cfg(feature = "generators")]
pub mod generators;
pub mod giffler_thompson;
pub mod johnson;
mod model;
pub mod neh;
mod permutation;
#[cfg(feature = "runner")]
pub mod runner;
pub mod shifting_bottleneck;
pub mod tabu_search;

pub use bound::makespan_lower_bound;
pub use builder::{BuildError, InstanceBuilder};
pub use check::{Order, Violation};
pub use class::ClassError;
pub use disjunctive_graph::{CycleError, DisjunctiveGraph, EvaluationError};
pub use model::{Instance, JobId, MachineId, Operation, OperationId, Selection, Shop, Visit};
pub use permutation::PermutationSchedule;
