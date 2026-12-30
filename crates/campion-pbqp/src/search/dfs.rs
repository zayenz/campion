//! Depth-first branch and bound on a [`SearchState`].
//!
//! [`run`] explores a tree of search nodes with an explicit stack, so a deep
//! binary tree cannot overflow the call stack. Each search node propagates
//! under its stopping policy, then branches on the node that the variable
//! ordering picks, or completes and offers a solution at a leaf. A branch
//! whose propagation fails is reported to the ordering, which may learn from
//! it. Each node on the stack holds one checkpoint and its remaining
//! branches, each with the lower bound of its region.
//!
//! **Offer before you prune**. The search keeps no
//! private bound. It offers every solution to the shared incumbent, with its
//! cost from the checker, and prunes only with the bound it reads back from
//! the incumbent, adopting a changed incumbent by its epoch. The reported
//! solution is always the incumbent's, so an exhausted search proves it
//! optimal even when another worker improved it.
//!
//! **Partial outcomes.** A search node whose propagation stops on a budget can
//! only be undone, so the search abandons its
//! region. The region's bound joins the reported lower bound, and the search
//! no longer claims `Optimal` or `Infeasible`.
//!
//! **Discrepancies.** Each branch carries the discrepancies of its path: its
//! parent's, plus its position in the parent's value order under d-way
//! branching, or 1 for a removal under binary branching. A dive cuts a
//! branch with more than its limit allows, as limited discrepancy search
//! does, and abandons the branch's region as above
//! ([`Inputs::discrepancy_limit`](crate::exact::Inputs::discrepancy_limit)).
//! A branch that the incumbent's bound prunes is pruned rather than cut.
//!
//! **Lower bounds.** The optimum is at least the minimum of the incumbent's
//! cost, the bounds of the open regions and those of the abandoned ones,
//! because a region pruned under an earlier, higher cutoff holds nothing
//! cheaper than the incumbent. Reported bounds never decrease.
//!
//! **Dives.** The search is also the dive engine of hybrid best-first search
//! ([`hbfs`](super::hbfs)). [`Dfs::dive`] explores with at most a given
//! number of backtracks, and [`Dfs::suspend`] then hands the branches still
//! open to the caller's open list. [`Dfs::restore`] rebuilds an open node by
//! replay from the root, and the regions held outside the stack join the
//! lower bound. DFS itself is one dive without a backtrack limit.
//!
//! **Clique slot.** With [`Setup::lap`], the stable root selects the LAP
//! clique slot after its VAC, and the root and every search node whose
//! propagation ends stable evaluate it
//! ([`SearchState::evaluate_clique_slot`]). A node it fails counts as a failed
//! branch that blames no edge. Otherwise c₀ plus the slot is the floor of the
//! node's branches, and the root's certificate holds the slot's duals. A
//! restart returns to the root's floor. In the search of one of the root's
//! components the slot covers the nodes of that component alone
//! ([`components`]).
//!
//! **Bucket elimination.** With [`Setup::bucket_elimination`], a stable root
//! that would branch first asks [`SearchState::solve_by_buckets`] to solve its
//! residual problem under [`DFS_BUCKET_LIMITS`]. A solution cheaper than the
//! incumbent is offered and ends the root with `Leaf`; otherwise the root
//! ends with `Fail`, so the search ends at the root with nodes = 1. A residual
//! problem that is too wide, or an elimination that a limit or the observer
//! stops, leaves the root to branch as it would without it. Restarts and
//! replay never run it again.
//!
//! **Sharing**. In a portfolio, the search may take
//! part in a [`Board`] of its solve ([`Dfs::share`]). A publishing search
//! offers the region of each `Assign` branch on its right spine when the
//! region closes: the spine is the root and each node below it whose path
//! holds only `Remove` decisions whose `Assign` sibling closed. A region
//! closes when it was explored or pruned with nothing abandoned below it;
//! the search then knows no solution with that assignment costs less than
//! the incumbent, since it pruned only with bounds no lower and offered every
//! solution first, and the spine makes the claim hold for the whole problem.
//! It publishes the node, the option and the incumbent's cost as the guard.
//! Searches with dead-end elimination or improving substitutions publish
//! nothing, since their removals keep only some optimal assignments, and
//! neither do HBFS dives, whose `Assign` siblings may wait in the open list.
//! Every sharing search checks for news before each propagation and adopts
//! each item whose guard holds at its bound as a restriction of its state,
//! never at the root's first propagation. An `Assign` branch on an adopted
//! restriction is pruned. A restart propagates the root again under the
//! restrictions adopted since.
//!
//! **Restarts.** With a Luby unit, DFS runs as a sequence of dives, the i-th
//! limited to unit × luby(i) failed search nodes. When a dive reaches its
//! limit, [`Dfs::restart`] abandons the stack and opens the root again. The
//! incumbent and the ordering's learned state, such as dom/wdeg weights, are
//! services of the search, so they carry over; the stack and the abandoned
//! regions do not. Each run covers the whole tree, so the last one, which
//! exhausts it, alone proves the result. Limits grow without bound, so some
//! run exhausts the tree.
//!
//! **Decomposition during search.** With [`Setup::dds`], which only a
//! search that splits its root on one thread, without the clique slot, has,
//! the AND-node step of the root ([`components`]) runs below the root too.
//!
//! - **When a node splits.** Every search node that a branch's propagation
//!   leaves stable is checked from scratch, the policy that pbqp-088
//!   measured: a breadth-first search over the live graph of the node's
//!   region, the members of the component it lies in, or of the root's one
//!   component. Two or more components that hold a node with more than one
//!   live option make the node an AND node, whatever their size. The root,
//!   a component's first node, which is connected, and the propagation that
//!   fixes a component are not checked. A node that 32 AND nodes enclose
//!   branches without a check, which bounds the recursion.
//! - **Order.** As at the root: the component that holds the node that the
//!   order picks over the region comes first, then the others by their
//!   smallest node id.
//! - **Budget.** The node's budget B is the incumbent's bound under the cap
//!   of the component search around it, adopted when it splits. Each
//!   component is searched alone under B, with the pruning scope at its
//!   members and the cap at B, then at the c₀ of each leaf it finds, so it
//!   looks only for cheaper ones. Each optimal component is fixed at its
//!   leaf before the next one starts, which raises c₀ by its cost and
//!   tightens the next one's budget. The search keeps the enclosing scope,
//!   focus and cap aside meanwhile and restores them, and undoes the state
//!   to the AND node when the step ends.
//! - **Why it is sound.** Every live unary and edge cost is non-negative:
//!   the instance's normalisation makes it so, and every reduction and cost
//!   move of the kernel keeps it so ([`crate::reduction`]). With no live
//!   edge between the components K₁…Kₘ, every completion of the node costs
//!   c₀ + Σ fⱼ, each fⱼ ≥ 0 depending only on Kⱼ's options. While Kᵢ is
//!   searched, c₀ holds the fixed optima of K₁…Kᵢ₋₁ and whatever propagation
//!   moved out of the later components, never more than they cost, and
//!   propagation and pruning, scoped to Kᵢ, change only Kᵢ. So a leaf of Kᵢ
//!   prices its part exactly, a region of Kᵢ that reaches B holds no
//!   completion below B, and a bound of Kᵢ's frontier bounds the node.
//! - **Outcomes.** A component ends infeasible, in a cutoff, optimal or
//!   interrupted. An infeasible component, a cutoff or a fixing that fails
//!   closes the node: nothing in it beats B. Once every component but the
//!   last is fixed, the last one's best leaf, from an optimal search or an
//!   interrupted one, completes a leaf of the node, whose c₀ is the leaf's.
//!   It goes to the leaf path of the search around the node: a component
//!   search records it as its best leaf and lowers its cap, and an
//!   unfocused search completes it and offers it, checked, to the
//!   incumbent. Components below the root never offer on their own. An
//!   interrupted component ends the step with its bound, which the search
//!   abandons as the node's region, without a leaf unless every component
//!   had one. A component's end never stops the solve.
//! - **Lower bounds.** Inside a component the frontier bounds only its AND
//!   node's region. The search keeps aside the lowest bound of the regions
//!   open or abandoned around every enclosing AND node, and reports the
//!   lower of the two.
//! - **Heuristics and inputs.** dom/wdeg weights are the search's own and
//!   carry over between components and levels. Last conflict picks its node
//!   only while it is a candidate of the current region, and is forgotten
//!   otherwise. Values come in the order of the solve's incumbent, as
//!   elsewhere. Assumptions are decided before the root, so they restrict a
//!   component only through its domains, and a warm start only seeds the
//!   incumbent, which tightens every budget.
//! - **Counts.** The search counts the AND nodes below the root and their
//!   components ([`NestedSplits`]); the fixing propagations count as search
//!   nodes, and the checks do not.
//!
//! **Register symmetry.** With [`Setup::symmetry`], every frame tracks the
//! closure of its last `Assign` branch as a spine frame does: the region
//! closes cleanly when the search abandoned nothing since it opened. When
//! the `Remove` sibling of a cleanly closed `Assign(n, r)` is explored, the
//! search also removes from n each live option whose fragment shares a
//! class with r's, unless an `Assign` on the path uses that fragment or r's
//! ([`RegisterClasses`]). Each is a decision of the path, applied before the
//! branch propagates. The classes are found at the first such branch. The
//! search runs unsplit, so every closure is one of a branch of the whole
//! problem, and it publishes nothing, since its `Remove` decisions are not
//! all closures of their siblings.
//! [`Config::symmetry`](crate::exact::Config::symmetry) gives the soundness
//! argument.

use std::num::{NonZeroU32, NonZeroU64};
use std::sync::Arc;

use campion_core::{
    Bound, Cost, Outcome as SolveOutcome, Report, Solution as CoreSolution, SolutionChecker, Statistics,
};

use super::board::Board;
use super::bucket_elimination::{BucketLimits, Buckets};
use super::components::{
    self, AndEnd, Component, ComponentLeaf, ComponentOutcome, ComponentSearch, Composition, Offers, Shared,
};
use super::events::{RootOutcome, SearchEvent, SearchEventKind, SearchObserver};
use super::frontier::Opened;
use super::incumbent::{Incumbent, Solution};
use super::ordering::{Failure, NodeOrder};
use super::symmetry::RegisterClasses;
use super::{Checkpoint, Control, Decision, Outcome, Restriction, SearchState, Settings, SlotOutcome};
use crate::bitset::Bitset;
use crate::certificate::Certificate;
use crate::exact::{Branching, ComponentCounts, ExactCost, NestedSplits, RootDac, Searched, SymmetryCounts, Vac};
use crate::model::{Assignment, Instance, NodeId};
use crate::propagation::{DacOrder, Stop};
use crate::working::{GraphEdge, Observer, Scope, WorkerId};

