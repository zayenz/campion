//! The `campion::pbqp` part of the bridge.

use std::io;
use std::num::{NonZeroU64, NonZeroUsize};
use std::ops::ControlFlow;
use std::path::Path;
use std::time::Duration;

use campion_core::{Limits, Report};
use campion_pbqp::exact::{self, Decision, ExactCost, Inputs, LocalSearchSeed};
use campion_pbqp::formats::{ReadError, ReadErrorKind};
use campion_pbqp::heuristic::{self, Config};
use campion_pbqp::proof::{self, ProofCost, ProofError};
use campion_pbqp::{Assignment, Instance, NodeId, brute_force, fusion};

impl From<campion_pbqp::BuildError> for ffi::BuildError {
    fn from(error: campion_pbqp::BuildError) -> Self {
        use campion_pbqp::BuildError as Refusal;

        match error {
            Refusal::EmptyDomain => Self::EmptyDomain,
            Refusal::InvalidCost => Self::InvalidCost,
            Refusal::MatrixSize { .. } => Self::MatrixSize,
            Refusal::UnknownNode(_) => Self::UnknownNode,
            // C++ cannot cause these two: matrices are never addressed by id,
            // and digits are not exposed.
            Refusal::UnknownMatrix(_) => Self::UnknownMatrix,
            Refusal::Digits(_) => Self::Digits,
            Refusal::SelfEdge(_) => Self::SelfEdge,
            Refusal::MatrixShape { .. } => Self::MatrixShape,
            Refusal::OptionLabelCount { .. } => Self::OptionLabelCount,
            Refusal::CostRange => Self::CostRange,
            Refusal::ComponentRange { .. } | Refusal::MixedWidths { .. } => {
                unreachable!("the C++ bridge has no lexicographic costs")
            }
        }
    }
}

impl From<ReadError> for ffi::ReadError {
    fn from(error: ReadError) -> Self {
        match error.kind {
            ReadErrorKind::Layout { .. } => Self::Layout,
            ReadErrorKind::NonPairwise { .. } => Self::NonPairwise,
            ReadErrorKind::UnsupportedFunctionType { .. } => Self::UnsupportedFunctionType,
            ReadErrorKind::UnsupportedHdf5Feature { .. } => Self::UnsupportedHdf5Feature,
            ReadErrorKind::InvalidCost { .. } => Self::InvalidCost,
            ReadErrorKind::CostOutOfRange { .. } => Self::CostOutOfRange,
            ReadErrorKind::Build(_) => Self::Model,
            kind => unreachable!("the OpenGM reader never refuses a file with {kind:?}"),
        }
    }
}

impl From<&campion_core::Statistics> for ffi::Statistics {
    fn from(statistics: &campion_core::Statistics) -> Self {
        Self {
            nodes: statistics.nodes,
            elapsed: statistics.elapsed.as_secs_f64(),
        }
    }
}

impl From<exact::SolveError> for ffi::SolveError {
    fn from(error: exact::SolveError) -> Self {
        match error {
            exact::SolveError::InvalidAssumption(_) => Self::InvalidAssumption,
            exact::SolveError::InvalidWarmStart(_) => Self::InvalidWarmStart,
            exact::SolveError::WarmStartOutsideAssumption(_) => Self::WarmStartOutsideAssumption,
            exact::SolveError::UnsupportedDiscrepancyLimit(_) => {
                unreachable!("the C++ bridge sets no discrepancy limit")
            }
            exact::SolveError::ScaledCostRange { .. }
            | exact::SolveError::VacNeedsIntegerCosts
            | exact::SolveError::UnsupportedVac(_) => {
                unreachable!("the C++ bridge offers no configuration with VAC")
            }
            exact::SolveError::UnsupportedCliqueBound(_) => {
                unreachable!("the C++ bridge offers the clique bound with depth-first search only")
            }
            exact::SolveError::UnsupportedSubstitution(_) => {
                unreachable!("the C++ bridge offers no configuration with improving substitutions")
            }
            exact::SolveError::UnsupportedBucketElimination(_) => {
                unreachable!("the C++ bridge offers no configuration with bucket elimination")
            }
            exact::SolveError::UnsupportedSymmetry(_)
            | exact::SolveError::SymmetryNeedsBinaryBranching
            | exact::SolveError::SymmetryNeedsDeeOff
            | exact::SolveError::SymmetryNeedsSubstitutionOff
            | exact::SolveError::SymmetryNeedsDdsOff => {
                unreachable!("the C++ bridge offers no configuration that register symmetry refuses")
            }
            exact::SolveError::CliqueBoundNeedsScalarCosts | exact::SolveError::ComponentRange { .. } => {
                unreachable!("the C++ bridge has no lexicographic costs")
            }
        }
    }
}

