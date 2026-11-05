//! The pairwise part of toulbar2's
//! [`.wcsp` format](https://toulbar2.github.io/toulbar2/formats/wcspformat.html):
//!
//! ```
//! use campion_core::SolutionChecker;
//! use campion_pbqp::Instance;
//! use campion_pbqp::formats::wcsp;
//!
//! // Two variables, a constant of 1, one unary function and one binary
//! // function. The cost 10 reaches the upper bound, so it forbids its tuple.
//! let file = b"example 2 2 3 10
//! 2 2
//! 0 1 0
//! 1 0 0 1
//! 1 3
//! 2 0 1 0 1
//! 1 1 10
//! ";
//! let instance: Instance<i64> = wcsp::read(file)?;
//! assert_eq!(instance.recompute_cost(&vec![0, 1]), Ok(1));
//! assert_eq!(instance.recompute_cost(&vec![1, 0]), Ok(4));
//! assert!(instance.recompute_cost(&vec![1, 1]).is_err());
//!
//! let mut written = Vec::new();
//! wcsp::write(&instance, &mut written)?;
//! let read_back: Instance<i64> = wcsp::read(&written)?;
//! assert_eq!(read_back.recompute_cost(&vec![1, 0]), Ok(4));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! A file is a stream of tokens, and line breaks mean nothing. Variable `i`
//! becomes node `i`.
//!
//! # Reading
//!
//! Costs are non-negative integers, so an `i64` target keeps them unscaled with
//! zero digits, and an `f64` target keeps their values. A negative or decimal
//! cost is [`InvalidCost`](super::ReadErrorKind::InvalidCost). toulbar2 has no
//! defined meaning for either in this format.
//!
//! - **Upper bound.** Any cost at or above the header's upper bound is
//!   infinite. The header's bound also limits the total cost of an assignment,
//!   which the model has no way to hold, so a file whose total could reach the
//!   bound is refused with
//!   [`TotalReachesBound`](super::ReadErrorKind::TotalReachesBound). That total
//!   adds the file's constants to the highest finite cost of each node and of
//!   each edge, counting each use of a shared table. It takes each node after
//!   its unary functions add up, and it uses the file's integers, so `i64` and
//!   `f64` targets refuse the same files. The check is conservative: the highest
//!   costs may not meet in one feasible assignment, so it can refuse a file
//!   where nothing reaches the bound. To read such a file, raise the bound in the
//!   file, which knowingly drops that limit and makes each cost below the new
//!   bound finite.
//! - **Constants.** The model has no constant cost, so the constants of a file
//!   add up and join every option of node 0. Each assignment then keeps its
//!   cost. A file with a nonzero constant and no variables has a single
//!   assignment, so it becomes one node with one option. That node is the only
//!   difference between the file's variables and the instance's nodes.
//! - **Several functions on one scope.** Unary functions on a variable add up
//!   into its node, and binary functions on a pair become parallel edges.
//!   [`BuildError::CostRange`](crate::BuildError::CostRange) reports unary costs
//!   whose sum would reach infinity.
//! - **Tuples.** A tuple listed twice takes its last cost, as in toulbar2.
//! - **Shared tables.** A negative arity defines a shared table, and a negative
//!   tuple count `-k` reuses the `k`-th shared table, counted from one.
//!
//! These are refused:
//!
//! - functions of arity three or more, with
//!   [`NonPairwise`](super::ReadErrorKind::NonPairwise);
//! - functions in intension, such as global cost functions, with
//!   [`NonPairwise`](super::ReadErrorKind::NonPairwise) above arity two and
//!   [`IntensionalFunction`](super::ReadErrorKind::IntensionalFunction) otherwise;
//! - variables with interval domains, which a negative domain size declares.
//!
//! # Writing
//!
//! The format holds non-negative integers without a scale, so [`write()`] refuses
//! any instance whose costs it could not keep, before it writes anything. It
//! reads the original tables, because those are the costs of each assignment.
//!
//! - A negative finite cost is [`WriteError::NegativeCost`]. An assignment's
//!   cost can be negative, which no `.wcsp` file can express, and toulbar2's
//!   reader assumes that a constant is not negative, so a constant cannot shift
//!   the tables back. A `.cfn` file is the format for such costs.
//! - An instance with digits is [`WriteError::Scaled`], because a file cannot
//!   record the scale.
//! - An `f64` cost that is not an integer in the range of `i64` is
//!   [`WriteError::NotAnInteger`].
//! - [`WriteError::CostRange`] reports an upper bound that does not fit `i64`.
//!
//! The upper bound of a written file is one more than the highest sum of finite
//! costs, so every finite assignment stays below it, and infinite costs are
//! written as the bound. toulbar2 clamps a bound above its own limit, which
//! depends on how it was built, and that can turn large finite costs into
//! forbidden ones. Labels are not written, because the format has none.

mod read;
mod write;

pub use read::read;
pub use write::{WriteError, write};
