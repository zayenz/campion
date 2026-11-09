//! The `campion::pbqp` part of the bridge.

use std::time::Duration;

use campion_core::{Cost, Limits, Report};
use campion_pbqp::heuristic::{self, Config};
use campion_pbqp::{Assignment, Instance, brute_force};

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

/// Runs the solver `config` names for at most `time_limit` seconds. The
/// heuristic takes no limits, so a valid `time_limit` has no effect on it.
fn run_solver<C: Cost>(
    instance: &Instance<C>,
    config: ffi::Config,
    time_limit: Option<f64>,
) -> Result<Report<C, Assignment>, ffi::SolveError> {
    let time = time_limit
        .map(Duration::try_from_secs_f64)
        .transpose()
        .map_err(|_| ffi::SolveError::InvalidTimeLimit)?;
    let limits = Limits {
        time,
        ..Limits::default()
    };
    match config {
        ffi::Config::BruteForce => {
            brute_force::solve(instance, limits).map_err(|_| ffi::SolveError::TooManyAssignments)
        }
        ffi::Config::RnLlvm => Ok(heuristic::solve(instance, Config::RN_LLVM)),
        ffi::Config::RnEarlyLlvm => Ok(heuristic::solve(instance, Config::RN_EARLY_LLVM)),
        ffi::Config::RnEarlyRatio => Ok(heuristic::solve(instance, Config::RN_EARLY_RATIO)),
    }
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

    use campion_core::{Report, Solution};
    use campion_pbqp::{Assignment, Instance, InstanceBuilder, NodeId};
    use diplomat_runtime::{DiplomatStr, DiplomatStrSlice};

    use super::{owned_label, run_solver};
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

    /// Why `solve` returned no result.
    ///
    /// An infeasible graph or a reached time limit is a result and not an error.
    pub enum SolveError {
        /// The graph has too many assignments for the brute-force solver to
        /// enumerate, so it did not search.
        TooManyAssignments,
        /// The time limit is negative, not a number, or too large.
        InvalidTimeLimit,
        /// Campion panicked, which is a bug. Discard this graph.
        Panic,
    }

    /// The solver `solve` runs.
    ///
    /// `solve(graph, config, time_limit)` takes a limit in seconds, or
    /// `std::nullopt` for none. Reaching the limit gives a result with the
    /// status `Feasible` or `Unknown`.
    ///
    /// The RN heuristic configurations take no limits and ignore a valid one.
    /// Their result is `Optimal` only if the reductions alone solve the graph.
    /// After a heuristic decision it is `Feasible` without a lower bound, or
    /// `Unknown` if the decisions reach an infinite cost, and the statistics
    /// count those decisions as nodes.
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
    }

    /// The effort a solve spent: search nodes, and elapsed time in seconds.
    pub struct Statistics {
        pub nodes: u64,
        pub elapsed: f64,
    }

    #[diplomat::macro_rules]
    macro_rules! bind_cost_type {
        ($cost:ty, $builder:ident, $graph:ident, $result:ident, $solve:ident) => {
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

            /// What a solve found.
            #[diplomat::opaque]
            pub struct $result(Report<$cost, Assignment>);

            impl $result {
                pub fn status(&self) -> Status {
                    self.0.outcome.status().into()
                }

                pub fn assignment<'a>(&'a self) -> Option<&'a [usize]> {
                    let solution = self.0.outcome.solution()?;
                    Some(solution.assignment().as_slice())
                }

                pub fn cost(&self) -> Option<$cost> {
                    self.0.outcome.solution().map(Solution::cost)
                }

                pub fn lower_bound(&self) -> Option<$cost> {
                    self.0.outcome.lower_bound()
                }

                pub fn statistics(&self) -> Statistics {
                    (&self.0.statistics).into()
                }
            }

            #[diplomat::attr(cpp, rename = "solve")]
            pub fn $solve(graph: &$graph, config: Config, time_limit: Option<f64>) -> Result<Box<$result>, SolveError> {
                guarded(SolveError::Panic, || {
                    Ok(Box::new($result(run_solver(&graph.0, config, time_limit)?)))
                })
            }
        };
    }

    bind_cost_type!(i64, Int64GraphBuilder, Int64Graph, Int64Result, solve_int64);
    bind_cost_type!(f64, Float64GraphBuilder, Float64Graph, Float64Result, solve_float64);
}
