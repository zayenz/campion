//! The AND-node step: the independent components of a propagated state,
//! searched one at a time under one budget and composed into one result.
//!
//! Components share no live edge, so the optimum of a stable state is c₀
//! plus the least cost that each component adds to it, each chosen on its
//! own. [`Dfs::solve_components`](super::dfs::Dfs) runs the step at the
//! stable root of DFS, and under
//! [`Config::dds`](crate::exact::Config::dds) the search runs it on one
//! thread at every stable search node below the root whose region falls
//! apart, nesting AND nodes inside components (see [`dfs`](super::dfs)).
//!
//! **What a caller supplies.** A stable state with a checkpoint at the AND
//! node, K, its components from [`split`] in the order it wants them
//! searched, and a budget: the normalised strict upper bound below which
//! the AND node's region must find solutions, the incumbent's bound at the
//! root, or the incumbent's bound under any cap that encloses the node.
//! The step leaves the state at K, with the caller's pruning scope, cap,
//! stack and abandoned bound, and returns an [`AndEnd`]: `Closed` if no
//! solution in the region costs less than the budget, or less than the
//! incumbent or the composed leaf that the step leaves, and `Interrupted`
//! with a lower bound of the region otherwise. The caller closes or abandons the region
//! accordingly. A component's end is never the solve's end: the step never
//! stops the solve's control.
//!
//! **Budgets.** Component i is searched in the state of K with every
//! component before it fixed at its optimum, K_{i−1}. Its c₀ there is c₀ of
//! K plus the optima of those components plus the share of each later
//! component's bound that propagation moved into c₀, so the cutoff of the
//! state is the budget U − c₀ − Σ_{j≠i} LB_j of the component's own cost.
//! Once a leaf of the component is found, the search caps its cutoff at the
//! leaf's c₀, so that it looks only for cheaper leaves. Since these bounds are
//! never subtracted, the budget always lies within the cost type's range.
//! Each proved component tightens the budget of the next one through the
//! decisions that fix it.
//!
//! **Clique slot.** With the LAP clique bound, a component search evaluates
//! the [clique slot](super::clique_slot) over its own nodes, whose value adds
//! to c₀ in every bound of the search. The slot over the components that are
//! still unsearched, the *rest*, moves nothing into c₀, so the search takes it
//! off the budget and adds it to every bound that it reports: an assignment
//! beats U only if the component's leaf has a c₀ below U − rest. The
//! subtraction stays within range, because c₀ plus the slot over all nodes is
//! below U in the stable state where the search starts. The rest holds while
//! the component is searched, since nothing outside it changes. Fixing the
//! component may move cost of the later ones from their residuals into c₀, so
//! the step takes the rest anew before each component. The fixing itself
//! evaluates the slot over all nodes. A fixed component adds nothing, as its
//! cost is in c₀. Without the bound the rest is 0.
//!
//! **Propagation is not local.** Within a component the cutoff is the
//! component's best cost so far, which does not bound the other components.
//! Unary projection prunes, when c₀ rises or the cutoff falls, every node
//! that the graph's buckets name, wherever it is, so a component search
//! sets a pruning scope ([`SearchState::set_pruning_scope`]) that limits
//! those prunes to its own nodes. Every other propagator runs only on nodes
//! that a change woke, which stay in the component since no live edge
//! leaves it, and dead-end elimination wakes nothing on a change of c₀ or of
//! the cutoff. Fixing an optimal component propagates under the scope
//! around K, none at the root, and under the bound in force at K, which
//! holds for the whole region, and counts as a search node.
//!
//! **Outcomes.** A component search ends in one of the four outcomes of
//! [`ComponentOutcome`], which the step composes: `Infeasible` or `Cutoff`
//! close the region, since the other components add no negative cost,
//! `Interrupted` ends the step with a bound, and `Optimal` fixes the
//! component and goes on, unless it was the last, or a limit or a request
//! to stop came, which interrupts the step with the leaf's c₀. An exhausted component without a leaf is
//! infeasible only under an infinite budget; under a finite one it ends in
//! cutoff, which claims nothing about feasibility.
//!
//! **Order.** The component that holds the node the configured order picks
//! over the whole region comes first, fail first, and the others follow in
//! ascending order of their smallest node id.
//!
//! **Parallel composition.** With more than one thread, every component is
//! searched from K itself, with a private incumbent that holds the solve's
//! incumbent, the time left, the solve's cancellation signal, and an equal
//! share of the nodes that the node limit still allows, whatever the thread
//! count. Each of at most min(threads, components) workers holds one fork
//! of the state, which it undoes to K after each component, and searches
//! each component with a fresh clone of the order at K, so the forks never
//! outnumber the threads and no component's result depends on which worker
//! searched it. The master then
//! composes their outcomes in component order: any `Infeasible` or
//! `Cutoff` closes the region; otherwise it offers the assignment that the
//! components' best leaves, or the incumbent's options where a component
//! has none, make up, and the region closes if every component is optimal,
//! or ends interrupted with c₀ of K plus each component's bound above it.
//! A share that a component leaves unused goes to no other component.