impl From<ProofError> for ffi::SolveError {
    fn from(error: ProofError) -> Self {
        match error {
            ProofError::InexactCosts => Self::InexactCosts,
            ProofError::FoldRange | ProofError::FoldReach => {
                unreachable!("the C++ bridge offers i64 and f64 costs only")
            }
            ProofError::CoefficientRange => {
                unreachable!("the steps of an i64 proof stay far inside i128")
            }
            ProofError::Parallel { .. } => unreachable!("the C++ bridge's proof inputs always allow one thread"),
            ProofError::ParallelSearch => {
                unreachable!("the C++ bridge writes proofs of sequential configurations only")
            }
            ProofError::DeadEndElimination => {
                unreachable!("the C++ bridge offers no configuration with dead-end elimination")
            }
            ProofError::VirtualArcConsistency => {
                unreachable!("the C++ bridge offers no configuration with VAC")
            }
            ProofError::CliqueBound => {
                unreachable!("the C++ bridge offers the clique bound only in a configuration that writes proofs")
            }
            ProofError::Substitution => {
                unreachable!("the C++ bridge offers no configuration with improving substitutions")
            }
            ProofError::BucketElimination => {
                unreachable!("the C++ bridge offers no configuration with bucket elimination")
            }
            ProofError::Symmetry => {
                unreachable!("the C++ bridge writes no proof under register symmetry")
            }
            ProofError::Solve(error) => error.into(),
            ProofError::Io(error) if error.kind() == io::ErrorKind::InvalidInput => Self::SameProofFile,
            ProofError::Io(_) => Self::Io,
        }
    }
}

impl From<io::Error> for ffi::SolveError {
    fn from(_: io::Error) -> Self {
        Self::Io
    }
}

impl From<ffi::ExactConfig> for exact::Config {
    fn from(config: ffi::ExactConfig) -> Self {
        match config {
            ffi::ExactConfig::DfsBab => Self::DFS_BAB,
            ffi::ExactConfig::DfsBabWdegEdac => Self::DFS_BAB_WDEG_EDAC,
            ffi::ExactConfig::DfsBabWdegEdacAlt => Self::DFS_BAB_WDEG_EDAC_ALT,
            ffi::ExactConfig::DfsBabWdegEdacLs => Self::DFS_BAB_WDEG_EDAC_LS,
            ffi::ExactConfig::DfsBabWdegEdacLap => Self::DFS_BAB_WDEG_EDAC_LAP,
        }
    }
}

impl TryFrom<ffi::LocalSearchSeed> for exact::Config {
    type Error = ffi::SolveError;

    /// Returns `pbqp.dfs_bab_wdeg_edac_ls` with the move budget of `seed`.
    fn try_from(seed: ffi::LocalSearchSeed) -> Result<Self, Self::Error> {
        let moves = NonZeroU64::new(seed.moves).ok_or(ffi::SolveError::InvalidMoves)?;
        let named = Self::DFS_BAB_WDEG_EDAC_LS;
        let descent = named
            .local_search
            .expect("pbqp.dfs_bab_wdeg_edac_ls has a local-search seed");
        Ok(Self {
            local_search: Some(LocalSearchSeed { moves, ..descent }),
            ..named
        })
    }
}

impl From<&ffi::Assumption> for Decision {
    fn from(assumption: &ffi::Assumption) -> Self {
        let node = NodeId::new(assumption.node);
        let option = assumption.option;
        match assumption.kind {
            ffi::AssumptionKind::Assign => Decision::Assign { node, option },
            ffi::AssumptionKind::Remove => Decision::Remove { node, option },
        }
    }
}

/// Returns the limits of a solve with at most `time_limit` seconds.
fn limits(time_limit: Option<f64>) -> Result<Limits, ffi::SolveError> {
    let time = time_limit
        .map(Duration::try_from_secs_f64)
        .transpose()
        .map_err(|_| ffi::SolveError::InvalidTimeLimit)?;
    Ok(Limits {
        time,
        ..Limits::default()
    })
}

/// Runs fusion seeded by `seed` for at most `time_limit` seconds and
/// `node_limit` search nodes.
fn run_fusion<C: ExactCost>(
    instance: &Instance<C>,
    seed: u64,
    time_limit: Option<f64>,
    node_limit: Option<u64>,
) -> Result<Report<C, Assignment>, ffi::SolveError> {
    let limits = Limits {
        nodes: node_limit,
        ..limits(time_limit)?
    };
    Ok(fusion::solve(instance, fusion::Config { seed }, limits).report)
}