/// How the search branches and propagates.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Setup {
    pub(crate) branching: Branching,
    pub(crate) settings: Settings,
    /// How the root enforces DAC, which [`RootDac::Alternating`] allows only
    /// when `settings` run directional projection.
    pub(crate) root_dac: RootDac,
    /// Whether the root, once stable, checks every node over every pair of
    /// its live options for dead-end elimination
    /// ([`Dee::RootSubstitutability`](crate::exact::Dee::RootSubstitutability)),
    /// which `settings` must run.
    pub(crate) root_checks_every_pair: bool,
    /// Whether RII, which `settings` must run, stops after the root's first
    /// propagation ([`Rii::Root`](crate::exact::Rii::Root)).
    pub(crate) rii_at_root_only: bool,
    /// VACε, if the root and the search nodes down to its depth, once
    /// stable, enforce it on an instance scaled by its K
    /// ([`Vac`](crate::exact::Vac)). The certificate records K.
    pub(crate) vac: Option<Vac>,
    /// Whether the stable root, after VAC, runs improving-substitution
    /// pruning once and propagates to its fixpoint again
    /// ([`Config::subst`](crate::exact::Config::subst)).
    pub(crate) subst: bool,
    /// Whether the stable root selects the LAP clique slot and every stable
    /// search node evaluates it ([`Config::lap`](crate::exact::Config::lap)).
    pub(crate) lap: bool,
    /// Whether a stable root that would branch first tries to solve its
    /// residual problem by bucket elimination under [`DFS_BUCKET_LIMITS`]
    /// ([`Config::bucket_elimination`](crate::exact::Config::bucket_elimination)).
    pub(crate) bucket_elimination: bool,
    /// When propagation at a search node below the root stops. The root
    /// always propagates to its fixpoint.
    pub(crate) stop: Stop,
    /// Whether every stable search node below the root splits its region
    /// into components ([`Config::dds`](crate::exact::Config::dds)), which
    /// only a search under [`Composition::Sequential`] without the clique
    /// slot may.
    pub(crate) dds: bool,
    /// Whether the search removes the options of interchangeable registers
    /// after a clean closure ([`Config::symmetry`](crate::exact::Config::symmetry)),
    /// which only an unsplit DFS with binary branching may.
    pub(crate) symmetry: bool,
    /// The worker that runs the search, which tags its events.
    pub(crate) worker: WorkerId,
}

/// How many AND nodes may enclose a search node below the root. A search
/// node beyond them branches without a split, which stays sound and bounds
/// the recursion of the AND step.
const MAX_NESTING: u32 = 32;

/// The limits under which [`Setup::bucket_elimination`] solves the root's
/// residual problem: messages of at most 2²⁰ costs, 8 MiB, and at most 2²⁴
/// bag tuples in all, which bounds the messages together to 2²³ costs, 64
/// MiB, since every branching node has at least two options.
pub(crate) const DFS_BUCKET_LIMITS: BucketLimits = BucketLimits {
    message: 1 << 20,
    total: 1 << 24,
};

/// Runs DFS branch and bound on `instance` under `assumptions` within the
/// limits of `control`, and returns the result, whose solution is the
/// incumbent's. A search that proves its result stops the other workers
/// through `control`.
/// `order` picks the node to branch on and learns from each failed branch,
/// every kernel event goes to `kernel` and every search event to `observer`.
/// With `luby_unit`, the search restarts on the Luby schedule of that many
/// failed search nodes. With `discrepancy_limit`, every run cuts the branches
/// whose paths have more discrepancies than that. With `board`, the search
/// shares closed regions with the other workers of its solve, publishing
/// unless it runs dead-end elimination, improving substitutions or register
/// symmetry. Under a `composition` other than [`Composition::Unsplit`], a
/// stable root that bucket elimination does not solve is split into its
/// components ([`components`]), and the result reports their counts. With
/// [`Setup::dds`], every stable search node below the root splits too, and
/// the result reports how often.
#[expect(
    clippy::too_many_arguments,
    reason = "each argument is a separate service of the search; a struct would only regroup them"
)]
pub(crate) fn run<'a, C: ExactCost, S: NodeOrder + Clone + Send, O: SearchObserver<C>, K: Observer<C>>(
    instance: &'a Instance<C>,
    setup: Setup,
    order: S,
    assumptions: &[Decision],
    control: &Control,
    view: &mut IncumbentView<'a, C>,
    observer: &mut O,
    kernel: K,
    luby_unit: Option<NonZeroU64>,
    discrepancy_limit: Option<u64>,
    board: Option<&Board<SharedRemoval<C>>>,
    composition: Composition,
) -> Searched<C> {
    let mut search = Dfs::new(instance, setup, order, assumptions, control, view, observer, kernel);
    if let Some(board) = board {
        // Dead-end elimination and improving substitutions remove options
        // that some assignments of least cost take, so their regions close
        // without covering every such assignment. Under register symmetry
        // a spine's `Remove` decisions need not be closures of their
        // siblings.
        let publishes = !setup.settings.classes.dead_end_elimination && !setup.subst && !setup.symmetry;
        search.share(board, publishes);
    }
    let upper_bound = search.upper_bound();
    let Some(root) = search.propagate_root(upper_bound) else {
        let symmetry = search.symmetry_counts();
        return Searched {
            report: search.finish(End::BeforeRoot),
            certificate: None,
            components: None,
            nested_splits: None,
            symmetry,
        };
    };
    let end = if search.branch_root_composed(&root, composition) {
        End::Stopped
    } else {
        let mut run_index = 1;
        loop {
            let failures = luby_unit.map_or(u64::MAX, |unit| unit.get().saturating_mul(luby(run_index)));
            let limit = DiveLimit::failures(failures).with_discrepancies(discrepancy_limit.unwrap_or(u64::MAX));
            match search.dive(limit) {
                DiveEnd::Exhausted => break End::Exhausted,
                DiveEnd::Stopped => break End::Stopped,
                DiveEnd::Suspended => search.restart(&root.checkpoint),
            }
            run_index += 1;
        }
    };
    let components = search.components;
    let nested_splits = setup.dds.then_some(search.nested_splits);
    let symmetry = search.symmetry_counts();
    let report = search.finish(end);
    // A root of one component searches it unsplit, so its proof is the
    // component's.
    let components = components.map(|counts| match counts.count {
        1 => ComponentCounts {
            proved: u32::from(matches!(
                report.outcome,
                SolveOutcome::Optimal { .. } | SolveOutcome::Infeasible
            )),
            ..counts
        },
        _ => counts,
    });
    Searched {
        report,
        certificate: root.certificate,
        components,
        nested_splits,
        symmetry,
    }
}

/// Returns the `index`-th term of the Luby sequence 1, 1, 2, 1, 1, 2, 4, …
/// (Luby, Sinclair & Zuckerman 1993), from 1.
fn luby(index: u64) -> u64 {
    // Within the first block of length 2^k − 1 that holds `index`, the term
    // is 2^(k−1) at the block's end, and otherwise that of the same position
    // in the earlier copy of the block.
    let mut index = index;
    loop {
        let k = u64::BITS - index.leading_zeros();
        let block = (1u64 << k) - 1;
        if index == block {
            return 1 << (k - 1);
        }
        index -= (1 << (k - 1)) - 1;
    }
}

/// A region that a worker closed, as it publishes it on its solve's board: no
/// solution with option `option` of `node` costs less than `guard`, a cost in
/// the caller's scale, so that a reader on a scaled instance can convert it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SharedRemoval<C> {
    pub(crate) node: NodeId,
    pub(crate) option: usize,
    pub(crate) guard: C,
}

/// The search's window on the shared incumbent: the only path for its offers
/// and the only source of its upper bound.
///
/// The incumbent keeps costs in the caller's scale, as the checker computes
/// them, while pruning works in the normalised scale. This view converts
/// between them in one place: the upper bound is the cost minus the
/// instance's offset, and a lower bound plus the offset is in the caller's
/// scale. On i64 both are exact. On f64 the two scales can round apart, which
/// the pruning tolerance absorbs.
///
/// A search on an instance scaled by K for root VAC prices solutions on the
/// original instance, which the view holds, and converts through K as well:
/// the upper bound U becomes the cutoff K·(U − 1) + 1, and a scaled lower
/// bound b becomes ⌈b/K⌉ before the offset.
///
/// A component search caps the upper bound at the c₀ of its best leaf
/// ([`set_cap`](Self::set_cap)), a normalised bound of its own that the
/// incumbent never sees.
pub(crate) struct IncumbentView<'a, C: ExactCost> {
    incumbent: &'a Incumbent<C, usize>,
    instance: &'a Instance<C>,
    /// K, if the search runs on the instance scaled by it.
    scale: Option<NonZeroU32>,
    /// The solution adopted at the last refresh, if there was one.
    adopted: Option<Arc<Solution<C, usize>>>,
    /// The epoch of `adopted`, or 0 without one.
    adopted_epoch: u64,
    /// The cost of the last solution reported as an improvement.
    reported_cost: C,
    /// The normalised bound that caps the upper bound, ∞ by default.
    cap: C,
}

impl<'a, C: ExactCost> IncumbentView<'a, C> {
    /// Returns a view of `incumbent`, a shared incumbent of `instance`, that
    /// has adopted its current solution.
    pub(crate) fn new(instance: &'a Instance<C>, incumbent: &'a Incumbent<C, usize>) -> Self {
        let mut view = Self {
            incumbent,
            instance,
            scale: None,
            adopted: None,
            adopted_epoch: 0,
            reported_cost: C::INFINITY,
            cap: C::INFINITY,
        };
        view.refresh();
        view
    }

    /// Returns the view for a search on the instance scaled by `scale`, if
    /// it is given.
    pub(crate) fn scaled_by(self, scale: Option<NonZeroU32>) -> Self {
        Self { scale, ..self }
    }

    /// Adopts the incumbent's solution if its epoch changed. It takes the
    /// incumbent's lock only then, and the cost, assignment and epoch it
    /// adopts all come from one offer.
    pub(super) fn refresh(&mut self) {
        let epoch = self.incumbent.epoch();
        if epoch == self.adopted_epoch {
            return;
        }
        self.adopted = self.incumbent.best();
        // Without a solution the epoch is that of the last reset, or 0.
        self.adopted_epoch = self.adopted.as_ref().map_or(epoch, |solution| solution.epoch);
    }

    /// Returns the adopted cost in the normalised scale, or ∞ without one,
    /// as the cutoff of the scaled instance if the search runs on one, or
    /// the cap if that is lower. It never rises while the cap does not,
    /// because the incumbent's cost never does.
    pub(super) fn upper_bound(&self) -> C {
        lower(self.cutoff(self.cost()), self.cap.clone())
    }

    /// Caps the upper bound at `cap`, normalised, and returns the cap
    /// before.
    pub(super) fn set_cap(&mut self, cap: C) -> C {
        std::mem::replace(&mut self.cap, cap)
    }

    /// Returns the instance whose solutions the view prices.
    pub(super) fn instance(&self) -> &'a Instance<C> {
        self.instance
    }

    /// Returns the adopted cost in the caller's scale, or ∞ without one.
    fn cost(&self) -> C {
        self.adopted
            .as_ref()
            .map_or(C::INFINITY, |solution| solution.cost.clone())
    }

    /// Returns the bound that the search prunes with for `cost`, in the
    /// caller's scale: `cost` in the normalised scale, as the cutoff of the
    /// scaled instance if the search runs on one, or ∞ for ∞.
    pub(super) fn cutoff(&self, cost: C) -> C {
        if cost.is_infinite() {
            return C::INFINITY;
        }
        let upper_bound = cost.minus(self.instance.offset());
        match self.scale {
            Some(scale) => C::scale_cutoff(upper_bound, scale),
            None => upper_bound,
        }
    }

    /// Returns the normalised `bound`, of the scaled instance if the search
    /// runs on one, in the caller's scale, or `None` if it is ∞.
    pub(super) fn to_original(&self, bound: C) -> Option<C> {
        (!bound.is_infinite()).then(|| {
            let bound = match self.scale {
                Some(scale) => C::unscale_bound(bound, scale),
                None => bound,
            };
            bound.plus(self.instance.offset())
        })
    }

    /// Returns the incumbent's current solution, which may be newer than the
    /// adopted one.
    pub(super) fn best(&self) -> Option<Arc<Solution<C, usize>>> {
        self.incumbent.best()
    }

    /// Returns the shared incumbent, so that another search can take a view
    /// of its own.
    pub(super) fn incumbent(&self) -> &'a Incumbent<C, usize> {
        self.incumbent
    }

    /// Returns the adopted solution's option of `node`, without copying its
    /// assignment.
    fn option_of(&self, node: NodeId) -> Option<usize> {
        self.adopted.as_ref().map(|solution| solution.assignment[node.index()])
    }

    /// Offers `assignment` to the incumbent at its checked cost, and reports
    /// it to `observer` as a solution of `worker` if the incumbent accepted
    /// it and it is cheaper than every solution reported before. An
    /// equal-cost replacement is not an improvement.
    ///
    /// # Panics
    ///
    /// Panics if the checker rejects `assignment`, which would be a solver
    /// bug that could otherwise end the search on a wrong optimum.
    pub(crate) fn offer(&mut self, assignment: &Assignment, worker: WorkerId, observer: &mut impl SearchObserver<C>) {
        let cost = self.checked_cost(assignment);
        if self.incumbent.offer(cost.clone(), assignment) {
            self.report_solution(cost, assignment, worker, observer);
        }
    }

    /// Reports `assignment`, a solution of `cost` that the incumbent
    /// accepted, to `observer` as a solution of `worker` if it is cheaper
    /// than every solution reported before.
    pub(super) fn report_solution(
        &mut self,
        cost: C,
        assignment: &[usize],
        worker: WorkerId,
        observer: &mut impl SearchObserver<C>,
    ) {
        if cost < self.reported_cost {
            self.reported_cost = cost.clone();
            emit(observer, worker, SearchEventKind::Solution { cost, assignment });
        }
    }

    /// Offers `assignment` as [`offer`](Self::offer) does if the checker
    /// accepts it, and otherwise does nothing: an assignment that a
    /// component search assembled from parts may cost ∞.
    pub(super) fn offer_if_accepted(
        &mut self,
        assignment: &Assignment,
        worker: WorkerId,
        observer: &mut impl SearchObserver<C>,
    ) {
        if let Ok(cost) = self.instance.recompute_cost(assignment)
            && self.incumbent.offer(cost.clone(), assignment)
        {
            self.report_solution(cost, assignment, worker, observer);
        }
    }

    /// Offers a warm start, which is never reported as an improvement.
    ///
    /// # Panics
    ///
    /// Panics if the checker rejects `assignment`; the caller validates it.
    pub(crate) fn offer_warm_start(&mut self, assignment: &Assignment) {
        let cost = self.checked_cost(assignment);
        self.incumbent.offer(cost, assignment);
    }

    fn checked_cost(&self, assignment: &Assignment) -> C {
        self.instance
            .recompute_cost(assignment)
            .unwrap_or_else(|violation| panic!("search offered an assignment that the checker rejects: {violation}"))
    }
}

