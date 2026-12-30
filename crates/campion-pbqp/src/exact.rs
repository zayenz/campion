//! Exact solving by branch and bound.
//!
//! [`solve`] seeds an upper bound with the RN heuristic, which
//! [`Config::local_search`] can improve by local search, or with a warm
//! start, then searches depth first, restarting under [`Strategy::LubyDfs`], or, under
//! [`Strategy::Hbfs`], by hybrid best-first search, which
//! [`Strategy::ParallelHbfs`] runs on several threads and
//! [`Strategy::DeterministicHbfs`] runs on several threads in reproducible
//! rounds. Each search node propagates hard ∞ constraints, the reductions
//! R0, RE and RI, with RII if the configuration asks for it, and AC*, FDAC or
//! EDAC, as [`Config::consistency`] selects, with dead-end elimination if
//! [`Config::dee`] asks for it, then
//! branches on the node that the [`Order`] picks, either on each option
//! ([`Branching::DWay`]) or on assigning and then removing one option
//! ([`Branching::Binary`]). The order is a stateless [`Selection`] rule, or
//! dom/wdeg with last-conflict, which learns from failed branches. Values come in
//! order: the incumbent's option first, then the lowest child bound. At a
//! leaf, backpropagation completes the assignment and the checker prices it.
//!
//! The result holds the core [`Report`], whose dual witness is, for i64, the
//! root's lower bound with its [`Certificate`], which [`Certificate::check`]
//! checks over the retained options. [`root_bound`] computes that bound
//! without searching:
//!
//! ```
//! use campion_core::Status;
//! use campion_pbqp::Instance;
//! use campion_pbqp::exact::{self, Config, Inputs};
//!
//! // A triangle that wants three different options but has only two.
//! let mut builder = Instance::<i64>::builder();
//! let nodes = [
//!     builder.add_node(vec![0, 1])?,
//!     builder.add_node(vec![1, 0])?,
//!     builder.add_node(vec![0, 2])?,
//! ];
//! let differ = builder.add_matrix(2, 2, vec![3, 0, 0, 3])?;
//! for (first, second) in [(0, 1), (1, 2), (0, 2)] {
//!     builder.add_edge(nodes[first], nodes[second], differ)?;
//! }
//! let instance = builder.build()?;
//!
//! let solved = exact::solve(&instance, Config::DFS_BAB, &Inputs::default()).unwrap();
//! assert_eq!(solved.report.outcome.status(), Status::Optimal);
//! assert_eq!(solved.report.outcome.solution().unwrap().cost(), 3);
//! let root = solved.root_bound().unwrap();
//! assert!(root.witness.check(&instance).is_ok());
//! assert!(root.value <= 3);
//! assert_eq!(Config::DFS_BAB.id(), Some("pbqp.dfs_bab"));
//!
//! let root = exact::root_bound(&instance, Config::DFS_BAB.consistency, &[])?.unwrap();
//! assert!(root.witness.check(&instance).is_ok());
//! assert!(root.value <= 3);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! **The incumbent.** A solve shares its best solution through an incumbent,
//! even when it runs alone. The search offers each solution it finds,
//! priced by the checker, and prunes only with the bound it reads back, so
//! an exhausted search proves the incumbent optimal. The reported solution is
//! always the incumbent's.
//!
//! **Progress.** [`solve_observed`] reports each improving solution and each
//! rise of the lower bound to an [`Observer`], which can also stop the solve.
//!
//! **Cancellation.** Another thread stops a running solve by cancelling the
//! [`Cancellation`] in [`Inputs::cancellation`]. Every solve checks it
//! where it checks its time limit: before each search node of every worker
//! (deterministic HBFS checks between its rounds instead), in each stage of a
//! primal worker, and in root substitution and bucket elimination. Root propagation to its fixpoint and the RN seed run to
//! their end, as they do under a time limit. A cancelled solve returns its
//! incumbent as [`Feasible`](campion_core::Outcome::Feasible), or
//! [`Unknown`](campion_core::Outcome::Unknown) without one, and
//! [`Solved::stop`] is [`StopReason::External`].
//!
//! **Threads.** [`solve`] runs on the calling thread, except under
//! [`Strategy::ParallelHbfs`] and [`Strategy::DeterministicHbfs`], whose
//! search runs on threads of its own, up to [`Inputs::threads`], while the
//! calling thread coordinates them.
//! [`solve_portfolio`] runs workers on threads of their own; see
//! [Portfolios](#portfolios).
//!
//! **Scales.** Costs and lower bounds in the result are in the caller's
//! original scale. Pruning, c₀ and [`Certificate::bound`] use the normalised
//! scale, which [`Instance::offset`] takes back to the caller's. With
//! [`Config::vac`] the search runs on the instance with every cost
//! multiplied by K, and pruning and c₀ use K times the normalised scale;
//! [`Vac`] describes how bounds come back.
//!
//! **f64 results are not exact**. An f64 solve computes in the
//! normalised scale, and its `Optimal`, its pruning and its lower bounds hold
//! under that floating-point arithmetic. When costs span more than f64
//! precision, normalisation and cost moves can round away the difference
//! between assignments. With −1e16 beside unit costs, for example, an f64
//! `Optimal` solution or lower bound can be wrong by more than ε in the
//! caller's scale. Solve with i64 when the result must be exact.
//!
//! # Certificates
//!
//! An exact solve's dual witness is a [`Bound`] in the caller's scale with
//! a Δ-certificate. [`Certificate::check`] confirms the bound over retained
//! options. The solver's assumptions and reasons for excluding options are
//! separate from the certificate. Use a checked proof for an independent
//! global claim. Search can raise the reported bound beyond the root bound.
//! A portfolio keeps the highest root bound among its workers.
//!
//! Only i64 solves carry one. It is `None` for f64, when a limit stops
//! the search before the root propagates, when the root fails, which with an
//! upper bound can leave a c₀ beyond the optimum, and when RII or RM created
//! an edge during the root's propagation. The certificate is taken at the
//! root, so reductions below it leave it valid. Only
//! [`Config::rii`] runs RII, and only [`Config::rm`] runs RM.
//! It covers the live options under the assumptions. After VAC it
//! reparametrises K times the normalised tables and records K as its
//! [`scale`](Certificate::scale). It certifies the root's bound c₀ and no
//! more: an optimum that [`Config::bucket_elimination`] finds at the root
//! rests on the exactness of the elimination, as a search's optimum rests on
//! the search being exhaustive.
//!
//! # Components
//!
//! A [`solve`] under [`Strategy::Dfs`] whose stable root falls apart
//! searches the parts on their own. Unless bucket elimination solves the
//! root, the search splits the root's live graph, the nodes that no
//! reduction eliminated and the edges between them, into connected
//! components, and keeps those that hold a node with more than one live
//! option; every other node keeps its one option, which an assumption or
//! propagation left it. Two components or more are solved as one AND node,
//! and [`Solved::components`] reports how many there were and how many
//! were proved.
//!
//! - **Order.** The component that holds the node that the configured
//!   [`Order`] picks over the whole root comes first, and the others follow
//!   in ascending order of their smallest node id.
//! - **Budgets.** c₀, the instance's offset and the costs of fixed nodes
//!   are counted once, outside the components. A component is searched for
//!   assignments that cost less than the incumbent less c₀ and the other
//!   components' lower bounds, and once it has a leaf, only for cheaper
//!   ones. On one thread the components run one after the other, and each
//!   proved component is fixed at its optimum before the next starts, which
//!   takes its cost off the budgets of the rest. The search applies budgets
//!   as cutoffs on its own state and never subtracts those lower bounds, so
//!   the budgets always lie within the cost type's range and no solve stays
//!   unsplit for that. Under the LAP clique bound ([`Config::lap`]) a
//!   component search counts the clique values of its own nodes alone. It
//!   subtracts those of the components still to search from its budget,
//!   which is larger than they are, and adds them to its reported bounds.
//! - **Outcomes.** Each component ends infeasible, optimal, in a cutoff,
//!   which bounds the result but claims nothing about feasibility, or
//!   interrupted. The solve is `Infeasible` only if a component is proved
//!   infeasible under no incumbent, and `Optimal` once every component is
//!   optimal or one ends in a cutoff, which leaves the incumbent optimal.
//!   Otherwise it is `Feasible` with the incumbent, or `Unknown`, and its
//!   lower bound is c₀ plus each component's bound above c₀, at most the
//!   incumbent's cost.
//! - **Limits.** The components share the solve's node limit and its
//!   deadline: on one thread their search nodes count on the solve's total,
//!   and a stop leaves the components after the stopped one unsearched.
//!   The end of a component never stops the solve; a limit, the observer
//!   or a range fault does, and then for the whole solve.
//! - **Threads.** With [`Inputs::threads`] above 1, every component is
//!   searched from the root, on at most that many threads, each with a
//!   copy of the incumbent, the time left and an equal share of the nodes
//!   left, which it never passes to another. Each thread holds one copy of
//!   the root's search state and returns it to the root between the
//!   components it searches, so the memory grows with the thread count,
//!   not with the components. The solve then composes them in component
//!   order. Results, bounds and node counts are the same
//!   for every thread count above 1, without a time limit, and differ from
//!   one thread's, whose budgets are tighter.
//! - **Below the root.** With [`Config::dds`], a solve that splits its
//!   root on one thread, without the LAP clique bound, also splits every
//!   stable search node below it whose region, the component it lies in,
//!   falls apart, and solves the node as an AND node in the same way: the
//!   components in the same order, each under the node's budget, the
//!   incumbent's bound under the cap of the component search around it.
//!   Components below the root offer nothing on their own; the leaf that
//!   they make up goes to the search around them, which offers it, checked,
//!   once it completes a solution. [`Solved::nested_splits`] counts these
//!   AND nodes and their components. With [`Inputs::threads`] above 1 only
//!   the root splits, as under **Threads**, so such a result is not one of
//!   decomposition during search. The same holds with the LAP clique bound and in any unsplit
//!   solve, which ignore the flag. Splitting below the root is sound for
//!   the reason the root's split is: normalisation and every reduction keep
//!   each live cost non-negative, so with no live edge between the
//!   components, a node's completions cost c₀ plus one non-negative part per
//!   component, each chosen on its own.
//! - **Ids, assumptions and warm starts.** The search splits the
//!   instance's own working graph, so nodes and options keep their ids:
//!   assumptions and the warm start are checked against the instance as for
//!   any solve, and an assumption that conflicts with a fixed node fails the
//!   root before any split. The incumbent's options, those of the warm start
//!   at first, come first when a component branches, and complete each
//!   assignment that a component offers with the options of the components
//!   still to search.
//! - **Observers.** The observer receives only complete assignments that
//!   the checker priced, and lower bounds of the whole instance. With more
//!   than one thread it hears of solutions once the components are
//!   composed.
//! - **Unsplit solves.** The other searches treat the root as one problem:
//!   [`Strategy::LubyDfs`], whose restarts each cover the whole tree; the
//!   frontier strategies, whose open nodes leave the dive that ordered
//!   them; portfolios of more than one worker, whose workers share closed
//!   regions of the whole tree; a [discrepancy
//!   limit](Inputs::discrepancy_limit), which counts over whole paths;
//!   [`Config::vac`], whose bound covers the whole graph at every stable
//!   search node; [`Config::symmetry`], whose removals rest on closures of
//!   branches of the whole problem; f64 costs, which keep the order of
//!   addition that their rounding depends on; and proof mode, whose log
//!   follows one search tree, as do the repairs of LNS and fusion.
//!
//! # Configuration text
//!
//! A [`Config`] prints and parses as
//!
//! ```text
//! config  := ID ['(' setting (',' setting)* ')']
//! setting := KEY '=' VALUE
//! ```
//!
//! with whitespace around tokens ignored. `ID` is a named configuration's
//! [id](Config::id), and each setting, at most once, changes it:
//!
//! | Key | Values |
//! |---|---|
//! | `seed` | the [id](heuristic::Config::id) of an RN seed; `TIMING:SELECTION` for any seed, with `early` or `late` and `llvm`, `ratio` or `max_degree`; `none` |
//! | `strategy` | `dfs`, `hbfs`, `phbfs`, `dhbfs:TASKS`, `luby:UNIT` |
//! | `order` | `llvm`, `ratio`, `max_degree`, `wdeg` |
//! | `consistency` | `ac`, `fdac`, `edac:BUDGET`; `fdac_alt`, `edac_alt:BUDGET` for the same with the alternating root passes of [`RootDac::Alternating`] |
//! | `branching` | `binary`, `dway` |
//! | `rii` | `off`, `root` for [`Rii::Root`], `on` for [`Rii::Search`] |
//! | `rm` | `on`, `off` |
//! | `dee` | `off`, `restricted`, `sns` for [`Dee::RootSubstitutability`] |
//! | `vac` | `off`, `root:K` for [`Vac`] with scale K at the root only, `depth:D:K` for scale K down to depth D ≥ 1 |
//! | `lap` | `on`, `off` for [`Config::lap`] |
//! | `subst` | `on`, `off` for [`Config::subst`] |
//! | `be` | `on`, `off` for [`Config::bucket_elimination`] |
//! | `dds` | `on`, `off` for [`Config::dds`] |
//! | `sym` | `on`, `off` for [`Config::symmetry`] |
//! | `ls` | `none`, `descent:MOVES`, `tabu:MOVES` for [`LocalSearchSeed`] |
//!
//! For example, `pbqp.dfs_bab_wdeg_edac(seed=none,vac=root:1000)`.
//!
//! A named configuration prints as its id. Any other prints as the named
//! one that differs from it in the fewest settings, the first in registry
//! order on ties, with the settings that differ in the table's order, so
//! what was printed parses to the same configuration. A later version may
//! name a nearer configuration and then print another text, so compare texts
//! from different versions by parsing them.
//!
//! The text names one configuration. A list of workers is a
//! [portfolio](#portfolios), and parsing it as a [`Config`] fails with
//! [`ParseConfigError::SeveralWorkers`]. A thread count is not a setting of a
//! configuration, so `threads` fails too.
//!
//! ```
//! use campion_pbqp::exact::{Config, ParseConfigError};
//!
//! let config: Config = "pbqp.dfs_bab_wdeg_edac(seed=none)".parse()?;
//! assert_eq!(config, Config { seed: None, ..Config::DFS_BAB_WDEG_EDAC });
//! assert_eq!(config.to_string(), "pbqp.dfs_bab_wdeg_edac(seed=none)");
//! # Ok::<(), ParseConfigError>(())
//! ```
//!
//! # Portfolios
//!
//! [`solve_portfolio`] runs several workers, each searching the whole tree
//! under its own [`Config`] or running a primal search, on threads that share
//! the incumbent and the limits. A [`Portfolio`] is an ordered list of
//! [`Worker`]s, each with the smallest thread count that includes it. [`Inputs::threads`] selects
//! the workers whose smallest count is at most it, in order, and at most that
//! many. [`Portfolio::default`] is the benchmark id `pbqp.portfolio`, and
//! [`Portfolio::primal`] the benchmark id `pbqp.portfolio_primal`. A plain
//! [`solve`] is a portfolio of one worker on the calling thread.
//!
//! - **Text form.** A portfolio prints and parses as
//!
//!   ```text
//!   portfolio := ['share' '=' ('on' | 'off') ';'] worker (',' worker)*
//!   worker    := ID ['(' setting (',' setting)* ')']
//!   setting   := KEY '=' VALUE
//!   ```
//!
//!   with whitespace around tokens ignored. The prefix `share=on;` turns on
//!   sharing, below, and prints only when it is on, as it is for
//!   [`Portfolio::default`]. An exact worker is written as its
//!   [configuration](#configuration-text), with one more setting, `threads`,
//!   the smallest thread count, 1 if left out. For example,
//!   `pbqp.dfs_bab_wdeg_edac, pbqp.hbfs_wdeg_edac(seed=none,threads=2)`.
//!   A primal worker's `ID` is `pbqp.ls_descent`, `pbqp.ls_tabu`, `pbqp.lns`
//!   or `pbqp.fusion`, and it takes only `seed`, its generator's seed as an
//!   integer, 0 if left out, and `threads`.
//! - **Primal workers** ([`WorkerKind`]) run local search, LNS or fusion
//!   from their own start until the solve stops, without limits of their
//!   own. Each stage, from RN on, asks the shared stop whether to go on, so
//!   they end soon after the solve stops and start nothing new after it.
//!   They offer each solution they report to the incumbent, and adopt the
//!   incumbent's solution when it is new: a descent at each restart, LNS
//!   before each repair and fusion into its pool before each fusion. They
//!   ignore assumptions, so their solutions that break one are dropped. They
//!   never prove, so [`Portfolio::new`] refuses a list from which some
//!   thread count would select a primal worker first, and the solve stops
//!   once every exact worker has finished.
//! - **Sharing.** In [`Portfolio::default`], or with
//!   [`Portfolio::with_shared_regions`], DFS and Luby workers without DEE,
//!   improving substitutions or register symmetry publish
//!   each region of their root's right spine that they closed without
//!   abandoning anything: an option of a node, with the incumbent's cost
//!   when it closed as its guard. Every exact worker of those strategies and
//!   HBFS then removes such an option, as a restriction that holds while its
//!   cutoff is at most the guard, when it next propagates below its root or
//!   restarts. A removed region holds nothing cheaper than the incumbent, so
//!   proofs and bounds hold as they do for pruned regions. The other
//!   strategies neither publish nor read. One thread shares nothing.
//! - **Proofs.** Each worker prunes only with bounds read from the
//!   incumbent, whose cost never rises. So a worker that exhausts its search,
//!   with no region abandoned, proves that nothing is cheaper than the final
//!   incumbent, whichever worker found it. Only such a worker makes the
//!   result `Optimal` or `Infeasible`, and it stops the others. A primal
//!   worker only offers solutions.
//! - **Bounds.** Each worker covers the whole tree, so each of its lower
//!   bounds holds for the whole problem. A solve that stops without a proof
//!   reports the highest final bound of any worker, at most the incumbent's
//!   cost.
//! - **Limits.** The node limit holds for the summed nodes of all workers,
//!   and the time limit is one limit from the call. Workers check the limits
//!   before each search node, so the total can pass the node limit by at most
//!   the number of workers less one. The repairs of LNS and fusion workers
//!   count their nodes when they end, each within the nodes left at its
//!   start, so with primal workers the total can pass the limit by more; the
//!   moves of local search count towards no limit.
//! - **Observers.** [`solve_portfolio_observed`] calls the observer on the
//!   calling thread only, which runs the first worker. It receives the
//!   solutions of every worker in strictly falling cost and their bounds as
//!   they rise.
//! - **Determinism.** One thread is deterministic and repeats the first
//!   worker alone, node for node. With more threads, the cost of a proved
//!   optimum and an infeasibility verdict are fixed, while the optimal
//!   assignment, node counts, bounds and the results of stopped solves can
//!   vary from run to run.
//!
//! A worker searches on one thread, so [`Portfolio::new`] refuses a worker
//! under [`Strategy::ParallelHbfs`] or [`Strategy::DeterministicHbfs`].
//!
//! Proof mode logs one worker: [`proof::solve_exact`](crate::proof::solve_exact)
//! refuses more than one thread, parallel search, and dead-end elimination
//! with restarts, under HBFS, or with RII or RM.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::num::{NonZeroU32, NonZeroU64, NonZeroUsize};
use std::ops::ControlFlow;
use std::time::Duration;

