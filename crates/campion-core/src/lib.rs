//! Shared foundations for Campion: Combinatorial Algorithms, Models, Proofs,
//! Inference, Optimisation and Networks.
//!
//! Every problem family builds on the vocabulary in this crate: [`Cost`] for
//! additive costs with an explicit infinity, [`Lex`] and [`HeapLex`] for costs
//! of several priorities, [`HalvableCost`] for those that blossom
//! duals can halve, [`Direction`] for which way a problem's objective runs, [`Report`]
//! and [`Limits`] for what a solve returns, with its [`Bound`] and dual witness, and how
//! far it may run, [`Cancellation`] for stopping a running solve from another thread,
//! and [`SolutionChecker`] for checking a claimed solution against its model.

mod check;
mod cost;
mod solve;

pub use check::{CheckError, SolutionChecker};
pub use cost::{Cost, HalvableCost, HeapLex, Lex};
pub use solve::{
    Bound, CancelSignal, Cancellation, Direction, Limits, Outcome, Report, Solution, Statistics, Status, StopReason,
};

/// Returns the Campion version.
///
/// ```
/// assert_eq!(campion_core::version(), env!("CARGO_PKG_VERSION"));
/// ```
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