/// One search, with the services it reports to.
pub(super) struct Dfs<'s, 'a, C: ExactCost, S, O, K> {
    state: SearchState<'a, C, K>,
    view: &'s mut IncumbentView<'a, C>,
    observer: &'s mut O,
    order: S,
    setup: Setup,
    control: &'s Control<'s>,
    /// The search nodes that this search propagated, the root included.
    nodes: u64,
    /// The search nodes whose propagation failed below the root.
    failures: u64,
    /// The search nodes still open, the root first.
    stack: Vec<Frame<C>>,
    /// The lowest bound of a region that the search abandoned, or ∞.
    abandoned: C,
    /// The lowest bound of the regions that a frontier search holds outside
    /// the stack, or ∞.
    elsewhere: C,
    /// The bound that every branch's bound is raised to: the bound of the
    /// open node that the current dive restored, whose region holds every
    /// branch below it, or 0.
    floor: C,
    /// The highest lower bound reported, normalised.
    reported: Option<C>,
    /// The discrepancies of the path to the search node that propagates,
    /// counted from the root, or from the open node that the current dive
    /// restored.
    discrepancies: u64,
    /// A lower bound of the region of the search node that expands next, which
    /// its branches take: c₀ plus the clique slot at the stable search node
    /// that propagated last, or at the start of a component search, and 0
    /// before either. Inside a component the slot covers its nodes alone.
    slot_floor: C,
    /// The root's `slot_floor`, to which a restart returns and below which the
    /// bound of a split root never falls.
    root_slot_floor: C,
    /// How many regions the search abandoned, which tells a closed region
    /// from one with an abandoned part.
    abandonments: u64,
    /// The search's part in its solve's board, if it shares.
    sharing: Option<Sharing<'s, C>>,
    /// The component that the search explores alone, if it explores one.
    focus: Option<Focus<C>>,
    /// The counts of the root's components, if the root was split.
    components: Option<ComponentCounts>,
    /// The work space of the searches for components.
    component_search: ComponentSearch,
    /// Empty pruning scopes over every node, kept for the next component
    /// search.
    scopes: Vec<Bitset>,
    /// An option for every node, the work space of
    /// [`leaf_options`](Self::leaf_options).
    leaf_scratch: Vec<usize>,
    /// The lowest bound of the regions open or abandoned outside the
    /// component that the search explores, at every level of nested AND
    /// nodes around it, or ∞ ([`report_lower_bound`](Self::report_lower_bound)).
    outside: C,
    /// How many AND nodes below the root enclose the search node that
    /// propagates.
    nesting: u32,
    /// The nodes of the root's one component, which a search below an
    /// unsplit root splits ([`Setup::dds`]).
    root_region: Vec<NodeId>,
    /// The AND nodes below the root and their components.
    nested_splits: NestedSplits,
    /// The classes of interchangeable registers, once [`Setup::symmetry`]
    /// first needs them.
    register_classes: Option<RegisterClasses>,
    /// The options that [`Setup::symmetry`] removed.
    symmetric_removals: u64,
}

/// The component that a search explores alone ([`components`]): its
/// nodes, which solutions it offers, the length of the elimination stack at
/// its AND node, the clique slot over the components still unsearched beside
/// it, which adds to every bound of the search, and its best leaf so far.
struct Focus<C> {
    component: Component,
    offers: Offers,
    first_elimination: usize,
    rest: C,
    best: Option<ComponentLeaf<C>>,
}

/// A search's part in its solve's board (see the module documentation).
struct Sharing<'s, C> {
    board: &'s Board<SharedRemoval<C>>,
    /// Whether the search publishes the regions it closes on its spine.
    publishes: bool,
    /// How many board items the search has read.
    cursor: usize,
    /// The items read and not yet adopted, kept to reuse the allocation.
    news: Vec<SharedRemoval<C>>,
}

/// How exploration ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum End {
    /// A limit or the observer stopped the search before the root
    /// propagated.
    BeforeRoot,
    /// A limit or the observer stopped the search with regions still open.
    Stopped,
    /// Every region is closed or abandoned.
    Exhausted,
}

/// The propagated root of a search.
pub(super) struct Root {
    /// The root certificate, for a certified cost type and a stable root.
    pub(super) certificate: Option<Certificate>,
    /// The checkpoint of the root, below which the search never undoes.
    pub(super) checkpoint: Checkpoint,
    outcome: RootOutcome,
}

/// How far a dive may go: at most `backtracks` backtracks, `failures`
/// failed search nodes and `nodes` search nodes, and no path with more than
/// `discrepancies` discrepancies. A dive suspends at the first three limits,
/// but cuts each branch beyond the last one and goes on.
#[derive(Debug, Clone, Copy)]
pub(super) struct DiveLimit {
    backtracks: u64,
    failures: u64,
    nodes: u64,
    discrepancies: u64,
}

impl DiveLimit {
    /// A limit of `backtracks` backtracks.
    pub(super) fn backtracks(backtracks: u64) -> Self {
        Self {
            backtracks,
            failures: u64::MAX,
            nodes: u64::MAX,
            discrepancies: u64::MAX,
        }
    }

    /// A limit of `failures` failed search nodes.
    pub(super) fn failures(failures: u64) -> Self {
        Self {
            backtracks: u64::MAX,
            failures,
            nodes: u64::MAX,
            discrepancies: u64::MAX,
        }
    }

    /// This limit, with at most `nodes` search nodes as well.
    pub(super) fn with_nodes(self, nodes: u64) -> Self {
        Self { nodes, ..self }
    }

    /// This limit, with at most `discrepancies` discrepancies on a path as
    /// well.
    fn with_discrepancies(self, discrepancies: u64) -> Self {
        Self { discrepancies, ..self }
    }
}

/// How a dive ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DiveEnd {
    /// Every region on the stack is closed or abandoned.
    Exhausted,
    /// A limit or the observer stopped the search with regions still open.
    Stopped,
    /// The dive used its backtracks, and its next branch would be one more,
    /// or it used its failures, or its search nodes and its next branch
    /// would explore another. The stack is unchanged, ready for
    /// [`Dfs::suspend`] or [`Dfs::restart`].
    Suspended,
}

/// A search node on the stack.
struct Frame<C> {
    checkpoint: Checkpoint,
    /// How many decisions the path holds at this node.
    depth: usize,
    /// The branches still to explore, the next one last.
    branches: Vec<Branch<C>>,
    /// The lowest bound of the regions still open at the node's ancestors.
    ancestors_bound: C,
    /// The node's c₀ when it opened, normalised.
    constant: C,
    /// Whether a branch of the node has been explored, so that exploring
    /// another is a backtrack.
    has_explored: bool,
    /// Whether the node is on the spine of a publishing search: the root, or
    /// a node whose path holds only `Remove` decisions whose `Assign` sibling
    /// closed in this run.
    is_spine: bool,
    /// The `Assign` branch that left last, on a spine node or under
    /// [`Setup::symmetry`], whose region closes when the node's next branch
    /// leaves.
    closing: Option<Closing>,
}

/// An `Assign` branch whose region closes when the next branch of its node
/// leaves, unless the search abandoned a region after `abandonments`.
#[derive(Debug, Clone, Copy)]
struct Closing {
    node: NodeId,
    option: usize,
    abandonments: u64,
}

/// One branch of a search node, with the lower bound of its region in the
/// normalised scale and the discrepancies of the path through it.
#[derive(Debug, Clone, Copy)]
struct Branch<C> {
    decision: Decision,
    bound: C,
    discrepancies: u64,
}

impl<C: Cost> Frame<C> {
    /// Returns the lowest bound of the regions still open at this node and
    /// its ancestors.
    fn open_bound(&self) -> C {
        self.branches
            .iter()
            .map(|branch| branch.bound.clone())
            .fold(self.ancestors_bound.clone(), lower)
    }
}

impl<'s, 'a, C: ExactCost, S: NodeOrder, O: SearchObserver<C>, K: Observer<C>> Dfs<'s, 'a, C, S, O, K> {
    /// Returns the search of `instance` under `assumptions`, which has not
    /// propagated its root. The arguments are those of [`run`].
    #[expect(
        clippy::too_many_arguments,
        reason = "each argument is a separate service of the search; a struct would only regroup them"
    )]
    pub(super) fn new(
        instance: &'a Instance<C>,
        setup: Setup,
        order: S,
        assumptions: &[Decision],
        control: &'s Control<'s>,
        view: &'s mut IncumbentView<'a, C>,
        observer: &'s mut O,
        kernel: K,
    ) -> Self {
        let state = SearchState::with_observer(instance, setup.settings, setup.worker, kernel, assumptions);
        Self::with_state(state, setup, order, control, view, observer)
    }

    /// Returns the search of `state`, a stable state that becomes its root,
    /// or a new state whose root has not propagated. The other arguments are
    /// those of [`run`].
    pub(super) fn with_state(
        state: SearchState<'a, C, K>,
        setup: Setup,
        order: S,
        control: &'s Control<'s>,
        view: &'s mut IncumbentView<'a, C>,
        observer: &'s mut O,
    ) -> Self {
        Self {
            state,
            view,
            observer,
            order,
            setup,
            control,
            nodes: 0,
            failures: 0,
            stack: Vec::new(),
            abandoned: C::INFINITY,
            elsewhere: C::INFINITY,
            floor: C::ZERO,
            reported: None,
            discrepancies: 0,
            slot_floor: C::ZERO,
            root_slot_floor: C::ZERO,
            abandonments: 0,
            sharing: None,
            focus: None,
            components: None,
            component_search: ComponentSearch::default(),
            scopes: Vec::new(),
            leaf_scratch: Vec::new(),
            outside: C::INFINITY,
            nesting: 0,
            root_region: Vec::new(),
            nested_splits: NestedSplits::default(),
            register_classes: None,
            symmetric_removals: 0,
        }
    }

    /// Ends the search and returns its state, where the search left it.
    pub(super) fn into_state(self) -> SearchState<'a, C, K> {
        self.state
    }

    /// Has the search share closed regions through `board`, adopting what
    /// others publish, and publishing its own if `publishes`. A search that
    /// propagated its root no longer can.
    pub(super) fn share(&mut self, board: &'s Board<SharedRemoval<C>>, publishes: bool) {
        debug_assert!(self.nodes == 0, "a search shares from its start");
        self.sharing = Some(Sharing {
            board,
            publishes,
            cursor: 0,
            news: Vec::new(),
        });
    }
}