use campion_core::{
    Bound, CancelSignal, Cancellation, Cost, HeapLex, Lex, Limits, Outcome, Report, SolutionChecker, StopReason,
};

pub use crate::certificate::{Certificate, Rejection};
use crate::check::Violation;
use crate::heuristic::selection::{LlvmRule, MaxDegreeRule, RatioRule};
use crate::heuristic::{self, Selection};
use crate::local_search;
use crate::model::{Assignment, Instance};
use crate::propagation::{Classes, Stop};
pub use crate::search::Decision;
use crate::search::board::Board;
use crate::search::components::Composition;
use crate::search::dfs::{self, IncumbentView, Setup, SharedRemoval};
use crate::search::events::SearchObserver;
use crate::search::ordering::{NodeOrder, WeightedDegree};
use crate::search::{Control, Incumbent, Settings, restricted_graph};
use crate::search::{dhbfs, hbfs, phbfs};
use crate::working::{self, WorkerId};

mod portfolio;
mod text;

use portfolio::primal::Offer;
pub(crate) use portfolio::primal::Shared;
pub use portfolio::{ParsePortfolioError, Portfolio, PortfolioError, Worker, WorkerKind};
pub use text::ParseConfigError;

/// A cost type that exact search and [local search](crate::local_search)
/// support: `i64`, which is exact and certified; `i128`, which is exact and
/// has proofs but no root certificate, for instances whose summed costs do
/// not fit `i64`; [`Lex`], which is exact, or stops with
/// [`SolveError::ComponentRange`], with proofs through a fold into integers
/// but no root certificate, VAC or LAP clique bound; [`HeapLex`], which
/// solves as `Lex` of its width does but has no proofs; and `f64`, which is
/// not exact.
///
/// The alternating root DAC passes of [`RootDac::Alternating`] repeat while
/// c₀ rises by more than 0.5% of its new value, toulbar2's relative rule. A
/// lexicographic c₀ applies the rule to the first component where the old
/// and new c₀ differ.
///
/// An f64 result is optimal under floating-point arithmetic in the
/// normalised scale, and can be wrong in the caller's scale when costs span
/// more than f64 precision; see the [module documentation](self).
///
/// The trait is sealed; other crates cannot implement it.
pub trait ExactCost: Cost + Send + Sync + sealed::Sealed {
    /// The configuration that the command line and Python run on costs of
    /// this type when a solve names none, chosen by measurement. It can
    /// change between versions; a named configuration keeps its meaning.
    const DEFAULT_CONFIG: Config;
}

impl ExactCost for i64 {
    const DEFAULT_CONFIG: Config = Config::DFS_BAB_WDEG_EDAC_LAP;
}

impl ExactCost for i128 {
    const DEFAULT_CONFIG: Config = Config::DFS_BAB_WDEG_EDAC_LAP;
}

/// The default has no LAP clique bound, which refuses lexicographic costs.
impl<const K: usize> ExactCost for Lex<K> {
    const DEFAULT_CONFIG: Config = Config::DFS_BAB_WDEG_EDAC;
}

/// The default has no LAP clique bound, which refuses lexicographic costs.
impl ExactCost for HeapLex {
    const DEFAULT_CONFIG: Config = Config::DFS_BAB_WDEG_EDAC;
}

/// The LAP clique bound proved no more instances on f64 costs, so the default
/// goes without it.
impl ExactCost for f64 {
    const DEFAULT_CONFIG: Config = Config::DFS_BAB_WDEG_EDAC;
}

#[expect(
    private_bounds,
    private_interfaces,
    reason = "other crates cannot name the sealed trait, so its crate-private bounds and signature expose nothing"
)]
mod sealed {
    use std::num::NonZeroU32;

    use campion_core::{Bound, Cost, HeapLex, Lex};

    use super::SolveError;
    use crate::builder::BuildError;
    use crate::certificate::Certificate;
    use crate::local_search::GainCost;
    use crate::model::Instance;
    use crate::propagation::virtual_arc_consistency::IntegerCost;
    use crate::propagation::{PruningTop, Stop};
    use crate::search::{Outcome, SearchState, SharedCost};
    use crate::working::{Observer, WorkingGraph};

    /// What exact and local search need of a cost type beyond
    /// [`Cost`](campion_core::Cost).
    pub trait Sealed: PruningTop + SharedCost + GainCost {
        /// Returns the certificate of the graph's c₀ plus the clique slot's
        /// last value, if it has one, for a certified cost type.
        fn root_certificate<Obs>(graph: &WorkingGraph<'_, Self, Obs>, slot: Option<&Self::Slot>)
        -> Option<Certificate>;

        /// Returns the bound that `certificate` proves in the caller's scale
        /// of an instance whose offset is `offset`, with the certificate.
        /// Only a certified cost type has certificates.
        fn certified_bound(certificate: Certificate, offset: Self) -> Bound<Self, Certificate>;

        /// Whether ∞ is a finite number that sums saturate to, as `i64::MAX`
        /// is, so that sums are exact only over non-negative terms. It gates
        /// debug checks.
        const SATURATES: bool;

        /// Whether a DFS may split its root into independent components
        /// ([Components](super#components)): the sums of exact costs do not
        /// depend on their grouping, while f64 keeps D2's order of addition.
        const SPLITS: bool;

        /// Returns whether a round of alternating DAC passes that raised c₀
        /// from `before` to `after` calls for another: whether c₀ rose by
        /// more than 0.5% of `after`, toulbar2's rule.
        fn rises_enough(before: Self, after: Self) -> bool;

        /// Returns `instance` with every finite cost multiplied by `scale`,
        /// for VAC, or why it cannot.
        fn scaled(instance: &Instance<Self>, scale: NonZeroU32) -> Result<Instance<Self>, SolveError>;

        /// Runs VAC on the stable `state` with `upper_bound`, in the state's
        /// scale, each propagation after a stage stopping under `stop`, and
        /// returns how the last propagation ended. Only a search on a
        /// [`scaled`](Self::scaled) instance calls it.
        fn enforce_vac<Obs: Observer<Self>>(
            state: &mut SearchState<'_, Self, Obs>,
            upper_bound: Self,
            stop: Stop,
        ) -> Outcome;

        /// Returns the cutoff on an instance scaled by `scale` for a
        /// normalised upper bound U: K·(U − 1) + 1 when U ≥ 1, so that a
        /// scaled bound b prunes exactly when ⌈b/K⌉ ≥ U, 0 when U is 0, and
        /// ∞ when U is.
        fn scale_cutoff(upper_bound: Self, scale: NonZeroU32) -> Self;

        /// Returns ⌈`bound`/K⌉, a finite lower bound on an instance scaled
        /// by K = `scale` taken back to the instance's normalised scale.
        fn unscale_bound(bound: Self, scale: NonZeroU32) -> Self;
    }

    impl Sealed for i64 {
        fn root_certificate<Obs>(
            graph: &WorkingGraph<'_, Self, Obs>,
            slot: Option<&Self::Slot>,
        ) -> Option<Certificate> {
            let certificate = graph.certificate()?;
            match slot {
                Some(slot) => certificate.with_cliques(slot.duals()),
                None => Some(certificate),
            }
        }

        fn certified_bound(certificate: Certificate, offset: Self) -> Bound<Self, Certificate> {
            Bound {
                value: certificate.bound().plus(offset),
                witness: certificate,
            }
        }

        const SATURATES: bool = true;

        const SPLITS: bool = true;

        fn rises_enough(before: Self, after: Self) -> bool {
            after > before && rises_relatively(before as f64, after as f64)
        }

        fn scaled(instance: &Instance<Self>, scale: NonZeroU32) -> Result<Instance<Self>, SolveError> {
            scaled_integer(instance, scale)
        }

        fn enforce_vac<Obs: Observer<Self>>(
            state: &mut SearchState<'_, Self, Obs>,
            upper_bound: Self,
            stop: Stop,
        ) -> Outcome {
            enforce_integer_vac(state, upper_bound, stop)
        }

        fn scale_cutoff(upper_bound: Self, scale: NonZeroU32) -> Self {
            integer_scale_cutoff(upper_bound, scale)
        }

        fn unscale_bound(bound: Self, scale: NonZeroU32) -> Self {
            unscale_integer_bound(bound, scale)
        }
    }

    /// i128 is exact and has proofs, but no root certificate. VAC and
    /// its scaling work as on i64.
    impl Sealed for i128 {
        fn root_certificate<Obs>(
            _graph: &WorkingGraph<'_, Self, Obs>,
            _slot: Option<&Self::Slot>,
        ) -> Option<Certificate> {
            None
        }

        fn certified_bound(_certificate: Certificate, _offset: Self) -> Bound<Self, Certificate> {
            unreachable!("i128 solves have no certificate")
        }

        const SATURATES: bool = true;

        const SPLITS: bool = true;

        fn rises_enough(before: Self, after: Self) -> bool {
            after > before && rises_relatively(before as f64, after as f64)
        }

        fn scaled(instance: &Instance<Self>, scale: NonZeroU32) -> Result<Instance<Self>, SolveError> {
            scaled_integer(instance, scale)
        }

        fn enforce_vac<Obs: Observer<Self>>(
            state: &mut SearchState<'_, Self, Obs>,
            upper_bound: Self,
            stop: Stop,
        ) -> Outcome {
            enforce_integer_vac(state, upper_bound, stop)
        }

        fn scale_cutoff(upper_bound: Self, scale: NonZeroU32) -> Self {
            integer_scale_cutoff(upper_bound, scale)
        }

        fn unscale_bound(bound: Self, scale: NonZeroU32) -> Self {
            unscale_integer_bound(bound, scale)
        }
    }

    /// Lexicographic costs are exact, but have no root certificate and no
    /// VAC, whose scaling and ⌈b/K⌉ have no lexicographic meaning.
    impl<const K: usize> Sealed for Lex<K> {
        fn root_certificate<Obs>(
            _graph: &WorkingGraph<'_, Self, Obs>,
            _slot: Option<&Self::Slot>,
        ) -> Option<Certificate> {
            None
        }

        fn certified_bound(_certificate: Certificate, _offset: Self) -> Bound<Self, Certificate> {
            unreachable!("lexicographic solves have no certificate")
        }

        const SATURATES: bool = true;

        const SPLITS: bool = true;

        /// Applies the relative rule to the first component where `before`
        /// and `after` differ, exactly in i128. With one component it is the
        /// scalar rule.
        fn rises_enough(before: Self, after: Self) -> bool {
            rises_at_first_difference(before.to_array().into_iter().zip(after.to_array()))
        }

        fn scaled(_instance: &Instance<Self>, _scale: NonZeroU32) -> Result<Instance<Self>, SolveError> {
            Err(SolveError::VacNeedsIntegerCosts)
        }

        fn enforce_vac<Obs: Observer<Self>>(
            _state: &mut SearchState<'_, Self, Obs>,
            _upper_bound: Self,
            _stop: Stop,
        ) -> Outcome {
            unreachable!("lexicographic instances are never scaled for VAC")
        }

        fn scale_cutoff(_upper_bound: Self, _scale: NonZeroU32) -> Self {
            unreachable!("lexicographic instances are never scaled for VAC")
        }

        fn unscale_bound(_bound: Self, _scale: NonZeroU32) -> Self {
            unreachable!("lexicographic instances are never scaled for VAC")
        }
    }

    /// Lexicographic costs of a run-time width solve as [`Lex`] does: no root
    /// certificate and no VAC.
    impl Sealed for HeapLex {
        fn root_certificate<Obs>(
            _graph: &WorkingGraph<'_, Self, Obs>,
            _slot: Option<&Self::Slot>,
        ) -> Option<Certificate> {
            None
        }

        fn certified_bound(_certificate: Certificate, _offset: Self) -> Bound<Self, Certificate> {
            unreachable!("lexicographic solves have no certificate")
        }

        const SATURATES: bool = true;

        const SPLITS: bool = true;

        /// Applies [`Lex`]'s rule, reading a widthless zero as zeros and a
        /// widthless infinity as `i64::MAX` at the other cost's width.
        fn rises_enough(before: Self, after: Self) -> bool {
            let width = |cost: &Self| cost.components().map_or(0, <[i64]>::len);
            let component = |cost: &Self, k: usize| {
                if cost.is_infinite() {
                    return i64::MAX;
                }
                cost.components()
                    .and_then(|components| components.get(k))
                    .copied()
                    .unwrap_or(0)
            };
            let pairs = (0..width(&before).max(width(&after))).map(|k| (component(&before, k), component(&after, k)));
            rises_at_first_difference(pairs)
        }

        fn scaled(_instance: &Instance<Self>, _scale: NonZeroU32) -> Result<Instance<Self>, SolveError> {
            Err(SolveError::VacNeedsIntegerCosts)
        }

        fn enforce_vac<Obs: Observer<Self>>(
            _state: &mut SearchState<'_, Self, Obs>,
            _upper_bound: Self,
            _stop: Stop,
        ) -> Outcome {
            unreachable!("lexicographic instances are never scaled for VAC")
        }

        fn scale_cutoff(_upper_bound: Self, _scale: NonZeroU32) -> Self {
            unreachable!("lexicographic instances are never scaled for VAC")
        }

        fn unscale_bound(_bound: Self, _scale: NonZeroU32) -> Self {
            unreachable!("lexicographic instances are never scaled for VAC")
        }
    }

    /// Applies the relative rule to the first pair of components, before and
    /// after, that differ, exactly in i128. With one component it is the
    /// scalar rule.
    fn rises_at_first_difference(pairs: impl IntoIterator<Item = (i64, i64)>) -> bool {
        match pairs.into_iter().find(|(old, new)| old != new) {
            Some((old, new)) if new > old => 200 * (i128::from(new) - i128::from(old)) > i128::from(new).abs(),
            _ => false,
        }
    }

    /// Returns whether c₀ rose from `before` to `after` by more than 0.5% of
    /// `after`, in f64.
    fn rises_relatively(before: f64, after: f64) -> bool {
        200.0 * (after - before) > after.abs()
    }

    /// Returns `instance` with every finite cost multiplied by `scale`, or
    /// [`SolveError::ScaledCostRange`] when a scaled cost, or the scaled
    /// instance's range check, would reach ∞. Nothing saturates, so a scaled
    /// instance is the caller's exactly, times K.
    fn scaled_integer<C: IntegerCost>(instance: &Instance<C>, scale: NonZeroU32) -> Result<Instance<C>, SolveError> {
        let range = SolveError::ScaledCostRange { scale };
        let factor = C::from(scale.get());
        let times = |costs: &[C]| -> Result<Vec<C>, SolveError> {
            costs
                .iter()
                .map(|&cost| {
                    if cost.is_infinite() {
                        Ok(cost)
                    } else {
                        cost.checked_mul(factor)
                            .filter(|scaled| !scaled.is_infinite())
                            .ok_or(range)
                    }
                })
                .collect()
        };
        // Search reads neither labels nor digits, so they stay behind.
        let mut builder = Instance::builder();
        for node in instance.nodes() {
            builder
                .add_node(times(instance.vector(node.original_costs()))?)
                .expect("the instance's nodes are valid");
        }
        for edge in instance.edges() {
            let matrix = instance.matrix(edge.original_matrix());
            let scaled = builder
                .add_matrix(matrix.rows(), matrix.cols(), times(matrix.costs())?)
                .expect("the instance's matrices are valid");
            builder
                .add_edge(edge.first(), edge.second(), scaled)
                .expect("the instance's edges are valid");
        }
        builder.build().map_err(|error| match error {
            BuildError::CostRange => range,
            error => unreachable!("only the range can fail a scaled valid instance: {error}"),
        })
    }

