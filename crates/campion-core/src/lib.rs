//! Shared foundations for Campion: Combinatorial Algorithms, Models, Proofs,
//! Inference, Optimisation and Networks.
//!
//! The crate currently holds only a placeholder API that the Python and C++
//! bindings use as a smoke test.

/// Returns the Campion version.
///
/// ```
/// assert_eq!(campion_core::version(), env!("CARGO_PKG_VERSION"));
/// ```
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
