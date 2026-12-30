//! Partitioned Boolean Quadratic Programming (PBQP) for Campion.
//!
//! A PBQP instance chooses one option for every node. Each option has a cost,
//! each edge has a matrix of costs for the option pairs of its two nodes, and
//! the goal is the lowest total. An infinite cost forbids a choice.
//!
//! [`InstanceBuilder`] checks an instance as it grows, and [`Instance`] is what
//! solvers and checkers read. An instance keeps the caller's costs, and also a
//! normalised copy without negative costs, which [`Instance::offset`] relates
//! to the original:
//!
//! ```
//! use campion_pbqp::Instance;
//!
//! let mut builder = Instance::<i64>::builder();
//! let first = builder.add_node(vec![-2, 3])?;
//! let second = builder.add_node(vec![0, i64::MAX])?;
//! let matrix = builder.add_matrix(2, 2, vec![0, 1, 1, 0])?;
//! builder.add_edge(first, second, matrix)?;
//! let instance = builder.build()?;
//!
//! let node = instance.node(first);
//! assert_eq!(instance.vector(node.original_costs()), [-2, 3]);
//! assert_eq!(instance.vector(node.costs()), [0, 5]);
//! assert_eq!(instance.offset(), -2);
//! # Ok::<(), campion_pbqp::BuildError>(())
//! ```
//!
//! [`brute_force::solve`] finds an optimum of a small instance by trying every
//! [`Assignment`]. It is also the family's oracle. `Instance` implements
//! [`SolutionChecker`](campion_core::SolutionChecker), which recomputes a
//! claimed solution from the original tables without using any solver and
//! reports each problem as a [`Violation`]. [`heuristic::solve`] quickly finds
//! a solution of a large instance with the RN heuristic of LLVM's PBQP
//! register allocator, or one of its variants; it proves optimality only when
//! the reductions alone solve the instance, and [`heuristic::beam::solve`]
//! runs a beam of its early-decision runs. [`exact::solve`] proves an optimum
//! by depth-first branch and bound, seeded by the heuristic, and attaches a
//! checkable certificate of its root lower bound to i64 results.
//! [`local_search::solve`] improves the heuristic's solution by descent with
//! seeded restarts or by tabu search, until a move or time limit. [`lns::solve`]
//! improves the descent solution by large neighbourhood search, which repairs
//! neighbourhoods of a tree decomposition with the exact solver under
//! assumptions, and [`fusion::solve`] fuses pairs from a pool of such
//! solutions with the same exact repair. The `generators` feature adds seeded
//! instance generators.
//!
//! The default `formats` feature adds [`formats::pbqp`], which reads and writes
//! the native `.pbqp` text format, readers for the compiler instances of
//! [`formats::pbqpgraph`] (LLVM dumps) and [`formats::papa`] (pbqp-papa JSON),
//! [`formats::wcsp`] and [`formats::cfn`], which read and write toulbar2's
//! pairwise `.wcsp` and `.cfn` files, and [`formats::uai`], which reads pairwise
//! UAI files and converts their probabilities to costs,
//! [`formats::opengm`], which reads OpenGM's HDF5 models of order 2, and
//! [`formats::qaplib`], which reads QAPLIB quadratic assignment instances as
//! dense PBQP.
//!
//! Costs may be `i64`, `i128`, `f64` or [`Lex`](campion_core::Lex), a
//! lexicographic vector of priorities, which [`lex::fold`] folds into one
//! exact `i128` for the formats and proofs that need a single number, or
//! [`HeapLex`](campion_core::HeapLex), the same with a number of priorities
//! chosen at run time.
//!
//! [`tree_decomposition::min_fill`] gives campion-graph's min-fill
//! elimination order of the interaction graph, with its tree decomposition
//! as bags of PBQP nodes.
//!
//! The `proof` feature adds the `proof` module, which writes an `i64`
//! instance as an OPB model in the local-polytope encoding and runs the exact
//! solver with a VeriPB proof of its bounds.
//!
//! The `runner` feature adds the `runner` module, whose adapter runs the
//! brute-force solver through `campion-runner`.

mod bitset;
pub mod brute_force;
mod builder;
mod certificate;
mod check;
pub mod exact;
#[cfg(feature = "formats")]
pub mod formats;
pub mod fusion;
#[cfg(feature = "generators")]
pub mod generators;
pub mod heuristic;
mod intern;
pub mod lex;
pub mod lns;
pub mod local_search;
mod metadata;
mod model;
#[cfg(feature = "proof")]
pub mod proof;
mod propagation;
mod reduction;
#[cfg(feature = "runner")]
pub mod runner;
mod search;
#[cfg(test)]
mod testing;
pub mod tree_decomposition;
mod working;

/// Counts allocations so that the unit tests can show that heap costs reuse
/// their storage in the working graph and the incumbent.
#[cfg(test)]
#[global_allocator]
static ALLOCATOR: campion_testkit::CountingAllocator = campion_testkit::CountingAllocator;

pub use builder::{BuildError, InstanceBuilder};
pub use check::Violation;
pub use model::{Assignment, Edge, EdgeId, Instance, Matrix, MatrixId, Node, NodeId, VectorId};
