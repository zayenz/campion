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

mod builder;
mod intern;
mod model;

pub use builder::{BuildError, InstanceBuilder};
pub use model::{Edge, EdgeId, Instance, Matrix, MatrixId, Node, NodeId, VectorId};
