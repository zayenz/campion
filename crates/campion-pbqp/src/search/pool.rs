//! The work pool of parallel hybrid best-first search.
//!
//! A [`Pool`] holds the open list of the search: the regions not yet
//! explored, each as a path in a [`PathStore`] and a lower bound, and the
//! regions leased to workers. One thread owns it. A worker gets a [`Lease`],
//! the path and bound of the region of least bound, explores below it, and
//! returns a [`Probe`]: the branches it left open, the bound of anything it
//! abandoned and the cutoff it ended under. Like the [frontier](super::frontier),
//! the pool knows nothing of what a decision is, so it holds no PBQP types.
//!
//! **Termination.** A lease is outstanding from [`take`](Pool::take) until
//! [`merge`](Pool::merge) or [`requeue`](Pool::requeue) returns it, and
//! `merge` queues the probe's open branches in the same call that ends the
//! lease. So when nothing is queued and no lease is outstanding, every region
//! is closed: no region can be in flight between a worker and the pool, the
//! defect of Gecode's parallel engine.
//!
//! **Bounds.** A region of bound b explored under cutoff u holds nothing
//! cheaper than min(b, u), since search pruned below it with u. The pool
//! keeps the least cutoff it has seen,
//! from probes and from closing the queue, which caps every region at once.
//! Each cutoff is the cost of a real incumbent, so the cap never falls below
//! the optimum. [`bound`](Pool::bound) is the least of that cutoff, the bound
//! of each queued and leased region and the abandoned bound. The root counts
//! at 0, normalised costs being non-negative, until its probe returns.

use campion_core::Cost;

use super::frontier::{Base, OpenList, OpenNode, Opened, PathStore, StoredPrefixes};

/// The id of a lease, unique within its pool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LeaseId(u64);

/// A region leased to a worker: the decisions that lead to it, none for the
/// root, and its lower bound.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Lease<D, C> {
    pub(crate) id: LeaseId,
    pub(crate) path: Vec<D>,
    pub(crate) bound: C,
}

/// What a worker found below a lease.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Probe<D, C> {
    pub(crate) lease: LeaseId,
    /// The decisions from the leased node down to the deepest search node
    /// with an open branch, or none if no branch is open.
    pub(crate) below: Vec<D>,
    /// The branches left open, each at its depth from the root and with
    /// the bound of its region.
    pub(crate) open: Vec<Opened<D, C>>,
    /// The least bound of the regions that the worker abandoned, or ∞.
    pub(crate) abandoned: C,
    /// The incumbent's bound when the probe ended, at most every bound that
    /// the worker pruned with.
    pub(crate) cutoff: C,
}

/// What [`Pool::take`] gives a worker that asks for work.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Take<D, C> {
    Lease(Lease<D, C>),
    /// Nothing is queued, but leased regions may still return open branches.
    Wait,
    /// Every region is closed.
    Done,
}

/// The open list and the leases of a parallel frontier search.
#[derive(Debug)]
pub(crate) struct Pool<D, C> {
    paths: PathStore<D>,
    open: OpenList<C>,
    root: RootRegion,
    leases: Vec<Leased<C>>,
    /// The least bound of an abandoned region, or ∞.
    abandoned: C,
    /// The least cutoff of a probe or of closing the queue, or ∞.
    least_cutoff: C,
    next_id: u64,
    prefixes: StoredPrefixes,
}

/// Where the root region is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RootRegion {
    Queued,
    Leased,
    Explored,
}

/// An outstanding lease: where its region is stored and its bound.
#[derive(Debug, Clone, Copy)]
struct Leased<C> {
    id: LeaseId,
    base: Base,
    bound: C,
}

impl<D: Copy, C: Cost> Pool<D, C> {
    /// A pool that holds the root alone.
    pub(crate) fn new() -> Self {
        Self {
            paths: PathStore::new(),
            open: OpenList::new(),
            root: RootRegion::Queued,
            leases: Vec::new(),
            abandoned: C::INFINITY,
            least_cutoff: C::INFINITY,
            next_id: 0,
            prefixes: StoredPrefixes::new(),
        }
    }