/// Runs the solver `config` names for at most `time_limit` seconds. The
/// heuristic takes no limits, so a valid `time_limit` has no effect on it.
fn run_solver<C: ExactCost>(
    instance: &Instance<C>,
    config: ffi::Config,
    time_limit: Option<f64>,
) -> Result<Report<C, Assignment>, ffi::SolveError> {
    let limits = limits(time_limit)?;
    match config {
        ffi::Config::BruteForce => {
            brute_force::solve(instance, limits).map_err(|_| ffi::SolveError::TooManyAssignments)
        }
        ffi::Config::RnLlvm => Ok(heuristic::solve(instance, Config::RN_LLVM)),
        ffi::Config::RnEarlyLlvm => Ok(heuristic::solve(instance, Config::RN_EARLY_LLVM)),
        ffi::Config::RnEarlyRatio => Ok(heuristic::solve(instance, Config::RN_EARLY_RATIO)),
        ffi::Config::DfsBab => run_exact_with_limits(instance, exact::Config::DFS_BAB, limits),
        ffi::Config::DfsBabWdegEdac => run_exact_with_limits(instance, exact::Config::DFS_BAB_WDEG_EDAC, limits),
        ffi::Config::DfsBabWdegEdacAlt => run_exact_with_limits(instance, exact::Config::DFS_BAB_WDEG_EDAC_ALT, limits),
        ffi::Config::DfsBabWdegEdacLs => run_exact_with_limits(instance, exact::Config::DFS_BAB_WDEG_EDAC_LS, limits),
        ffi::Config::DfsBabWdegEdacLap => run_exact_with_limits(instance, exact::Config::DFS_BAB_WDEG_EDAC_LAP, limits),
        ffi::Config::Fusion => Ok(fusion::solve(instance, fusion::Config::default(), limits).report),
    }
}

/// Runs the exact solver under `limits` alone: no assumptions, warm start or
/// observer.
fn run_exact_with_limits<C: ExactCost>(
    instance: &Instance<C>,
    config: exact::Config,
    limits: Limits,
) -> Result<Report<C, Assignment>, ffi::SolveError> {
    let inputs = Inputs {
        limits,
        ..Inputs::default()
    };
    Ok(without_root_bound(exact::solve(instance, config, &inputs)?))
}

/// Returns the report of an exact solve without its root bound, which the
/// C++ API does not expose.
fn without_root_bound<C: ExactCost>(solved: exact::Solved<C>) -> Report<C, Assignment> {
    let Report { outcome, statistics } = solved.report;
    Report {
        outcome: outcome.map_witness(|_| ()),
        statistics,
    }
}

/// The C++ closures of an exact solve. Diplomat cannot pass `size_t` spans to
/// a closure, so each assignment goes out as `uint64_t`.
struct Closures<S, B> {
    on_solution: S,
    on_bound: B,
}

impl<C, S: FnMut(C, &[u64]), B: FnMut(C)> exact::Observer<C> for Closures<S, B> {
    fn on_solution(&mut self, cost: C, assignment: &[usize]) -> ControlFlow<()> {
        let assignment: Vec<u64> = assignment.iter().map(|&option| option as u64).collect();
        (self.on_solution)(cost, &assignment);
        ControlFlow::Continue(())
    }

    fn on_bound(&mut self, bound: C) -> ControlFlow<()> {
        (self.on_bound)(bound);
        ControlFlow::Continue(())
    }
}

/// Runs the exact configuration `config` under the inputs, reporting its
/// progress to the closures.
fn run_exact<C: ExactCost>(
    instance: &Instance<C>,
    config: exact::Config,
    inputs: &Inputs,
    on_solution: impl FnMut(C, &[u64]),
    on_bound: impl FnMut(C),
) -> Result<Report<C, Assignment>, ffi::SolveError> {
    let mut closures = Closures { on_solution, on_bound };
    Ok(without_root_bound(exact::solve_observed(
        instance,
        config,
        inputs,
        &mut closures,
    )?))
}

/// Runs `pbqp.phbfs_wdeg_edac` on the threads of `search` under the inputs,
/// reporting its progress to the closures on the calling thread.
fn run_parallel_hbfs<C: ExactCost>(
    instance: &Instance<C>,
    search: ffi::ParallelHbfs,
    inputs: Inputs,
    on_solution: impl FnMut(C, &[u64]),
    on_bound: impl FnMut(C),
) -> Result<Report<C, Assignment>, ffi::SolveError> {
    let threads = NonZeroUsize::new(search.threads).ok_or(ffi::SolveError::InvalidThreads)?;
    let inputs = Inputs { threads, ..inputs };
    run_exact(instance, exact::Config::PHBFS_WDEG_EDAC, &inputs, on_solution, on_bound)
}

/// Runs the exact configuration `config` under the inputs, writing the OPB
/// model to the file at `opb` and its proof to the file at `proof`. Both
/// files are staged until the solve succeeds.
fn run_exact_with_proof<C: ProofCost>(
    instance: &Instance<C>,
    config: exact::Config,
    inputs: &Inputs,
    opb: &[u8],
    proof: &[u8],
) -> Result<Report<C, Assignment>, ffi::SolveError> {
    let (opb, proof) = (Path::new(utf8_path(opb)?), Path::new(utf8_path(proof)?));
    Ok(without_root_bound(proof::solve_exact_to_files(
        instance, config, inputs, opb, proof,
    )?))
}

/// Reads a path from C++, whose strings can hold any bytes.
fn utf8_path(path: &[u8]) -> Result<&str, ffi::SolveError> {
    str::from_utf8(path).map_err(|_| ffi::SolveError::Io)
}

/// Returns the inputs of an exact solve from its C++ arguments.
fn exact_inputs(
    time_limit: Option<f64>,
    assumptions: &[ffi::Assumption],
    warm_start: Option<&[usize]>,
) -> Result<Inputs, ffi::SolveError> {
    Ok(Inputs {
        assumptions: assumptions.iter().map(Into::into).collect(),
        warm_start: warm_start.map(<[usize]>::to_vec),
        limits: limits(time_limit)?,
        ..Inputs::default()
    })
}

