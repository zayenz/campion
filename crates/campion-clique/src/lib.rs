//! Maximum clique, maximum independent set and minimum vertex cover on the graphs of
//! `campion-graph`.
//!
//! The three are one problem class: a clique of a graph is an independent set of its
//! complement, and the nodes outside an independent set are a vertex cover. [`model`]
//! holds the [`Instance`], which pairs a [`Graph`](campion_graph::Graph) with a
//! [`Problem`], and the checker that confirms a set of nodes from the graph alone.
//!
//! ```
//! use campion_clique::brute_force::solve;
//! use campion_clique::{Instance, Problem};
//! use campion_core::{Limits, SolutionChecker};
//! use campion_graph::Graph;
//!
//! // A path 0, 1, 2, 3.
//! let graph = Graph::from_edges(4, &[0, 1, 2], &[1, 2, 3])?;
//! let instance = Instance::new(&graph, Problem::MinVertexCover);
//!
//! let cover = solve(&instance, Limits::default())?.outcome;
//! let cover = cover.solution().unwrap();
//! assert_eq!(cover.cost(), 2);
//! assert_eq!(instance.check(cover), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! - [`model`] holds the problems, the instance and the checker.
//! - [`max_clique`] holds the exact maximum clique solver, a branch and bound with greedy
//!   colouring bounds over bitsets.
//! - [`kernel`] holds the reductions for maximum independent set, the degree, folding,
//!   domination and twin rules and the Nemhauser-Trotter kernel, and the lift of a
//!   solution of the reduced graph back to the input.
//! - [`independent_set`] holds the exact maximum independent set solver, which reduces the
//!   graph and solves what remains as maximum clique on the complement.
//! - [`vertex_cover`] holds the exact minimum vertex cover solver, which returns the nodes
//!   outside a maximum independent set.
//! - [`branch_and_reduce`] holds an experimental exact minimum vertex cover solver, which
//!   branches on the sparse kernel and reduces it again at every search node.
//! - [`clique_cover`] holds the upper bounds on independent sets, and lower bounds on
//!   vertex covers, that stopped independent set and vertex cover solves report, with the
//!   cliques that prove them and their check.
//! - [`brute_force`] holds the oracle that tests compare the solvers with.
//! - `generators` holds the seeded G(n, p) generator, behind the `generators` feature.
//! - `proof` runs the maximum clique solver and writes a VeriPB proof of its result,
//!   behind the `proof` feature.
//!
//! Unlike the polynomial graph algorithms, the solvers honour
//! [`Limits`](campion_core::Limits). The `runner` feature adds the `campion-runner`
//! adapters, which read graph files, DIMACS `p edge` or `p col` and PACE `.gr` among them,
//! through `campion_graph::formats::read_graph`.

pub mod branch_and_reduce;
pub mod brute_force;
pub mod clique_cover;
#[cfg(feature = "generators")]
pub mod generators;
pub mod independent_set;
pub mod kernel;
pub mod max_clique;
pub mod model;
#[cfg(feature = "proof")]
pub mod proof;
#[cfg(feature = "runner")]
pub mod runner;
pub mod vertex_cover;

pub use model::{Instance, Problem, Violation};