    fn enforce_integer_vac<C: IntegerCost, Obs: Observer<C>>(
        state: &mut SearchState<'_, C, Obs>,
        upper_bound: C,
        stop: Stop,
    ) -> Outcome {
        state
            .enforce_virtual_arc_consistency(upper_bound, stop)
            .expect("VAC runs on a stable search node under its own cutoff")
    }

    fn integer_scale_cutoff<C: IntegerCost>(upper_bound: C, scale: NonZeroU32) -> C {
        if upper_bound.is_infinite() || upper_bound <= C::ZERO {
            return upper_bound.max(C::ZERO);
        }
        // A cutoff that saturates to ∞ only prunes less.
        (upper_bound - C::from(1))
            .saturating_mul(C::from(scale.get()))
            .saturating_add(C::from(1))
    }

    fn unscale_integer_bound<C: IntegerCost>(bound: C, scale: NonZeroU32) -> C {
        debug_assert!(
            bound >= C::ZERO && !bound.is_infinite(),
            "a scaled lower bound is finite and not negative"
        );
        let scale = C::from(scale.get());
        let remainder = if bound % scale > C::ZERO { C::from(1) } else { C::ZERO };
        bound / scale + remainder
    }

    impl Sealed for f64 {
        fn root_certificate<Obs>(
            _graph: &WorkingGraph<'_, Self, Obs>,
            _slot: Option<&Self::Slot>,
        ) -> Option<Certificate> {
            None
        }

        fn certified_bound(_certificate: Certificate, _offset: Self) -> Bound<Self, Certificate> {
            unreachable!("f64 solves have no certificate")
        }

        const SATURATES: bool = false;

        const SPLITS: bool = false;

        fn rises_enough(before: Self, after: Self) -> bool {
            after > before && rises_relatively(before, after)
        }

        fn scaled(_instance: &Instance<Self>, _scale: NonZeroU32) -> Result<Instance<Self>, SolveError> {
            Err(SolveError::VacNeedsIntegerCosts)
        }

        fn enforce_vac<Obs: Observer<Self>>(
            _state: &mut SearchState<'_, Self, Obs>,
            _upper_bound: Self,
            _stop: Stop,
        ) -> Outcome {
            unreachable!("f64 instances are never scaled for VAC")
        }

        fn scale_cutoff(_upper_bound: Self, _scale: NonZeroU32) -> Self {
            unreachable!("f64 instances are never scaled for VAC")
        }

        fn unscale_bound(_bound: Self, _scale: NonZeroU32) -> Self {
            unreachable!("f64 instances are never scaled for VAC")
        }
    }
}

/// How the search branches on a node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Branching {
    /// One branch per live option, each assigning it.
    DWay,
    /// Two branches on the first option in value order: assign it, then
    /// remove it.
    Binary,
}

/// How the search picks the node to branch on, the variable ordering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// A selection rule of the RN heuristic, which reads only the current
    /// graph.
    Rule(Selection),
    /// dom/wdeg with last-conflict (Boussemart et al. 2004, Lecoutre et al.
    /// 2009), as toulbar2 orders by default.
    ///
    /// - **Last-conflict.** After a branch fails, the search branches next on
    ///   the node of the failed decision, an assignment or a removal, for as
    ///   long as that node is a candidate: not eliminated and with more than
    ///   one live option. The first time it is not, the search forgets it
    ///   until the next failure.
    /// - **dom/wdeg.** Otherwise it picks the candidate with the smallest
    ///   ratio of live options to the summed weights of its live edges. Ties
    ///   go to the lowest node id. A candidate without live edges has
    ///   no weight and ranks after every other.
    /// - **Weights.** Each edge starts at weight 1 and gains 1 for each
    ///   failure blamed on it. A failure is a branch whose propagation fails.
    ///   It is blamed on the edge that propagation last worked on: for a
    ///   hard-support wipeout, the edge whose ∞ entries removed the last
    ///   option; for a bound failure, where unary projection empties a domain
    ///   against the upper bound or the lower bound reaches it, the edge of
    ///   the run's latest edge step, toulbar2's last conflict constraint.
    ///   An edge step is a revision of one endpoint of an edge, by hard
    ///   propagation or edge projection, a revision of an edge towards its
    ///   earlier endpoint under [`Consistency::Fdac`] or
    ///   [`Consistency::Edac`], a revision of each edge of a node that an
    ///   existential repair under [`Consistency::Edac`] gives full supports,
    ///   or RE, RI or RM on the edge they use.
    ///   A failure with no edge step in its run, such as a decision that
    ///   empties a domain, changes no weight but still sets the last conflict.
    ///   A branch pruned by its bound before it is tried, an abandoned partial
    ///   region and a failed root are not failures.
    /// - **Lifetime.** Weights are search statistics, not search state: they
    ///   survive backtracking and never prune. An edge that RII created keeps
    ///   its weight only while it exists. Undo releases it, and an edge that
    ///   a later reduction creates at the same index starts at weight 1, even
    ///   when it equals the released one.
    ///
    /// The search stays deterministic: the same inputs and node limit give
    /// the same result and node count.
    WeightedDegree,
}

/// The soft arc consistency that propagation enforces at each search node,
/// which decides the strength of the lower bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Consistency {
    /// AC* (Larrosa & Schiex 2004): every node has an option of zero unary
    /// cost, and every live option at either end of an edge has an option at
    /// the other end with which the edge costs zero.
    AcStar,
    /// FDAC* (Larrosa & Schiex 2003): AC*, and directional arc consistency
    /// along a fixed node order. Every live option a at the earlier end of
    /// each edge has a full support b at the later end, an option with which
    /// the edge costs zero and whose own unary cost is zero. To keep it, the
    /// later node's unary costs move through the edge into the earlier node,
    /// where they collect and raise the lower bound.
    ///
    /// - **Order.** Nodes come in ascending id, toulbar2's default order, so
    ///   the earlier end of an edge is the node with the lower id. `root`
    ///   says whether the root also propagates in the reverse order.
    /// - **Created edges.** An edge that RII creates during search takes part
    ///   from its creation, like the edges of the instance, with the same
    ///   order. Nothing is kept per edge, so an edge created at the index of
    ///   one that backtracking released starts afresh.
    /// - **Stopping rule.** The latest node that needs a revision goes first,
    ///   and revising a node can only call for revisions of earlier ones, so
    ///   propagation sweeps the nodes in descending waves. A new wave starts
    ///   only after propagation removes an option, disconnects an edge or
    ///   creates one, which bounds the work on any cost type. On i64 the rule
    ///   never stops work that is needed, and each search node reaches the
    ///   FDAC* closure. On f64, rounding in the repairs of AC* can call for a
    ///   revision that no such event allows, and the rule drops it. The
    ///   result is then a weaker state, which keeps AC* and every full
    ///   support except those that only rounding broke. Either way, the same
    ///   inputs give the same result.
    Fdac {
        /// How the root enforces DAC.
        root: RootDac,
    },
    /// EDAC* (Larrosa, de Givry, Heras & Zytnicki 2005): FDAC*, and
    /// existential arc consistency. Every live node has an option of zero
    /// unary cost that has a full support on every incident live edge at
    /// once. To keep it, a node without such an option takes cost from its
    /// neighbours' unary costs through the edges until every option has full
    /// supports, which leaves every option that lacked one with a positive
    /// unary cost that moves into the lower bound.
    ///
    /// - **Counted unit.** `budget` counts existential repairs: steps at a
    ///   node with no such option that give every live option of the node a
    ///   full support on each incident live edge. Checks that find a
    ///   supported option write nothing and are not counted.
    /// - **Reset.** The budget resets for each propagation run at a search
    ///   node: the run at the root and the run after each decision or
    ///   replayed batch of decisions.
    /// - **Exhaustion.** When a run would make one repair more than `budget`,
    ///   existential repairs stop for the rest of that run. Hard propagation,
    ///   the reductions, AC* and DAC still finish, so the node ends in the
    ///   FDAC* state, and search continues as after a complete run. Later
    ///   runs revisit only the nodes that their own changes wake.
    /// - **Termination.** On any cost type a run makes at most `budget`
    ///   repairs, checks write nothing, and each repair adds at most one wave
    ///   of DAC work.
    /// - **f64.** Rounding can make repairs that gain nothing. The budget
    ///   ends them, and the result keeps the f64 state described for
    ///   [`Fdac`](Self::Fdac).
    /// - **Root.** `root` says whether the root also propagates in the
    ///   reverse DAC order. Each such propagation run has its own budget.
    /// - **toulbar2.** toulbar2's `maxEACIter` of 10,000 counts rounds of its
    ///   whole propagation loop and, once passed, switches to FDAC for the
    ///   rest of the solve. Here repairs are counted, the budget holds per
    ///   run, and existential repairs wait for the FDAC* fixpoint rather
    ///   than coming first in each round, so node counts can differ from
    ///   toulbar2's. toulbar2's root also always runs the alternating passes
    ///   of [`RootDac::Alternating`], which account for most of the
    ///   difference between its root bound and that of [`RootDac::Once`] on
    ///   the instances measured. With them the root bound is within about
    ///   1.6% of toulbar2's, or above it.
    Edac {
        /// The most existential repairs in one propagation run.
        budget: u64,
        /// How the root enforces DAC.
        root: RootDac,
    },
}

/// How the root enforces DAC under [`Consistency::Fdac`] and
/// [`Consistency::Edac`]. The search below the root always propagates in
/// ascending order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootDac {
    /// The root propagates to its fixpoint once, in ascending order, like any
    /// other search node.
    Once,
    /// After the root reaches its fixpoint, it propagates in rounds: once in
    /// descending order and once in ascending order again, each time with
    /// every node queued. Another round follows only while the last one
    /// raised the root's lower bound c₀ by more than 0.5% of the raised
    /// value. This is the loop of toulbar2's `Solver::preprocessing` (its
    /// "Reverse original DAC dual bound" output), which toulbar2 always runs
    /// and no option turns off.
    ///
    /// - **Why it helps.** The cost moves of FDAC and EDAC are not monotone,
    ///   so their fixpoints depend on the order of the moves. A pass
    ///   in the reverse order moves cost to where the next ascending pass
    ///   can collect more of it into c₀. Either order alone gives a weaker
    ///   bound on the instances measured.
    /// - **Search.** The rounds end in ascending order, so every search node
    ///   below keeps the FDAC* or EDAC* closure that order gives.
    /// - **Cost.** The rounds are propagation runs of the root, not search
    ///   nodes, so they count no nodes. A round fails the root if it proves
    ///   that nothing costs less than the upper bound.
    /// - **Termination.** c₀ never falls and must rise strictly for another
    ///   round, which ends the rounds on any cost type.
    /// - **Proofs.** The rounds make the same kinds of moves as any
    ///   propagation run, and the root's bound and certificate are read
    ///   after them.
    Alternating,
}

/// Where RII, the degree-two reduction, runs ([`Config::rii`]).
///
/// - **What it keeps.** RII eliminates a node of degree two and joins its
///   neighbours by an edge that carries the least cost through it, which
///   backpropagation reads to choose the node's option at a leaf.
/// - **Certificates.** An edge that RII creates while the root propagates
///   leaves an i64 result without a certificate, under
///   [`Root`](Self::Root) as under [`Search`](Self::Search).
/// - **Proofs.** [`proof::solve_exact`](crate::proof::solve_exact) logs each
///   elimination with `red`-introduced literals wherever it runs, and refuses
///   RII together with dead-end elimination or VAC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rii {
    /// RII never runs.
    Off,
    /// RII runs only in the root's first propagation to its fixpoint, after
    /// the assumptions. The nodes it eliminates there stay eliminated, with
    /// their reconstruction data, and no later propagation runs it: not the
    /// root's later passes, such as alternating DAC rounds or VAC, and no
    /// search node below the root.
    Root,
    /// RII runs at the root and at every search node.
    Search,
}

/// Whether and how propagation removes dominated options by dead-end
/// elimination (DEE; de Givry, Prestwich & O'Sullivan 2013), after the soft
/// arc consistency.
///
/// - **The test.** An option b of a node goes when another option a, its
///   witness, is no worse in every completion whose cost with b stays below
///   the upper bound: when a's unary cost plus, on each edge, the most that a
///   costs more than b with an option of the neighbour that b can take below
///   the bound, is at most b's unary cost. The same check also removes every
///   other option whose unary cost is at least a's unary cost plus, on each
///   edge, the most that a costs with any option of the neighbour. All of
///   these costs are the reparametrised costs of the search node.
/// - **What it keeps.** DEE moves no cost, so the lower bound and the
///   certificate stay as they are. It keeps an optimal assignment but not
///   every one, so the search still proves the optimum.
/// - **When it runs.** At every search node, once hard propagation, the
///   reductions and the soft arc consistency have reached their fixpoint, on
///   the nodes whose options or costs changed and their neighbours.
/// - **f64.** The comparisons are exact, with no tolerance. On f64 a removal
///   can lose at most the rounding error of the reparametrised costs, within
///   what an f64 result means.
/// - **Proofs.** [`proof::solve_exact`](crate::proof::solve_exact) logs each
///   removal as a dominance step in depth-first search without restarts,
///   RII or RM, and refuses DEE otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dee {
    /// No dead-end elimination, toulbar2's DEE=0.
    Off,
    /// Restricted DEE (DEEr), toulbar2's DEE=1. Each check looks at one pair
    /// of options of a node: a, the lowest option of least unary cost, and
    /// b, the highest option of greatest unary cost. It tries a as b's
    /// witness, then b as a's, and repeats on the new pair while either
    /// removes an option. toulbar2 takes its EAC support value as a, so node
    /// counts can differ from toulbar2's.
    Restricted,
    /// [`Restricted`](Self::Restricted) below the root, and at the root,
    /// after the root reaches its fixpoint and any alternating DAC rounds,
    /// one check of every node over every pair of its live options, in index
    /// order: soft neighbourhood substitutability, toulbar2's DEE=2. toulbar2
    /// repeats those checks until nothing changes; here each node gets them
    /// once, and later checks of the root use the restricted pairs, which
    /// bounds the cost of the root.
    RootSubstitutability,
}

/// Virtual arc consistency, VACε (Cooper et al. 2010), at the root and at
/// search nodes down to [`depth`](Self::depth), on an instance whose costs
/// are multiplied by [`scale`](Self::scale), K.
///
/// - **The scaled instance.** The solve builds it once per worker, before
///   any search, from the original tables times K, and refuses with
///   [`SolveError::ScaledCostRange`] when the scaled costs leave the range
///   that [`Instance::builder`] accepts. The search, its propagation below
///   the root included, runs on it.
/// - **ε.** VAC raises c₀ only through thresholds θ ≥ 1 in the scaled
///   costs, so ε is one scaled unit, 1/K in the caller's scale. VAC runs
///   after the root's fixpoint and any alternating DAC rounds and DEE pair
///   checks, in up to 32 stages each followed by the fixpoint again. A stage
///   tries up to 20 power-of-two thresholds from the highest down, then 1.
///   At each it stops after 5 consecutive gains each smaller than θ, or
///   after 1,000 gains.
/// - **Depth.** The depth of a search node is the number of decisions on
///   its path after the assumptions; the root is at depth 0. Each search
///   node within the depth runs the same stages once its propagation ends
///   stable, each followed by propagation under the node's own stopping
///   rule. Its cost moves are trailed EPTs, so backtracking undoes them
///   exactly. Deeper nodes run the configuration's consistency alone, on
///   the scaled instance. Depth D matches toulbar2's `vac` option
///   at D + 1.
/// - **The caller's scale.** Solution costs are priced on the original
///   instance. A scaled bound b becomes ⌈b/K⌉ plus the offset, which is
///   sound because every scaled assignment cost is a multiple of K. With an
///   incumbent at U above the offset, the search prunes at a scaled bound
///   of K·(U − 1) + 1, which loses no cheaper solution. The certificate
///   records K; [`Certificate::bound`] is in the instance's normalised
///   scale and [`Certificate::check`] reads the original instance.
/// - **Refusals.** f64 and [`Lex`] solves refuse VAC with
///   [`SolveError::VacNeedsIntegerCosts`], and HBFS and its parallel forms
///   with [`SolveError::UnsupportedVac`]. Proof mode covers VAC, but refuses
///   it together with RII or RM with
///   [`ProofError::VirtualArcConsistency`](crate::proof::ProofError::VirtualArcConsistency).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Vac {
    /// K, the factor that every cost is multiplied by.
    pub scale: NonZeroU32,
    /// The deepest search node that enforces VAC; 0 enforces it at the root
    /// only.
    pub depth: u32,
}