impl<C: ExactCost, S: NodeOrder, O: SearchObserver<C>, K: Observer<C>> Dfs<'_, '_, C, S, O, K> {
    /// Propagates the root to its fixpoint under the incumbent's bound,
    /// checkpoints it, and branches on it, offers its leaf or fails. Returns
    /// the root, or `None` if a limit or the observer stopped the search
    /// before the root propagated.
    ///
    /// The proof log mirrors the stack from the search events, so their
    /// order is a contract: `Open` pushes a frame, and `Close` or, when a
    /// dive is suspended, `Park` pops it, `Branch` comes after the undo to
    /// its frame's checkpoint, and `Fail` or `Leaf` ends a search node that
    /// does not open. [`suspend`](Self::suspend) gives each frame's `Suspend`
    /// events before its `Park`, and [`restart`](Self::restart) drops every
    /// frame with one `Restart`, before the root's `Open`.
    pub(super) fn start(&mut self) -> Option<Root> {
        let upper_bound = self.upper_bound();
        let root = self.propagate_root(upper_bound)?;
        self.branch_root(&root);
        Some(root)
    }

    /// Propagates the root to its fixpoint, pruning with `upper_bound`, at
    /// least the incumbent's bound, then stops RII if the setup runs it at
    /// the root only, then runs the alternating DAC passes, then
    /// the check of every pair of options, then VAC, then improving
    /// substitutions and then the selection and evaluation of the clique
    /// slot if the setup asks for them, and
    /// checkpoints it. Returns the root, or `None`
    /// if a limit or the observer stopped the search first, or a range
    /// fault stopped it ([`Control::stop_on_range_fault`]).
    ///
    /// Searches that propagate their roots under the same bound reach the
    /// same root, so each can replay the paths of the others.
    pub(super) fn propagate_root(&mut self, upper_bound: C) -> Option<Root> {
        if self.must_stop() {
            return None;
        }
        self.count_node();
        // The root always reaches its fixpoint, so it can be checkpointed and
        // gives the strongest root bound and certificate.
        let mut outcome = self
            .state
            .propagate(upper_bound.clone(), Stop::AtFixpoint)
            .expect("a new state takes any bound");
        if self.setup.rii_at_root_only {
            self.state.stop_degree_two();
        }
        if outcome == Outcome::Stable && self.setup.root_dac == RootDac::Alternating {
            outcome = self.alternate_dac_orders(upper_bound.clone());
        }
        if outcome == Outcome::Stable && self.setup.root_checks_every_pair {
            self.state.check_every_pair();
            outcome = self
                .state
                .propagate(upper_bound.clone(), Stop::AtFixpoint)
                .expect("the root's cutoff is `upper_bound`");
        }
        if outcome == Outcome::Stable && self.setup.vac.is_some() {
            outcome = C::enforce_vac(&mut self.state, upper_bound.clone(), Stop::AtFixpoint);
        }
        if outcome == Outcome::Stable && self.setup.subst {
            let incumbent = self.view.best();
            let (control, observer) = (&self.control, &self.observer);
            self.state
                .substitute(
                    incumbent.as_deref().map(|solution| solution.assignment.as_slice()),
                    || control.must_stop() || observer.is_stop_requested(),
                )
                .expect("the root is stable");
            outcome = self
                .state
                .propagate(upper_bound.clone(), Stop::AtFixpoint)
                .expect("the root's cutoff is `upper_bound`");
        }
        if outcome == Outcome::Stable && self.setup.lap {
            self.state.select_clique_slot().expect("the root is stable");
            outcome = self.evaluate_slot(upper_bound, Stop::AtFixpoint);
            self.root_slot_floor = self.slot_floor.clone();
        }
        let outcome = match outcome {
            Outcome::Stable => RootOutcome::Stable,
            Outcome::Failed { .. } => RootOutcome::Failed,
            // Only a range fault ends propagation to the fixpoint early.
            Outcome::Partial => {
                self.pass_on_range_fault(outcome);
                return None;
            }
        };
        self.observer.observe_root(outcome);
        // A failed root can hold a c₀ beyond the incumbent, whose options it
        // pruned, so only a stable root's certificate bounds the optimum.
        let scale = self.setup.vac.map(|vac| vac.scale);
        let certificate = (outcome == RootOutcome::Stable)
            .then(|| C::root_certificate(self.state.graph(), self.state.clique_slot()))
            .flatten()
            .map(|certificate| certificate.scaled_by(scale));
        if outcome == RootOutcome::Stable {
            // The certificate holds the root baseline, and search never
            // undoes past the root, so its history goes before the root
            // checkpoint.
            self.state
                .drop_root_history()
                .expect("a stable root holds only its assumptions");
        }
        let checkpoint = self.state.checkpoint().expect("a propagated root takes a checkpoint");
        Some(Root {
            certificate,
            checkpoint,
            outcome,
        })
    }

    /// Propagates the stable root in rounds, each to the fixpoint in
    /// descending and then in ascending DAC order, while a round raises c₀
    /// by more than 0.5% of the raised value ([`RootDac::Alternating`]), and
    /// returns how the last propagation ended. The rounds prune with
    /// `upper_bound`, as the root's first propagation did.
    fn alternate_dac_orders(&mut self, upper_bound: C) -> Outcome {
        loop {
            let before = self.state.graph().constant();
            for order in [DacOrder::Descending, DacOrder::Ascending] {
                self.state.set_dac_order(order);
                let outcome = self
                    .state
                    .propagate(upper_bound.clone(), Stop::AtFixpoint)
                    .expect("the root's cutoff is `upper_bound`");
                if outcome != Outcome::Stable {
                    return outcome;
                }
            }
            if !C::rises_enough(before, self.state.graph().constant()) {
                return Outcome::Stable;
            }
        }
    }

    /// Branches on the propagated `root`, offers its leaf or fails, and
    /// reports the lower bound. With [`Setup::bucket_elimination`], a stable
    /// root that would branch tries bucket elimination first. The state must
    /// still be at the root.
    pub(super) fn branch_root(&mut self, root: &Root) {
        match root.outcome {
            RootOutcome::Stable if self.setup.bucket_elimination && self.would_branch() => {
                if !self.solve_root_by_buckets() {
                    self.expand(self.publishes());
                }
            }
            RootOutcome::Stable => self.expand(self.publishes()),
            RootOutcome::Failed => self.emit_fail(),
        }
        self.report_lower_bound();
    }

    /// Returns whether the search publishes the regions it closes, which
    /// makes the root a spine node.
    fn publishes(&self) -> bool {
        self.sharing.as_ref().is_some_and(|sharing| sharing.publishes)
    }

    /// Returns whether [`expand`](Self::expand) would branch: whether some
    /// node that no reduction eliminated has more than one live option.
    fn would_branch(&self) -> bool {
        let graph = self.state.graph();
        (0..graph.node_count())
            .map(NodeId::new)
            .any(|node| !graph.is_eliminated(node) && graph.domain(node).count() > 1)
    }

    /// Solves the stable root's residual problem by bucket elimination, and
    /// offers its optimum and ends the root with `Leaf` if it is cheaper than
    /// the incumbent, or ends the root with `Fail` if it is not or there is
    /// none. Returns whether it ended the root: not if the residual problem
    /// is too wide, its sums could leave the range of a lexicographic
    /// component or the elimination stopped.
    fn solve_root_by_buckets(&mut self) -> bool {
        let (control, observer) = (&self.control, &self.observer);
        let buckets = self
            .state
            .solve_by_buckets(DFS_BUCKET_LIMITS, || {
                control.must_stop() || observer.is_stop_requested()
            })
            .expect("the root is stable");
        match buckets {
            Buckets::TooWide | Buckets::OutOfRange | Buckets::Stopped => return false,
            Buckets::Infeasible => self.emit_fail(),
            // The root pruned with at most this bound, so an optimum at or
            // above it leaves the incumbent optimal.
            Buckets::Solved { assignment, value } if value < self.upper_bound() => self.end_at_leaf(&assignment),
            Buckets::Solved { .. } => self.emit_fail(),
        }
        true
    }

    /// Searches `component` of the stable state alone under `budget`, the
    /// normalised strict bound of its AND node, offering what `offers` asks
    /// for, and returns its outcome, whose costs leave out `rest`. `rest` is
    /// the clique slot over the components still unsearched beside it, which
    /// the state's c₀ does not hold, so the component has only the budget less
    /// `rest`. `first_elimination` is the length of the elimination stack at
    /// the AND node. The search keeps the pruning scope at the component, and
    /// caps the upper bound at what the component may cost and then at each
    /// leaf's c₀. The regions open or abandoned around the AND node join
    /// [`outside`](Self::outside) meanwhile. It leaves the state where the
    /// search ended, for the caller to undo, and the cap, the stack, the
    /// abandoned bound, the focus, the scope, the slot's floor and `outside`
    /// as it found them. It never stops the solve.
    pub(super) fn search_component(
        &mut self,
        component: &Component,
        offers: Offers,
        budget: C,
        rest: C,
        first_elimination: usize,
    ) -> ComponentOutcome<C> {
        let budget = lower(budget, self.upper_bound()).minus(rest.clone());
        let own_slot = self.slot_within(&component.members);
        let floor = self.state.graph().constant().plus(own_slot);
        let outer_slot_floor = std::mem::replace(&mut self.slot_floor, floor);
        let outer_stack = std::mem::take(&mut self.stack);
        let outer_abandoned = std::mem::replace(&mut self.abandoned, C::INFINITY);
        let around = outer_stack.last().map_or(outer_abandoned.clone(), |frame| {
            lower(frame.open_bound(), outer_abandoned.clone())
        });
        let outer_outside = self.outside.clone();
        self.outside = lower(outer_outside.clone(), around);
        let scope = self.take_scope(&component.members);
        let outer_scope = self.state.set_pruning_scope(Some(scope));
        let outer_cap = self.view.set_cap(budget.clone());
        let outer_focus = self.focus.replace(Focus {
            component: component.clone(),
            offers,
            first_elimination,
            rest,
            best: None,
        });
        self.expand(false);
        let end = self.dive(DiveLimit::failures(u64::MAX));
        debug_assert_ne!(end, DiveEnd::Suspended, "a dive without limits never suspends");
        let best = std::mem::replace(&mut self.focus, outer_focus)
            .expect("the focus stays until the component ends")
            .best;
        self.view.refresh();
        let outcome = if end == DiveEnd::Exhausted && self.abandoned.is_infinite() {
            self.view.set_cap(budget);
            let upper_bound = self.view.upper_bound();
            match best {
                Some(leaf) if leaf.constant < upper_bound => ComponentOutcome::Optimal { leaf },
                None if upper_bound.is_infinite() => ComponentOutcome::Infeasible,
                Some(_) | None => ComponentOutcome::Cutoff,
            }
        } else {
            // Under the cap at the best leaf's c₀, which bounds the explored
            // regions.
            let bound = self.frontier_bound();
            ComponentOutcome::Interrupted { bound, best }
        };
        self.view.set_cap(outer_cap);
        self.stack = outer_stack;
        self.abandoned = outer_abandoned;
        self.outside = outer_outside;
        self.slot_floor = outer_slot_floor;
        if let Some(scope) = self.state.set_pruning_scope(outer_scope) {
            self.release_scope(scope, &component.members);
        }
        outcome
    }