    /// Leases the root while it is queued, and otherwise closes the queue if
    /// `top`, the pruning top of the incumbent's bound `upper_bound`, prunes
    /// it, then leases the queued region of least bound, ties to the greatest
    /// depth and then to the one queued last. Returns [`Take::Wait`] or
    /// [`Take::Done`] if nothing is queued.
    pub(crate) fn take(&mut self, upper_bound: C, top: C) -> Take<D, C> {
        if self.root == RootRegion::Queued {
            self.root = RootRegion::Leased;
            return Take::Lease(self.lease(Base::ROOT, C::ZERO, Vec::new()));
        }
        self.close_pruned(upper_bound, top);
        match self.open.pop() {
            Some(node) => {
                let mut path = Vec::with_capacity(node.depth);
                self.paths.write_path(node.path, &mut path);
                let base = Base {
                    path: Some(node.path),
                    depth: node.depth,
                };
                Take::Lease(self.lease(base, node.bound, path))
            }
            None if self.leases.is_empty() => Take::Done,
            None => Take::Wait,
        }
    }

    /// Drops every queued region if `top`, the pruning top of the
    /// incumbent's bound `upper_bound`, prunes the least of them, and so
    /// each, and records `upper_bound` as a cutoff. The root is never
    /// dropped.
    pub(crate) fn close_pruned(&mut self, upper_bound: C, top: C) {
        if self.open.least_bound().is_some_and(|least| least >= top) {
            while self.open.pop().is_some() {}
            self.least_cutoff = lower(self.least_cutoff.clone(), upper_bound);
        }
    }

    /// Ends the lease of `probe` and queues the branches it left open, which
    /// lie below the leased region, and records its abandoned bound and
    /// cutoff.
    ///
    /// # Panics
    ///
    /// Panics if the lease is not outstanding.
    pub(crate) fn merge(&mut self, probe: Probe<D, C>) {
        let leased = self.end_lease(probe.lease);
        if leased.base == Base::ROOT {
            self.root = RootRegion::Explored;
        }
        if !probe.open.is_empty() {
            self.prefixes.store(&mut self.paths, leased.base, &probe.below);
            for opened in probe.open {
                self.prefixes.push_open(&mut self.paths, &mut self.open, opened);
            }
        }
        self.abandoned = lower(self.abandoned.clone(), probe.abandoned);
        self.least_cutoff = lower(self.least_cutoff.clone(), probe.cutoff);
    }

    /// Ends the lease `id` of a worker that explored nothing, and queues its
    /// region again.
    ///
    /// # Panics
    ///
    /// Panics if the lease is not outstanding.
    pub(crate) fn requeue(&mut self, id: LeaseId) {
        let leased = self.end_lease(id);
        match leased.base.path {
            None => self.root = RootRegion::Queued,
            Some(path) => self.open.push(OpenNode {
                path,
                bound: leased.bound,
                depth: leased.base.depth,
            }),
        }
    }

    /// Returns a lower bound of every region not yet closed: the least of
    /// the least cutoff, the bounds of the queued and leased regions and the
    /// abandoned bound, normalised. With the incumbent's cost, it bounds the
    /// optimum.
    pub(crate) fn bound(&self) -> C {
        let root = if self.root == RootRegion::Queued {
            C::ZERO
        } else {
            C::INFINITY
        };
        let queued = self.open.least_bound().unwrap_or(C::INFINITY);
        self.leases.iter().map(|leased| leased.bound.clone()).fold(
            lower(
                lower(root, queued),
                lower(self.abandoned.clone(), self.least_cutoff.clone()),
            ),
            lower,
        )
    }

    /// Returns whether nothing is queued and no lease is outstanding, so
    /// that every region is closed.
    pub(crate) fn is_exhausted(&self) -> bool {
        self.root != RootRegion::Queued && self.open.least_bound().is_none() && self.leases.is_empty()
    }

    /// Returns whether a lease is outstanding.
    pub(crate) fn has_leases(&self) -> bool {
        !self.leases.is_empty()
    }

    /// Returns whether the root's probe has returned.
    pub(crate) fn is_root_explored(&self) -> bool {
        self.root == RootRegion::Explored
    }

    /// Returns whether a region was abandoned, so that the regions closed do
    /// not cover the tree.
    pub(crate) fn has_abandoned(&self) -> bool {
        !self.abandoned.is_infinite()
    }

    fn lease(&mut self, base: Base, bound: C, path: Vec<D>) -> Lease<D, C> {
        let id = LeaseId(self.next_id);
        self.next_id += 1;
        self.leases.push(Leased {
            id,
            base,
            bound: bound.clone(),
        });
        Lease { id, path, bound }
    }

    fn end_lease(&mut self, id: LeaseId) -> Leased<C> {
        let index = self
            .leases
            .iter()
            .position(|leased| leased.id == id)
            .expect("a returned lease is outstanding");
        self.leases.swap_remove(index)
    }
}

fn lower<C: Cost>(first: C, second: C) -> C {
    if second < first { second } else { first }
}

#[cfg(test)]
mod tests;