/// Copies a label from C++, whose strings can hold any bytes.
fn owned_label(label: &[u8]) -> Result<String, ffi::BuildError> {
    str::from_utf8(label)
        .map(str::to_owned)
        .map_err(|_| ffi::BuildError::InvalidLabel)
}

#[diplomat::bridge]
#[allow(
    clippy::needless_lifetimes,
    reason = "Diplomat requires named lifetimes on borrowed returns"
)]
#[diplomat::abi_rename = "campion_pbqp_{0}"]
#[diplomat::attr(auto, namespace = "pbqp")]
pub mod ffi {
    use std::mem;

    use campion_core::{Report, Solution, SolutionChecker};
    use campion_pbqp::exact::Inputs;
    use campion_pbqp::formats::opengm;
    use campion_pbqp::{Assignment, Instance, InstanceBuilder, NodeId};
    use diplomat_runtime::{DiplomatStr, DiplomatStrSlice};

    use super::{
        exact_inputs, owned_label, run_exact, run_exact_with_proof, run_fusion, run_parallel_hbfs, run_solver,
    };
    use crate::ffi::Cancellation;
    use crate::guarded;

    /// How a solve ended.
    #[diplomat::enum_convert(campion_core::Status)]
    pub enum Status {
        /// The solver proved that its solution has the lowest cost. For `double`
        /// costs this means best under floating-point arithmetic, and it is
        /// never certified.
        Optimal,
        /// The solver found a solution but did not prove it optimal.
        Feasible,
        /// The solver proved that every assignment has infinite cost.
        Infeasible,
        /// The solver stopped without a solution or a proof.
        Unknown,
    }

    /// Which way a problem's objective runs. PBQP always minimises.
    #[diplomat::enum_convert(campion_core::Direction)]
    pub enum Direction {
        /// Lower costs are better.
        Minimise,
        /// Higher costs are better.
        Maximise,
    }