impl Vac {
    /// K = 1000, so ε is a thousandth of a cost unit, at the root only:
    /// the VAC of `pbqp.dfs_bab_wdeg_vac_root`.
    pub const ROOT: Self = Self {
        scale: NonZeroU32::new(1000).expect("1000 is not zero"),
        depth: 0,
    };

    /// K = 1000 down to depth 2, at most 7 search nodes per run under
    /// binary branching: the VAC of `pbqp.dfs_bab_wdeg_vac`. Depth 2 proved
    /// as many pairwise instances as depths 4 and 8 in the least time, and
    /// depth 16 proved one fewer.
    pub const DEFAULT: Self = Self { depth: 2, ..Self::ROOT };
}

/// How the search explores the tree of search nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strategy {
    /// Depth-first branch and bound, which restores search nodes by
    /// trailing.
    Dfs,
    /// Depth-first branch and bound that restarts from the root on the Luby
    /// schedule (Luby, Sinclair & Zuckerman 1993).
    ///
    /// - **Unit.** The i-th run ends once `unit` × luby(i) of its search
    ///   nodes have failed, where luby is 1, 1, 2, 1, 1, 2, 4, … A failed
    ///   search node is a branch whose propagation fails, the count that
    ///   [`Order::WeightedDegree`] learns from. Counting failures rather than
    ///   time keeps runs deterministic.
    /// - **What carries over.** The incumbent, which the value order prefers,
    ///   and the ordering's learned state, dom/wdeg weights and the last
    ///   conflict. Nothing else does: the open nodes of a run are dropped.
    /// - **Completeness.** Each run covers the whole tree and limits grow
    ///   without bound, so a run that exhausts the tree ends the search and
    ///   alone proves its result.
    /// - **Lower bound.** As under DFS, from the current run's open regions;
    ///   reported bounds still only rise.
    ///
    /// Proof mode logs each run as DFS, and deletes an abandoned run's
    /// steps at its restart, keeping its solutions ([`proof`](crate::proof)).
    LubyDfs {
        /// The failed search nodes of one Luby unit. It is non-zero, since a
        /// run with no failures to spend would restart before it branched.
        unit: NonZeroU64,
    },
    /// Hybrid best-first search (Allouche et al. 2015): depth-first dives of
    /// at most Z backtracks, between which the search jumps to the open node
    /// of least bound.
    ///
    /// - **Open nodes.** When a dive would backtrack once more, every branch
    ///   still open on its stack becomes an open node: the decisions that
    ///   lead to it and the lower bound of its region. The search then takes
    ///   the open node of least bound, ties to the greatest depth and then to
    ///   the node suspended last, which is the branch that DFS would take
    ///   next. An open node whose bound reaches the incumbent's is dropped.
    /// - **Backtracks.** A backtrack is the exploration of a branch of a
    ///   search node that has already explored one. A branch pruned by its
    ///   bound is not explored, and so is not a backtrack.
    /// - **Z.** Z starts at 1. After each dive it doubles while the
    ///   recomputation, the decisions that restores replay, exceeds 10 % of
    ///   the search nodes, and halves while it stays under 5 %, within 1 to
    ///   2¹⁴, as in toulbar2.
    /// - **Restoration.** The search rebuilds an open node by replaying its
    ///   decisions from the root in one batch of propagation, which counts as
    ///   one search node. Replay can reach a different state from the one the
    ///   dive left, and the node's bound is the larger of its stored bound and
    ///   the replayed c₀. A replay that fails counts as a failed branch for
    ///   [`Order::WeightedDegree`].
    /// - **Lower bound.** The optimum is at least the least of the
    ///   incumbent's cost, the least bound in the open list, the bounds of
    ///   the regions open in the current dive and those abandoned. The search
    ///   reports it only when it rises, so reported bounds increase
    ///   strictly, as under DFS.
    /// - **Ordering.** dom/wdeg weights and the last conflict persist across
    ///   jumps.
    ///
    /// Proof mode logs it sequentially, and the proof of a stopped solve
    /// concludes the lower bound it reports ([`proof`](crate::proof)).
    Hbfs,
    /// [`Hbfs`](Self::Hbfs) on [`Inputs::threads`] worker threads, which take
    /// their work from one shared open list (Beldjilali et al. 2022).
    ///
    /// - **Hand-out.** The calling thread is a master that owns the open
    ///   list and does not search. It leases the open node of least bound,
    ///   in the order of [`Hbfs`](Self::Hbfs), to each idle worker as the
    ///   decisions that lead to it and its bound. The worker rebuilds the
    ///   node by replay, dives below it with at most Z backtracks, and sends
    ///   back the branches still open on its stack, which join the open list.
    ///   Each worker owns its search state, its ordering, whose dom/wdeg
    ///   weights persist across its leases, and its own Z, adapted to its own
    ///   replays as under [`Hbfs`](Self::Hbfs). Only open nodes, bounds and
    ///   the incumbent cross threads.
    /// - **Termination.** Only the master changes the open list, and a lease
    ///   stays outstanding until the master has added the branches it sends
    ///   back. So when the open list is empty, after the incumbent's bound has
    ///   pruned it, and no lease is outstanding, no work can be in flight:
    ///   every region is closed under a bound read from the incumbent, which
    ///   proves the incumbent optimal, or the instance infeasible without
    ///   one.
    /// - **Lower bound.** The optimum is at least the least of the
    ///   incumbent's cost and the bound of every region not yet closed: the
    ///   queued open nodes, each leased node at its bound until the master
    ///   has merged what its worker sends back, and every region returned or
    ///   closed under a cutoff, capped at that cutoff. The master reports it
    ///   when it rises, so reported bounds increase strictly.
    /// - **Stops.** On a limit or a stop, workers return what is still open,
    ///   and the result's bound covers it.
    /// - **Threads and nodes.** The solve uses one thread more than
    ///   [`Inputs::threads`], the master, which mostly waits. Each worker
    ///   propagates the root, so the node count includes one root per
    ///   worker.
    /// - **Determinism.** One thread repeats [`Hbfs`](Self::Hbfs) node for
    ///   node, with the same result. With more, the cost of a proved optimum
    ///   and an infeasibility verdict are fixed, while the optimal
    ///   assignment, node counts, bounds and the results of stopped solves
    ///   can vary from run to run.
    ///
    /// Proof mode refuses it, even on one thread.
    ParallelHbfs,
    /// [`Hbfs`](Self::Hbfs) on up to [`Inputs::threads`] worker threads in
    /// bulk-synchronous rounds, whose result does not depend on the thread
    /// count or on timing.
    ///
    /// - **Rounds.** The calling thread is a master that owns the open list,
    ///   as under [`ParallelHbfs`](Self::ParallelHbfs). Each round it sends
    ///   out the `tasks` best open nodes, or fewer if fewer are open, as
    ///   tasks. A task rebuilds its node by replay, dives below it with at
    ///   most Z backtracks and at most 1,000 search nodes, and returns the
    ///   branches still open. The root is the only task of the first round.
    /// - **Lanes.** Task i of a round searches with the ordering, dom/wdeg
    ///   weights and last conflict included, and the Z that task i of the
    ///   round before left, whichever thread runs it. Weights blamed on edges
    ///   that reductions created during a task are dropped at its end.
    /// - **Upper bound.** A task prunes with the incumbent of its round's
    ///   start, tightened only by its own solutions.
    /// - **Barrier.** After every task of a round has returned, the master
    ///   takes their results in task order: it offers each solution to the
    ///   incumbent, which keeps the cheapest, ties to the lexicographically
    ///   smaller assignment, and adds each task's open nodes to the open list.
    /// - **Termination and lower bound** are those of
    ///   [`ParallelHbfs`](Self::ParallelHbfs); no task is outstanding between
    ///   rounds.
    /// - **Limits.** The master checks the limits and the observer's stop
    ///   only between rounds, and splits the nodes left over a round's tasks,
    ///   so the node limit is never passed. A time limit or a stop decides
    ///   only after which round the search ends. The observer receives
    ///   solutions and bounds at the barriers.
    /// - **Threads and nodes.** The solve uses at most `tasks` worker
    ///   threads, and the master. Each worker propagates the root before its
    ///   first task, but the node count includes the root once.
    /// - **Determinism.** For the same `tasks`, inputs and node limit, the
    ///   status, solution, lower bound, certificate, node count and the
    ///   solutions and bounds the observer receives are the same on every
    ///   run and at every thread count. Only the elapsed time varies, and
    ///   with a time limit, the round the search stops after.
    ///
    /// Proof mode refuses it, even on one thread.
    DeterministicHbfs {
        /// The most open nodes that one round sends out, k. It fixes how the
        /// search splits its work, while the thread count only decides how
        /// many of a round's tasks run at once.
        tasks: NonZeroUsize,
    },
}

impl Strategy {
    /// Returns whether the strategy searches on threads of its own, which
    /// portfolios and proof mode refuse.
    pub fn is_parallel(self) -> bool {
        matches!(self, Self::ParallelHbfs | Self::DeterministicHbfs { .. })
    }

    /// Returns whether the strategy keeps open nodes outside DFS's stack,
    /// which a discrepancy limit refuses.
    fn is_frontier(self) -> bool {
        matches!(self, Self::Hbfs | Self::ParallelHbfs | Self::DeterministicHbfs { .. })
    }
}

/// A local search that improves on the RN seed of an exact search before
/// the search starts ([`Config::local_search`]).
///
/// - **Start.** It starts from the solution of [`Config::seed`], or of
///   `pbqp.rn_llvm` if the configuration has no RN seed, also when that
///   solution has an infinite cost; if RN wipes out, from an assignment that
///   takes at every node an option drawn uniformly among those of finite
///   unary cost that the assumptions leave. It does not run when RN solves the
///   instance under the assumptions or proves it infeasible under them, nor,
///   as RN does not, with a warm start.
/// - **Offers.** Each improving solution it finds goes to the incumbent
///   before the search starts, as RN's does, so the search prunes against the
///   best of them.
/// - **Assumptions.** An option that they exclude counts as one of infinite
///   unary cost, so no solution it finds takes one.
/// - **Budget.** It makes at most [`moves`](Self::moves) moves, counted as
///   [`local_search`] counts them, which are not search
///   nodes. It stops early once the solve must stop: at a limit, or when it
///   is stopped. Its
///   random draws come from a generator seeded with 0, so the seed repeats
///   with the same inputs.
/// - **Proofs.** In proof mode each offered solution is logged with `soli`,
///   as RN's is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalSearchSeed {
    /// The local-search method.
    pub method: local_search::Method,
    /// The most moves it makes.
    pub moves: NonZeroU64,
}