use std::num::NonZeroUsize;
use std::panic;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use campion_core::{CancelSignal, Cost, Limits, StopReason};

use super::dfs::{Dfs, IncumbentView, Setup};
use super::incumbent::{Incumbent, Solution};
use super::ordering::NodeOrder;
use super::{Control, SearchState};
use crate::exact::ExactCost;
use crate::model::{Instance, NodeId};
use crate::working::{NoObserver, Observer, RangeFault, WorkingGraph};

/// How a search composes the independent components of its stable root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Composition {
    /// The search treats the root as one problem.
    Unsplit,
    /// The components run one after the other on the search's own state.
    Sequential,
    /// The components run on up to `threads` threads, each on a fork.
    Parallel { threads: NonZeroUsize },
}

/// A connected component of a state's live graph.
#[derive(Debug, Clone)]
pub(crate) struct Component {
    /// The component's nodes that no reduction eliminated, ascending.
    pub(crate) members: Vec<NodeId>,
}

/// Returns the connected components of the live graph of `graph` within
/// `region` that hold a node with more than one live option, in ascending
/// order of their smallest node, as [`ComponentSearch::search`] finds them.
/// The nodes of the other components keep their one option at every leaf.
pub(crate) fn split<C: Cost, Obs: Observer<C>>(
    graph: &WorkingGraph<'_, C, Obs>,
    region: &[NodeId],
    search: &mut ComponentSearch,
) -> Vec<Component> {
    search.search(graph, region);
    search.components(graph)
}

/// A breadth-first search for the components of a live graph, which keeps
/// its work space from one search to the next: which nodes it reached, and
/// the reached nodes in the order it reached them, one component after the
/// other.
#[derive(Debug, Default)]
pub(crate) struct ComponentSearch {
    is_reached: Vec<bool>,
    reached: Vec<NodeId>,
    /// Where each component starts in `reached`.
    starts: Vec<usize>,
}

impl ComponentSearch {
    /// Searches the live graph of `graph` within `region` for its connected
    /// components, and returns how many of them hold a node with more than
    /// one live option.
    ///
    /// `region` lists nodes in ascending order, and no live edge may leave
    /// its live nodes: it is the live graph, or a union of its components.
    /// The work is linear in `region` and the live edges of its nodes.
    pub(crate) fn search<C: Cost, Obs: Observer<C>>(
        &mut self,
        graph: &WorkingGraph<'_, C, Obs>,
        region: &[NodeId],
    ) -> usize {
        self.is_reached.resize(graph.node_count(), false);
        self.reached.clear();
        self.starts.clear();
        // A component's first node is its smallest, since the seeds ascend.
        for &seed in region {
            if graph.is_eliminated(seed) || self.is_reached[seed.index()] {
                continue;
            }
            let start = self.reached.len();
            self.starts.push(start);
            self.is_reached[seed.index()] = true;
            self.reached.push(seed);
            let mut next = start;
            while let Some(&node) = self.reached.get(next) {
                next += 1;
                for adjacent in graph.adjacent(node) {
                    let neighbour = adjacent.neighbour;
                    if !self.is_reached[neighbour.index()] {
                        self.is_reached[neighbour.index()] = true;
                        self.reached.push(neighbour);
                    }
                }
            }
        }
        for node in &self.reached {
            self.is_reached[node.index()] = false;
        }
        self.undecided(graph).count()
    }

    /// Returns the components of the last search that hold a node with more
    /// than one live option in `graph`, in ascending order of their
    /// smallest node.
    pub(crate) fn components<C: Cost, Obs: Observer<C>>(&self, graph: &WorkingGraph<'_, C, Obs>) -> Vec<Component> {
        self.undecided(graph)
            .map(|reached| {
                let mut members = reached.to_vec();
                members.sort_unstable();
                Component { members }
            })
            .collect()
    }

    /// Returns the nodes of each component of the last search that holds a
    /// node with more than one live option, in the order they were reached.
    fn undecided<'s, C: Cost, Obs: Observer<C>>(
        &'s self,
        graph: &'s WorkingGraph<'_, C, Obs>,
    ) -> impl Iterator<Item = &'s [NodeId]> {
        let ends = self.starts.iter().skip(1).copied().chain([self.reached.len()]);
        self.starts
            .iter()
            .zip(ends)
            .map(|(&start, end)| &self.reached[start..end])
            .filter(|reached| reached.iter().any(|&node| graph.domain(node).count() > 1))
    }
}

