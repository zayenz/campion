//! Bidirectional labelling, after Righini and Salani, "Symmetry helps: bounded
//! bi-directional dynamic programming for the elementary shortest path problem with
//! resource constraints", Discrete Optimization 3(3), 2006.
//!
//! [`solve`] finds a cheapest elementary path from the source to the sink within every
//! budget, or proves that none exists, as [`labelling::solve`](crate::labelling::solve)
//! does. It grows paths from both ends, each to about half the length of the longest
//! elementary path, and joins them where they meet.
//!
//! # Two searches
//!
//! The forward search is the search of [`labelling`](crate::labelling): its labels are
//! paths from the source, extended along the edges leaving their last node. The backward
//! search mirrors it: its labels are paths to the sink, extended along the edges
//! entering their first node. Dominance between backward labels at the same node is the
//! rule of [`labelling`](crate::labelling#dominance), with paths from the source to the
//! label's node as the completions. Pruning mirrors it as well. A backward
//! label is dropped when its consumption plus the [instance's](Instance) least
//! consumption from the source exceeds a budget, or when its cost plus a lower bound on
//! the cost of any path from the source to its node is not below the cost to beat. That
//! bound is the larger of the sum of all negative costs and the least cost of a walk of
//! at most n - k edges from the source to the label's node, where k is the number of
//! nodes the label visits. Both bounds hold for signed costs. No rule assumes that costs
//! are nonnegative, and the solver has no stopping rule of the kind bidirectional
//! Dijkstra uses.
//!
//! The forward search runs first and prunes against its own best complete path. The
//! backward search then prunes against the cheaper of that path and its own best, and
//! keeps a backward label that reaches the source only if it is cheaper than both.
//!
//! # Split by edge count
//!
//! Let n be the number of nodes, so that an elementary path has at most n - 1 edges.
//! The forward search extends a label only while it has fewer than F = ⌈(n - 1)/2⌉
//! edges, and the backward search only while it has fewer than B = ⌊(n - 1)/2⌋, so
//! their labels have at most F and B edges. Since F + B = n - 1, a path of L edges
//! splits after its first k = min(L, F) edges into a prefix of k ≤ F edges and a suffix
//! of L - k ≤ B edges.
//!
//! A split at half the budget of one resource could miss paths: a path can cross the
//! half on an edge that consumes nothing, or jump past it in one edge.
//!
//! Short paths need no join. When the source is the sink, the only path is the empty
//! one, and the empty path each search starts from is already complete. When L ≤ F, the
//! forward search finds the path alone; F ≥ 1 whenever n ≥ 2, so this covers every path
//! of one edge. A backward label that reaches the source is a complete path as well.
//!
//! # Join
//!
//! After both searches, the solver examines every pair of a forward label f and a
//! backward label b listed at the same node v. They form a path when both hold:
//!
//! - The nodes f visits and the nodes b visits have v as their only common node, so the
//!   joined path is elementary.
//! - For every resource, f's consumption plus b's is within the budget. A sum that
//!   overflows exceeds it.
//!
//! Resources are consumed on edges, so v adds to neither side and nothing is counted
//! twice. The joined path costs f's cost plus b's. The two labels share no edge, so this
//! is a sum of distinct edges' costs, which the [range rule](Instance#range) keeps
//! exact. Complete paths are never listed, so neither side of a join is a complete path.
//!
//! # Why dominance loses no path
//!
//! Dominance removes labels, including ones that a particular join would have used. The
//! solver is still exact. Suppose that a solve ran to the end without a limit stopping
//! it, and that a feasible elementary path P from u_0, the source, through u_1, ...,
//! u_L, the sink, costs less than the path the solver returned, or that it returned
//! none. Every cost to beat during the solve is at least the returned path's cost, so P
//! costs less than each of them. L ≥ 1, since the empty path is found when the source is
//! the sink, and so n ≥ 2 and F ≥ 1. Split P after k = min(L, F) ≥ 1 edges, and let p_j
//! be its prefix of j edges.
//!
//! First, for each j ≤ k the forward search stores a label that dominates p_j. For
//! j = 0 this is the empty path, which the resource check keeps since P fits the
//! budgets, and which is queued since F ≥ 1. Suppose that a stored label dominates p_j, for some
//! j < k. A label leaves its node's list only when a newer label there dominates it,
//! which then dominates p_j too, so following these removals ends at a label X that
//! stays listed and dominates p_j. X visits a subset of p_j's nodes, so it has at most
//! j < F edges and was queued. When taken from the queue it was not dominated, and the
//! rest of P completes X, so X's cost plus its completion bound is at most P's cost,
//! below the cost to beat. So X was extended, along P's edge from u_j to u_{j+1}, which
//! leads to a node X has not visited. The new label dominates p_{j+1} and passes both
//! pruning rules for the same reasons. If u_{j+1} is the sink, it is a complete path
//! that costs no more than P, so it becomes the best path and the returned path costs
//! no more than P, against the assumption. Otherwise it is stored, or a listed label
//! dominates it and so dominates p_{j+1}.
//!
//! If L ≤ F, the last step reaches the sink, a contradiction. Otherwise k = F, u_k is
//! neither end, and when the search ends a label X listed at u_k dominates p_k. The
//! same argument for the backward search and P's suffixes, with B ≥ L - k ≥ 1 in place
//! of F, gives a backward label Y listed at u_k that dominates P's suffix of L - k
//! edges. X and Y both visit u_k, and they visit subsets of the prefix's and the
//! suffix's nodes, so u_k is their only common node. Their consumptions sum to at most
//! P's, within every budget, and their costs to at most P's. So the join of X and Y is
//! a path that costs no more than P, and the solver keeps it or a cheaper one, against
//! the assumption.
//!
//! The argument needs two properties of dominance. A label that dominates another visits
//! a subset of its nodes, so it has no more edges, and the cap on edges never stops it
//! where the dominated label would have gone on. And X may have fewer than k edges, so
//! the solver joins every pair of listed labels at every node, not only labels of
//! exactly F edges.
//!
//! # Limits and outcome
//!
//! Each label extended, forward or backward, is a search node. Before it extends a
//! label, the solve stops if it has reached a [`Limits`] limit. Before it joins each
//! forward label, the solve stops if it has reached the time limit. A solve stopped
//! before or during the join returns the cheapest complete path found by then, if any.
//! Outcomes follow [`labelling`](crate::labelling#limits-and-outcome): optimal or
//! infeasible after a complete solve, and feasible or unknown with no bound after a
//! stopped one.
//!
//! # Bucket screening
//!
//! A workspace made by [`BidirectionalWorkspace::with_bucket_screening`] screens the
//! comparisons between labels with resource buckets. The idea of grouping labels by
//! intervals of resource consumption comes from Sadykov, Uchoa and Pessoa, "A bucket
//! graph-based labeling algorithm with application to vehicle routing", Transportation
//! Science 55(1), 2021. This crate takes only that idea. The layout and the rules below
//! are its own, stated and argued here. The searches keep their order, oldest label
//! first, and screening only skips comparisons.
//!
//! Each search splits the labels listed at a node into buckets by their consumption of
//! resource 0, so a caller should put the most binding resource first. With a budget B
//! on resource 0, each node has M = min(B + 1, 16) buckets of width w = ⌊B / M⌋ + 1, and
//! bucket i holds the labels whose consumption u of resource 0 has ⌊u / w⌋ = i. Every
//! listed label consumes at most B, and M·w > B, so it falls in one of the M buckets.
//! Each bucket records the lower end i·w of its interval and the least cost of its
//! labels. Without screening, or without resources, each node has one bucket.
//!
//! Four rules skip comparisons. Let h be the bucket of a label L.
//!
//! - **R1.** A listed label K can dominate a new label L only if K consumes no more of
//!   resource 0 and costs no more. Division rounding down is monotone, so K is in a
//!   bucket up to h, and that bucket's least cost is at most L's. The test of whether a
//!   listed label dominates L skips the buckets after h, and the buckets whose least
//!   cost exceeds L's.
//! - **R2.** L can dominate a listed label K only if K consumes at least as much of
//!   resource 0, so K is in a bucket from h onwards. The removal of the labels L
//!   dominates skips the buckets before h. They lose no label, so their least costs stay
//!   exact.
//! - **R3.** A forward label f and a backward label b join within the budgets only if
//!   f's consumption of resource 0 plus b's is at most B. Every label in a backward
//!   bucket consumes at least its lower end, and the lower ends ascend, so the join of f
//!   stops at the first backward bucket whose lower end plus f's consumption exceeds B or
//!   overflows.
//! - **R4.** The join of f skips a backward bucket when f's cost plus the bucket's least
//!   cost exceeds the cost of the cheapest path held so far, either from before this
//!   node or from this node's earlier pairs. Every pair it skips then costs more than a
//!   path already held.
//!
//! Each rule compares only the stored consumption and cost of the labels involved with
//! the fixed interval of a bucket. None depends on how a label reached its consumption,
//! on the order in which labels are processed, or on a resource that grows along every
//! edge. So the rules hold for the whole model:
//!
//! - An edge that consumes nothing leaves a label in its parent's bucket, which the
//!   rules treat like any other.
//! - An edge that consumes much in one step can move a label to any bucket, or skip
//!   buckets, and the rules still compare actual consumptions.
//! - A consumption that overflows is never stored, since it exceeds every budget, and
//!   R3 treats an overflowing sum as over the budget.
//! - Two equal labels share a bucket whose least cost is at most their cost, so R1 tests
//!   that bucket and the older label still wins.
//!
//! Every comparison that R1 or R2 skips is a dominance test that would have failed. So
//! the searches store the same labels in the same order, mark the same labels
//! dominated, extend the same labels and stop at the same node limit as without
//! screening, and the [argument](self#why-dominance-loses-no-path) that dominance loses
//! no path holds unchanged. Every pair that R3 or R4 skips is over a budget or costs
//! more than a path already held, so it could not change the path the join takes.
//!
//! The join keeps, at each node, the pair with the least cost, then the least forward
//! label, then the least backward label, by their order of storage. It takes that pair
//! when it is cheaper than the path held from earlier nodes. Without screening the join
//! visits each node's pairs in that order, so this is the first cheapest pair. With
//! screening it visits them in another order and skips only pairs that could not be
//! taken, so a solve that no time limit stops returns the same path either way.
//!
//! Extending a label compares it only with the instance's bounds, never with other
//! labels, so screening has nothing to skip there.
//!
//! # Counts
//!
//! [`BidirectionalWorkspace::counts`] adds the [`LabelCounts`] of the two searches and
//! counts every pair the join examined. With screening it also counts every bucket test
//! of R1, R3 and R4. Screening never adds a pair to the join, so the join count can only
//! fall. The dominance count can rise as well as fall: the test of whether a listed label
//! dominates a new one stops at the first that does, and the buckets visit the listed
//! labels in another order.