/// A configuration of [`solve`].
///
/// It has a text form, which [`Display`] prints and
/// [`FromStr`](std::str::FromStr) parses; see
/// [Configuration text](self#configuration-text).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Config {
    /// How the search branches on the node it picks.
    pub branching: Branching,
    /// How the search picks the node to branch on, the variable ordering.
    pub order: Order,
    /// The RN configuration that seeds the upper bound, if any. RN runs on the
    /// options that the assumptions leave. A warm start replaces it.
    pub seed: Option<heuristic::Config>,
    /// The local search that improves on the RN seed before the search
    /// starts, if any. A warm start replaces it too.
    pub local_search: Option<LocalSearchSeed>,
    /// Where RII, the degree-two reduction, runs. An edge it creates while
    /// the root propagates leaves an i64 result without a certificate.
    pub rii: Rii,
    /// Whether RM, the merge reduction, runs at every search node. No named
    /// configuration turns it on. Like RII, an edge it creates while the root
    /// propagates leaves an i64 result without a certificate.
    pub rm: bool,
    /// The soft arc consistency that each search node enforces.
    pub consistency: Consistency,
    /// Whether and how each search node removes dominated options.
    pub dee: Dee,
    /// Whether the root and the search nodes down to a depth enforce VACε
    /// on a scaled instance, under DFS or Luby restarts on i64 or i128 only.
    pub vac: Option<Vac>,
    /// Whether the search keeps the LAP clique bound for the colouring core,
    /// a redundant global slot beside c₀ in the Δ state, under DFS or
    /// Luby restarts.
    ///
    /// - **Cliques.** Once, at the stable root after its EDAC and any VAC,
    ///   the search takes one greedy clique of the ∞ graph per live seed
    ///   node, grown through its live ∞ neighbours by descending ∞ degree,
    ///   then ascending id. It then repeatedly selects the candidate,
    ///   restricted to the nodes not yet selected, whose LAP value less its
    ///   nodes' least residual unary costs is largest and positive, until
    ///   none gains. The selected cliques are node-disjoint and stay fixed;
    ///   below the root an eliminated node counts only at cost 0.
    /// - **Resources.** The ∞ entries come from the sum of each node pair's
    ///   matrices. Options joined by an ∞ entry that is the only ∞ of its row
    ///   and its column form register fragments, by union-find. Within a
    ///   clique, a fragment's live options form a capacity-one resource when
    ///   they lie at distinct nodes, number at least two and are pairwise ∞.
    /// - **Unsupported patterns.** Every other option, whatever its ∞
    ///   entries, is unbounded spill for its clique, which only weakens the
    ///   bound.
    /// - **The bound.** Each clique's LAP assigns its nodes to resources or
    ///   to a private spill column at their residual unary costs. The slot,
    ///   the sum of the cliques' dual values, adds to c₀: it fails a search
    ///   node when c₀ plus the slot reaches the pruning top, and is otherwise
    ///   the floor of the node's branches and of the root's bound and
    ///   certificate. Forced-pair costs of each clique remove the options
    ///   that the bound prices at the top.
    /// - **When.** At the root and at every search node whose propagation
    ///   ends stable, after VAC; a Luby restart returns to the root's slot.
    ///   Each evaluation re-solves each clique from its last result. In the
    ///   search of one of the root's [components](self#components) it covers
    ///   the nodes of that component alone.
    /// - **Refusals.** HBFS and its parallel forms refuse it with
    ///   [`SolveError::UnsupportedCliqueBound`], [`Lex`] solves with
    ///   [`SolveError::CliqueBoundNeedsScalarCosts`], since a LAP sums
    ///   unboundedly many costs, and proof mode outside DFS and Luby
    ///   restarts, or with dead-end elimination, VAC, RII or RM, with
    ///   [`ProofError::CliqueBound`](crate::proof::ProofError::CliqueBound).
    ///   On f64 it runs without a certificate, as the rest of the search does.
    /// - **Proofs.** A proof derives each failure, pruned branch and
    ///   forced-pair removal of the slot from the cliques' duals or a Hall
    ///   set, as [`proof`](crate::proof#proofs) describes.
    pub lap: bool,
    /// Whether the stable root removes the options that a strictly improving
    /// substitution displaces (Shekhovtsov, Swoboda & Savchynskyy, arXiv
    /// 1508.07902), under DFS or Luby restarts.
    ///
    /// - **The map.** Each node keeps a set K of its live options, holding
    ///   its option in a test labelling y, and maps the rest, Y, to that
    ///   option: the incumbent's option where it is live, otherwise the
    ///   option of least reparametrised unary cost. The map is strictly
    ///   improving when it lowers the cost of every assignment that it
    ///   changes, and then no optimum uses an option of Y.
    /// - **The proof.** A lower bound of the reduced difference problem ḡ
    ///   (the paper's Def 6.1) proves it: the search's own soft arc
    ///   consistency on a separate state of ḡ, then on integer VACε on ḡ scaled
    ///   by K = 1000. Starting from K = {y}, each round moves to K every
    ///   option of Y that an assignment of zero reparametrised cost could
    ///   use (the arc-consistent closure of the zero options and pairs), or
    ///   whose cost a negative bound does not lift above zero, until none
    ///   moves; the options left in Y are removed.
    /// - **When.** Once, at the stable root after its EDAC, any check of
    ///   every pair of options and any VAC, followed by one propagation to
    ///   the fixpoint, and before the LAP clique bound. It checks the time
    ///   and node budget before each round and removes nothing once it is
    ///   spent.
    /// - **What it keeps.** Every assignment of least cost within the
    ///   current domains. The removals are not logical consequences, so a
    ///   later bound must not treat them as such; search only needs one
    ///   optimum to survive.
    /// - **Refusals.** HBFS and its parallel forms refuse it with
    ///   [`SolveError::UnsupportedSubstitution`], and proof mode with
    ///   [`ProofError::Substitution`](crate::proof::ProofError::Substitution).
    ///   On f64 it runs without VACε and without a certificate, and its
    ///   comparisons round as dead-end elimination's do.
    pub subst: bool,
    /// Whether the stable root solves its residual problem by bucket
    /// elimination when it is narrow enough (Dechter 1999; Bertelè & Brioschi
    /// 1972), under DFS or Luby restarts.
    ///
    /// - **The problem.** The residual problem R holds the nodes that no
    ///   reduction eliminated, their live options and reparametrised costs.
    ///   Its optimum, completed by backpropagation, is an optimum within the
    ///   root's domains. Nodes with one live option are conditioned out
    ///   first; the rest are R's branching nodes, with dᵤ live options at u.
    /// - **The width measure.** π is campion-graph's min-fill order of the
    ///   branching nodes and their edges, and sep(v) holds v's later
    ///   neighbours in its fill graph. The measure is
    ///   μ = maxᵥ Σ_{u ∈ sep(v)} log₂ dᵤ bits, w·log₂ d at width w when every
    ///   domain has d options.
    /// - **The threshold and memory.** R is narrow when every message has at
    ///   most 2²⁰ costs, μ ≤ 20 (8 MiB of 8-byte costs), and the buckets
    ///   hold at most 2²⁴ bag tuples, Σᵥ dᵥ·Π_{u ∈ sep(v)} dᵤ ≤ 2²⁴, which
    ///   bounds the messages together to 2²³ costs, 64 MiB. Both are
    ///   computed exactly from π and the domain sizes before a cost is read.
    /// - **When.** Once, at the stable root after every other root pass
    ///   (EDAC, any check of every pair, VAC, improving substitutions and
    ///   the LAP clique bound), and only if the root would branch. The
    ///   elimination runs along π and recovers the optimum in reverse,
    ///   the lowest live option on a tie. The solution, priced by the
    ///   checker, is offered if it beats the incumbent, and the search ends
    ///   at the root with one search node.
    /// - **Otherwise.** Above the threshold, and when a limit, a stop request
    ///   or the observer stops the elimination, the search continues exactly
    ///   as without it: the same events, nodes and result, plus the gate's
    ///   time. The elimination counts no search nodes of its own: the root
    ///   is the first, so a node limit of one stops the elimination at its
    ///   first check, and a limit of two or more lets it finish. Below the
    ///   threshold it can therefore finish `Optimal` under a node limit that
    ///   would stop the search without it.
    /// - **The certificate.** On i64 it stays the root's Δ-certificate of c₀,
    ///   taken before the elimination. It certifies the bound c₀, not the
    ///   optimum that the elimination finds; that rests on the elimination
    ///   being exact.
    /// - **Refusals.** HBFS and its parallel forms refuse it with
    ///   [`SolveError::UnsupportedBucketElimination`], and proof mode with
    ///   [`ProofError::BucketElimination`](crate::proof::ProofError::BucketElimination).
    ///   On f64 sums and minima round, and the result is not certified.
    pub bucket_elimination: bool,
    /// Decomposition during search: whether every stable search node below
    /// the root, not only the root, splits its region into independent
    /// components and solves them as an AND node
    /// ([Components](self#components)).
    ///
    /// Only a search that splits its root on one thread splits below it.
    /// With [`Inputs::threads`] above 1 the components of the root are
    /// searched in parallel, and none of them splits again. A solve with
    /// [`lap`](Self::lap) splits its root alone and ignores it, as does every
    /// unsplit solve, f64 among them.
    pub dds: bool,
    /// Whether depth-first search breaks the symmetry of interchangeable
    /// registers, under DFS with binary branching.
    ///
    /// - **Fragments.** Options join when an ∞ entry of their node pair's
    ///   summed matrices is the only ∞ in its row and in its column, as for
    ///   [`lap`](Self::lap). A fragment is a union-find component of this
    ///   relation that holds at most one option per node; an option in no
    ///   such entry is a fragment of its own.
    /// - **Classes.** Two fragments over the same nodes swap when exchanging
    ///   their options at every one of those nodes keeps each unary cost and
    ///   each edge entry in a moved row or column: an exact automorphism of
    ///   the normalised costs. A class is a set of fragments every two of
    ///   which swap. A fragment that holds an option that an assumption
    ///   assigns or removes is in no class.
    /// - **The rule.** After the branch that assigns option r of node n
    ///   closes cleanly, the branch that removes r also removes from n each
    ///   live option of a fragment in the class of r's, unless an assignment
    ///   on the path takes an option of r's fragment or of the other one. A
    ///   closure is clean when the search abandoned nothing in the assigning
    ///   branch: no discrepancy cut, and no propagation that a budget or a
    ///   range fault stopped. Each removal is a decision of the path, but not
    ///   a discrepancy.
    /// - **Why it is sound.** Let B be the least of the incumbent's cost and
    ///   the bounds of the regions that the search abandoned; B never rises.
    ///   Every assignment that costs less than B and satisfies the
    ///   assumptions and the path's `Assign` decisions also satisfies its
    ///   `Remove` decisions. For the branch's own removal of r, that is
    ///   because the closed branch holds nothing below B. For a partner r',
    ///   take such an assignment with r' at n. The swap of the two fragments
    ///   fixes the assumptions and the path's `Assign` decisions, since
    ///   neither names an option of the two, and keeps the cost, so it gives
    ///   one with r at n, which the closed branch rules out. A search that
    ///   ends without abandoning a region has therefore proved its
    ///   incumbent, and any other reports a lower bound of at most B.
    /// - **Why only after a clean closure.** The argument holds after any
    ///   closure. But after a cut or a stopped propagation, r's branch was
    ///   not searched to the end, so a limited search still looks for a
    ///   solution under r'.
    /// - **Beside the bounds and reductions.** Pruning, soft arc
    ///   consistency, [`vac`](Self::vac), whose scale multiplies every cost
    ///   alike, [`lap`](Self::lap), [`rii`](Self::rii), [`rm`](Self::rm) and
    ///   [`bucket_elimination`](Self::bucket_elimination) each claim
    ///   something about every assignment within the live options that is
    ///   cheaper than the incumbent: a bound on its cost, or that it avoids
    ///   an option. None relies on how an option left the domain, so a
    ///   symmetric removal is to them a branch decision like any other. The
    ///   LAP clique bound in particular matches the live options at their
    ///   residual costs. It may prune the branch of r that the rule then
    ///   counts as closed, since its bound covers every assignment there.
    /// - **Beside the inputs.** A warm start or a local-search seed only
    ///   lowers the incumbent's cost. A time or node limit, a cancellation
    ///   and a cost range fault end the search before another branch leaves
    ///   its search node. A discrepancy limit abandons what it cuts. In a
    ///   [portfolio](self#portfolios), a region that another worker closed
    ///   holds nothing cheaper than the shared incumbent, whatever the path,
    ///   so a symmetric worker adopts it and publishes none.
    /// - **When.** The fragments are found when the rule first applies, and
    ///   the fragments over one node set are classified when the rule first
    ///   reaches them, so a solve that its root decides pays nothing.
    ///   [`Solved::symmetry`] reports the removals and the classes.
    /// - **Unsplit.** The solve never splits into components
    ///   ([Components](self#components)), since a component's completion is
    ///   no clean closure of a whole branch.
    /// - **Refusals.** Strategies other than [`Strategy::Dfs`] refuse it with
    ///   [`SolveError::UnsupportedSymmetry`]: a restart or an open list
    ///   leaves branches before their siblings close. D-way branching has no
    ///   branch that removes, and refuses it with
    ///   [`SolveError::SymmetryNeedsBinaryBranching`]. Dead-end elimination
    ///   removes options that some optima take, and improving substitutions
    ///   options that assignments cheaper than the incumbent take, so a
    ///   closed branch no longer rules out the images of what it lost; they
    ///   refuse it with [`SolveError::SymmetryNeedsDeeOff`] and
    ///   [`SolveError::SymmetryNeedsSubstitutionOff`]. Decomposition during
    ///   search closes components, not branches, and refuses it with
    ///   [`SolveError::SymmetryNeedsDdsOff`]. Proof mode has no step for the
    ///   removals, and refuses it with
    ///   [`ProofError::Symmetry`](crate::proof::ProofError::Symmetry).
    /// - **f64.** The swap check compares costs exactly, and a swapped
    ///   assignment's sum can round differently, as with dead-end
    ///   elimination.
    pub symmetry: bool,
    /// How the search explores the tree.
    pub strategy: Strategy,
}

impl Config {
    /// Binary branching on LLVM's rule, seeded by `pbqp.rn_llvm`:
    /// `pbqp.dfs_bab`.
    pub const DFS_BAB: Self = Self {
        branching: Branching::Binary,
        order: Order::Rule(Selection::Llvm),
        seed: Some(heuristic::Config::RN_LLVM),
        local_search: None,
        rii: Rii::Off,
        rm: false,
        consistency: Consistency::AcStar,
        dee: Dee::Off,
        vac: None,
        lap: false,
        subst: false,
        bucket_elimination: false,
        dds: false,
        symmetry: false,
        strategy: Strategy::Dfs,
    };

    /// [`DFS_BAB`](Self::DFS_BAB) with RII during search:
    /// `pbqp.dfs_bab_rii`. It is a benchmark id for measuring RII, not a
    /// registered algorithm.
    pub const DFS_BAB_RII: Self = Self {
        rii: Rii::Search,
        ..Self::DFS_BAB
    };

    /// [`DFS_BAB`](Self::DFS_BAB) ordered by dom/wdeg with last-conflict
    /// ([`Order::WeightedDegree`]): `pbqp.dfs_bab_wdeg`. It is a benchmark id
    /// for measuring the ordering, not a registered algorithm.
    pub const DFS_BAB_WDEG: Self = Self {
        order: Order::WeightedDegree,
        ..Self::DFS_BAB
    };

    /// [`DFS_BAB`](Self::DFS_BAB) with FDAC in place of AC*
    /// ([`Consistency::Fdac`]): `pbqp.dfs_bab_fdac`. It is a benchmark id for
    /// measuring the bound, not a registered algorithm.
    pub const DFS_BAB_FDAC: Self = Self {
        consistency: Consistency::Fdac { root: RootDac::Once },
        ..Self::DFS_BAB
    };

    /// [`DFS_BAB`](Self::DFS_BAB) with EDAC in place of AC*, with a budget
    /// of 10,000 existential repairs per propagation run
    /// ([`Consistency::Edac`]): `pbqp.dfs_bab_edac`. It is a benchmark id for
    /// measuring the bound, not a registered algorithm.
    pub const DFS_BAB_EDAC: Self = Self {
        consistency: Consistency::Edac {
            budget: 10_000,
            root: RootDac::Once,
        },
        ..Self::DFS_BAB
    };

    /// [`DFS_BAB`](Self::DFS_BAB) ordered by RN's ratio rule
    /// ([`Selection::Ratio`]): `pbqp.dfs_bab_ratio`. It is a benchmark id for
    /// measuring the ordering, not a registered algorithm.
    pub const DFS_BAB_RATIO: Self = Self {
        order: Order::Rule(Selection::Ratio),
        ..Self::DFS_BAB
    };

    /// [`DFS_BAB`](Self::DFS_BAB) ordered by RN's max-degree rule
    /// ([`Selection::MaxDegree`]): `pbqp.dfs_bab_max_degree`. It is a
    /// benchmark id for measuring the ordering, not a registered algorithm.
    pub const DFS_BAB_MAX_DEGREE: Self = Self {
        order: Order::Rule(Selection::MaxDegree),
        ..Self::DFS_BAB
    };

    /// [`DFS_BAB_FDAC`](Self::DFS_BAB_FDAC) ordered by dom/wdeg with
    /// last-conflict: `pbqp.dfs_bab_wdeg_fdac`. It is a benchmark id for
    /// measuring the combination, not a registered algorithm.
    pub const DFS_BAB_WDEG_FDAC: Self = Self {
        order: Order::WeightedDegree,
        ..Self::DFS_BAB_FDAC
    };

    /// [`DFS_BAB_EDAC`](Self::DFS_BAB_EDAC) ordered by dom/wdeg with
    /// last-conflict: `pbqp.dfs_bab_wdeg_edac`. It is registered at preview
    /// and is the default of the cost types whose
    /// [`ExactCost::DEFAULT_CONFIG`] names it.
    pub const DFS_BAB_WDEG_EDAC: Self = Self {
        order: Order::WeightedDegree,
        ..Self::DFS_BAB_EDAC
    };

    /// [`DFS_BAB_WDEG_FDAC`](Self::DFS_BAB_WDEG_FDAC) with RII during
    /// search: `pbqp.dfs_bab_wdeg_fdac_rii`. It is a benchmark id for
    /// measuring the combination, not a registered algorithm.
    pub const DFS_BAB_WDEG_FDAC_RII: Self = Self {
        rii: Rii::Search,
        ..Self::DFS_BAB_WDEG_FDAC
    };

    /// [`DFS_BAB_WDEG_EDAC`](Self::DFS_BAB_WDEG_EDAC) with RII during
    /// search: `pbqp.dfs_bab_wdeg_edac_rii`. It is a benchmark id for
    /// measuring the combination, not a registered algorithm.
    pub const DFS_BAB_WDEG_EDAC_RII: Self = Self {
        rii: Rii::Search,
        ..Self::DFS_BAB_WDEG_EDAC
    };

    /// [`DFS_BAB_WDEG_EDAC`](Self::DFS_BAB_WDEG_EDAC) with RII in the
    /// root's first propagation only ([`Rii::Root`]):
    /// `pbqp.dfs_bab_wdeg_edac_rii_root`. It is a benchmark id for measuring
    /// RII as a default candidate, not a registered algorithm.
    pub const DFS_BAB_WDEG_EDAC_RII_ROOT: Self = Self {
        rii: Rii::Root,
        ..Self::DFS_BAB_WDEG_EDAC
    };

    /// [`DFS_BAB_WDEG_EDAC`](Self::DFS_BAB_WDEG_EDAC) searched by hybrid
    /// best-first search ([`Strategy::Hbfs`]): `pbqp.hbfs_wdeg_edac`. It is a
    /// benchmark id for measuring the strategy, not a registered algorithm.
    pub const HBFS_WDEG_EDAC: Self = Self {
        strategy: Strategy::Hbfs,
        ..Self::DFS_BAB_WDEG_EDAC
    };

    /// [`HBFS_WDEG_EDAC`](Self::HBFS_WDEG_EDAC) on [`Inputs::threads`]
    /// worker threads ([`Strategy::ParallelHbfs`]): `pbqp.phbfs_wdeg_edac`.
    /// It is registered at preview as the parallel configuration that the S3
    /// speedup study chose.
    pub const PHBFS_WDEG_EDAC: Self = Self {
        strategy: Strategy::ParallelHbfs,
        ..Self::HBFS_WDEG_EDAC
    };

    /// [`HBFS_WDEG_EDAC`](Self::HBFS_WDEG_EDAC) in deterministic rounds of
    /// 8 tasks on up to [`Inputs::threads`] worker threads
    /// ([`Strategy::DeterministicHbfs`]): `pbqp.dhbfs_wdeg_edac`. It is
    /// registered at experimental.
    pub const DHBFS_WDEG_EDAC: Self = Self {
        strategy: Strategy::DeterministicHbfs {
            tasks: NonZeroUsize::new(8).unwrap(),
        },
        ..Self::HBFS_WDEG_EDAC
    };

    /// [`DFS_BAB_WDEG_EDAC`](Self::DFS_BAB_WDEG_EDAC) restarted on the Luby
    /// schedule with a unit of 100 failed search nodes
    /// ([`Strategy::LubyDfs`]): `pbqp.dfs_bab_wdeg_edac_luby`. It is a
    /// benchmark id for measuring restarts, not a registered algorithm.
    pub const DFS_BAB_WDEG_EDAC_LUBY: Self = Self {
        strategy: Strategy::LubyDfs {
            unit: NonZeroU64::new(100).unwrap(),
        },
        ..Self::DFS_BAB_WDEG_EDAC
    };

    /// [`DFS_BAB_WDEG_FDAC`](Self::DFS_BAB_WDEG_FDAC) with the alternating
    /// root passes ([`RootDac::Alternating`]): `pbqp.dfs_bab_wdeg_fdac_alt`.
    /// It is a benchmark id for measuring the root, not a registered
    /// algorithm.
    pub const DFS_BAB_WDEG_FDAC_ALT: Self = Self {
        consistency: Consistency::Fdac {
            root: RootDac::Alternating,
        },
        ..Self::DFS_BAB_WDEG_FDAC
    };

    /// [`DFS_BAB_WDEG_EDAC`](Self::DFS_BAB_WDEG_EDAC) with the alternating
    /// root passes ([`RootDac::Alternating`]): `pbqp.dfs_bab_wdeg_edac_alt`.
    /// It is registered at preview. It proves the same benchmark instances as
    /// `pbqp.dfs_bab_wdeg_edac` but is about 1% slower on the pairwise
    /// track.
    pub const DFS_BAB_WDEG_EDAC_ALT: Self = Self {
        consistency: Consistency::Edac {
            budget: 10_000,
            root: RootDac::Alternating,
        },
        ..Self::DFS_BAB_WDEG_EDAC
    };

    /// [`DFS_BAB_WDEG_EDAC`](Self::DFS_BAB_WDEG_EDAC) with restricted
    /// dead-end elimination ([`Dee::Restricted`]):
    /// `pbqp.dfs_bab_wdeg_edac_dee`. It is a benchmark id for measuring DEE,
    /// not a registered algorithm.
    pub const DFS_BAB_WDEG_EDAC_DEE: Self = Self {
        dee: Dee::Restricted,
        ..Self::DFS_BAB_WDEG_EDAC
    };