    /// Returns the clique slot of the stable state over `members` alone, a
    /// lower bound of what they add to c₀, or 0 without [`Setup::lap`].
    fn slot_within(&mut self, members: &[NodeId]) -> C {
        if !self.setup.lap {
            return C::ZERO;
        }
        let scope = self.take_scope(members);
        let slot = self.state.clique_slot_within(&scope);
        self.release_scope(scope, members);
        slot
    }

    /// Returns the set of `members` over every node of the graph, taking
    /// the set from the search's pool of empty scopes if it holds one.
    fn take_scope(&mut self, members: &[NodeId]) -> Bitset {
        let node_count = self.state.graph().node_count();
        let mut scope = self.scopes.pop().unwrap_or_else(|| Bitset::new(node_count));
        for node in members {
            scope.insert(node.index());
        }
        scope
    }

    /// Empties `scope`, the set of `members`, and keeps it in the pool.
    fn release_scope(&mut self, mut scope: Bitset, members: &[NodeId]) {
        for node in members {
            scope.remove(node.index());
        }
        self.scopes.push(scope);
    }

    /// Counts `outcome` among the proved components if it is proved.
    fn count_proved(&mut self, outcome: &ComponentOutcome<C>) {
        if outcome.is_proved()
            && let Some(counts) = &mut self.components
        {
            counts.proved += 1;
        }
    }

    /// Searches `components` one after the other on the search's state
    /// under `budget`, the AND node's normalised strict bound, and composes
    /// their outcomes. Each optimal component but the last is fixed at its
    /// best leaf by decisions, propagated under the incumbent's bound as a
    /// search node, before the next one starts, so c₀ carries its cost into
    /// the next budget. Any other outcome ends the step: infeasible, cutoff,
    /// or a failed fixing close it, and an interrupted component interrupts
    /// it with its bound, as a limit or a request to stop before a fixing
    /// does with the leaf's c₀, each with the clique slot over the later
    /// components added.
    ///
    /// At the root the components offer completed solutions and count among
    /// the proved ones. Below it they offer nothing: once every component
    /// but the last is fixed, the last one's best leaf, from an optimal or
    /// an interrupted search, completes a leaf of the AND node's region,
    /// which goes to the enclosing leaf path
    /// ([`end_at_composed_leaf`](Self::end_at_composed_leaf)). Leaves the
    /// state as it found it.
    fn solve_components_in_turn(&mut self, components: &[Component], budget: C) -> AndEnd<C> {
        let is_root = self.nesting == 0;
        let start = self.state.checkpoint().expect("the AND node is stable");
        let first_elimination = self.state.graph().eliminations().len();
        let mut fixed: Option<Checkpoint> = None;
        let mut end = AndEnd::Closed;
        for (index, component) in components.iter().enumerate() {
            let is_last = index + 1 == components.len();
            let later: Vec<NodeId> = components[index + 1..]
                .iter()
                .flat_map(|later| later.members.iter().copied())
                .collect();
            // The last fixing may have moved cost of the later components
            // into c₀, so their slot is taken anew.
            let rest = self.slot_within(&later);
            let offers = if is_root {
                Offers::Completed { later }
            } else {
                Offers::Never
            };
            let outcome = self.search_component(component, offers, budget.clone(), rest.clone(), first_elimination);
            if is_root {
                self.count_proved(&outcome);
            }
            self.state
                .undo_to(fixed.as_ref().unwrap_or(&start))
                .expect("the component searches never undo past the AND node");
            match outcome {
                ComponentOutcome::Infeasible | ComponentOutcome::Cutoff => break,
                ComponentOutcome::Interrupted { bound, best } => {
                    if is_last
                        && !is_root
                        && let Some(leaf) = best
                    {
                        self.end_at_composed_leaf(component, &leaf);
                    }
                    end = AndEnd::Interrupted {
                        bound: bound.plus(rest),
                    };
                    break;
                }
                ComponentOutcome::Optimal { leaf } if is_last => {
                    if !is_root {
                        self.end_at_composed_leaf(component, &leaf);
                    }
                }
                // Fixing the component propagates, which counts a search
                // node, so the limits are checked first.
                ComponentOutcome::Optimal { leaf } if self.must_stop() => {
                    end = AndEnd::Interrupted {
                        bound: leaf.constant.plus(rest),
                    };
                    break;
                }
                ComponentOutcome::Optimal { leaf } => {
                    self.assign_leaf(component, &leaf);
                    match self.propagate(Stop::AtFixpoint) {
                        Outcome::Stable => {
                            fixed = Some(self.state.checkpoint().expect("a stable state takes a checkpoint"))
                        }
                        Outcome::Failed { .. } => break,
                        // Only a range fault ends propagation to the
                        // fixpoint early.
                        Outcome::Partial => {
                            end = AndEnd::Interrupted {
                                bound: leaf.constant.plus(rest),
                            };
                            break;
                        }
                    }
                }
            }
        }
        self.state
            .undo_to(&start)
            .expect("the AND node's checkpoint stays valid");
        end
    }

    /// Assigns each member of `component` that no reduction eliminated its
    /// option at `leaf`, without propagating.
    fn assign_leaf(&mut self, component: &Component, leaf: &ComponentLeaf<C>) {
        for (&node, &option) in component.members.iter().zip(&leaf.options) {
            if !self.state.graph().is_eliminated(node) {
                self.state
                    .apply(Decision::Assign { node, option })
                    .expect("a leaf's options are live where its search started");
            }
        }
    }

    /// Ends the region of an AND node below the root at the leaf that the
    /// components fixed so far and `leaf`, the best leaf of the last one,
    /// `component`, make up, and whose c₀ is `leaf`'s. It assigns the last
    /// component's options without propagating, which would count a search
    /// node beyond the limits, and runs the leaf path of the search around:
    /// a component search records the leaf as its best, and an unfocused
    /// search offers its completion to the checker and the incumbent.
    fn end_at_composed_leaf(&mut self, component: &Component, leaf: &ComponentLeaf<C>) {
        self.assign_leaf(component, leaf);
        if self.focus.is_some() {
            self.end_at_component_leaf(leaf.constant.clone());
        } else {
            self.offer_leaf();
        }
    }

    /// Splits the region of the stable search node into components if
    /// [`Setup::dds`] asks for it, fewer than [`MAX_NESTING`] AND nodes
    /// enclose the node and its region falls apart, and otherwise expands
    /// it as [`expand`](Self::expand) does, as a spine node if `is_spine`.
    fn split_or_expand(&mut self, is_spine: bool) {
        let splits = self.setup.dds && self.nesting < MAX_NESTING && self.split_region();
        if !splits {
            self.expand(is_spine);
        }
    }

    /// Splits the region of the stable search node, the focused component's
    /// members or the root's one component, into the components that hold
    /// a node with more than one live option, and returns whether there
    /// were two or more. Then the node is an AND node: its components,
    /// ordered as at the root, are searched in turn under the incumbent's
    /// bound adopted now ([`solve_components_in_turn`]), and an interrupted
    /// step abandons the node's region with its bound.
    ///
    /// [`solve_components_in_turn`]: Self::solve_components_in_turn
    fn split_region(&mut self) -> bool {
        let graph = self.state.graph();
        let region = self
            .focus
            .as_ref()
            .map_or(&self.root_region, |focus| &focus.component.members);
        if self.component_search.search(graph, region) < 2 {
            return false;
        }
        let mut components = self.component_search.components(graph);
        let candidates = components
            .iter()
            .flat_map(|component| component.members.iter().copied())
            .filter(|&node| graph.domain(node).count() > 1);
        let first = self
            .order
            .select(graph, candidates)
            .expect("a component has a branching node");
        components::put_first(&mut components, first);
        self.nested_splits.and_nodes += 1;
        self.nested_splits.components += components.len() as u64;
        let budget = self.upper_bound();
        self.nesting += 1;
        let end = self.solve_components_in_turn(&components, budget);
        self.nesting -= 1;
        if let AndEnd::Interrupted { bound } = end {
            self.abandon(bound);
        }
        true
    }

    /// Explores from the stack until every region on it is closed or
    /// abandoned, a limit or the observer stops the search, the next branch
    /// would be a backtrack beyond those that `limit` allows or a search node
    /// beyond those it allows, or the dive's failures reached its limit.
    /// Branches with more discrepancies than `limit` allows are cut.
    ///
    /// A backtrack is the exploration of a branch of a search node that has
    /// already explored one. A branch that the incumbent's bound prunes or
    /// the discrepancy limit cuts is not explored, and so is not a backtrack
    /// (Allouche et al. 2015).
    pub(super) fn dive(&mut self, limit: DiveLimit) -> DiveEnd {
        let mut backtracks = 0;
        let first_failure = self.failures;
        let first_node = self.nodes;
        while self.close_exhausted_frames() {
            // Checked before a branch leaves its frame, so that a stopped
            // search keeps it in the frontier.
            if self.must_stop() {
                return DiveEnd::Stopped;
            }
            if self.failures - first_failure >= limit.failures {
                return DiveEnd::Suspended;
            }
            let frame = self.stack.last_mut().expect("a frame remains");
            let branch = frame.branches.pop().expect("the top frame has a branch left");
            let has_closed_sibling = self.open_region(branch.clone());
            if self.is_pruned(branch.bound.clone()) || self.is_covered(branch.decision) {
                self.emit_prune(branch);
            } else if branch.discrepancies > limit.discrepancies {
                self.cut(branch);
            } else {
                let is_out_of_nodes = self.nodes - first_node >= limit.nodes;
                let frame = self.stack.last_mut().expect("a frame remains");
                let is_out_of_backtracks = frame.has_explored && backtracks == limit.backtracks;
                if is_out_of_nodes || is_out_of_backtracks {
                    frame.closing = None;
                    frame.branches.push(branch);
                    return DiveEnd::Suspended;
                }
                if frame.has_explored {
                    backtracks += 1;
                }
                frame.has_explored = true;
                self.explore(branch, has_closed_sibling);
            }
            self.report_lower_bound();
        }
        DiveEnd::Exhausted
    }

    /// Empties the stack after a suspended dive, and passes each branch still
    /// open to `each`, the frames from the top and each frame's branches
    /// with the next one to explore last. Each branch leaves with `Suspend`,
    /// and then its frame with `Park` rather than `Close`, since its region
    /// is not closed.
    pub(super) fn suspend(&mut self, mut each: impl FnMut(Opened<Decision, C>)) {
        let upper_bound = self.view.upper_bound();
        while let Some(frame) = self.stack.pop() {
            let path = &self.state.path()[..frame.depth];
            let constant = frame.constant;
            for branch in frame.branches {
                emit(
                    self.observer,
                    self.setup.worker,
                    SearchEventKind::Suspend {
                        path,
                        decision: branch.decision,
                        bound: branch.bound.clone(),
                        constant: constant.clone(),
                        upper_bound: upper_bound.clone(),
                    },
                );
                each(Opened {
                    depth: frame.depth,
                    decision: branch.decision,
                    bound: branch.bound,
                });
            }
            emit(
                self.observer,
                self.setup.worker,
                SearchEventKind::Park {
                    path,
                    constant,
                    upper_bound: upper_bound.clone(),
                },
            );
        }
    }

    /// Abandons every node on the stack of a suspended dive and opens the
    /// root again, whose checkpoint is `root`. The regions abandoned before
    /// lie in the new run's tree, so they no longer weaken its result. If the
    /// search adopted restrictions that the root lacks, the root propagates
    /// again under them first, and a range fault there abandons the root's
    /// region.
    pub(super) fn restart(&mut self, root: &Checkpoint) {
        emit(self.observer, self.setup.worker, SearchEventKind::Restart);
        self.stack.clear();
        self.abandoned = C::INFINITY;
        self.discrepancies = 0;
        self.slot_floor = self.root_slot_floor.clone();
        self.state
            .undo_to(root)
            .expect("search never undoes past the root, so its checkpoint stays valid");
        self.take_in_shared();
        if !self.state.has_pending_restrictions() {
            self.expand(self.publishes());
        } else {
            let bound = self.state.graph().constant();
            match self.propagate(Stop::AtFixpoint) {
                Outcome::Stable => self.expand(self.publishes()),
                Outcome::Failed { .. } => self.emit_fail(),
                // Only a range fault ends propagation to the fixpoint early.
                Outcome::Partial => self.abandon(bound),
            }
        }
        self.report_lower_bound();
    }