/// Moves the component that holds `first` to the front of `components`,
/// keeping the order of the others.
///
/// # Panics
///
/// Panics if no component holds `first`.
pub(crate) fn put_first(components: &mut [Component], first: NodeId) {
    let index = components
        .iter()
        .position(|component| component.members.binary_search(&first).is_ok())
        .expect("a component holds the node that the order picks");
    components[..=index].rotate_right(1);
}

/// A leaf of a component's search: c₀ there, normalised, and the option of
/// each of the component's members, in their order.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ComponentLeaf<C> {
    pub(crate) constant: C,
    pub(crate) options: Vec<usize>,
}

/// How the search of one component ended. Its costs are c₀ in the state's
/// normalised scale, so they include c₀ of the state it started from, but not
/// the clique slot over the other components.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ComponentOutcome<C> {
    /// The search was exhausted under an infinite budget without a leaf:
    /// no assignment of the component has a finite cost.
    Infeasible,
    /// The search was exhausted, and its best leaf is below the budget:
    /// no assignment of the component costs less.
    Optimal { leaf: ComponentLeaf<C> },
    /// The search was exhausted under a finite budget, and no leaf is below
    /// it: with the other components' costs, which are not negative, no
    /// assignment of the region beats the budget.
    Cutoff,
    /// A limit, the observer or a range fault stopped the search before it
    /// was exhausted. Every assignment of the region costs at least
    /// `bound`, and `best` is its best leaf so far, if any.
    Interrupted { bound: C, best: Option<ComponentLeaf<C>> },
}

impl<C> ComponentOutcome<C> {
    /// Returns whether the outcome is proved, which every outcome but
    /// `Interrupted` is.
    pub(crate) fn is_proved(&self) -> bool {
        !matches!(self, Self::Interrupted { .. })
    }
}

/// How an AND-node step ended, with bounds normalised.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum AndEnd<C> {
    /// No solution of the region costs less than the incumbent's that the
    /// step leaves, or than the budget, other than the composed leaf that
    /// the step handed to the search around it below the root.
    Closed,
    /// The step stopped, and every solution of the region costs at least
    /// `bound`.
    Interrupted { bound: C },
}

/// Which solutions a component search offers to the incumbent.
#[derive(Debug, Clone)]
pub(crate) enum Offers {
    /// None: a parallel component, whose master composes, or a component
    /// below the root, whose AND node hands the leaf that its components
    /// make up to the search around it.
    Never,
    /// Each leaf, completed with the incumbent's options for `later`, the
    /// nodes of the components still to search, if the incumbent has a
    /// solution or `later` is empty.
    Completed { later: Vec<NodeId> },
}

/// The node limit of component `index` of `count` components that together
/// explore at most `nodes_left` nodes, the earlier ones taking the
/// remainder, or no limit without one.
fn node_share(index: usize, count: usize, nodes_left: Option<u64>) -> Option<u64> {
    let (index, count) = (index as u64, count as u64);
    nodes_left.map(|left| left / count + u64::from(index < left % count))
}

/// One thread of the parallel step: a fork of the AND node's state, and
/// the search's order as it was at the AND node.
pub(super) struct Worker<'a, C: ExactCost, S> {
    state: SearchState<'a, C, NoObserver>,
    order: S,
}

/// What one parallel component search returns: its outcome, its search
/// nodes, the limit that stopped it and the range fault it met, if any.
pub(super) struct Finished<C> {
    pub(super) outcome: ComponentOutcome<C>,
    pub(super) nodes: u64,
    pub(super) stop: Option<StopReason>,
    pub(super) range_fault: Option<RangeFault>,
}

/// What every parallel component search shares: the instance, the setup,
/// the solve's incumbent, the budget, the time and nodes left, the solve's
/// cancellation signal, the components, and for each of them the clique slot
/// over the others at the AND node.
pub(super) struct Shared<'s, 'a, C: ExactCost> {
    pub(super) instance: &'a Instance<C>,
    pub(super) setup: Setup,
    pub(super) incumbent: Option<Arc<Solution<C, usize>>>,
    pub(super) budget: C,
    pub(super) time_left: Option<Duration>,
    pub(super) nodes_left: Option<u64>,
    pub(super) cancel_signal: CancelSignal<'s>,
    pub(super) components: &'s [Component],
    pub(super) rests: Vec<C>,
}