    /// [`DFS_BAB_WDEG_EDAC`](Self::DFS_BAB_WDEG_EDAC) with soft
    /// neighbourhood substitutability at the root and restricted dead-end
    /// elimination below it ([`Dee::RootSubstitutability`]):
    /// `pbqp.dfs_bab_wdeg_edac_dee_sns`. It is a benchmark id for measuring
    /// DEE, not a registered algorithm.
    pub const DFS_BAB_WDEG_EDAC_DEE_SNS: Self = Self {
        dee: Dee::RootSubstitutability,
        ..Self::DFS_BAB_WDEG_EDAC
    };

    /// [`DFS_BAB_EDAC`](Self::DFS_BAB_EDAC) ordered by RN's max-degree rule:
    /// `pbqp.dfs_bab_max_degree_edac`. It is a benchmark id for measuring
    /// ordering robustness, not a registered algorithm.
    pub const DFS_BAB_MAX_DEGREE_EDAC: Self = Self {
        order: Order::Rule(Selection::MaxDegree),
        ..Self::DFS_BAB_EDAC
    };

    /// [`DFS_BAB_EDAC`](Self::DFS_BAB_EDAC) restarted like
    /// [`DFS_BAB_WDEG_EDAC_LUBY`](Self::DFS_BAB_WDEG_EDAC_LUBY):
    /// `pbqp.dfs_bab_edac_luby`. It is a benchmark id for measuring ordering
    /// robustness, not a registered algorithm.
    pub const DFS_BAB_EDAC_LUBY: Self = Self {
        strategy: Self::DFS_BAB_WDEG_EDAC_LUBY.strategy,
        ..Self::DFS_BAB_EDAC
    };

    /// [`DFS_BAB_MAX_DEGREE_EDAC`](Self::DFS_BAB_MAX_DEGREE_EDAC) restarted
    /// like [`DFS_BAB_WDEG_EDAC_LUBY`](Self::DFS_BAB_WDEG_EDAC_LUBY):
    /// `pbqp.dfs_bab_max_degree_edac_luby`. It is a benchmark id for
    /// measuring ordering robustness, not a registered algorithm.
    pub const DFS_BAB_MAX_DEGREE_EDAC_LUBY: Self = Self {
        strategy: Self::DFS_BAB_WDEG_EDAC_LUBY.strategy,
        ..Self::DFS_BAB_MAX_DEGREE_EDAC
    };

    /// [`DFS_BAB_EDAC`](Self::DFS_BAB_EDAC) searched by hybrid best-first
    /// search: `pbqp.hbfs_edac`. It is a benchmark id for measuring ordering
    /// robustness, not a registered algorithm.
    pub const HBFS_EDAC: Self = Self {
        strategy: Strategy::Hbfs,
        ..Self::DFS_BAB_EDAC
    };

    /// [`DFS_BAB_MAX_DEGREE_EDAC`](Self::DFS_BAB_MAX_DEGREE_EDAC) searched by
    /// hybrid best-first search: `pbqp.hbfs_max_degree_edac`. It is a
    /// benchmark id for measuring ordering robustness, not a registered
    /// algorithm.
    pub const HBFS_MAX_DEGREE_EDAC: Self = Self {
        strategy: Strategy::Hbfs,
        ..Self::DFS_BAB_MAX_DEGREE_EDAC
    };

    /// [`DFS_BAB_WDEG_EDAC`](Self::DFS_BAB_WDEG_EDAC) with VACε at the root
    /// on an instance scaled by K = 1000 ([`Vac::ROOT`]):
    /// `pbqp.dfs_bab_wdeg_vac_root`. It is registered at experimental.
    pub const DFS_BAB_WDEG_VAC_ROOT: Self = Self {
        vac: Some(Vac::ROOT),
        ..Self::DFS_BAB_WDEG_EDAC
    };

    /// [`DFS_BAB_WDEG_EDAC`](Self::DFS_BAB_WDEG_EDAC) with VACε at the root
    /// and down to depth 2 on an instance scaled by K = 1000
    /// ([`Vac::DEFAULT`]): `pbqp.dfs_bab_wdeg_vac`. It is registered at
    /// experimental.
    pub const DFS_BAB_WDEG_VAC: Self = Self {
        vac: Some(Vac::DEFAULT),
        ..Self::DFS_BAB_WDEG_EDAC
    };

    /// [`DFS_BAB_WDEG_EDAC`](Self::DFS_BAB_WDEG_EDAC) with its RN seed
    /// improved by 10,000 moves of descent before the search
    /// ([`LocalSearchSeed`]): `pbqp.dfs_bab_wdeg_edac_ls`. It is registered at
    /// preview.
    pub const DFS_BAB_WDEG_EDAC_LS: Self = Self {
        local_search: Some(LocalSearchSeed {
            method: local_search::Method::Descent,
            moves: NonZeroU64::new(10_000).unwrap(),
        }),
        ..Self::DFS_BAB_WDEG_EDAC
    };

    /// [`DFS_BAB_WDEG_EDAC`](Self::DFS_BAB_WDEG_EDAC) with the LAP clique
    /// bound ([`lap`](Self::lap)): `pbqp.dfs_bab_wdeg_edac_lap`. It is
    /// registered at preview and is the default of the cost types whose
    /// [`ExactCost::DEFAULT_CONFIG`] names it.
    pub const DFS_BAB_WDEG_EDAC_LAP: Self = Self {
        lap: true,
        ..Self::DFS_BAB_WDEG_EDAC
    };

    /// [`DFS_BAB_WDEG_EDAC`](Self::DFS_BAB_WDEG_EDAC) with improving-substitution
    /// pruning at the root ([`subst`](Self::subst)):
    /// `pbqp.dfs_bab_wdeg_edac_subst`. It is registered at experimental.
    pub const DFS_BAB_WDEG_EDAC_SUBST: Self = Self {
        subst: true,
        ..Self::DFS_BAB_WDEG_EDAC
    };

    /// [`DFS_BAB_WDEG_EDAC`](Self::DFS_BAB_WDEG_EDAC) with bucket elimination
    /// of a narrow residual problem at the root
    /// ([`bucket_elimination`](Self::bucket_elimination)):
    /// `pbqp.dfs_bab_wdeg_edac_be`. It is registered at experimental.
    pub const DFS_BAB_WDEG_EDAC_BE: Self = Self {
        bucket_elimination: true,
        ..Self::DFS_BAB_WDEG_EDAC
    };

    /// [`DFS_BAB_WDEG_EDAC`](Self::DFS_BAB_WDEG_EDAC) with decomposition
    /// during search ([`dds`](Self::dds)): `pbqp.dfs_bab_wdeg_edac_dds`. It
    /// is registered at experimental.
    pub const DFS_BAB_WDEG_EDAC_DDS: Self = Self {
        dds: true,
        ..Self::DFS_BAB_WDEG_EDAC
    };

    /// [`DFS_BAB_WDEG_EDAC`](Self::DFS_BAB_WDEG_EDAC) breaking the symmetry
    /// of interchangeable registers ([`symmetry`](Self::symmetry)):
    /// `pbqp.dfs_bab_wdeg_edac_sym`. It is registered at experimental.
    pub const DFS_BAB_WDEG_EDAC_SYM: Self = Self {
        symmetry: true,
        ..Self::DFS_BAB_WDEG_EDAC
    };

    /// Returns the id that run records show for a named configuration, or
    /// `None` for any other combination. `algorithms.toml` registers
    /// `pbqp.dfs_bab`, `pbqp.dfs_bab_wdeg_edac`,
    /// `pbqp.dfs_bab_wdeg_edac_alt`, `pbqp.phbfs_wdeg_edac`,
    /// `pbqp.dhbfs_wdeg_edac`, `pbqp.dfs_bab_wdeg_vac_root`,
    /// `pbqp.dfs_bab_wdeg_vac`, `pbqp.dfs_bab_wdeg_edac_ls`,
    /// `pbqp.dfs_bab_wdeg_edac_lap`,
    /// `pbqp.dfs_bab_wdeg_edac_subst`, `pbqp.dfs_bab_wdeg_edac_be`,
    /// `pbqp.dfs_bab_wdeg_edac_dds` and `pbqp.dfs_bab_wdeg_edac_sym`; the
    /// others are benchmark ids.
    ///
    /// `pbqp.dfs_bab_wdeg_vac_root` is `pbqp.dfs_bab_wdeg_edac` with
    /// [`Vac::ROOT`]; its `vac_root` part stands in for `edac`.
    /// `pbqp.dfs_bab_wdeg_vac` is `pbqp.dfs_bab_wdeg_edac` with
    /// [`Vac::DEFAULT`]; its `vac` part stands in for `edac`. The
    /// benchmark ids follow
    /// `pbqp.STRATEGY[_ORDER][_CONSISTENCY][_dee|_dee_sns][_rii|_rii_root][_luby][_ls][_lap][_subst][_be][_dds][_sym]`, each part naming a
    /// change from [`DFS_BAB`](Self::DFS_BAB): `STRATEGY` is `dfs_bab`,
    /// `hbfs` for [`Strategy::Hbfs`], `phbfs` for
    /// [`Strategy::ParallelHbfs`] or `dhbfs` for
    /// [`Strategy::DeterministicHbfs`] with 8 tasks, `ORDER` is `ratio`, `max_degree` or
    /// `wdeg`, `CONSISTENCY` is `fdac`, or `edac` with a budget of 10,000
    /// repairs, each with [`RootDac::Once`], or `fdac_alt` or `edac_alt` for
    /// the same with [`RootDac::Alternating`], `_dee` turns on
    /// [`Dee::Restricted`] and `_dee_sns` [`Dee::RootSubstitutability`],
    /// `_rii` turns on RII during
    /// search and `_rii_root` RII in the root's first propagation only, `_luby` restarts on the Luby schedule with a unit of 100
    /// failures, `_ls` improves the seed by 10,000 moves of descent,
    /// `_lap` keeps the LAP clique bound, `_subst` runs
    /// improving-substitution pruning at the root, `_be` solves a narrow
    /// residual problem at the root by bucket elimination, `_dds` splits
    /// every stable search node into its components, and `_sym` breaks the
    /// symmetry of interchangeable registers.
    /// Binary branching and the `pbqp.rn_llvm` seed are the same in all.
    pub fn id(self) -> Option<&'static str> {
        Self::NAMED
            .iter()
            .find(|(config, _)| *config == self)
            .map(|&(_, id)| id)
    }

    /// Returns the named configuration whose id is `id`, the inverse of
    /// [`id`](Self::id).
    pub fn from_id(id: &str) -> Option<Self> {
        Self::NAMED
            .iter()
            .find(|&&(_, named)| named == id)
            .map(|&(config, _)| config)
    }

    /// The registry of named configurations and their ids, in the order
    /// that the [text form](self#configuration-text) prefers them. New
    /// entries go at the end, so that printed configurations keep their text
    /// where they can.
    pub(crate) const NAMED: [(Self, &'static str); 33] = [
        (Self::DFS_BAB, "pbqp.dfs_bab"),
        (Self::DFS_BAB_RII, "pbqp.dfs_bab_rii"),
        (Self::DFS_BAB_WDEG, "pbqp.dfs_bab_wdeg"),
        (Self::DFS_BAB_FDAC, "pbqp.dfs_bab_fdac"),
        (Self::DFS_BAB_EDAC, "pbqp.dfs_bab_edac"),
        (Self::DFS_BAB_RATIO, "pbqp.dfs_bab_ratio"),
        (Self::DFS_BAB_MAX_DEGREE, "pbqp.dfs_bab_max_degree"),
        (Self::DFS_BAB_WDEG_FDAC, "pbqp.dfs_bab_wdeg_fdac"),
        (Self::DFS_BAB_WDEG_EDAC, "pbqp.dfs_bab_wdeg_edac"),
        (Self::DFS_BAB_WDEG_FDAC_RII, "pbqp.dfs_bab_wdeg_fdac_rii"),
        (Self::DFS_BAB_WDEG_EDAC_RII, "pbqp.dfs_bab_wdeg_edac_rii"),
        (Self::HBFS_WDEG_EDAC, "pbqp.hbfs_wdeg_edac"),
        (Self::DFS_BAB_WDEG_EDAC_LUBY, "pbqp.dfs_bab_wdeg_edac_luby"),
        (Self::PHBFS_WDEG_EDAC, "pbqp.phbfs_wdeg_edac"),
        (Self::DFS_BAB_WDEG_FDAC_ALT, "pbqp.dfs_bab_wdeg_fdac_alt"),
        (Self::DFS_BAB_WDEG_EDAC_ALT, "pbqp.dfs_bab_wdeg_edac_alt"),
        (Self::DFS_BAB_WDEG_EDAC_DEE, "pbqp.dfs_bab_wdeg_edac_dee"),
        (Self::DFS_BAB_WDEG_EDAC_DEE_SNS, "pbqp.dfs_bab_wdeg_edac_dee_sns"),
        (Self::DHBFS_WDEG_EDAC, "pbqp.dhbfs_wdeg_edac"),
        (Self::DFS_BAB_MAX_DEGREE_EDAC, "pbqp.dfs_bab_max_degree_edac"),
        (Self::DFS_BAB_EDAC_LUBY, "pbqp.dfs_bab_edac_luby"),
        (Self::DFS_BAB_MAX_DEGREE_EDAC_LUBY, "pbqp.dfs_bab_max_degree_edac_luby"),
        (Self::HBFS_EDAC, "pbqp.hbfs_edac"),
        (Self::HBFS_MAX_DEGREE_EDAC, "pbqp.hbfs_max_degree_edac"),
        (Self::DFS_BAB_WDEG_VAC_ROOT, "pbqp.dfs_bab_wdeg_vac_root"),
        (Self::DFS_BAB_WDEG_VAC, "pbqp.dfs_bab_wdeg_vac"),
        (Self::DFS_BAB_WDEG_EDAC_LS, "pbqp.dfs_bab_wdeg_edac_ls"),
        (Self::DFS_BAB_WDEG_EDAC_LAP, "pbqp.dfs_bab_wdeg_edac_lap"),
        (Self::DFS_BAB_WDEG_EDAC_SUBST, "pbqp.dfs_bab_wdeg_edac_subst"),
        (Self::DFS_BAB_WDEG_EDAC_BE, "pbqp.dfs_bab_wdeg_edac_be"),
        (Self::DFS_BAB_WDEG_EDAC_RII_ROOT, "pbqp.dfs_bab_wdeg_edac_rii_root"),
        (Self::DFS_BAB_WDEG_EDAC_DDS, "pbqp.dfs_bab_wdeg_edac_dds"),
        (Self::DFS_BAB_WDEG_EDAC_SYM, "pbqp.dfs_bab_wdeg_edac_sym"),
    ];
}

/// What a caller gives one solve besides the instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inputs {
    /// Decisions that hold for the whole solve. The result is the optimum
    /// among the assignments that satisfy them. The seeds of the upper bound,
    /// [`Config::seed`] and [`Config::local_search`], keep to them too.
    pub assumptions: Vec<Decision>,
    /// A solution that seeds the upper bound in place of the heuristic. It
    /// must satisfy the assumptions, and is never reported as an improving
    /// solution.
    pub warm_start: Option<Assignment>,
    /// The time and search nodes the solve may use, summed over its threads.
    pub limits: Limits,
    /// The most threads the solve may use, 1 by default. The configuration
    /// decides how many it uses: a [`Config`] uses one, except under
    /// [`Strategy::ParallelHbfs`], which searches on this many threads while
    /// the calling thread coordinates them, and
    /// [`Strategy::DeterministicHbfs`], which does the same on at most as
    /// many threads as a round has tasks, and [`Strategy::Dfs`] on a root
    /// that splits into components, which it searches on at most as many
    /// threads as there are components ([Components](self#components)); a
    /// [`Portfolio`] uses one per worker it selects.
    pub threads: NonZeroUsize,
    /// The most discrepancies a path of the search may have, or `None` for
    /// no limit, the default. Limited discrepancy search (Harvey & Ginsberg
    /// 1995) with this limit explores the paths that depart from the value
    /// order at most this often, so that a limit of 0 follows the value
    /// order only.
    ///
    /// - **Discrepancies.** Under [`Branching::DWay`], the branch to the
    ///   k-th option in value order, counted from 0, adds k. Under
    ///   [`Branching::Binary`], the branch that removes an option adds 1 and
    ///   the one that assigns it adds nothing, so reaching the k-th option of
    ///   a node also takes k. A path's discrepancies are the sum over its
    ///   decisions.
    ///   The value order is the one each search node computes, the
    ///   incumbent's option first; see the [module documentation](self).
    /// - **Cut branches.** A branch that the incumbent's bound prunes is
    ///   pruned, whatever its discrepancies. Any other branch beyond the
    ///   limit is cut: the search leaves its region unexplored, and its
    ///   bound joins the lower bound, as for a region that a limit stopped.
    ///   A search that cut a branch has not covered the tree, so it reports
    ///   [`Feasible`](campion_core::Outcome::Feasible) or
    ///   [`Unknown`](campion_core::Outcome::Unknown), never `Optimal` or
    ///   `Infeasible`, unless a later Luby run covers it. A limit of at least the summed domain sizes less one
    ///   per node never cuts, and proves the optimum that no limit proves.
    ///   It also gives the same assignment and node count, unless the search
    ///   without a limit splits into [components](self#components).
    /// - **Strategies.** [`Strategy::Dfs`] counts from the root.
    ///   [`Strategy::LubyDfs`] counts from the root in each run, so each run
    ///   covers the paths within the limit, and a run that cuts no branch
    ///   proves its result, as without a limit. The incumbent and the
    ///   learned ordering change between runs, and with them which paths are
    ///   within the limit. The frontier strategies,
    ///   [`Strategy::Hbfs`], [`Strategy::ParallelHbfs`] and
    ///   [`Strategy::DeterministicHbfs`], refuse a limit with
    ///   [`SolveError::UnsupportedDiscrepancyLimit`]: their open nodes leave
    ///   the dive that ordered them, so the limit has no single meaning there.
    ///   A portfolio applies the limit to each of its workers, and refuses it
    ///   if any selected worker uses a frontier strategy.
    /// - **Proofs.** A proof of a search that cut a branch proves what a
    ///   stopped search proves: the root's lower bound
    ///   ([`proof`](crate::proof)).
    pub discrepancy_limit: Option<u64>,
    /// A handle that another thread may cancel to stop the solve, or `None`,
    /// the default. A cancelled solve ends as one whose time limit passed at
    /// that moment, as the [module documentation](self) describes, with
    /// [`StopReason::External`]. A handle cancelled before the call stops
    /// the solve at its first check, as a zero time limit does. A search
    /// that proves its result still reports it.
    pub cancellation: Option<Cancellation>,
}

