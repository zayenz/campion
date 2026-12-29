//! The native `.pbqp` text format, specified in `formats/pbqp.md` of this crate.
//!
//! [`read`] turns the bytes of a file into an [`Instance`](crate::Instance) and
//! [`write()`] turns an instance back into a file:
//!
//! ```
//! use campion_pbqp::Instance;
//! use campion_pbqp::formats::pbqp;
//!
//! let file = b"pbqp 1
//! cost decimal 6
//! nodes 2
//! matrices 0
//! edges 1
//! node 0 \"first\" 1.500000 inf
//! node 1 0.250000
//! edge 0 1 inline 0.000000 1.000000
//! ";
//! let instance: Instance<i64> = pbqp::read(file)?;
//! assert_eq!(instance.digits(), 6);
//! assert_eq!(instance.node_count(), 2);
//!
//! let mut written = Vec::new();
//! pbqp::write(&instance, &mut written)?;
//! assert_eq!(written, file);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Cost types
//!
//! The file's cost line and the target cost type decide how costs convert.
//!
//! - An `f64` target keeps the values of the file, and its instance has zero
//!   digits. [`read_with_digits`] ignores its argument for this target.
//! - An `i64` target stores each cost times 10 to the power of
//!   [`Instance::digits`](crate::Instance::digits). With [`read`], that power
//!   is zero for `cost int` and [`DEFAULT_DIGITS`](super::DEFAULT_DIGITS) for
//!   `cost decimal` and `cost float`, whatever digit count the file gives.
//!   [`read_with_digits`] chooses it instead, and a file with more digits than
//!   the default needs that to read exactly.
//! - Integer and decimal costs convert exactly. A cost with more significant
//!   fraction digits than the target keeps fails with
//!   [`ReadErrorKind::CostPrecision`](super::ReadErrorKind::CostPrecision) and is never rounded. Float costs round
//!   to the nearest integer.
//! - A [`Lex<K>`](campion_core::Lex) target reads only a `cost lex W` file
//!   with W ≤ K, padding each cost with zeros, and its instance has zero
//!   digits. [`cost_width`] reads W without reading the file. A scalar
//!   target refuses a `cost lex` file, and a `Lex` target a scalar one.
//!   [`write()`] writes the smallest width that holds every finite cost, so
//!   the file does not depend on K.
//! - A [`HeapLex`](campion_core::HeapLex) target reads a `cost lex W` file of
//!   any W with W components per cost, and refuses a scalar file. [`write()`]
//!   writes the width of the instance's costs.

mod read;
mod write;

pub use read::{cost_width, read, read_with_digits};
pub use write::write;

/// The largest W of a `cost lex W` line, as `formats/pbqp.iris` states it.
const MAX_LEX_WIDTH: u32 = 64;

/// Returns whether a label must write `character` as an escape.
fn needs_escape(character: char) -> bool {
    character <= ' ' || matches!(character, '\x7f' | '"' | '\\')
}
