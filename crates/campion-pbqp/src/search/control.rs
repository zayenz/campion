//! The limits and stop signal that every worker of one solve shares.
//!
//! **Summed limits**. The node limit holds for the
//! search nodes of all workers together, and the time limit is one wall-clock
//! limit from the solve's start. A worker checks both before each search
//! node, so workers that are each inside a node when the sum reaches the
//! limit finish it: the total can pass the node limit by at most the number
//! of workers less one. With one worker, the solve stops at the limit
//! exactly.
//!
//! **Stop.** Any worker may stop the others: one whose search proves its
//! result, or the one that runs the caller's observer when it asks to stop.
//!
//! **Cancellation.** The control borrows the signal of the caller's
//! [`Cancellation`](campion_core::Cancellation), if any, and
//! [`Control::must_stop`] checks it after the limits, so a cancelled solve
//! stops where a passed time limit would.
//!
//! **Reason.** The control keeps the first reason to stop that a worker
//! observed: a limit that [`Control::must_stop`] found reached, the
//! cancellation it found, or the caller's request through
//! [`Control::interrupt`]. A worker that stops the others because it
//! finished records none, so a solve that no limit or request stopped has
//! no recorded reason. When one check finds both limits reached, the node
//! limit is recorded ([`Limits::reached_by`]), and when it finds a limit
//! reached and the handle cancelled, the limit is recorded.
//!
//! **Range fault.** A worker whose working graph records a [`RangeFault`]
//! stops every worker through [`Control::stop_on_range_fault`], and the
//! control keeps the first fault, which the solve then returns as its error.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use campion_core::{CancelSignal, Limits, Statistics, StopReason};

use crate::working::RangeFault;

/// The shared limits, node count and stop signal of one solve's workers.
#[derive(Debug)]
pub(crate) struct Control<'c> {
    limits: Limits,
    cancel_signal: CancelSignal<'c>,
    start: Instant,
    /// The search nodes of every worker.
    nodes: AtomicU64,
    is_stopped: AtomicBool,
    /// The first limit or request that stopped a worker.
    reason: OnceLock<StopReason>,
    /// The first range fault that a worker met.
    range_fault: OnceLock<RangeFault>,
}

impl<'c> Control<'c> {
    /// Returns the control of a solve under `limits` and `cancel_signal` that
    /// starts now.
    pub(crate) fn new(limits: Limits, cancel_signal: CancelSignal<'c>) -> Self {
        Self {
            limits,
            cancel_signal,
            start: Instant::now(),
            nodes: AtomicU64::new(0),
            is_stopped: AtomicBool::new(false),
            reason: OnceLock::new(),
            range_fault: OnceLock::new(),
        }
    }

    /// Counts one search node of some worker.
    pub(crate) fn count_node(&self) {
        // The count only feeds the limit, which needs no ordering with other
        // memory.
        self.nodes.fetch_add(1, Ordering::Relaxed);
    }

    /// Counts `nodes` search nodes at once, which deterministic search does
    /// at a barrier.
    pub(crate) fn add_nodes(&self, nodes: u64) {
        self.nodes.fetch_add(nodes, Ordering::Relaxed);
    }

    /// Returns the search nodes that the node limit still allows, or `None`
    /// without a node limit.
    pub(crate) fn nodes_left(&self) -> Option<u64> {
        self.limits.nodes.map(|limit| limit.saturating_sub(self.nodes()))
    }

    /// Returns the search nodes that every worker has counted so far.
    pub(crate) fn nodes(&self) -> u64 {
        self.nodes.load(Ordering::Relaxed)
    }

    /// Asks every worker to stop before its next search node, without a
    /// reason: the caller finished its part of the solve, or panicked.
    pub(crate) fn stop(&self) {
        self.is_stopped.store(true, Ordering::Relaxed);
    }

    /// Asks every worker to stop on the caller's request, and records
    /// [`StopReason::External`] unless a reason came first.
    pub(crate) fn interrupt(&self) {
        let _ = self.reason.set(StopReason::External);
        self.stop();
    }

    /// Asks every worker to stop because `reason`, a limit that a part of
    /// the solve with limits of its own reached, stopped it, and records
    /// `reason` unless one came first.
    pub(crate) fn stop_for(&self, reason: StopReason) {
        let _ = self.reason.set(reason);
        self.stop();
    }

    /// Records `fault`, unless a fault came first, and asks every worker to
    /// stop, without a reason: the solve ends with an error rather than a
    /// result.
    pub(crate) fn stop_on_range_fault(&self, fault: RangeFault) {
        let _ = self.range_fault.set(fault);
        self.stop();
    }

    /// Returns the first range fault that a worker met, or `None` if none
    /// did.
    pub(crate) fn range_fault(&self) -> Option<RangeFault> {
        self.range_fault.get().copied()
    }

    /// Returns the first limit or request that stopped a worker, or `None`
    /// if none did.
    pub(crate) fn reason(&self) -> Option<StopReason> {
        self.reason.get().copied()
    }

    /// Returns whether a worker asked the others to stop.
    pub(crate) fn is_stopped(&self) -> bool {
        self.is_stopped.load(Ordering::Relaxed)
    }

    /// Returns whether a worker must stop before its next search node: a
    /// worker asked to stop, the time or summed nodes reached a limit, or
    /// the caller cancelled the solve, which it then records as the reason
    /// unless one came first.
    pub(crate) fn must_stop(&self) -> bool {
        if self.is_stopped() {
            return true;
        }
        let statistics = Statistics {
            nodes: self.nodes(),
            elapsed: self.elapsed(),
        };
        if let Some(limit) = self.limits.reached_by(&statistics) {
            let _ = self.reason.set(limit);
            return true;
        }
        if self.cancel_signal.is_cancelled() {
            self.interrupt();
            return true;
        }
        false
    }

    /// Returns the caller's cancellation signal, which a part of the solve
    /// with a control of its own passes on.
    pub(crate) fn cancel_signal(&self) -> CancelSignal<'c> {
        self.cancel_signal
    }

    /// Returns the time since the solve started.
    pub(crate) fn elapsed(&self) -> Duration {
        self.start.elapsed()
    }

    /// Returns the time that the time limit still allows, zero once it has
    /// passed, or `None` without a time limit.
    pub(crate) fn time_left(&self) -> Option<Duration> {
        self.limits.time.map(|limit| limit.saturating_sub(self.elapsed()))
    }
}