impl Inputs {
    /// Returns the signal of the caller's cancellation, or one that is never
    /// cancelled without a handle.
    pub(crate) fn cancel_signal(&self) -> CancelSignal<'_> {
        self.cancellation.as_ref().map(Cancellation::signal).unwrap_or_default()
    }
}

impl Default for Inputs {
    fn default() -> Self {
        Self {
            assumptions: Vec::new(),
            warm_start: None,
            limits: Limits::default(),
            threads: NonZeroUsize::MIN,
            discrepancy_limit: None,
            cancellation: None,
        }
    }
}

/// The result of [`solve`]: the core report, whose dual witness is the root
/// bound with its certificate, for i64 and a root that has one (see
/// [Certificates](self#certificates)), and why the solve stopped.
///
/// It is a struct, as the results of [`lns`](crate::lns::Solved) and
/// [`fusion`](crate::fusion::Solved) are, so that every solve's report is
/// its `report`.
#[derive(Debug, Clone, PartialEq)]
pub struct Solved<C> {
    pub report: Report<C, Assignment, Option<Bound<C, Certificate>>>,
    /// [`StopReason::Completed`] if the search proved its result, which takes
    /// precedence over any limit or request that came at the same time.
    /// Otherwise the first limit or request to stop that a worker observed,
    /// which is [`StopReason::External`] for a cancelled
    /// [`Inputs::cancellation`], or `Completed` when none stopped it, as
    /// when a [discrepancy limit](Inputs::discrepancy_limit) ended the
    /// search. A check that finds both limits reached records the node
    /// limit, and one that finds a limit reached and the handle cancelled
    /// records the limit.
    pub stop: StopReason,
    /// The counts of the root's components if the solve split its root
    /// ([Components](self#components)): `None` under a configuration that
    /// never splits, and when the root failed, did not propagate, or bucket
    /// elimination solved it.
    pub components: Option<ComponentCounts>,
    /// The AND nodes below the root and their components, if the search
    /// split below the root ([`Config::dds`]): `None` under any other
    /// configuration and in a solve that splits only its root, and zero
    /// counts when no search node below the root fell apart.
    pub nested_splits: Option<NestedSplits>,
    /// What register symmetry removed and found ([`Config::symmetry`]),
    /// summed over the workers that break it: `None` if none does.
    pub symmetry: Option<SymmetryCounts>,
}

impl<C: ExactCost> Solved<C> {
    /// Returns the result of a solve of `instance` that ended with `report`,
    /// whose witness is the root bound that `certificate` proves, if the
    /// solve has one, after `stopped_by` stopped it, if anything did, with
    /// the counts of its root's `components`, its `nested_splits` and its
    /// `symmetry`.
    pub(crate) fn new(
        report: Report<C, Assignment>,
        certificate: Option<Certificate>,
        instance: &Instance<C>,
        stopped_by: Option<StopReason>,
        components: Option<ComponentCounts>,
        nested_splits: Option<NestedSplits>,
        symmetry: Option<SymmetryCounts>,
    ) -> Self {
        let root = certificate.map(|certificate| C::certified_bound(certificate, instance.offset()));
        let Report { outcome, statistics } = report;
        let is_proof = matches!(outcome, Outcome::Optimal { .. } | Outcome::Infeasible);
        let stop = match stopped_by {
            Some(reason) if !is_proof => reason,
            _ => StopReason::Completed,
        };
        Self {
            report: Report {
                outcome: outcome.map_witness(|()| root),
                statistics,
            },
            stop,
            components,
            nested_splits,
            symmetry,
        }
    }

    /// Returns the root bound with its certificate, the outcome's witness,
    /// if the solve has one.
    pub fn root_bound(&self) -> Option<&Bound<C, Certificate>> {
        self.report.outcome.witness().and_then(Option::as_ref)
    }
}

/// What one worker's search returns: its report, the certificate of its
/// root if the root ended stable and has one, the counts of the root's
/// components if it split its root, its splits below the root if it split
/// there, and its symmetry counts if it breaks register symmetry.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Searched<C> {
    pub(crate) report: Report<C, Assignment>,
    pub(crate) certificate: Option<Certificate>,
    pub(crate) components: Option<ComponentCounts>,
    pub(crate) nested_splits: Option<NestedSplits>,
    pub(crate) symmetry: Option<SymmetryCounts>,
}

/// How many components a solve split its root into, and how many of them
/// it proved ([Components](self#components)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComponentCounts {
    /// The root's components that hold a node with more than one live
    /// option. With one, the search runs as it would unsplit.
    pub count: u32,
    /// The components whose search ended with a proof: optimal, infeasible,
    /// or a cutoff, which proves that nothing in the component beats its
    /// budget. Components that an earlier proof or a stop left unsearched
    /// are not proved. With one component, 1 if the solve proved its result.
    pub proved: u32,
}

/// How often a search split below the root ([`Config::dds`]): the search
/// nodes below the root that fell apart into two components or more, each
/// solved as an AND node, and the components of those nodes in all. The
/// root's split is counted in [`ComponentCounts`] alone.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NestedSplits {
    /// The search nodes below the root that were split.
    pub and_nodes: u64,
    /// The components of those nodes, summed over the nodes; each node has
    /// at least two.
    pub components: u64,
}

/// What a search that breaks register symmetry ([`Config::symmetry`]) did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SymmetryCounts {
    /// The options that the rule removed.
    pub removals: u64,
    /// The classes found, or `None` if the rule never applied, as when the
    /// root decides the solve.
    pub classes: Option<ClassSummary>,
}

impl SymmetryCounts {
    /// Returns the counts of two searches together: their sums.
    pub(crate) fn plus(self, other: Self) -> Self {
        let classes = match (self.classes, other.classes) {
            (Some(first), Some(second)) => Some(ClassSummary {
                classes: first.classes + second.classes,
                fragments: first.fragments + second.fragments,
                largest: first.largest.max(second.largest),
                elapsed: first.elapsed + second.elapsed,
            }),
            (first, second) => first.or(second),
        };
        Self {
            removals: self.removals + other.removals,
            classes,
        }
    }
}

/// The classes of interchangeable registers that a search found, over the
/// node sets that its rule reached ([`Config::symmetry`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ClassSummary {
    /// The classes, each of two fragments or more.
    pub classes: usize,
    /// The fragments in those classes.
    pub fragments: usize,
    /// The fragments of the largest class.
    pub largest: usize,
    /// The time spent finding the fragments and classifying them.
    pub elapsed: Duration,
}

/// Why [`solve`] refused its inputs or ended without a result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolveError {
    /// The assumption names a node or option that the instance lacks.
    InvalidAssumption(Decision),
    /// The checker rejects the warm start.
    InvalidWarmStart(Violation),
    /// The warm start breaks this assumption.
    WarmStartOutsideAssumption(Decision),
    /// The inputs set a discrepancy limit, which this strategy refuses; see
    /// [`Inputs::discrepancy_limit`].
    UnsupportedDiscrepancyLimit(Strategy),
    /// Some finite cost times the [`Vac`] scale, or a sum of such costs,
    /// leaves the range of finite costs.
    ScaledCostRange { scale: NonZeroU32 },
    /// The configuration asks for [`Vac`] on f64 or [`Lex`] costs.
    VacNeedsIntegerCosts,
    /// The configuration asks for [`Vac`] under this strategy, which does
    /// not run it.
    UnsupportedVac(Strategy),
    /// The configuration asks for the LAP clique bound ([`Config::lap`])
    /// under this strategy, which does not run it.
    UnsupportedCliqueBound(Strategy),
    /// The configuration asks for the LAP clique bound ([`Config::lap`]) on
    /// [`Lex`] costs.
    CliqueBoundNeedsScalarCosts,
    /// The configuration asks for improving-substitution pruning
    /// ([`Config::subst`]) under this strategy, which does not run it.
    UnsupportedSubstitution(Strategy),
    /// The configuration asks for bucket elimination at the root
    /// ([`Config::bucket_elimination`]) under this strategy, which does not
    /// run it.
    UnsupportedBucketElimination(Strategy),
    /// The configuration asks for register symmetry ([`Config::symmetry`])
    /// under this strategy, which does not run it.
    UnsupportedSymmetry(Strategy),
    /// The configuration asks for register symmetry ([`Config::symmetry`])
    /// with d-way branching, which has no branch that removes an option.
    SymmetryNeedsBinaryBranching,
    /// The configuration asks for register symmetry ([`Config::symmetry`])
    /// with dead-end elimination, which removes options that some optima
    /// take.
    SymmetryNeedsDeeOff,
    /// The configuration asks for register symmetry ([`Config::symmetry`])
    /// with improving substitutions, which remove options that assignments
    /// cheaper than the incumbent take.
    SymmetryNeedsSubstitutionOff,
    /// The configuration asks for register symmetry ([`Config::symmetry`])
    /// with decomposition during search ([`Config::dds`]), whose component
    /// searches close no branch of the whole problem.
    SymmetryNeedsDdsOff,
    /// Trailing component `component` of a [`Lex`] cost that the search
    /// formed would have left the range that it keeps exact, ±2⁵⁹, so the
    /// search stopped; component 0 is the leading one. The instance builder
    /// bounds each component by 2⁴⁷, but soft arc consistency can move a
    /// lexicographically small cost with a large trailing component back and
    /// forth until the moved amounts add up that far.
    ComponentRange { component: usize },
}

impl Display for SolveError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidAssumption(decision) => {
                write!(formatter, "the instance has no node and option for {decision:?}")
            }
            Self::InvalidWarmStart(violation) => write!(formatter, "the warm start is not a solution: {violation}"),
            Self::WarmStartOutsideAssumption(decision) => {
                write!(formatter, "the warm start breaks the assumption {decision:?}")
            }
            Self::UnsupportedDiscrepancyLimit(strategy) => {
                write!(formatter, "the strategy {strategy:?} takes no discrepancy limit")
            }
            Self::ScaledCostRange { scale } => {
                write!(formatter, "the costs times {scale} leave the range of finite costs")
            }
            Self::VacNeedsIntegerCosts => write!(formatter, "VAC needs i64 or i128 costs"),
            Self::UnsupportedVac(strategy) => {
                write!(formatter, "the strategy {strategy:?} does not run VAC")
            }
            Self::UnsupportedCliqueBound(strategy) => {
                write!(formatter, "the strategy {strategy:?} does not run the LAP clique bound")
            }
            Self::CliqueBoundNeedsScalarCosts => {
                write!(formatter, "the LAP clique bound needs i64, i128 or f64 costs")
            }
            Self::UnsupportedSubstitution(strategy) => {
                write!(
                    formatter,
                    "the strategy {strategy:?} does not run improving substitutions"
                )
            }
            Self::UnsupportedBucketElimination(strategy) => {
                write!(formatter, "the strategy {strategy:?} does not run bucket elimination")
            }
            Self::UnsupportedSymmetry(strategy) => {
                write!(formatter, "the strategy {strategy:?} does not break register symmetry")
            }
            Self::SymmetryNeedsBinaryBranching => {
                write!(formatter, "register symmetry needs binary branching")
            }
            Self::SymmetryNeedsDeeOff => write!(formatter, "register symmetry needs dead-end elimination off"),
            Self::SymmetryNeedsSubstitutionOff => {
                write!(formatter, "register symmetry needs improving substitutions off")
            }
            Self::SymmetryNeedsDdsOff => {
                write!(formatter, "register symmetry needs decomposition during search off")
            }
            Self::ComponentRange { component } => {
                write!(
                    formatter,
                    "lexicographic component {component} left the range of the search"
                )
            }
        }
    }
}

impl Error for SolveError {}

/// Receives the progress of an anytime solve: each improving solution
/// and each rise of the lower bound, in the caller's scale.
///
/// A method that returns [`ControlFlow::Break`] stops the solve before its
/// next search node, as a reached limit would, and the observer receives
/// nothing more. A search with no node left has finished, so it still ends
/// with its proof. Both methods continue by default.
///
/// [`solve_observed`] takes the observer as a type parameter, so its calls
/// are statically dispatched, and a `&mut dyn Observer<C>` serves callers
/// that pick the observer at run time, such as the bindings.
pub trait Observer<C> {
    /// The solve found a solution cheaper than every one it reported before.
    /// A warm start is never reported.
    fn on_solution(&mut self, cost: C, assignment: &[usize]) -> ControlFlow<()> {
        let _ = (cost, assignment);
        ControlFlow::Continue(())
    }

    /// The optimum is at least `bound`, which is higher than every bound
    /// reported before. The search compares bounds before converting them
    /// to the instance's scale, so for f64 two reported bounds can be equal
    /// after rounding.
    fn on_bound(&mut self, bound: C) -> ControlFlow<()> {
        let _ = bound;
        ControlFlow::Continue(())
    }
}

/// Solves `instance` exactly under `config` and `inputs`, on the calling
/// thread, or under [`Strategy::ParallelHbfs`] and
/// [`Strategy::DeterministicHbfs`] on threads that the calling thread
/// coordinates.
///
/// - An exhausted search reports [`Optimal`](campion_core::Outcome::Optimal),
///   or [`Infeasible`](campion_core::Outcome::Infeasible) if no assignment
///   that satisfies the assumptions has a finite cost.
/// - A search that a limit stopped reports
///   [`Feasible`](campion_core::Outcome::Feasible) or
///   [`Unknown`](campion_core::Outcome::Unknown), with a lower bound once the
///   root has propagated.
///
/// For f64 these claims hold under floating-point arithmetic, not exactly;
/// see the [module documentation](self).
///
/// The statistics count the search nodes that propagated, the root included
/// once per searching thread under [`Strategy::ParallelHbfs`] and once
/// otherwise, and the time since the call, which includes the seed.
pub fn solve<C: ExactCost>(instance: &Instance<C>, config: Config, inputs: &Inputs) -> Result<Solved<C>, SolveError> {
    portfolio::run(
        instance,
        &[Worker::new(config)],
        false,
        Stop::AtFixpoint,
        inputs,
        &mut Unobserved,
    )
}

/// [`solve`] that reports its progress to `observer`, which can also stop it.
///
/// A solve that the observer stopped ends like one that a limit stopped:
/// [`Feasible`](campion_core::Outcome::Feasible) or
/// [`Unknown`](campion_core::Outcome::Unknown), unless the search had
/// already finished.
pub fn solve_observed<C: ExactCost, O: Observer<C> + ?Sized>(
    instance: &Instance<C>,
    config: Config,
    inputs: &Inputs,
    observer: &mut O,
) -> Result<Solved<C>, SolveError> {
    portfolio::run(
        instance,
        &[Worker::new(config)],
        false,
        Stop::AtFixpoint,
        inputs,
        observer,
    )
}

/// Solves `instance` exactly with the workers of `portfolio` that
/// [`Inputs::threads`] selects, each on its own thread, sharing one
/// incumbent and the limits; see [Portfolios](self#portfolios).
///
/// The result claims what [`solve`] claims: `Optimal` or `Infeasible` only
/// when one worker exhausted its search, and otherwise the incumbent with the
/// highest lower bound that a worker proved. The statistics count the search
/// nodes of every worker.
pub fn solve_portfolio<C: ExactCost>(
    instance: &Instance<C>,
    portfolio: &Portfolio,
    inputs: &Inputs,
) -> Result<Solved<C>, SolveError> {
    solve_portfolio_observed(instance, portfolio, inputs, &mut Unobserved)
}