    /// Rebuilds the open node at `path`, whose region has lower bound
    /// `bound`, by batched replay from `root`, the root's checkpoint, and
    /// counts it as a search node. The stack must be empty. The node then
    /// branches, offers its leaf or fails like an explored branch, or its
    /// region is abandoned if propagation stops.
    ///
    /// Replay may reach a weaker c₀ than the stored bound, and the larger of
    /// the two holds, so it becomes the floor of
    /// every branch below.
    pub(super) fn restore(&mut self, root: &Checkpoint, path: &[Decision], bound: C) {
        debug_assert!(self.stack.is_empty(), "a restore starts a new dive");
        let (&decision, prefix) = path.split_last().expect("an open node is below the root");
        self.view.refresh();
        let upper_bound = self.view.upper_bound();
        emit(
            self.observer,
            self.setup.worker,
            SearchEventKind::Restore {
                path: prefix,
                decision,
                bound: bound.clone(),
                upper_bound,
            },
        );
        // Undoing to the root also discards a partial state, which replay
        // refuses, and the checkpoints of the last dive.
        self.state
            .undo_to(root)
            .expect("search never undoes past the root, so its checkpoint stays valid");
        self.count_node();
        self.take_in_shared();
        let outcome = self
            .state
            .replay(path, self.view.upper_bound(), self.setup.stop)
            .expect("an open path starts at the root and decides live nodes, under a cutoff that only tightens");
        self.pass_on_range_fault(outcome);
        match outcome {
            Outcome::Stable => {
                self.floor = higher(bound, self.state.graph().constant());
                self.discrepancies = 0;
                self.expand(false);
            }
            Outcome::Failed { blamed } => self.record_failure(decision, blamed),
            Outcome::Partial => self.abandon(bound),
        }
    }

    /// Emits `Discard` for the open node at `path`, whose `bound` reached the
    /// pruning top.
    pub(super) fn discard(&mut self, path: &[Decision], bound: C) {
        let (&decision, prefix) = path.split_last().expect("an open node is below the root");
        let upper_bound = self.view.upper_bound();
        emit(
            self.observer,
            self.setup.worker,
            SearchEventKind::Discard {
                path: prefix,
                decision,
                bound,
                upper_bound,
            },
        );
    }

    /// Exchanges the search's ordering with `order`, so that one search can
    /// explore with the orderings of several tasks in turn.
    pub(super) fn swap_order(&mut self, order: &mut S) {
        std::mem::swap(&mut self.order, order);
    }

    /// Sets the lowest bound of the regions held outside the stack.
    pub(super) fn set_elsewhere(&mut self, bound: C) {
        self.elsewhere = bound;
    }

    /// Returns the decisions of the current search node after the
    /// assumptions.
    pub(super) fn path(&self) -> &[Decision] {
        self.state.path()
    }

    /// Returns how many decisions lead to the deepest search node on the
    /// stack, or `None` if the stack is empty.
    pub(super) fn open_depth(&self) -> Option<usize> {
        self.stack.last().map(|frame| frame.depth)
    }

    /// Returns the search nodes propagated so far, the root included.
    pub(super) fn nodes(&self) -> u64 {
        self.nodes
    }

    /// Returns the lowest bound of the regions abandoned since the last call,
    /// or ∞, and forgets them.
    pub(super) fn take_abandoned(&mut self) -> C {
        std::mem::replace(&mut self.abandoned, C::INFINITY)
    }

    /// Returns the incumbent's bound, normalised, adopted now: at most every
    /// bound that the search has pruned with.
    pub(super) fn upper_bound(&mut self) -> C {
        self.view.refresh();
        self.view.upper_bound()
    }

    /// Pops the frames on top of the stack that have no branch left, and
    /// returns whether a frame remains.
    fn close_exhausted_frames(&mut self) -> bool {
        while let Some(frame) = self.stack.last() {
            if !frame.branches.is_empty() {
                return true;
            }
            let path = &self.state.path()[..frame.depth];
            let constant = frame.constant.clone();
            let upper_bound = self.view.upper_bound();
            emit(
                self.observer,
                self.setup.worker,
                SearchEventKind::Close {
                    path,
                    constant,
                    upper_bound,
                },
            );
            self.stack.pop();
        }
        false
    }

    /// Reports `branch` of the top frame as pruned by the incumbent's bound or
    /// covered by an adopted restriction.
    fn emit_prune(&mut self, branch: Branch<C>) {
        let frame = self.stack.last().expect("a frame remains");
        let path = &self.state.path()[..frame.depth];
        let constant = frame.constant.clone();
        let upper_bound = self.view.upper_bound();
        emit(
            self.observer,
            self.setup.worker,
            SearchEventKind::Prune {
                path,
                decision: branch.decision,
                bound: branch.bound,
                constant,
                upper_bound,
            },
        );
    }

    /// Leaves `branch` of the top frame unexplored, since its path has more
    /// discrepancies than the dive allows, and abandons its region.
    fn cut(&mut self, branch: Branch<C>) {
        self.abandon(branch.bound.clone());
        let frame = self.stack.last().expect("a frame remains");
        let path = &self.state.path()[..frame.depth];
        emit(
            self.observer,
            self.setup.worker,
            SearchEventKind::Cut {
                path,
                decision: branch.decision,
                bound: branch.bound,
            },
        );
    }

    /// Explores `branch` of the top frame, a `Remove` whose `Assign` sibling
    /// closed cleanly if `has_closed_sibling`. Its search node is then on
    /// the spine if the frame is, and under [`Setup::symmetry`] it removes
    /// the options interchangeable with the sibling's too. A failed branch
    /// is reported to the ordering; an abandoned one is not.
    fn explore(&mut self, branch: Branch<C>, has_closed_sibling: bool) {
        self.discrepancies = branch.discrepancies;
        let frame = self.stack.last().expect("a frame remains");
        let is_spine = frame.is_spine && has_closed_sibling;
        self.state
            .undo_to(&frame.checkpoint)
            .expect("the checkpoint of a frame on the stack is valid");
        let path = self.state.path();
        let decision = branch.decision;
        let constant = self.state.graph().constant();
        let upper_bound = self.view.upper_bound();
        emit(
            self.observer,
            self.setup.worker,
            SearchEventKind::Branch {
                path,
                decision,
                bound: branch.bound.clone(),
                constant,
                upper_bound,
            },
        );
        self.state
            .apply(decision)
            .expect("a stable state takes a decision on a live node");
        if has_closed_sibling
            && self.setup.symmetry
            && let Decision::Remove { node, option } = decision
        {
            self.remove_symmetric(node, option);
        }
        match self.propagate(self.setup.stop) {
            Outcome::Stable => self.split_or_expand(is_spine),
            Outcome::Failed { blamed } => self.record_failure(decision, blamed),
            Outcome::Partial => self.abandon(branch.bound),
        }
    }

    /// Removes from `node` every live partner of `option` that no `Assign`
    /// on the path uses ([`RegisterClasses::unassigned_partners`]), after the
    /// path removed `option` and its `Assign` closed cleanly. Each removal is
    /// a decision of the path, left for the next propagation. Finds the
    /// fragments on the first call.
    fn remove_symmetric(&mut self, node: NodeId, option: usize) {
        let instance = self.view.instance();
        let partners = self
            .register_classes
            .get_or_insert_with(|| RegisterClasses::find(instance, self.state.assumptions()))
            .unassigned_partners(instance, self.state.path(), node, option);
        for partner in partners {
            if !self.state.graph().domain(node).contains(partner) {
                continue;
            }
            self.state
                .apply(Decision::Remove { node, option: partner })
                .expect("the node of a decision just applied is live");
            self.symmetric_removals += 1;
        }
    }

    /// Returns what register symmetry did, under [`Setup::symmetry`].
    fn symmetry_counts(&self) -> Option<SymmetryCounts> {
        self.setup.symmetry.then(|| SymmetryCounts {
            removals: self.symmetric_removals,
            classes: self.register_classes.as_ref().map(RegisterClasses::summary),
        })
    }

    /// Abandons a region with lower bound `bound`, which then joins the
    /// lower bound, and counts it.
    fn abandon(&mut self, bound: C) {
        self.abandonments += 1;
        self.abandoned = lower(self.abandoned.clone(), bound);
    }

    /// Reports the failure of the search node that `decision` led to, blamed
    /// on `blamed`, to the ordering and the observer.
    fn record_failure(&mut self, decision: Decision, blamed: Option<GraphEdge>) {
        let failure = Failure {
            node: decision.node(),
            blamed,
        };
        self.order.record_failure(self.state.graph(), failure);
        self.failures += 1;
        self.emit_fail();
    }

    /// Counts a search node and propagates it under `stop`, pruning with the
    /// incumbent's bound adopted just before, together with the board's
    /// news ([`take_in_shared`](Self::take_in_shared)), then enforces VAC if the node
    /// ends stable within the setup's VAC depth, and evaluates the clique
    /// slot if it is still stable. A range fault ends it partial and stops
    /// every worker ([`Control::stop_on_range_fault`]).
    fn propagate(&mut self, stop: Stop) -> Outcome {
        self.count_node();
        self.take_in_shared();
        let upper_bound = self.view.upper_bound();
        let mut outcome = self
            .state
            .propagate(upper_bound.clone(), stop)
            .expect("the incumbent's bound never rises above the cutoff");
        if outcome == Outcome::Stable && self.is_within_vac_depth() {
            outcome = C::enforce_vac(&mut self.state, upper_bound.clone(), stop);
        }
        if outcome == Outcome::Stable && self.setup.lap {
            outcome = self.evaluate_slot(upper_bound, stop);
        }
        self.pass_on_range_fault(outcome);
        outcome
    }

    /// Passes the range fault of the state's graph, if a partial `outcome`
    /// comes from one, to the control, which stops every worker.
    fn pass_on_range_fault(&self, outcome: Outcome) {
        if outcome == Outcome::Partial
            && let Some(fault) = self.state.graph().range_fault()
        {
            self.control.stop_on_range_fault(fault);
        }
    }

    /// Evaluates the clique slot on the stable state with `upper_bound`,
    /// propagating under `stop` after forced-pair removals, and keeps c₀
    /// plus the slot as the floor of the node's branches if it stays stable.
    fn evaluate_slot(&mut self, upper_bound: C, stop: Stop) -> Outcome {
        let outcome = self
            .state
            .evaluate_clique_slot(upper_bound, stop)
            .expect("the slot is evaluated on a stable state under its own cutoff");
        match outcome {
            SlotOutcome::Stable { floor } => {
                self.slot_floor = floor;
                Outcome::Stable
            }
            SlotOutcome::Failed { blamed } => Outcome::Failed { blamed },
            SlotOutcome::Partial => Outcome::Partial,
        }
    }

    /// Whether the search node in the state lies within the setup's VAC
    /// depth, counted in decisions after the assumptions.
    fn is_within_vac_depth(&self) -> bool {
        self.setup
            .vac
            .is_some_and(|vac| u32::try_from(self.state.path().len()).is_ok_and(|depth| depth <= vac.depth))
    }

