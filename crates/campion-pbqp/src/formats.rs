//! Reading and writing instance files.
//!
//! Each submodule is one file format. Readers take the bytes of a file, because
//! `campion-runner` opens and decompresses files before they get here.

pub mod pbqp;

/// The decimal scale that a reader targeting `i64` gives to decimal and float
/// costs, unless the caller chooses another.
pub const DEFAULT_DIGITS: u32 = 6;