/// [`solve_portfolio`] that reports the progress of every worker to
/// `observer`, which can also stop the solve. The observer runs on the
/// calling thread only, and receives solutions of strictly falling cost and
/// bounds that rise, as for [`solve_observed`].
pub fn solve_portfolio_observed<C: ExactCost, O: Observer<C> + ?Sized>(
    instance: &Instance<C>,
    portfolio: &Portfolio,
    inputs: &Inputs,
    observer: &mut O,
) -> Result<Solved<C>, SolveError> {
    let workers = portfolio.select(inputs.threads);
    portfolio::run(
        instance,
        &workers,
        portfolio.shares_regions(),
        Stop::AtFixpoint,
        inputs,
        observer,
    )
}

/// Returns the lower bound that propagating the root of `instance` under
/// `consistency` and `assumptions` proves, in the caller's scale, with its
/// Δ-certificate, without searching. It is `None` when the root proves that
/// no assignment that satisfies the assumptions has a finite cost.
///
/// The root runs what every search node runs (hard ∞ constraints, R0, RE, RI
/// and `consistency`, with its root DAC passes) with no upper bound, so the
/// bound holds for every assignment that satisfies the assumptions, and
/// [`Certificate::check`] checks its arithmetic on the retained domains. The root runs none
/// of the configurable root passes: RII and RM would leave it without a
/// certificate, and dead-end elimination and improving substitutions remove
/// options that the bound would then not cover. VAC and the LAP clique bound
/// strengthen it only at the cost of a scaled or clique certificate, which a
/// [`solve`] under them returns as its witness. Pass
/// `Config::DFS_BAB_WDEG_EDAC.consistency` for the root bound that
/// `pbqp.dfs_bab_wdeg_edac` starts its search from, or
/// [`Consistency::AcStar`] for the cheapest one.
///
/// # Errors
///
/// [`SolveError::InvalidAssumption`] if an assumption names a node or option
/// that the instance lacks.
pub fn root_bound(
    instance: &Instance<i64>,
    consistency: Consistency,
    assumptions: &[Decision],
) -> Result<Option<Bound<i64, Certificate>>, SolveError> {
    let config = Config {
        seed: None,
        consistency,
        ..Config::DFS_BAB
    };
    let inputs = Inputs {
        assumptions: assumptions.to_vec(),
        limits: Limits {
            time: None,
            nodes: Some(1),
        },
        ..Inputs::default()
    };
    let solved = solve(instance, config, &inputs)?;
    let (_, witness) = solved.report.outcome.into_solution_and_witness();
    Ok(witness.flatten())
}

/// The observer of an unobserved solve.
pub(crate) struct Unobserved;

impl<C> Observer<C> for Unobserved {}

/// [`solve_observed`] on the calling thread, as worker 0, with the incumbent
/// shared with others, `stop` as the stopping policy below the root, search
/// events sent to `observer`, the progress to `progress` as [`solve_observed`]
/// reports it, and the search graph's kernel events to `kernel`. Proof logging
/// uses it to watch one worker's search directly, and [LNS](crate::lns) to
/// time each repair's root.
#[expect(
    clippy::too_many_arguments,
    reason = "each argument is a separate service of the search; a struct would only regroup them"
)]
pub(crate) fn solve_shared<C: ExactCost, O: SearchObserver<C>, P: Observer<C> + ?Sized, K: working::Observer<C>>(
    instance: &Instance<C>,
    config: Config,
    stop: Stop,
    inputs: &Inputs,
    incumbent: &Incumbent<C, usize>,
    observer: &mut O,
    progress: &mut P,
    kernel: K,
) -> Result<Solved<C>, SolveError> {
    let control = Control::new(inputs.limits, inputs.cancel_signal());
    validate(instance, inputs, [config.strategy])?;
    let scaled = scaled_instance(instance, config)?;
    offer_warm_start(instance, inputs, incumbent);
    let mut coordinator = portfolio::Coordinator::new(instance.direction(), progress, &control);
    let mut observer = (observer, portfolio::Inline::alone(&mut coordinator));
    let searched = run_worker(
        instance,
        scaled.as_ref(),
        config,
        stop,
        inputs,
        incumbent,
        &control,
        WorkerId(0),
        &mut observer,
        kernel,
        None,
        Composition::Unsplit,
    );
    if let Some(fault) = control.range_fault() {
        return Err(SolveError::ComponentRange {
            component: fault.component,
        });
    }
    Ok(Solved::new(
        searched.report,
        searched.certificate,
        instance,
        control.reason(),
        searched.components,
        searched.nested_splits,
        searched.symmetry,
    ))
}

/// Runs one worker of a solve whose inputs passed validation and whose
/// warm start, if any, `incumbent` already holds: the configured RN seed
/// unless there is a warm start, then the search of `config` within the
/// limits of `control`, as `worker`. The search runs on `scaled`, the
/// [`scaled_instance`] of `config`, if it has one. With `board`, a DFS, Luby
/// or HBFS search shares closed regions with the other workers of the solve;
/// parallel strategies ignore it. Under `composition`, a DFS search splits
/// its root into components; the other strategies ignore it.
#[expect(
    clippy::too_many_arguments,
    reason = "each argument is a separate service of the search; a struct would only regroup them"
)]
pub(crate) fn run_worker<C: ExactCost, O: SearchObserver<C>, K: working::Observer<C>>(
    instance: &Instance<C>,
    scaled: Option<&Instance<C>>,
    config: Config,
    stop: Stop,
    inputs: &Inputs,
    incumbent: &Incumbent<C, usize>,
    control: &Control,
    worker: WorkerId,
    observer: &mut O,
    kernel: K,
    board: Option<&Board<SharedRemoval<C>>>,
    composition: Composition,
) -> Searched<C> {
    debug_assert_eq!(scaled.is_some(), config.vac.is_some(), "only VAC scales the instance");
    let mut view = IncumbentView::new(instance, incumbent).scaled_by(config.vac.map(|vac| vac.scale));
    if inputs.warm_start.is_none() {
        seed_upper_bound(
            instance,
            config,
            &inputs.assumptions,
            control,
            worker,
            &mut view,
            observer,
        );
    }
    let setup = Setup {
        branching: config.branching,
        settings: Settings::new(search_classes(config)),
        root_dac: root_dac(config.consistency),
        root_checks_every_pair: config.dee == Dee::RootSubstitutability,
        rii_at_root_only: config.rii == Rii::Root,
        vac: config.vac,
        lap: config.lap,
        subst: config.subst,
        bucket_elimination: config.bucket_elimination,
        stop,
        dds: config.dds && !config.lap && composition == Composition::Sequential,
        symmetry: config.symmetry,
        worker,
    };
    let instance = scaled.unwrap_or(instance);
    let strategy = config.strategy;
    let threads = inputs.threads;
    let discrepancy_limit = inputs.discrepancy_limit;
    let assumptions = &inputs.assumptions;
    // Static dispatch on the ordering.
    let view = &mut view;
    match config.order {
        Order::Rule(Selection::Llvm) => search(
            strategy,
            threads,
            discrepancy_limit,
            instance,
            setup,
            LlvmRule,
            assumptions,
            control,
            view,
            observer,
            kernel,
            board,
            composition,
        ),
        Order::Rule(Selection::Ratio) => search(
            strategy,
            threads,
            discrepancy_limit,
            instance,
            setup,
            RatioRule,
            assumptions,
            control,
            view,
            observer,
            kernel,
            board,
            composition,
        ),
        Order::Rule(Selection::MaxDegree) => search(
            strategy,
            threads,
            discrepancy_limit,
            instance,
            setup,
            MaxDegreeRule,
            assumptions,
            control,
            view,
            observer,
            kernel,
            board,
            composition,
        ),
        Order::WeightedDegree => search(
            strategy,
            threads,
            discrepancy_limit,
            instance,
            setup,
            WeightedDegree::default(),
            assumptions,
            control,
            view,
            observer,
            kernel,
            board,
            composition,
        ),
    }
}

/// Runs the search of `strategy`, with static dispatch on it, on up to
/// `threads` threads under a parallel strategy and on the calling thread
/// otherwise, within `discrepancy_limit` under DFS and Luby restarts, the
/// only strategies that validation lets take one, sharing through `board`
/// under DFS, Luby restarts and HBFS, and splitting the root under
/// `composition` under DFS.
#[expect(
    clippy::too_many_arguments,
    reason = "each argument is a separate service of the search; a struct would only regroup them"
)]
fn search<'a, C: ExactCost, S: NodeOrder + Clone + Send, O: SearchObserver<C>, K: working::Observer<C>>(
    strategy: Strategy,
    threads: NonZeroUsize,
    discrepancy_limit: Option<u64>,
    instance: &'a Instance<C>,
    setup: Setup,
    order: S,
    assumptions: &[Decision],
    control: &Control,
    view: &mut IncumbentView<'a, C>,
    observer: &mut O,
    kernel: K,
    board: Option<&Board<SharedRemoval<C>>>,
    composition: Composition,
) -> Searched<C> {
    match strategy {
        Strategy::Dfs => dfs::run(
            instance,
            setup,
            order,
            assumptions,
            control,
            view,
            observer,
            kernel,
            None,
            discrepancy_limit,
            board,
            composition,
        ),
        Strategy::LubyDfs { unit } => dfs::run(
            instance,
            setup,
            order,
            assumptions,
            control,
            view,
            observer,
            kernel,
            Some(unit),
            discrepancy_limit,
            board,
            Composition::Unsplit,
        ),
        Strategy::Hbfs => hbfs::run(
            instance,
            setup,
            order,
            assumptions,
            control,
            view,
            observer,
            kernel,
            board,
        ),
        // Proof mode, the only kernel observer, refuses parallel search.
        Strategy::ParallelHbfs => phbfs::run(instance, setup, order, assumptions, control, view, observer, threads),
        Strategy::DeterministicHbfs { tasks } => dhbfs::run(
            instance,
            setup,
            order,
            assumptions,
            control,
            view,
            observer,
            threads,
            tasks,
        ),
    }
}

/// Returns the instance that the search of `config` runs on in place of
/// `instance`, scaled for [`Vac`], or `None` if it runs on `instance`.
/// Refuses VAC under a strategy that does not run it, on f64 and when
/// the scaled costs leave the range; the LAP clique bound on [`Lex`]; the
/// LAP clique bound, improving substitutions and bucket elimination under a
/// strategy that does not run them; and register symmetry outside DFS with
/// binary branching or beside a feature it excludes.
pub(crate) fn scaled_instance<C: ExactCost>(
    instance: &Instance<C>,
    config: Config,
) -> Result<Option<Instance<C>>, SolveError> {
    check_symmetry(config)?;
    if config.lap && config.strategy.is_frontier() {
        return Err(SolveError::UnsupportedCliqueBound(config.strategy));
    }
    if config.lap && C::ZERO.components().is_some() {
        return Err(SolveError::CliqueBoundNeedsScalarCosts);
    }
    if config.subst && config.strategy.is_frontier() {
        return Err(SolveError::UnsupportedSubstitution(config.strategy));
    }
    if config.bucket_elimination && config.strategy.is_frontier() {
        return Err(SolveError::UnsupportedBucketElimination(config.strategy));
    }
    let Some(vac) = config.vac else {
        return Ok(None);
    };
    if config.strategy.is_frontier() {
        return Err(SolveError::UnsupportedVac(config.strategy));
    }
    C::scaled(instance, vac.scale).map(Some)
}

/// Refuses register symmetry ([`Config::symmetry`]) under a strategy other
/// than DFS, d-way branching, dead-end elimination, improving substitutions
/// and decomposition during search, in that order.
fn check_symmetry(config: Config) -> Result<(), SolveError> {
    if !config.symmetry {
        return Ok(());
    }
    if config.strategy != Strategy::Dfs {
        return Err(SolveError::UnsupportedSymmetry(config.strategy));
    }
    if config.branching != Branching::Binary {
        return Err(SolveError::SymmetryNeedsBinaryBranching);
    }
    if config.dee != Dee::Off {
        return Err(SolveError::SymmetryNeedsDeeOff);
    }
    if config.subst {
        return Err(SolveError::SymmetryNeedsSubstitutionOff);
    }
    if config.dds {
        return Err(SolveError::SymmetryNeedsDdsOff);
    }
    Ok(())
}

/// Returns the cutoff that a search on an instance scaled by `scale` prunes
/// at for the normalised upper bound `upper_bound`, which proof mode checks
/// its steps against.
#[cfg(feature = "proof")]
pub(crate) fn scale_cutoff<C: ExactCost>(upper_bound: C, scale: NonZeroU32) -> C {
    <C as sealed::Sealed>::scale_cutoff(upper_bound, scale)
}

/// Returns the propagator classes of a search under `config`.
fn search_classes(config: Config) -> Classes {
    let mut classes = Classes::SEARCH;
    if let Some(rules) = &mut classes.reductions {
        rules.degree_two = config.rii != Rii::Off;
        rules.merge = config.rm;
    }
    (classes.directional_projection, classes.existential_projection) = match config.consistency {
        Consistency::AcStar => (false, None),
        Consistency::Fdac { .. } => (true, None),
        Consistency::Edac { budget, .. } => (true, Some(budget)),
    };
    classes.dead_end_elimination = config.dee != Dee::Off;
    classes
}

/// Returns how the root of a search under `consistency` enforces DAC, which
/// is once under AC*, where it has no DAC.
fn root_dac(consistency: Consistency) -> RootDac {
    match consistency {
        Consistency::AcStar => RootDac::Once,
        Consistency::Fdac { root } | Consistency::Edac { root, .. } => root,
    }
}

/// Offers the warm start of `inputs`, if any, to `incumbent`, once per
/// solve. The inputs must have passed validation.
pub(crate) fn offer_warm_start<C: ExactCost>(instance: &Instance<C>, inputs: &Inputs, incumbent: &Incumbent<C, usize>) {
    if let Some(warm_start) = &inputs.warm_start {
        IncumbentView::new(instance, incumbent).offer_warm_start(warm_start);
    }
}

/// Offers the solution of the configured RN seed, then each improvement of
/// the configured local search, which stops early when `control` says so
/// ([`LocalSearchSeed`]), as solutions of `worker`. Both run on the options
/// that the assumptions leave.
///
/// RN's outcome holds only under the assumptions, and it goes no further than
/// this function: `Optimal` and `Infeasible` end the seed, because local
/// search cannot improve on them, and the exact search proves its own result.
fn seed_upper_bound<C: ExactCost>(
    instance: &Instance<C>,
    config: Config,
    assumptions: &[Decision],
    control: &Control,
    worker: WorkerId,
    view: &mut IncumbentView<'_, C>,
    observer: &mut impl SearchObserver<C>,
) {
    let rn = match (config.seed, config.local_search) {
        (Some(seed), _) => seed,
        (None, Some(_)) => heuristic::Config::RN_LLVM,
        (None, None) => return,
    };
    let run = heuristic::run(instance, assumptions, rn);
    let outcome = run.outcome(instance);
    let mut offer = Offer {
        view,
        worker,
        observer,
        assumptions,
    };
    if let Some(solution) = outcome.solution() {
        let _ = offer.on_solution(solution.cost(), solution.assignment());
    }
    let Some(seed) = config.local_search else {
        return;
    };
    if matches!(outcome, Outcome::Optimal { .. } | Outcome::Infeasible) {
        return;
    }
    let graph = restricted_graph(instance, assumptions).expect("RN ran on the options that the assumptions leave");
    local_search::improve(
        &graph,
        run.assignment.ok(),
        seed.method,
        seed.moves,
        control,
        &mut offer,
    );
}

/// Checks that every assumption names a node and option of `instance`, that
/// the warm start, if any, is a solution that satisfies them, and that each
/// of `strategies` takes the discrepancy limit, if any.
pub(crate) fn validate<C: Cost>(
    instance: &Instance<C>,
    inputs: &Inputs,
    strategies: impl IntoIterator<Item = Strategy>,
) -> Result<(), SolveError> {
    for &assumption in &inputs.assumptions {
        let (Decision::Assign { node, option } | Decision::Remove { node, option }) = assumption;
        if node.index() >= instance.node_count() || option >= instance.domain_size(node) {
            return Err(SolveError::InvalidAssumption(assumption));
        }
    }
    if let Some(warm_start) = &inputs.warm_start {
        instance
            .recompute_cost(warm_start)
            .map_err(SolveError::InvalidWarmStart)?;
        if let Some(&broken) = inputs
            .assumptions
            .iter()
            .find(|assumption| !assumption.permits(warm_start[assumption.node().index()]))
        {
            return Err(SolveError::WarmStartOutsideAssumption(broken));
        }
    }
    if inputs.discrepancy_limit.is_some()
        && let Some(frontier) = strategies.into_iter().find(|strategy| strategy.is_frontier())
    {
        return Err(SolveError::UnsupportedDiscrepancyLimit(frontier));
    }
    Ok(())
}

/// Returns whether `assignment` satisfies every one of `assumptions`.
fn satisfies(assignment: &[usize], assumptions: &[Decision]) -> bool {
    assumptions
        .iter()
        .all(|assumption| assumption.permits(assignment[assumption.node().index()]))
}

#[cfg(test)]
mod tests;