    /// Branches on the node that the ordering picks in the stable state, as a
    /// spine node if `is_spine`, or completes and offers its solution if
    /// every node is decided.
    ///
    /// A search that explores one component branches only on its nodes, and
    /// ends at a leaf of the component ([`end_at_component_leaf`]).
    ///
    /// [`end_at_component_leaf`]: Self::end_at_component_leaf
    fn expand(&mut self, is_spine: bool) {
        let graph = self.state.graph();
        let is_candidate = |node: &NodeId| !graph.is_eliminated(*node) && graph.domain(*node).count() > 1;
        let selected = match &self.focus {
            Some(focus) => {
                let candidates = focus.component.members.iter().copied().filter(is_candidate);
                self.order.select(graph, candidates)
            }
            None => {
                let candidates = (0..graph.node_count()).map(NodeId::new).filter(is_candidate);
                self.order.select(graph, candidates)
            }
        };
        let Some(node) = selected else {
            if self.focus.is_some() {
                self.end_at_component_leaf(self.state.graph().constant());
            } else {
                self.offer_leaf();
            }
            return;
        };
        let branches = self.branches(node);
        let checkpoint = self.state.checkpoint().expect("a stable state takes a checkpoint");
        let ancestors_bound = self.stack.last().map_or(C::INFINITY, Frame::open_bound);
        let constant = self.state.graph().constant();
        self.stack.push(Frame {
            checkpoint,
            depth: self.state.path().len(),
            branches,
            ancestors_bound,
            constant: constant.clone(),
            has_explored: false,
            is_spine,
            closing: None,
        });
        let path = self.state.path();
        let upper_bound = self.view.upper_bound();
        emit(
            self.observer,
            self.setup.worker,
            SearchEventKind::Open {
                path,
                node,
                constant,
                upper_bound,
            },
        );
    }

    /// Returns the branches on `node`, the first to explore last, with bounds
    /// raised to the floor and the slot's floor, and the discrepancies of
    /// their paths. Values come
    /// in order: the incumbent's option first, then by child bound.
    fn branches(&self, node: NodeId) -> Vec<Branch<C>> {
        let preferred = self.view.option_of(node);
        let mut values: Vec<(usize, C)> = self
            .state
            .graph()
            .domain(node)
            .iter()
            .map(|option| (option, self.state.child_bound(node, option)))
            .collect();
        // The sort is stable and the domain ascending, so ties keep the lower
        // option first.
        values.sort_by(|(option, bound), (other, other_bound)| {
            let is_other = |option| Some(option) != preferred;
            is_other(*option).cmp(&is_other(*other)).then_with(|| {
                bound
                    .partial_cmp(other_bound)
                    .expect("child bounds are comparable costs")
            })
        });
        // The branch to the value at `position` departs from the value order
        // that many times.
        let discrepancies = |position: usize| self.discrepancies.saturating_add(position as u64);
        let floor = higher(self.floor.clone(), self.slot_floor.clone());
        let assign = |position: usize, (option, bound): &(usize, C)| Branch {
            decision: Decision::Assign { node, option: *option },
            bound: higher(bound.clone(), floor.clone()),
            discrepancies: discrepancies(position),
        };
        match self.setup.branching {
            Branching::DWay => values
                .iter()
                .enumerate()
                .rev()
                .map(|(position, value)| assign(position, value))
                .collect(),
            Branching::Binary => {
                let (first, rest) = values.split_first().expect("a branching node has live options");
                let remove = Branch {
                    decision: Decision::Remove { node, option: first.0 },
                    bound: higher(
                        rest.iter().map(|(_, bound)| bound.clone()).fold(C::INFINITY, lower),
                        floor.clone(),
                    ),
                    discrepancies: discrepancies(1),
                };
                vec![remove, assign(0, first)]
            }
        }
    }

    /// Completes the leaf's assignment by backpropagation and offers it.
    fn offer_leaf(&mut self) {
        let assignment = self.completion(std::iter::empty());
        self.end_at_leaf(&assignment);
    }

    /// Returns the assignment that takes each live node's option in
    /// `options`, if it is a live option of a node that no reduction
    /// eliminated, and otherwise its first live option, completed by
    /// backpropagation.
    fn completion(&self, options: impl IntoIterator<Item = (NodeId, usize)>) -> Assignment {
        let graph = self.state.graph();
        let mut assignment: Vec<usize> = (0..graph.node_count())
            .map(|node| {
                let mut options = graph.domain(NodeId::new(node)).iter();
                options.next().expect("a stable state leaves every node a live option")
            })
            .collect();
        for (node, option) in options {
            if !graph.is_eliminated(node) && graph.domain(node).contains(option) {
                assignment[node.index()] = option;
            }
        }
        graph.backpropagate(&mut assignment);
        assignment
    }

    /// Offers `assignment`, a solution within the current domains, and ends
    /// the search node with `Leaf`.
    fn end_at_leaf(&mut self, assignment: &Assignment) {
        self.view.offer(assignment, self.setup.worker, self.observer);
        self.view.refresh();
        self.emit_leaf();
    }

    /// Records the leaf of the focused component, whose c₀ is `constant`, as
    /// its best, since the search reaches only leaves cheaper than the one
    /// before, and caps the upper bound at `constant`, then offers what the
    /// focus asks for and ends the search node with `Leaf`. The component's
    /// cost at the leaf is exact: each of its nodes is eliminated or has one
    /// live option, whose unary cost, and the costs of the live edges
    /// between such nodes, have moved into c₀, or into `constant` at a
    /// composed leaf ([`end_at_composed_leaf`](Self::end_at_composed_leaf)).
    fn end_at_component_leaf(&mut self, constant: C) {
        let mut focus = self.focus.take().expect("a component search has a focus");
        focus.best = Some(ComponentLeaf {
            constant: constant.clone(),
            options: self.leaf_options(&focus),
        });
        self.view.set_cap(constant);
        match &focus.offers {
            Offers::Never => {}
            Offers::Completed { later } if later.is_empty() => {
                let leaf = self.completion(std::iter::empty());
                self.view.offer(&leaf, self.setup.worker, self.observer);
            }
            Offers::Completed { later } => {
                if let Some(incumbent) = self.view.best() {
                    let options = later.iter().map(|&node| (node, incumbent.assignment[node.index()]));
                    let assignment = self.completion(options);
                    self.view
                        .offer_if_accepted(&assignment, self.setup.worker, self.observer);
                }
            }
        }
        self.focus = Some(focus);
        self.view.refresh();
        self.emit_leaf();
    }

    /// Returns the option of each of `focus`'s members at a leaf of its
    /// search, in their order: a live member's one option, and the option
    /// that [`completion`](Self::completion) would give a member eliminated
    /// since the AND node. Replaying only the eliminations since then keeps
    /// the work within the region.
    fn leaf_options(&mut self, focus: &Focus<C>) -> Vec<usize> {
        let graph = self.state.graph();
        let options = &mut self.leaf_scratch;
        // Every entry holds an option of its node. Eliminations since the
        // AND node in another component read and write only that
        // component's entries, which nothing here reads.
        options.resize(graph.node_count(), 0);
        for &node in &focus.component.members {
            if !graph.is_eliminated(node) {
                let mut live = graph.domain(node).iter();
                options[node.index()] = live.next().expect("a leaf leaves every node one live option");
            }
        }
        graph.backpropagate_since(focus.first_elimination, options);
        focus
            .component
            .members
            .iter()
            .map(|node| options[node.index()])
            .collect()
    }

    fn emit_leaf(&mut self) {
        let path = self.state.path();
        let constant = self.state.graph().constant();
        let upper_bound = self.view.upper_bound();
        emit(
            self.observer,
            self.setup.worker,
            SearchEventKind::Leaf {
                path,
                constant,
                upper_bound,
            },
        );
    }

    fn emit_fail(&mut self) {
        let path = self.state.path();
        let constant = self.state.graph().constant();
        let upper_bound = self.view.upper_bound();
        emit(
            self.observer,
            self.setup.worker,
            SearchEventKind::Fail {
                path,
                constant,
                upper_bound,
            },
        );
    }

    /// Reports the frontier bound of the whole problem
    /// ([`global_bound`](Self::global_bound)) if it rose above every
    /// reported bound.
    ///
    /// On a scaled instance a higher bound can round up to the bound already
    /// reported in the caller's scale; it is kept for the final bound but not
    /// reported again.
    pub(super) fn report_lower_bound(&mut self) {
        self.view.refresh();
        let bound = self.global_bound();
        if self.reported.as_ref().is_some_and(|reported| bound <= *reported) {
            return;
        }
        let Some(original) = self.view.to_original(bound.clone()) else {
            return;
        };
        let rounds_to_reported = self.view.scale.is_some()
            && self
                .reported
                .clone()
                .and_then(|reported| self.view.to_original(reported))
                .is_some_and(|last| original <= last);
        self.reported = Some(bound);
        if !rounds_to_reported {
            emit(
                self.observer,
                self.setup.worker,
                SearchEventKind::LowerBound { bound: original },
            );
        }
    }

    /// Returns the lowest of the incumbent's bound and the bounds of the open
    /// regions, on the stack and elsewhere, and the abandoned ones,
    /// normalised. It bounds the optimum only after a refresh that follows
    /// the search's last offer: a closed leaf's region is as cheap as its
    /// solution, which only the incumbent may know.
    fn frontier_bound(&self) -> C {
        let stack = self.stack.last().map_or(C::INFINITY, Frame::open_bound);
        let open = lower(stack, self.elsewhere.clone());
        lower(lower(self.view.upper_bound(), open), self.abandoned.clone())
    }

    /// Returns the frontier bound of the whole problem: the lower of
    /// [`frontier_bound`](Self::frontier_bound), which inside a component
    /// bounds only the region of its AND node once the clique slot over the
    /// components beside it joins in, and the bound of the regions outside it.
    fn global_bound(&self) -> C {
        let rest = self.focus.as_ref().map_or(C::ZERO, |focus| focus.rest.clone());
        lower(self.frontier_bound().plus(rest), self.outside.clone())
    }

    /// Returns whether the incumbent's bound, adopted now, prunes a region
    /// with lower bound `bound`: whether `bound` reached the pruning top.
    pub(super) fn is_pruned(&mut self, bound: C) -> bool {
        self.view.refresh();
        bound >= C::pruning_top(self.view.upper_bound(), self.setup.settings.epsilon)
    }

    /// Settles the region of the top frame's last branch as `branch` leaves
    /// the frame, and opens `branch`'s region. On a spine node or under
    /// [`Setup::symmetry`], the last branch's region closes unless the
    /// search abandoned a region since it opened, a spine node publishes it
    /// then, and the region of `branch`, if it assigns, starts closing.
    /// Returns whether `branch` removes and its `Assign` sibling closed.
    fn open_region(&mut self, branch: Branch<C>) -> bool {
        let frame = self.stack.last_mut().expect("a frame remains");
        let is_spine = frame.is_spine;
        if !is_spine && !self.setup.symmetry {
            return false;
        }
        let closing = frame.closing.take();
        frame.closing = match branch.decision {
            Decision::Assign { node, option } => Some(Closing {
                node,
                option,
                abandonments: self.abandonments,
            }),
            Decision::Remove { .. } => None,
        };
        let Some(closed) = closing.filter(|closing| closing.abandonments == self.abandonments) else {
            return false;
        };
        if is_spine {
            self.publish_closure(closed);
        }
        matches!(branch.decision, Decision::Remove { .. })
    }

    /// Publishes the region of `closed`, an `Assign` branch whose region
    /// closed. Its guard is the incumbent's cost now: every prune inside used
    /// a bound at least as high, and every solution inside was offered first.
    /// A region that an adopted restriction covers is closed already, and
    /// not published again.
    fn publish_closure(&mut self, closed: Closing) {
        if self.state.is_restricted(closed.node, closed.option) {
            return;
        }
        self.view.refresh();
        let sharing = self.sharing.as_ref().expect("only a publishing search has spine nodes");
        let removal = SharedRemoval {
            node: closed.node,
            option: closed.option,
            guard: self.view.cost(),
        };
        sharing.board.publish(self.setup.worker.0, removal);
    }