use campion_core::{Limits, Report, Solution};
use campion_graph::{EdgeId, NodeId};

use crate::search::{self, Bucket, Effort, LabelSearch, Screening, SearchEnd, Side};
use crate::{Instance, LabelCounts, PathReport};

/// Finds a cheapest elementary path within every budget by bidirectional labelling, as
/// the [module documentation](self) describes.
///
/// ```
/// use campion_core::{Limits, SolutionChecker};
/// use campion_graph::{Digraph, NodeId};
/// use campion_resource_constrained_path::{Instance, bidirectional};
///
/// // Node 0 reaches node 3 by one edge, or by three edges through nodes 1 and 2.
/// let graph = Digraph::from_edges(4, &[0, 0, 1, 2], &[3, 1, 2, 3])?;
/// let consumption = vec![1, 1, 1, 1];
/// let instance = Instance::new(graph, NodeId::new(0), NodeId::new(3), consumption, vec![3], vec![9, 1, 1, 1])?;
///
/// let mut workspace = bidirectional::BidirectionalWorkspace::default();
/// let report = workspace.solve(&instance, Limits::default());
/// let solution = report.outcome.solution().unwrap();
/// assert_eq!(solution.cost(), 3);
/// assert_eq!(instance.check(solution), Ok(()));
/// // The long path is too long for either search alone, so a join formed it.
/// assert!(workspace.counts().join_checks > 0);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn solve(instance: &Instance, limits: Limits) -> PathReport {
    BidirectionalWorkspace::default().solve(instance, limits)
}