/// Returns the workers for searching `count` components on up to `threads`
/// threads, each on a fork of `state` with a clone of `order`: one per
/// thread, and never more than components.
pub(super) fn workers<'a, C: ExactCost, S: Clone, K: Observer<C>>(
    state: &SearchState<'a, C, K>,
    order: &S,
    worker: crate::working::WorkerId,
    threads: NonZeroUsize,
    count: usize,
) -> Vec<Worker<'a, C, S>> {
    (0..threads.get().min(count))
        .map(|_| Worker {
            state: state.fork(worker, NoObserver).expect("the AND node is stable"),
            order: order.clone(),
        })
        .collect()
}

/// Searches each component of `shared` on one of `workers`, each on a
/// thread of its own that takes the next component whenever it is idle,
/// and returns what each search found, in component order.
///
/// A worker undoes its state to the AND node after each component, and
/// searches each one with a fresh clone of the order as it was at the AND
/// node, so that what it learned in one component never steers another.
/// Undo leaves the propagators' residual supports as the search left them,
/// but a component search touches only the supports of its own edges, so
/// every component starts from the supports of the AND node. Which worker
/// searches a component therefore never matters.
pub(super) fn search_in_parallel<C: ExactCost, S: NodeOrder + Clone + Send>(
    workers: Vec<Worker<'_, C, S>>,
    shared: &Shared<'_, '_, C>,
) -> Vec<Finished<C>> {
    let count = shared.components.len();
    let next = AtomicUsize::new(0);
    let is_aborted = AtomicBool::new(false);
    let mut slots: Vec<Option<Finished<C>>> = std::iter::repeat_with(|| None).take(count).collect();
    let incumbents: Vec<Incumbent<C, usize>> = workers.iter().map(|_| Incumbent::new()).collect();
    thread::scope(|scope| {
        let handles: Vec<_> = workers
            .into_iter()
            .zip(&incumbents)
            .map(|(worker, incumbent)| {
                let (next, is_aborted) = (&next, &is_aborted);
                scope.spawn(move || {
                    let _guard = AbortOnPanic(is_aborted);
                    let Worker { mut state, order } = worker;
                    let start = state.checkpoint().expect("the AND node is stable");
                    let mut done = Vec::new();
                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        if index >= count || is_aborted.load(Ordering::Relaxed) {
                            return done;
                        }
                        let (finished, searched) = search(state, order.clone(), incumbent, index, shared);
                        state = searched;
                        state
                            .undo_to(&start)
                            .expect("a component search never undoes past the AND node");
                        done.push((index, finished));
                    }
                })
            })
            .collect();
        for handle in handles {
            let done = handle.join().unwrap_or_else(|payload| panic::resume_unwind(payload));
            for (index, finished) in done {
                slots[index] = Some(finished);
            }
        }
    });
    slots
        .into_iter()
        .map(|slot| slot.expect("every component is searched once"))
        .collect()
}

/// Searches component `index` of `shared` on `state` with `order`, with
/// `incumbent`, a private one that it resets to the solve's, within the
/// component's node share and the time left, and returns what it found and
/// the state where the search ended.
fn search<'a, C: ExactCost, S: NodeOrder>(
    state: SearchState<'a, C, NoObserver>,
    order: S,
    incumbent: &'a Incumbent<C, usize>,
    index: usize,
    shared: &Shared<'_, 'a, C>,
) -> (Finished<C>, SearchState<'a, C, NoObserver>) {
    incumbent.reset(
        shared
            .incumbent
            .as_deref()
            .map(|best| (best.cost.clone(), best.assignment.as_slice())),
    );
    let mut view = IncumbentView::new(shared.instance, incumbent);
    let limits = Limits {
        time: shared.time_left,
        nodes: node_share(index, shared.components.len(), shared.nodes_left),
    };
    let control = Control::new(limits, shared.cancel_signal);
    let mut quiet = NoObserver;
    let first_elimination = state.graph().eliminations().len();
    let mut search = Dfs::with_state(state, shared.setup, order, &control, &mut view, &mut quiet);
    let component = &shared.components[index];
    let outcome = search.search_component(
        component,
        Offers::Never,
        shared.budget.clone(),
        shared.rests[index].clone(),
        first_elimination,
    );
    let finished = Finished {
        outcome,
        nodes: search.nodes(),
        stop: control.reason(),
        range_fault: control.range_fault(),
    };
    (finished, search.into_state())
}

/// Has the other threads take no further component if the thread that holds it
/// panics.
struct AbortOnPanic<'f>(&'f AtomicBool);

impl Drop for AbortOnPanic<'_> {
    fn drop(&mut self) {
        if thread::panicking() {
            self.0.store(true, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests;