    /// Why a builder refused a call.
    ///
    /// To forbid a choice, use `INF` as an `int64_t` cost and
    /// `std::numeric_limits<double>::infinity()` as a `double` cost. `INF` in a
    /// `double` array is an ordinary large number.
    #[diplomat::attr(
        cpp,
        custom_extra_code(
            source = "/// The `int64_t` cost that forbids a choice.\ninline constexpr int64_t INF = INT64_MAX;",
            location = "post_def_block"
        )
    )]
    pub enum BuildError {
        /// A node has no options.
        EmptyDomain,
        /// A cost is NaN or negative infinity.
        InvalidCost,
        /// A matrix does not have `rows * cols` costs.
        MatrixSize,
        /// A node id does not belong to this builder.
        UnknownNode,
        /// A matrix id does not belong to this builder.
        UnknownMatrix,
        /// An edge has the same node at both ends.
        SelfEdge,
        /// A matrix does not fit the options of its edge's nodes.
        MatrixShape,
        /// A node has a different number of options and option labels.
        OptionLabelCount,
        /// The finite costs are so large that a sum could reach infinity.
        CostRange,
        /// A decimal scale is above 18.
        Digits,
        /// A label is not valid UTF-8.
        InvalidLabel,
        /// Campion panicked, which is a bug. Discard this builder.
        Panic,
    }

    /// Why a reader refused a file.
    pub enum ReadError {
        /// The file is not HDF5, is damaged, or does not hold one model in the layout of the format.
        Layout,
        /// The model has a factor of three or more variables.
        NonPairwise,
        /// The model uses a function type that the reader does not support.
        UnsupportedFunctionType,
        /// The file uses a part of HDF5 that the reader does not support, such as compression.
        UnsupportedHdf5Feature,
        /// A cost is NaN or negative infinity.
        InvalidCost,
        /// A cost does not fit the graph's cost type.
        CostOutOfRange,
        /// The graph refused the file's values, for a reason that `BuildError` names.
        Model,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// Why `solve` returned no result.
    ///
    /// An infeasible graph or a reached time limit is a result and not an error.
    pub enum SolveError {
        /// The graph has too many assignments for the brute-force solver to
        /// enumerate, so it did not search.
        TooManyAssignments,
        /// The time limit is negative, not a number, or too large.
        InvalidTimeLimit,
        /// An assumption names a node or option that the graph lacks.
        InvalidAssumption,
        /// The warm start does not give every node one of its options, or
        /// has an infinite cost.
        InvalidWarmStart,
        /// The warm start breaks an assumption.
        WarmStartOutsideAssumption,
        /// A proof was requested for `double` costs, which are not exact.
        InexactCosts,
        /// A proof file could not be written, or its path is not valid UTF-8.
        Io,
        /// The model and the proof were given the same file.
        SameProofFile,
        /// A local-search seed has a budget of zero moves.
        InvalidMoves,
        /// A parallel search was given zero threads.
        InvalidThreads,
        /// Campion panicked, which is a bug. Discard this graph.
        Panic,
    }

    /// The solver `solve` runs.
    ///
    /// `solve(graph, config, time_limit)` takes a limit in seconds, or
    /// `std::nullopt` for none. A limit that interrupts the search gives a
    /// result with the status `Feasible` or `Unknown`; a search that finished
    /// keeps its proof.
    ///
    /// The RN heuristic configurations take no limits and ignore a valid one.
    /// Their result is `Optimal` only if the reductions alone solve the graph.
    /// After a heuristic decision it is `Feasible`, or `Unknown` if the
    /// decisions reach an infinite cost, and its bound is the cost that the
    /// reductions showed every assignment pays before the first decision. The
    /// statistics count those decisions as nodes.
    ///
    /// `DfsBab` and the configurations whose names start with it run without
    /// assumptions, warm start or callbacks; use `solve_exact` for those.
    /// `Fusion` runs with seed 0 and no node limit; use `solve_fusion` to
    /// choose them. Parallel hybrid best-first search needs a thread count, so
    /// only `solve_exact` with a `ParallelHbfs` runs it.
    ///
    /// Every solver is a preview algorithm whose API may change.
    pub enum Config {
        /// The brute-force solver, which enumerates every assignment.
        BruteForce,
        /// The RN heuristic with late decisions and LLVM's rule,
        /// `pbqp.rn_llvm`.
        RnLlvm,
        /// The RN heuristic with early decisions and LLVM's rule,
        /// `pbqp.rn_early_llvm`.
        RnEarlyLlvm,
        /// The RN heuristic with early decisions and the ratio rule,
        /// `pbqp.rn_early_ratio`.
        RnEarlyRatio,
        /// Exact depth-first branch and bound with LLVM's ordering and AC*,
        /// `pbqp.dfs_bab`.
        DfsBab,
        /// Exact depth-first branch and bound with dom/wdeg ordering and
        /// EDAC, `pbqp.dfs_bab_wdeg_edac`.
        DfsBabWdegEdac,
        /// `DfsBabWdegEdac` whose root also propagates in the reverse DAC
        /// order, `pbqp.dfs_bab_wdeg_edac_alt`.
        DfsBabWdegEdacAlt,
        /// `DfsBabWdegEdac` whose RN seed is first improved by 10,000 moves
        /// of descent, `pbqp.dfs_bab_wdeg_edac_ls`.
        DfsBabWdegEdacLs,
        /// `DfsBabWdegEdac` with the LAP clique bound,
        /// `pbqp.dfs_bab_wdeg_edac_lap`.
        DfsBabWdegEdacLap,
        /// Fusion moves over a pool of solutions, `pbqp.fusion`. It proves
        /// nothing: its result is `Feasible` without a lower bound, or
        /// `Unknown`.
        Fusion,
    }

    /// The exact solver that `solve_exact(graph, config, ...)` runs on the
    /// calling thread. Pass a `ParallelHbfs` instead for a search on several
    /// threads.
    ///
    /// Every configuration is a preview algorithm whose API may change.
    pub enum ExactConfig {
        /// Exact depth-first branch and bound with LLVM's ordering and AC*,
        /// `pbqp.dfs_bab`.
        DfsBab,
        /// Exact depth-first branch and bound with dom/wdeg ordering and
        /// EDAC, `pbqp.dfs_bab_wdeg_edac`.
        DfsBabWdegEdac,
        /// `DfsBabWdegEdac` whose root also propagates in the reverse DAC
        /// order, `pbqp.dfs_bab_wdeg_edac_alt`.
        DfsBabWdegEdacAlt,
        /// `DfsBabWdegEdac` whose RN seed is first improved by 10,000 moves
        /// of descent, `pbqp.dfs_bab_wdeg_edac_ls`. Pass a `LocalSearchSeed`
        /// instead to choose the number of moves.
        DfsBabWdegEdacLs,
        /// `DfsBabWdegEdac` with the LAP clique bound,
        /// `pbqp.dfs_bab_wdeg_edac_lap`.
        DfsBabWdegEdacLap,
    }

    /// The local search of `pbqp.dfs_bab_wdeg_edac_ls`: descent that
    /// improves the RN seed within `moves` moves before the search starts.
    /// Passed to `solve_exact` or `solve_exact_with_proof` in place of an
    /// `ExactConfig`, it runs that configuration with this budget, which must
    /// be positive. Moves are not search nodes, so no limit counts them.
    pub struct LocalSearchSeed {
        pub moves: u64,
    }

    /// Parallel hybrid best-first search, `pbqp.phbfs_wdeg_edac`: the
    /// propagation and ordering of `DfsBabWdegEdac` searched best first by
    /// `threads` worker threads that share the open nodes, while the calling
    /// thread coordinates them and runs the callbacks. Passed to
    /// `solve_exact` in place of an `ExactConfig`; the count must be
    /// positive. Above one thread the search nodes, solutions and bounds vary
    /// from run to run, but a proved optimum's cost does not. Proofs log a
    /// sequential search, so no `solve_exact_with_proof` takes it. It is a
    /// preview algorithm whose API may change.
    pub struct ParallelHbfs {
        pub threads: usize,
    }

    /// Whether an assumption fixes its node's option or forbids it.
    pub enum AssumptionKind {
        /// The node takes the option.
        Assign,
        /// The node does not take the option.
        Remove,
    }

    /// A constraint that holds for a whole exact solve.
    #[diplomat::attr(auto, abi_compatible)]
    pub struct Assumption {
        pub kind: AssumptionKind,
        pub node: usize,
        pub option: usize,
    }

    /// The effort a solve spent: search nodes, and elapsed time in seconds.
    pub struct Statistics {
        pub nodes: u64,
        pub elapsed: f64,
    }

    #[diplomat::macro_rules]
    macro_rules! bind_cost_type {
        (
            $cost:ty,
            $builder:ident,
            $graph:ident,
            $result:ident,
            $solve:ident,
            $solve_exact:ident,
            $solve_exact_with_config:ident,
            $solve_exact_with_cancellation:ident,
            $solve_exact_with_local_search:ident,
            $solve_exact_with_parallel_hbfs:ident,
            $solve_exact_with_proof:ident,
            $solve_exact_with_local_search_and_proof:ident,
            $solve_fusion:ident
        ) => {
            /// Collects the nodes and edges of a graph.
            #[diplomat::opaque_mut]
            pub struct $builder(InstanceBuilder<$cost>);

            impl $builder {
                pub fn create() -> Box<$builder> {
                    Box::new($builder(Instance::builder()))
                }

                pub fn add_node(&mut self, costs: &[$cost]) -> Result<usize, BuildError> {
                    guarded(BuildError::Panic, || Ok(self.0.add_node(costs.to_vec())?.index()))
                }

                /// Adds an edge whose `costs` are `rows` by `cols`, in row-major order.
                pub fn add_edge(
                    &mut self,
                    first: usize,
                    second: usize,
                    rows: usize,
                    cols: usize,
                    costs: &[$cost],
                ) -> Result<usize, BuildError> {
                    guarded(BuildError::Panic, || {
                        let matrix = self.0.add_matrix(rows, cols, costs.to_vec())?;
                        let edge = self.0.add_edge(NodeId::new(first), NodeId::new(second), matrix)?;
                        Ok(edge.index())
                    })
                }

                pub fn label_node(&mut self, node: usize, label: &DiplomatStr) -> Result<(), BuildError> {
                    guarded(BuildError::Panic, || {
                        Ok(self.0.label_node(NodeId::new(node), owned_label(label)?)?)
                    })
                }

                pub fn label_options(&mut self, node: usize, labels: &[DiplomatStrSlice]) -> Result<(), BuildError> {
                    guarded(BuildError::Panic, || {
                        let labels = labels
                            .iter()
                            .map(|label| owned_label(label))
                            .collect::<Result<_, _>>()?;
                        Ok(self.0.label_options(NodeId::new(node), labels)?)
                    })
                }

                /// Returns the graph and leaves this builder empty, even on failure.
                pub fn build(&mut self) -> Result<Box<$graph>, BuildError> {
                    guarded(BuildError::Panic, || {
                        let builder = mem::replace(&mut self.0, Instance::builder());
                        Ok(Box::new($graph(builder.build()?)))
                    })
                }
            }

            /// A checked graph.
            #[diplomat::opaque]
            pub struct $graph(Instance<$cost>);

            impl $graph {
                /// Reads an OpenGM model of order 2 from the bytes of its HDF5 file, which
                /// may not be compressed. Variable `i` becomes node `i`, and an infinite
                /// energy forbids its options. `double` costs keep each energy.
                /// `int64_t` costs count in millionths: each energy is multiplied by
                /// 10^6 and rounded to the nearest integer.
                pub fn read_opengm(input: &[u8]) -> Result<Box<$graph>, ReadError> {
                    guarded(ReadError::Panic, || Ok(Box::new($graph(opengm::read(input)?))))
                }

                pub fn node_count(&self) -> usize {
                    self.0.node_count()
                }

                pub fn node_label<'a>(&'a self, node: usize) -> Option<&'a str> {
                    self.0.nodes().get(node)?.label()
                }

                pub fn option_label<'a>(&'a self, node: usize, option: usize) -> Option<&'a str> {
                    let labels = self.0.nodes().get(node)?.option_labels()?;
                    labels.get(option).map(String::as_str)
                }
            }

            /// What a solve found, with the proven bound on the optimum in the
            /// problem's direction.
            #[diplomat::opaque]
            pub struct $result {
                report: Report<$cost, Assignment>,
                direction: campion_core::Direction,
            }

            impl $result {
                /// Wraps the report of a solve of `graph`.
                fn of(graph: &$graph, report: Report<$cost, Assignment>) -> Box<Self> {
                    Box::new(Self {
                        report,
                        direction: graph.0.direction(),
                    })
                }

                pub fn status(&self) -> Status {
                    self.report.outcome.status().into()
                }

                pub fn assignment<'a>(&'a self) -> Option<&'a [usize]> {
                    let solution = self.report.outcome.solution()?;
                    Some(solution.assignment().as_slice())
                }

                pub fn cost(&self) -> Option<$cost> {
                    self.report.outcome.solution().map(Solution::cost)
                }

                /// Returns the proven bound on the optimum, a lower bound because
                /// PBQP minimises. An optimal result's cost is its own bound.
                pub fn bound(&self) -> Option<$cost> {
                    self.report.outcome.bound()
                }

                pub fn direction(&self) -> Direction {
                    self.direction.into()
                }

                pub fn statistics(&self) -> Statistics {
                    (&self.report.statistics).into()
                }
            }

            #[diplomat::attr(cpp, rename = "solve")]
            pub fn $solve(graph: &$graph, config: Config, time_limit: Option<f64>) -> Result<Box<$result>, SolveError> {
                guarded(SolveError::Panic, || {
                    Ok($result::of(graph, run_solver(&graph.0, config, time_limit)?))
                })
            }

            /// Solves `graph` with `DfsBab` for at most `time_limit` seconds,
            /// under `assumptions` and seeded by `warm_start` if it is given.
            ///
            /// `on_solution(cost, assignment)` runs for each solution cheaper
            /// than every one before, but never for the warm start, and
            /// `on_bound(bound)` each time the lower bound rises, a lower bound
            /// because PBQP minimises. Both run on
            /// the calling thread during this call. An exception that leaves
            /// either one aborts the program.
            #[diplomat::attr(cpp, rename = "solve_exact")]
            pub fn $solve_exact(
                graph: &$graph,
                time_limit: Option<f64>,
                assumptions: &[Assumption],
                warm_start: Option<&[usize]>,
                on_solution: impl FnMut($cost, &[u64]),
                on_bound: impl FnMut($cost),
            ) -> Result<Box<$result>, SolveError> {
                $solve_exact_with_config(
                    graph,
                    ExactConfig::DfsBab,
                    time_limit,
                    assumptions,
                    warm_start,
                    on_solution,
                    on_bound,
                )
            }

            /// Solves `graph` like `solve_exact` above, but with the exact
            /// solver `config` names.
            #[diplomat::attr(cpp, rename = "solve_exact")]
            pub fn $solve_exact_with_config(
                graph: &$graph,
                config: ExactConfig,
                time_limit: Option<f64>,
                assumptions: &[Assumption],
                warm_start: Option<&[usize]>,
                on_solution: impl FnMut($cost, &[u64]),
                on_bound: impl FnMut($cost),
            ) -> Result<Box<$result>, SolveError> {
                guarded(SolveError::Panic, || {
                    let inputs = exact_inputs(time_limit, assumptions, warm_start)?;
                    let report = run_exact(&graph.0, config.into(), &inputs, on_solution, on_bound)?;
                    Ok($result::of(graph, report))
                })
            }

            /// Solves `graph` like `solve_exact` above with the exact solver
            /// `config` names, and stops when another thread cancels
            /// `cancellation`, as it would at its time limit: with a
            /// `Feasible` result holding the best solution, or an `Unknown`
            /// one. A search that finished keeps its proof.
            #[diplomat::attr(cpp, rename = "solve_exact")]
            #[expect(
                clippy::too_many_arguments,
                reason = "each argument is one parameter of the C++ overload"
            )]
            pub fn $solve_exact_with_cancellation(
                graph: &$graph,
                config: ExactConfig,
                cancellation: &Cancellation,
                time_limit: Option<f64>,
                assumptions: &[Assumption],
                warm_start: Option<&[usize]>,
                on_solution: impl FnMut($cost, &[u64]),
                on_bound: impl FnMut($cost),
            ) -> Result<Box<$result>, SolveError> {
                guarded(SolveError::Panic, || {
                    let inputs = Inputs {
                        cancellation: Some(cancellation.0.clone()),
                        ..exact_inputs(time_limit, assumptions, warm_start)?
                    };
                    let report = run_exact(&graph.0, config.into(), &inputs, on_solution, on_bound)?;
                    Ok($result::of(graph, report))
                })
            }

            /// Solves `graph` like `solve_exact` above with
            /// `DfsBabWdegEdacLs`, whose descent makes at most
            /// `local_search.moves` moves. A budget of zero moves gives
            /// `InvalidMoves`.
            #[diplomat::attr(cpp, rename = "solve_exact")]
            pub fn $solve_exact_with_local_search(
                graph: &$graph,
                local_search: LocalSearchSeed,
                time_limit: Option<f64>,
                assumptions: &[Assumption],
                warm_start: Option<&[usize]>,
                on_solution: impl FnMut($cost, &[u64]),
                on_bound: impl FnMut($cost),
            ) -> Result<Box<$result>, SolveError> {
                guarded(SolveError::Panic, || {
                    let inputs = exact_inputs(time_limit, assumptions, warm_start)?;
                    let report = run_exact(&graph.0, local_search.try_into()?, &inputs, on_solution, on_bound)?;
                    Ok($result::of(graph, report))
                })
            }

            /// Solves `graph` like `solve_exact` above with parallel hybrid
            /// best-first search on `parallel_hbfs.threads` worker threads.
            /// The callbacks still run on the calling thread, one at a time.
            /// Zero threads give `InvalidThreads`.
            #[diplomat::attr(cpp, rename = "solve_exact")]
            pub fn $solve_exact_with_parallel_hbfs(
                graph: &$graph,
                parallel_hbfs: ParallelHbfs,
                time_limit: Option<f64>,
                assumptions: &[Assumption],
                warm_start: Option<&[usize]>,
                on_solution: impl FnMut($cost, &[u64]),
                on_bound: impl FnMut($cost),
            ) -> Result<Box<$result>, SolveError> {
                guarded(SolveError::Panic, || {
                    let inputs = exact_inputs(time_limit, assumptions, warm_start)?;
                    let report = run_parallel_hbfs(&graph.0, parallel_hbfs, inputs, on_solution, on_bound)?;
                    Ok($result::of(graph, report))
                })
            }

            /// Solves `graph` with fusion, `pbqp.fusion`, seeded by `seed`,
            /// for at most `time_limit` seconds and `node_limit` search
            /// nodes, or without either limit for `std::nullopt`. Fusion also
            /// stops by itself. The same graph, seed and node limit give the
            /// same result on every run.
            ///
            /// The result is `Feasible` without a lower bound, or `Unknown`,
            /// since fusion proves nothing.
            #[diplomat::attr(cpp, rename = "solve_fusion")]
            pub fn $solve_fusion(
                graph: &$graph,
                seed: u64,
                time_limit: Option<f64>,
                node_limit: Option<u64>,
            ) -> Result<Box<$result>, SolveError> {
                guarded(SolveError::Panic, || {
                    Ok($result::of(
                        graph,
                        run_fusion(&graph.0, seed, time_limit, node_limit)?,
                    ))
                })
            }

            /// Solves `graph` like `solve_exact` above, without callbacks,
            /// and writes the OPB model of `graph` under `assumptions` to the
            /// file at `opb_path` and a VeriPB proof of the result's bounds to
            /// the file at `proof_path`. The two files are replaced separately
            /// once both writes succeed.
            ///
            /// Only `int64_t` costs are exact: `double` costs give
            /// `InexactCosts`, and the same file for both gives
            /// `SameProofFile`. Refused inputs leave both files untouched.
            /// After an `Io` error, verify the pair before using it.
            #[diplomat::attr(cpp, rename = "solve_exact_with_proof")]
            pub fn $solve_exact_with_proof(
                graph: &$graph,
                config: ExactConfig,
                time_limit: Option<f64>,
                assumptions: &[Assumption],
                warm_start: Option<&[usize]>,
                opb_path: &DiplomatStr,
                proof_path: &DiplomatStr,
            ) -> Result<Box<$result>, SolveError> {
                guarded(SolveError::Panic, || {
                    let inputs = exact_inputs(time_limit, assumptions, warm_start)?;
                    let report = run_exact_with_proof(&graph.0, config.into(), &inputs, opb_path, proof_path)?;
                    Ok($result::of(graph, report))
                })
            }

            /// Solves `graph` like `solve_exact_with_proof` above with
            /// `DfsBabWdegEdacLs`, whose descent makes at most
            /// `local_search.moves` moves. A budget of zero moves gives
            /// `InvalidMoves`.
            #[diplomat::attr(cpp, rename = "solve_exact_with_proof")]
            pub fn $solve_exact_with_local_search_and_proof(
                graph: &$graph,
                local_search: LocalSearchSeed,
                time_limit: Option<f64>,
                assumptions: &[Assumption],
                warm_start: Option<&[usize]>,
                opb_path: &DiplomatStr,
                proof_path: &DiplomatStr,
            ) -> Result<Box<$result>, SolveError> {
                guarded(SolveError::Panic, || {
                    let inputs = exact_inputs(time_limit, assumptions, warm_start)?;
                    let report =
                        run_exact_with_proof(&graph.0, local_search.try_into()?, &inputs, opb_path, proof_path)?;
                    Ok($result::of(graph, report))
                })
            }
        };
    }

    bind_cost_type!(
        i64,
        Int64GraphBuilder,
        Int64Graph,
        Int64Result,
        solve_int64,
        solve_exact_int64,
        solve_exact_with_config_int64,
        solve_exact_with_cancellation_int64,
        solve_exact_with_local_search_int64,
        solve_exact_with_parallel_hbfs_int64,
        solve_exact_with_proof_int64,
        solve_exact_with_local_search_and_proof_int64,
        solve_fusion_int64
    );
    bind_cost_type!(
        f64,
        Float64GraphBuilder,
        Float64Graph,
        Float64Result,
        solve_float64,
        solve_exact_float64,
        solve_exact_with_config_float64,
        solve_exact_with_cancellation_float64,
        solve_exact_with_local_search_float64,
        solve_exact_with_parallel_hbfs_float64,
        solve_exact_with_proof_float64,
        solve_exact_with_local_search_and_proof_float64,
        solve_fusion_float64
    );
}