    /// Refreshes the incumbent, then adopts each board item that other
    /// workers published since the last call and whose guard holds at the
    /// refreshed bound. The refresh comes after the read, so the bound is at
    /// most every guard just read, and an item is dropped only if a scaled
    /// cutoff rounds it below. Without a board, it only refreshes.
    fn take_in_shared(&mut self) {
        let Some(sharing) = &mut self.sharing else {
            self.view.refresh();
            return;
        };
        sharing
            .board
            .read_news(&mut sharing.cursor, self.setup.worker.0, &mut sharing.news);
        self.view.refresh();
        let upper_bound = self.view.upper_bound();
        let is_assumed = !self.state.assumptions().is_empty();
        for SharedRemoval { node, option, guard } in sharing.news.drain(..) {
            let cutoff = self.view.cutoff(guard);
            if cutoff >= upper_bound {
                let guard = Scope { cutoff, is_assumed };
                self.state.adopt(Restriction { node, option, guard });
            }
        }
    }

    /// Returns whether an adopted restriction removes the option that
    /// `decision` assigns, so that its region is closed already.
    fn is_covered(&self, decision: Decision) -> bool {
        match decision {
            Decision::Assign { node, option } => self.state.is_restricted(node, option),
            Decision::Remove { .. } => false,
        }
    }

    /// Counts a search node, for this search and in the shared total.
    fn count_node(&mut self) {
        self.nodes += 1;
        self.control.count_node();
    }

    /// Returns this search's statistics: its own nodes and the time since
    /// the solve started.
    fn statistics(&self) -> Statistics {
        Statistics {
            nodes: self.nodes,
            elapsed: self.control.elapsed(),
        }
    }

    /// Returns whether a limit is reached, a worker asked the others to stop
    /// or the observer asks the search to stop.
    pub(super) fn must_stop(&self) -> bool {
        self.control.must_stop() || self.observer.is_stop_requested()
    }

    /// Returns the report of a search that ended with `end`. Its solution is
    /// the incumbent's. A search that proves its result stops the other
    /// workers.
    pub(super) fn finish(mut self, end: End) -> Report<C, Assignment> {
        let is_proof = end == End::Exhausted && self.abandoned.is_infinite();
        if is_proof {
            self.control.stop();
        }
        let solution = self.view.best().map(|best| {
            CoreSolution::new(best.assignment.clone(), best.cost.clone()).expect("the incumbent holds finite costs")
        });
        let outcome = match (is_proof, solution) {
            (true, Some(solution)) => {
                self.report_lower_bound();
                SolveOutcome::Optimal { solution, witness: () }
            }
            (true, None) => SolveOutcome::Infeasible,
            (false, solution) => {
                let lower_bound = self.final_lower_bound(end);
                match solution {
                    Some(solution) => SolveOutcome::Feasible {
                        solution,
                        bound: lower_bound.map(Bound::from),
                    },
                    None => SolveOutcome::Unknown {
                        bound: lower_bound.map(Bound::from),
                    },
                }
            }
        };
        Report {
            outcome,
            statistics: self.statistics(),
        }
    }

    /// Returns the lower bound of a search that ended without a proof, in
    /// the caller's scale: the highest of the reported bounds and the final
    /// frontier bound of the whole problem.
    fn final_lower_bound(&mut self, end: End) -> Option<C> {
        if end == End::BeforeRoot {
            return None;
        }
        self.view.refresh();
        let bound = self.global_bound();
        let bound = self
            .reported
            .clone()
            .map_or(bound.clone(), |reported| higher(reported, bound));
        self.view.to_original(bound)
    }
}

impl<'a, C: ExactCost, S: NodeOrder + Clone + Send, O: SearchObserver<C>, K: Observer<C>> Dfs<'_, 'a, C, S, O, K> {
    /// Branches on the propagated `root` as [`branch_root`](Self::branch_root)
    /// does, unless `composition` splits it. Then a stable root that bucket
    /// elimination does not solve is split into its components: one is
    /// branched on as the whole root would be, and more go to the AND-node
    /// step ([`solve_components`](Self::solve_components)), which closes the
    /// root's region or abandons it with its bound, at least the root's floor.
    /// Returns whether the step was interrupted, which ends the search as
    /// stopped. One component is the region that the search nodes below an
    /// unsplit root split under [`Setup::dds`].
    pub(super) fn branch_root_composed(&mut self, root: &Root, composition: Composition) -> bool {
        if composition == Composition::Unsplit || root.outcome != RootOutcome::Stable {
            self.branch_root(root);
            return false;
        }
        if self.setup.bucket_elimination && self.would_branch() && self.solve_root_by_buckets() {
            self.report_lower_bound();
            return false;
        }
        let graph = self.state.graph();
        let live: Vec<NodeId> = (0..graph.node_count())
            .map(NodeId::new)
            .filter(|&node| !graph.is_eliminated(node))
            .collect();
        let mut components = components::split(graph, &live, &mut self.component_search);
        let count = u32::try_from(components.len()).expect("a graph in memory has fewer than 2³² components");
        self.components = Some(ComponentCounts { count, proved: 0 });
        let is_interrupted = if components.len() < 2 {
            if self.setup.dds {
                self.root_region = components.pop().map(|component| component.members).unwrap_or_default();
            }
            self.expand(self.publishes());
            false
        } else {
            let graph = self.state.graph();
            let candidates = (0..graph.node_count())
                .map(NodeId::new)
                .filter(|&node| !graph.is_eliminated(node) && graph.domain(node).count() > 1);
            let first = self
                .order
                .select(graph, candidates)
                .expect("a component has a branching node");
            components::put_first(&mut components, first);
            let budget = self.upper_bound();
            match self.solve_components(&components, budget, composition) {
                AndEnd::Closed => false,
                AndEnd::Interrupted { bound } => {
                    // Propagation in a component can lower the slot by more
                    // than it raises c₀, but the root's bound still holds.
                    self.abandon(higher(bound, self.root_slot_floor.clone()));
                    true
                }
            }
        };
        self.report_lower_bound();
        is_interrupted
    }

    /// The AND-node step ([`components`]): searches `components` of the
    /// stable state, in their order, under `budget`, the AND node's
    /// normalised strict bound, one after the other under
    /// [`Composition::Sequential`] and on forks under
    /// [`Composition::Parallel`], and composes their outcomes. The stack
    /// must hold no frame that the step would pop. Leaves the state, the
    /// cap, the stack and the abandoned bound as it found them.
    pub(super) fn solve_components(
        &mut self,
        components: &[Component],
        budget: C,
        composition: Composition,
    ) -> AndEnd<C> {
        debug_assert_ne!(composition, Composition::Unsplit, "an unsplit search has no AND node");
        let outer_cap = self.view.set_cap(budget.clone());
        let end = match composition {
            Composition::Parallel { threads } => self.solve_components_together(components, budget, threads),
            Composition::Sequential | Composition::Unsplit => self.solve_components_in_turn(components, budget),
        };
        self.view.set_cap(outer_cap);
        end
    }

    /// Searches every one of `components` from the AND node on up to
    /// `threads` threads, each with one fork of the state that it undoes to
    /// the AND node between components, each component within an equal
    /// share of the nodes left, and composes their outcomes in component order. The
    /// search counts their nodes, and takes on the first range fault and
    /// the first limit that stopped one if the step ends interrupted.
    fn solve_components_together(
        &mut self,
        components: &[Component],
        budget: C,
        threads: std::num::NonZeroUsize,
    ) -> AndEnd<C> {
        let slots: Vec<C> = components
            .iter()
            .map(|component| self.slot_within(&component.members))
            .collect();
        let total = slots.iter().cloned().fold(C::ZERO, C::plus);
        let rests = slots.into_iter().map(|slot| total.clone().minus(slot)).collect();
        let workers = components::workers(&self.state, &self.order, self.setup.worker, threads, components.len());
        self.view.refresh();
        let shared = Shared {
            instance: self.view.instance(),
            setup: self.setup,
            incumbent: self.view.best(),
            budget,
            time_left: self.control.time_left(),
            nodes_left: self.control.nodes_left(),
            cancel_signal: self.control.cancel_signal(),
            components,
            rests,
        };
        let finished = components::search_in_parallel(workers, &shared);
        let nodes = finished.iter().map(|finished| finished.nodes).sum();
        self.nodes += nodes;
        self.control.add_nodes(nodes);
        if let Some(fault) = finished.iter().find_map(|finished| finished.range_fault) {
            self.control.stop_on_range_fault(fault);
        }
        for finished in &finished {
            self.count_proved(&finished.outcome);
        }
        let outcomes: Vec<_> = finished.iter().map(|finished| &finished.outcome).collect();
        if outcomes
            .iter()
            .any(|outcome| matches!(outcome, ComponentOutcome::Infeasible | ComponentOutcome::Cutoff))
        {
            return AndEnd::Closed;
        }
        self.offer_assembled(components, &outcomes);
        if outcomes
            .iter()
            .all(|outcome| matches!(outcome, ComponentOutcome::Optimal { .. }))
        {
            return AndEnd::Closed;
        }
        if let Some(reason) = finished.iter().find_map(|finished| finished.stop) {
            self.control.stop_for(reason);
        }
        AndEnd::Interrupted {
            bound: self.summed_bound(&outcomes),
        }
    }

    /// Offers the assignment that the best leaves of `outcomes`, one per
    /// component of `components`, make up at the AND node, taking the
    /// incumbent's options for a component without a leaf, if there is an
    /// incumbent.
    fn offer_assembled(&mut self, components: &[Component], outcomes: &[&ComponentOutcome<C>]) {
        self.view.refresh();
        let incumbent = self.view.best();
        let mut options = Vec::new();
        for (component, outcome) in components.iter().zip(outcomes) {
            match outcome {
                ComponentOutcome::Optimal { leaf } | ComponentOutcome::Interrupted { best: Some(leaf), .. } => {
                    options.extend(component.members.iter().copied().zip(leaf.options.iter().copied()));
                }
                _ => {
                    let Some(incumbent) = &incumbent else {
                        return;
                    };
                    options.extend(
                        component
                            .members
                            .iter()
                            .map(|&node| (node, incumbent.assignment[node.index()])),
                    );
                }
            }
        }
        let assignment = self.completion(options);
        self.view
            .offer_if_accepted(&assignment, self.setup.worker, self.observer);
        self.view.refresh();
    }

    /// Returns the lower bound of the AND node's region from `outcomes`,
    /// none of them infeasible or cutoff, normalised: c₀ plus what each
    /// component's best leaf or bound adds to it, or the highest of those
    /// if the sum leaves the cost type's range. Each bound holds the clique
    /// slot over its own component alone, so no slot counts twice.
    fn summed_bound(&self, outcomes: &[&ComponentOutcome<C>]) -> C {
        let constant = self.state.graph().constant();
        let bounds = outcomes.iter().map(|outcome| match outcome {
            ComponentOutcome::Optimal { leaf } => leaf.constant.clone(),
            ComponentOutcome::Interrupted { bound, .. } => bound.clone(),
            ComponentOutcome::Infeasible | ComponentOutcome::Cutoff => {
                unreachable!("an infeasible or cutoff component closes the AND node")
            }
        });
        let (sum, highest) = bounds.fold((constant.clone(), constant.clone()), |(sum, highest), bound| {
            (sum.plus(bound.clone().minus(constant.clone())), higher(highest, bound))
        });
        if sum.is_infinite() || crate::working::RangeFault::of(&sum).is_some() {
            highest
        } else {
            sum
        }
    }
}

/// Sends `observer` the event `kind` of `worker`. It is not a method of
/// [`Dfs`], because events borrow the search state.
fn emit<C>(observer: &mut impl SearchObserver<C>, worker: WorkerId, kind: SearchEventKind<'_, C>) {
    observer.observe(SearchEvent { worker, kind });
}

fn lower<C: Cost>(first: C, second: C) -> C {
    if second < first { second } else { first }
}

fn higher<C: Cost>(first: C, second: C) -> C {
    if second > first { second } else { first }
}