/// The storage of [`solve`], kept between solves.
///
/// A pricing loop can reuse one workspace, so that its buffers grow to the largest
/// search and stay. Each solve clears it first, so earlier solves never change a result.
/// The default workspace does not screen; [`with_bucket_screening`](Self::with_bucket_screening)
/// makes one that does.
#[derive(Debug, Clone, Default)]
pub struct BidirectionalWorkspace {
    forward: LabelSearch,
    backward: LabelSearch,
    screening: Screening,
    join_checks: u64,
    bucket_checks: u64,
}

impl BidirectionalWorkspace {
    /// Returns an empty workspace whose solves use
    /// [bucket screening](self#bucket-screening). Unless a time limit stops
    /// them, they return the same outcome, search nodes and labels as a default
    /// workspace's, and join no more pairs.
    ///
    /// ```
    /// use campion_core::{Limits, SolutionChecker};
    /// use campion_graph::{Digraph, NodeId};
    /// use campion_resource_constrained_path::{Instance, bidirectional};
    ///
    /// // Node 0 reaches node 3 through node 1 or node 2, and both reach node 3 directly
    /// // or through each other. One resource, with a budget of 6.
    /// let graph = Digraph::from_edges(4, &[0, 0, 1, 2, 1, 2], &[1, 2, 3, 3, 2, 1])?;
    /// let consumption = vec![1, 3, 3, 1, 1, 1];
    /// let instance = Instance::new(graph, NodeId::new(0), NodeId::new(3), consumption, vec![6], vec![2, 1, 2, 2, 1, -1])?;
    ///
    /// let mut workspace = bidirectional::BidirectionalWorkspace::with_bucket_screening();
    /// let report = workspace.solve(&instance, Limits::default());
    /// let solution = report.outcome.solution().unwrap();
    /// assert_eq!(instance.check(solution), Ok(()));
    /// assert_eq!(report.outcome, bidirectional::solve(&instance, Limits::default()).outcome);
    /// assert!(workspace.counts().bucket_checks > 0);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn with_bucket_screening() -> Self {
        Self {
            screening: Screening::Buckets,
            ..Self::default()
        }
    }

    /// Solves as [`solve`] does, reusing this workspace's buffers.
    pub fn solve(&mut self, instance: &Instance, limits: Limits) -> PathReport {
        let mut effort = Effort::new(limits);
        let mut best = None;
        let end = self.find_cheapest(instance, &mut best, &mut effort);
        Report {
            outcome: search::outcome(best.map(|join| self.solution(join)), end),
            statistics: effort.into_statistics(),
        }
    }

    /// Returns the counts of the last solve, or zeros before the first.
    pub fn counts(&self) -> LabelCounts {
        let (forward, backward) = (self.forward.counts(), self.backward.counts());
        LabelCounts {
            labels: forward.labels + backward.labels,
            dominance_checks: forward.dominance_checks + backward.dominance_checks,
            join_checks: self.join_checks,
            bucket_checks: forward.bucket_checks + backward.bucket_checks + self.bucket_checks,
        }
    }

    /// Runs the forward search, the backward search and the join, keeping the cheapest
    /// path found in `best`. Returns how the solve ended: a stopped search skips the
    /// steps after it.
    fn find_cheapest(&mut self, instance: &Instance, best: &mut Option<Join>, effort: &mut Effort) -> SearchEnd {
        let max_edges = instance.graph().node_count() as usize - 1;
        self.forward
            .start(instance, Side::Forward, max_edges.div_ceil(2), self.screening);
        self.backward
            .start(instance, Side::Backward, max_edges / 2, self.screening);
        self.join_checks = 0;
        self.bucket_checks = 0;

        let forward_end = self.forward.run(instance, None, effort);
        if let Some(label) = self.forward.best() {
            keep_cheaper(best, self.join_with_root(label, Side::Forward));
        }
        if forward_end == SearchEnd::Interrupted {
            return forward_end;
        }
        let backward_end = self.backward.run(instance, best.map(|join| join.cost), effort);
        if let Some(label) = self.backward.best() {
            keep_cheaper(best, self.join_with_root(label, Side::Backward));
        }
        if backward_end == SearchEnd::Interrupted {
            return backward_end;
        }
        self.join_lists(instance, best, effort)
    }

    /// Returns the path of `label`, a complete path of the `side` search, as a join with
    /// the empty path of the other search.
    fn join_with_root(&self, label: usize, side: Side) -> Join {
        match side {
            Side::Forward => Join {
                forward: label,
                backward: LabelSearch::ROOT,
                cost: self.forward.cost(label),
            },
            Side::Backward => Join {
                forward: LabelSearch::ROOT,
                backward: label,
                cost: self.backward.cost(label),
            },
        }
    }

    /// Examines every pair of a forward and a backward label listed at the same node,
    /// except those that screening skips, counts the pairs, and keeps in `best` the
    /// cheapest path a pair forms, by the tie-break of the
    /// [module documentation](self#bucket-screening). Before the pairs of each forward
    /// label it stops if the solve has reached its time limit.
    fn join_lists(&mut self, instance: &Instance, best: &mut Option<Join>, effort: &mut Effort) -> SearchEnd {
        for node in (0..instance.graph().node_count()).map(NodeId::new) {
            let mut node_best = None;
            let end = self.join_at(instance, node, *best, &mut node_best, effort);
            if let Some(join) = node_best {
                keep_cheaper(best, join);
            }
            if end == SearchEnd::Interrupted {
                return end;
            }
        }
        SearchEnd::Exhausted
    }

    /// Joins the labels listed at `node`, and keeps in `node_best` the least pair by cost,
    /// forward label and backward label. `best` is the cheapest path from earlier nodes,
    /// which R4 screens against.
    fn join_at(
        &mut self,
        instance: &Instance,
        node: NodeId,
        best: Option<Join>,
        node_best: &mut Option<Join>,
        effort: &mut Effort,
    ) -> SearchEnd {
        let forward_labels = self.forward.buckets(node).iter().flat_map(Bucket::labels);
        for &forward in forward_labels {
            if effort.is_out_of_time() {
                return SearchEnd::Interrupted;
            }
            for bucket in self.backward.buckets(node) {
                if self.screening == Screening::Buckets {
                    let Some(least_cost) = bucket.least_cost() else {
                        continue;
                    };
                    self.bucket_checks += 1;
                    if !self.may_fit(instance, forward, bucket) {
                        break;
                    }
                    let cost_to_beat = [best, *node_best].into_iter().flatten().map(|join| join.cost).min();
                    if !self.may_beat(forward, least_cost, cost_to_beat) {
                        continue;
                    }
                }
                for &backward in bucket.labels() {
                    self.join_checks += 1;
                    if let Some(join) = self.join(instance, node, forward, backward) {
                        keep_least(node_best, join);
                    }
                }
            }
        }
        SearchEnd::Exhausted
    }

    /// Returns whether `forward` may join a label of the backward `bucket` within the
    /// budget of resource 0 (R3). Every label in the bucket consumes at least the lower
    /// end of its interval.
    fn may_fit(&self, instance: &Instance, forward: usize, bucket: &Bucket) -> bool {
        match (self.forward.uses(forward).first(), instance.budgets().first()) {
            (Some(&used), Some(&budget)) => used
                .checked_add(bucket.least_use())
                .is_some_and(|total| total <= budget),
            _ => true,
        }
    }

    /// Returns whether `forward` may join a backward label of cost at least `least_cost`
    /// into a path that costs at most `cost_to_beat` (R4). A tie is not skipped, so the
    /// tie-break sees every pair that may cost as little as the cheapest.
    fn may_beat(&self, forward: usize, least_cost: i64, cost_to_beat: Option<i64>) -> bool {
        cost_to_beat.is_none_or(|cost_to_beat| {
            i128::from(self.forward.cost(forward)) + i128::from(least_cost) <= i128::from(cost_to_beat)
        })
    }

    /// Returns the path that the `forward` and `backward` labels at `node` form by the
    /// [join rule](self#join), or `None` if they form none.
    fn join(&self, instance: &Instance, node: NodeId, forward: usize, backward: usize) -> Option<Join> {
        let is_elementary = self
            .forward
            .visited(forward)
            .meets_only_at(self.backward.visited(backward), node);
        let is_within_budgets = || {
            instance
                .budgets()
                .iter()
                .zip(self.forward.uses(forward).iter().zip(self.backward.uses(backward)))
                .all(|(&budget, (&ahead, &behind))| ahead.checked_add(behind).is_some_and(|total| total <= budget))
        };
        if !is_elementary || !is_within_budgets() {
            return None;
        }
        let cost = self
            .forward
            .cost(forward)
            .checked_add(self.backward.cost(backward))
            .expect("the labels share no edge, so the range rule keeps the sum exact");
        Some(Join {
            forward,
            backward,
            cost,
        })
    }

    /// Returns `join`'s path: the forward label's edges from the source, then the
    /// backward label's edges to the sink.
    fn solution(&self, join: Join) -> Solution<i64, Vec<EdgeId>> {
        let mut path: Vec<EdgeId> = self.forward.edges_to_root(join.forward).collect();
        path.reverse();
        path.extend(self.backward.edges_to_root(join.backward));
        search::solution(path, join.cost)
    }
}

/// A complete path, as a forward label followed by a backward label at the same node.
/// A complete path that one search found alone has the other search's empty path on
/// the other side.
#[derive(Debug, Clone, Copy)]
struct Join {
    forward: usize,
    backward: usize,
    cost: i64,
}

impl Join {
    /// Returns the order in which the join prefers paths: by cost, then by forward label,
    /// then by backward label.
    fn preference(self) -> (i64, usize, usize) {
        (self.cost, self.forward, self.backward)
    }
}

/// Replaces `best` by `join` if `join` is cheaper.
fn keep_cheaper(best: &mut Option<Join>, join: Join) {
    if best.is_none_or(|best| join.cost < best.cost) {
        *best = Some(join);
    }
}

/// Replaces `best` by `join` if `join` comes first in the join's preference.
fn keep_least(best: &mut Option<Join>, join: Join) {
    if best.is_none_or(|best| join.preference() < best.preference()) {
        *best = Some(join);
    }
}
