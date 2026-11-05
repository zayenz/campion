//! The pairwise part of toulbar2's
//! [`.cfn` format](https://toulbar2.github.io/toulbar2/formats/cfnformat.html):
//!
//! ```
//! use campion_core::SolutionChecker;
//! use campion_pbqp::Instance;
//! use campion_pbqp::formats::cfn;
//!
//! let file = br#"{
//!   "problem": {"name": "example", "mustbe": "<20.00"},
//!   "variables": {"a": ["red", "blue"], "b": 2},
//!   "functions": {
//!     "unary": {"scope": ["a"], "costs": [1.5, -0.25]},
//!     "pair": {"scope": ["a", "b"], "defaultcost": 0, "costs": ["blue", 1, "inf"]}
//!   }
//! }"#;
//! let instance: Instance<i64> = cfn::read(file)?;
//! assert_eq!(instance.digits(), 6);
//! assert_eq!(instance.recompute_cost(&vec![0, 1]), Ok(1_500_000));
//! assert_eq!(instance.recompute_cost(&vec![1, 0]), Ok(-250_000));
//! assert!(instance.recompute_cost(&vec![1, 1]).is_err());
//!
//! let mut written = Vec::new();
//! cfn::write(&instance, &mut written)?;
//! let read_back: Instance<i64> = cfn::read(&written)?;
//! assert_eq!(read_back.recompute_cost(&vec![1, 0]), Ok(-250_000));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Variable `i` becomes node `i`. A named variable keeps its name as the node's
//! label, and named values become option labels.
//!
//! # Syntax
//!
//! The format is lenient JSON: quotes, colons and commas are optional, and `{}`
//! and `[]` are interchangeable. `serde_json` reads none of that. Iris can, so it
//! splits the file into tokens exactly as toulbar2 does, with the spec in
//! `formats/cfn.iris`. The structure is parsed here by hand, which ADR 0005 would
//! otherwise leave to the spec, because Iris cannot express it: a name and a
//! number differ only in their first byte, which a spec cannot test, and the
//! parameters of a global function nest to any depth.
//!
//! Numbers have digits on both sides of any decimal point, as in JSON. Comments
//! take a whole line and start with `#` or `//`. toulbar2 also ends a line at a
//! later `//`, which the format's documentation does not mention and which is
//! an error here. Tags may be left out, as in `{{example <20.00} [2 2] {}}`. The
//! closing bracket of the whole file may be missing, because toulbar2 stops
//! reading before it and some of its own files leave it out.
//!
//! # Reading
//!
//! - **Scale.** Costs are decimal, so an `i64` target multiplies them by 10 to
//!   the power of `digits` and records that on the instance. [`read`] uses
//!   [`DEFAULT_DIGITS`](super::DEFAULT_DIGITS) and [`read_with_digits`] lets the
//!   caller choose. An `f64` target keeps the values, and has zero digits. The
//!   precision that the file declares in `mustbe` plays no part: an exact cost
//!   with a fraction too long for `digits` is
//!   [`CostPrecision`](super::ReadErrorKind::CostPrecision), and nothing is
//!   rounded. [`CostOutOfRange`](super::ReadErrorKind::CostOutOfRange) reports a
//!   cost too large for the scale, including one that would equal the `i64`
//!   sentinel. A large integer cost may need a smaller `digits`.
//! - **Upper bound.** `mustbe` limits the total cost of an assignment, and the
//!   model has no way to hold that, so a file whose total could reach the bound
//!   is refused with
//!   [`TotalReachesBound`](super::ReadErrorKind::TotalReachesBound). The total is
//!   worked out as for [`wcsp`](super::wcsp): the file's constants, the highest
//!   finite cost of each node after its unary functions add up, and that of each
//!   edge, counting each use of a shared table. It uses exact values at the
//!   file's finest decimal place, so `i64` and `f64` targets refuse the same
//!   files, and it can refuse a file where nothing reaches the bound. To read
//!   such a file, raise the bound in the file, which knowingly drops that limit.
//! - **Costs at or above the bound.** Such a cost is infinite when every
//!   assignment that uses it reaches the bound. That always holds without
//!   negative costs. Negative costs elsewhere can bring the total back under the
//!   bound, as toulbar2 allows, and then the cost stays finite and counts towards
//!   the total above.
//! - **Exact range.** The file's costs and bound, written as integers at its
//!   finest decimal place, must fit `i128`. Otherwise the file is refused with
//!   [`CostOutOfRange`](super::ReadErrorKind::CostOutOfRange), whatever the target.
//!   The sums behind the bound must fit too, in the order of the file, or the
//!   file is refused with [`BuildError::CostRange`](crate::BuildError::CostRange).
//! - **Maximisation.** A bound with `>` is
//!   [`Maximisation`](super::ReadErrorKind::Maximisation). The model minimises, so
//!   it could only hold such a file with its costs negated, and each assignment
//!   would then report the wrong cost.
//! - **Constants.** A function with an empty scope is a constant. The model has
//!   no constant cost, so as in [`wcsp`](super::wcsp) the constants add up and
//!   join every option of node 0, or form a node with one option in a file
//!   without variables.
//! - **Several functions on one scope.** Unary functions on a variable add up
//!   into its node, and binary functions on a pair become parallel edges.
//!   [`BuildError::CostRange`](crate::BuildError::CostRange) reports unary costs
//!   whose sum, at any step, leaves the finite costs of the target.
//! - **Tuples.** Values are names or indices. A tuple listed twice takes its last
//!   cost.
//! - **Shared tables.** A string in place of `costs` names another function with
//!   a table, which may come before or after this one. Its domain sizes must
//!   match, and a function that shares a table has no `defaultcost`. Function
//!   names may repeat, but [`DuplicateMatrix`](super::ReadErrorKind::DuplicateMatrix)
//!   refuses a repeated name that a shared table uses.
//!
//! These are refused:
//!
//! - functions of arity three or more, with
//!   [`NonPairwise`](super::ReadErrorKind::NonPairwise);
//! - global and arithmetic functions, with
//!   [`NonPairwise`](super::ReadErrorKind::NonPairwise) above arity two and
//!   [`IntensionalFunction`](super::ReadErrorKind::IntensionalFunction) otherwise;
//! - variables with interval domains, which a negative domain size declares.
//!
//! # Writing
//!
//! [`write()`] writes valid JSON, with one function for each node and edge from
//! the original tables. An `i64` instance writes its costs at its own scale, so
//! an instance with other than the default digits reads back through
//! [`read_with_digits`], and it writes `inf` for an infinite cost. Any instance
//! can be written, apart from these, which write nothing:
//!
//! - [`WriteError::Label`] reports a label that the format cannot hold. A name
//!   cannot be empty, start with one of `0123456789-.+`, or contain a space or
//!   one of `/#[]{}:,"`.
//! - [`WriteError::DuplicateLabel`] reports two nodes with one label, or two
//!   options of a node with one label, which a file cannot tell apart.
//! - [`WriteError::CostRange`] reports costs that do not fit `i128` at their
//!   finest decimal place, which can only happen with `f64`.
//!
//! The upper bound of a written file adds up the highest finite cost of each
//! table, leaving out tables whose highest cost is negative, and adds one unit of
//! the finest decimal place. It is above every finite assignment and also above
//! every single finite cost, so no cost is mistaken for a forbidden one, however
//! negative the rest of the instance is. Its decimal places give toulbar2 the
//! precision of the costs. An instance with labels on only some nodes needs a
//! name for every variable, so the others are written with toulbar2's own default
//! name `x` and their index, and read back with that label.

mod parse;
mod read;
mod write;

pub use read::{read, read_with_digits};
pub use write::{WriteError, write};
