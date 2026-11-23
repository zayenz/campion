//! The limits and stop signal that every worker of one solve shares (D12).
//!
//! **Summed limits** (portfolio lessons §1). The node limit holds for the
//! search nodes of all workers together, and the time limit is one wall-clock
//! limit from the solve's start. A worker checks both before each search
//! node, so workers that are each inside a node when the sum reaches the
//! limit finish it: the total can pass the node limit by at most the number
//! of workers less one. With one worker, the solve stops at the limit
//! exactly.
//!
//! **Stop.** Any worker may stop the others: one whose search proves its
//! result, or the one that runs the caller's observer when it asks to stop.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use campion_core::{Limits, Statistics};

/// The shared limits, node count and stop signal of one solve's workers.
#[derive(Debug)]
pub(crate) struct Control {
    limits: Limits,
    start: Instant,
    /// The search nodes of every worker.
    nodes: AtomicU64,
    is_stopped: AtomicBool,
}

impl Control {
    /// Returns the control of a solve under `limits` that starts now.
    pub(crate) fn new(limits: Limits) -> Self {
        Self {
            limits,
            start: Instant::now(),
            nodes: AtomicU64::new(0),
            is_stopped: AtomicBool::new(false),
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

    /// Asks every worker to stop before its next search node.
    pub(crate) fn stop(&self) {
        self.is_stopped.store(true, Ordering::Relaxed);
    }

    /// Returns whether a worker asked the others to stop.
    pub(crate) fn is_stopped(&self) -> bool {
        self.is_stopped.load(Ordering::Relaxed)
    }

    /// Returns whether a worker must stop before its next search node: a
    /// worker asked to stop, or the time or summed nodes reached a limit.
    pub(crate) fn must_stop(&self) -> bool {
        let statistics = Statistics {
            nodes: self.nodes(),
            elapsed: self.elapsed(),
        };
        self.is_stopped() || self.limits.is_reached_by(&statistics)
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
