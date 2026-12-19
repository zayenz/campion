//! The `campion::flow` part of the bridge.
//!
//! Solves take the opaque `Digraph` or `Graph` of `campion::graph`. SSP workspaces
//! borrow the graph and spans only during the call. A network crosses
//! as a supply per node and a capacity, a cost and a lower bound per edge. Node, edge and
//! arc ids cross as `uint32_t` values. Each cost type has its own result types, and each
//! solve is overloaded on the cost span. Network simplex and the Chinese postman take
//! `int64_t` costs only, as in Rust.
//!
//! Every result is the one Rust computes, by the same arithmetic in the same order, so it
//! matches Rust's exactly for both cost types.

use std::iter::zip;

use campion_flow::bipartite::{self, BipartiteOutcome, BuildError, CostOverflow, Link, Quota};
use campion_flow::chinese_postman::{self, Instance, InstanceError};
use campion_flow::ssp::{self, Rounding, SspOutcome};
use campion_flow::{Arc, FlowCost, FlowOutcome, Network, NetworkError, network_simplex};
use campion_graph::{Digraph, EdgeId, GraphError};

impl From<NetworkError> for ffi::FlowError {
    fn from(error: NetworkError) -> Self {
        match error {
            NetworkError::SupplyCount { .. } => Self::SupplyCount,
            NetworkError::ArcCount { .. } => Self::ArcCount,
            NetworkError::NegativeLowerBound { .. } => Self::NegativeLowerBound,
            NetworkError::LowerAboveCapacity { .. } => Self::LowerAboveCapacity,
            NetworkError::InvalidCost { .. } => Self::InvalidCost,
            NetworkError::UnbalancedSupplies { .. } => Self::UnbalancedSupplies,
            NetworkError::AmountRange => Self::AmountRange,
            NetworkError::CostRange => Self::CostRange,
        }
    }
}

impl From<Rounding> for ffi::FlowError {
    fn from(_: Rounding) -> Self {
        Self::Rounding
    }
}

impl From<CostOverflow> for ffi::FlowError {
    fn from(_: CostOverflow) -> Self {
        Self::CostOverflow
    }
}

impl From<BuildError> for ffi::FlowError {
    fn from(error: BuildError) -> Self {
        match error {
            BuildError::NegativeAmount { .. } => Self::NegativeAmount,
            BuildError::InvalidQuota { .. } => Self::InvalidQuota,
            BuildError::Unbalanced { .. } => Self::UnbalancedSupplies,
            BuildError::UnknownEnd { .. } => Self::UnknownEnd,
            BuildError::TooManyNodes => Self::TooManyNodes,
            BuildError::Graph(GraphError::TooManyEdges) => Self::TooManyEdges,
            BuildError::Graph(error) => unreachable!("a builder's checks rule out {error}"),
            BuildError::Network(error) => error.into(),
        }
    }
}

impl From<InstanceError> for ffi::FlowError {
    fn from(error: InstanceError) -> Self {
        match error {
            InstanceError::WeightCount { .. } => Self::WeightCount,
            InstanceError::NegativeWeight { .. } => Self::NegativeWeight,
        }
    }
}

impl From<chinese_postman::Overflow> for ffi::FlowError {
    fn from(_: chinese_postman::Overflow) -> Self {
        Self::Overflow
    }
}

/// Builds and checks the network of a solve on `graph`, from its spans.
fn build_network<C: FlowCost>(
    graph: &Digraph,
    supplies: &[i64],
    capacities: &[i64],
    costs: &[C],
    lower_bounds: &[i64],
) -> Result<Network<C>, ffi::FlowError> {
    let edges = graph.edge_count() as usize;
    if [capacities.len(), costs.len(), lower_bounds.len()] != [edges; 3] {
        return Err(ffi::FlowError::ArcCount);
    }
    let arcs = zip(zip(lower_bounds, capacities), costs)
        .map(|((&lower, &capacity), &cost)| Arc { lower, capacity, cost })
        .collect();
    Ok(Network::new(graph.clone(), supplies.to_vec(), arcs)?)
}

/// Returns a borrowed view of `outcome`, in the shape a workspace solve gives.
fn view<C>(outcome: &FlowOutcome<C>) -> SspOutcome<'_, C> {
    match outcome {
        FlowOutcome::Optimal(optimal) => SspOutcome::Optimal {
            flows: &optimal.flows,
            potentials: &optimal.potentials,
        },
        FlowOutcome::Infeasible(cut) => SspOutcome::Infeasible { inside: &cut.inside },
        FlowOutcome::Unbounded(unbounded) => SspOutcome::Unbounded {
            flows: &unbounded.flows,
            cycle: &unbounded.cycle,
        },
    }
}

/// The last result of a minimum-cost flow solve, as C++ reads it. Each part is empty, and
/// the cost zero, unless the result's status gives it meaning.
struct FlowResult<C> {
    flows: Vec<i64>,
    potentials: Vec<C>,
    cost: C,
    inside: Vec<bool>,
    cycle: Vec<u32>,
}

impl<C: FlowCost> FlowResult<C> {
    fn new() -> Self {
        Self {
            flows: Vec::new(),
            potentials: Vec::new(),
            cost: C::ZERO,
            inside: Vec::new(),
            cycle: Vec::new(),
        }
    }

    /// Returns the result of a one-shot solve of `network`.
    fn from_outcome(network: &Network<C>, outcome: &FlowOutcome<C>) -> Result<(ffi::FlowStatus, Self), ffi::FlowError> {
        let mut result = Self::new();
        let status = result.record(network.arcs().iter().map(|arc| arc.cost), view(outcome))?;
        Ok((status, result))
    }

    /// Replaces this result with `outcome`, pricing the flow in edge order, reusing the
    /// buffers, and returns its status. A refusal leaves this result as it was.
    fn record(
        &mut self,
        costs: impl Iterator<Item = C>,
        outcome: SspOutcome<'_, C>,
    ) -> Result<ffi::FlowStatus, ffi::FlowError> {
        Ok(match outcome {
            SspOutcome::Optimal { flows, potentials } => {
                let cost = C::total(costs.zip(flows.iter().copied())).ok_or(ffi::FlowError::CostOverflow)?;
                self.replace(flows, potentials, &[], &[]);
                self.cost = cost;
                ffi::FlowStatus::Optimal
            }
            SspOutcome::Infeasible { inside } => {
                self.replace(&[], &[], inside, &[]);
                ffi::FlowStatus::Infeasible
            }
            SspOutcome::Unbounded { flows, cycle } => {
                self.replace(flows, &[], &[], cycle);
                ffi::FlowStatus::Unbounded
            }
        })
    }

    fn replace(&mut self, flows: &[i64], potentials: &[C], inside: &[bool], cycle: &[EdgeId]) {
        self.flows.clear();
        self.flows.extend_from_slice(flows);
        self.potentials.clear();
        self.potentials.extend_from_slice(potentials);
        self.cost = C::ZERO;
        self.inside.clear();
        self.inside.extend_from_slice(inside);
        self.cycle.clear();
        self.cycle.extend(cycle.iter().map(|edge| edge.index() as u32));
    }
}

fn solve_ssp<C: FlowCost>(network: &Network<C>) -> Result<(ffi::FlowStatus, FlowResult<C>), ffi::FlowError> {
    FlowResult::from_outcome(network, &ssp::solve(network)?)
}

fn solve_network_simplex(network: &Network<i64>) -> Result<(ffi::FlowStatus, FlowResult<i64>), ffi::FlowError> {
    FlowResult::from_outcome(network, &network_simplex::solve(network))
}

/// The outcome of a builder's solve, with its solution as `int64_t` values. After
/// `Infeasible`, only `inside` has meaning.
struct BipartiteResult<C> {
    status: ffi::FlowStatus,
    solution: Vec<i64>,
    cost: C,
    flows: Vec<i64>,
    potentials: Vec<C>,
    inside: Vec<bool>,
}

impl<C: FlowCost> BipartiteResult<C> {
    /// Returns the result of a builder's `outcome`, whose solution `to_values` converts.
    fn new<S>(
        outcome: Result<BipartiteOutcome<S, C>, CostOverflow>,
        to_values: impl FnOnce(S) -> Vec<i64>,
    ) -> Result<Self, ffi::FlowError> {
        Ok(match outcome? {
            BipartiteOutcome::Optimal { solution, cost, flow } => Self {
                status: ffi::FlowStatus::Optimal,
                solution: to_values(solution),
                cost,
                flows: flow.flows,
                potentials: flow.potentials,
                inside: Vec::new(),
            },
            BipartiteOutcome::Infeasible(cut) => Self {
                status: ffi::FlowStatus::Infeasible,
                solution: Vec::new(),
                cost: C::ZERO,
                flows: Vec::new(),
                potentials: Vec::new(),
                inside: cut.inside,
            },
        })
    }
}

/// Reads a link per position of `rows`, `columns` and `costs`.
fn read_links<C: Copy>(rows: &[u32], columns: &[u32], costs: &[C]) -> Result<Vec<Link<C>>, ffi::FlowError> {
    if rows.len() != columns.len() || rows.len() != costs.len() {
        return Err(ffi::FlowError::LinkCount);
    }
    let links = zip(zip(rows, columns), costs).map(|((&row, &column), &cost)| Link { row, column, cost });
    Ok(links.collect())
}

/// Reads a quota per column from its lower and upper bounds.
fn read_quotas(lowers: &[i64], uppers: &[i64]) -> Result<Vec<Quota>, ffi::FlowError> {
    if lowers.len() != uppers.len() {
        return Err(ffi::FlowError::QuotaCount);
    }
    Ok(zip(lowers, uppers)
        .map(|(&lower, &upper)| Quota { lower, upper })
        .collect())
}

fn solve_transportation<C: FlowCost>(
    supplies: &[i64],
    demands: &[i64],
    links: &[Link<C>],
) -> Result<BipartiteResult<C>, ffi::FlowError> {
    let problem = bipartite::Transportation::new(supplies, demands, links)?;
    BipartiteResult::new(problem.solve(), |shipments| shipments)
}

fn solve_b_matching<C: FlowCost>(
    row_degrees: &[i64],
    column_degrees: &[i64],
    links: &[Link<C>],
) -> Result<BipartiteResult<C>, ffi::FlowError> {
    let problem = bipartite::BMatching::new(row_degrees, column_degrees, links)?;
    BipartiteResult::new(problem.solve(), |chosen| {
        chosen.into_iter().map(|link| link as i64).collect()
    })
}

fn solve_semi_assignment<C: FlowCost>(
    row_count: u32,
    quotas: &[Quota],
    links: &[Link<C>],
) -> Result<BipartiteResult<C>, ffi::FlowError> {
    let problem = bipartite::SemiAssignment::new(row_count, quotas, links)?;
    BipartiteResult::new(problem.solve(), |columns| columns.into_iter().map(i64::from).collect())
}

/// The outcome of a Chinese postman solve. After `Optimal`, `inside` is empty, and after
/// `Infeasible`, only `inside` has meaning.
struct PostmanResult {
    status: ffi::FlowStatus,
    walk: Vec<u32>,
    weight: i64,
    inside: Vec<bool>,
}

fn solve_chinese_postman(instance: &Instance) -> Result<PostmanResult, ffi::FlowError> {
    Ok(match chinese_postman::solve(instance)? {
        chinese_postman::PostmanOutcome::Optimal(tour) => PostmanResult {
            status: ffi::FlowStatus::Optimal,
            walk: tour.walk.iter().map(|arc| arc.index() as u32).collect(),
            weight: tour.weight,
            inside: Vec::new(),
        },
        chinese_postman::PostmanOutcome::Infeasible(set) => PostmanResult {
            status: ffi::FlowStatus::Infeasible,
            walk: Vec::new(),
            weight: 0,
            inside: set.inside,
        },
    })
}

#[diplomat::bridge]
#[allow(
    clippy::needless_lifetimes,
    reason = "Diplomat requires named lifetimes on borrowed returns"
)]
#[diplomat::abi_rename = "campion_flow_{0}"]
#[diplomat::attr(auto, namespace = "flow")]
pub mod ffi {
    use campion_flow::NetworkView;
    use campion_flow::chinese_postman::Instance;
    use campion_flow::ssp::SspWorkspace;

    use super::{
        BipartiteResult, FlowResult, PostmanResult, build_network, read_links, read_quotas, solve_b_matching,
        solve_chinese_postman, solve_network_simplex, solve_semi_assignment, solve_ssp, solve_transportation,
    };
    use crate::graph::ffi::{Digraph, Graph};
    use crate::guarded;

    /// Why a flow solve or a builder refused its input. A workspace keeps its previous
    /// result, except after `Panic`.
    pub enum FlowError {
        /// The supply span does not have one supply per node.
        SupplyCount,
        /// The capacity, cost and lower bound spans do not each have one value per edge.
        ArcCount,
        /// A lower bound is negative.
        NegativeLowerBound,
        /// A lower bound is above its capacity.
        LowerAboveCapacity,
        /// A cost is infinite or NaN.
        InvalidCost,
        /// The supplies do not sum to zero, or the supplies and demands of a
        /// transportation problem have different totals.
        UnbalancedSupplies,
        /// The supplies, lower bounds and capacities are too large for a solve, as the
        /// pages' Range sections say: with B the sum of the magnitudes of the supplies
        /// plus each finite capacity and the lower bound of each infinite one, 4B is not
        /// below `INT64_MAX`.
        AmountRange,
        /// The costs are too large in magnitude for a solve: with n the node count, k 4n
        /// rounded up to a power of two, and C the largest magnitude of a cost, kC is not
        /// finite.
        CostRange,
        /// The optimal cost is not a finite cost, which the range of a network does not
        /// rule out.
        CostOverflow,
        /// Rounding on `double` invalidated a negative cycle or the final potentials.
        /// This cannot happen on `int64_t`.
        Rounding,
        /// A supply, demand or degree of a builder is negative.
        NegativeAmount,
        /// A quota has a lower bound below zero or above its upper bound.
        InvalidQuota,
        /// A link names a row or a column that the problem does not have.
        UnknownEnd,
        /// The row, column and cost spans of a builder do not have one value per link.
        LinkCount,
        /// The lower and upper quota spans do not have one value per column.
        QuotaCount,
        /// The rows and columns of a builder, with a hub, do not fit `uint32_t` node ids.
        TooManyNodes,
        /// A builder's network would have more than 2^31 - 1 edges.
        TooManyEdges,
        /// The weight span of the Chinese postman does not have one weight per edge.
        WeightCount,
        /// The Chinese postman was given a negative weight.
        NegativeWeight,
        /// The Chinese postman's weights could overflow its arithmetic, or the walk's
        /// weight is not a finite `int64_t`. `campion::graph::INF` is always refused.
        Overflow,
        /// Campion panicked, which is a bug. A workspace's results have no meaning until
        /// its next solve.
        Panic,
    }

    /// How a flow solve, a builder or the Chinese postman ended.
    pub enum FlowStatus {
        /// The outcome holds an optimal result.
        Optimal,
        /// No solution exists, and the outcome holds a set of nodes, `inside`, that
        /// proves it.
        Infeasible,
        /// The cost has no lower bound, and the outcome holds a feasible flow and a
        /// negative cycle of infinite edges. Only `ssp` and `network_simplex` end so.
        Unbounded,
    }

    /// A shortest closed walk over every edge, or a set of nodes that proves there is
    /// none. After `Optimal`, `inside` is empty. After `Infeasible`, only `inside` has
    /// meaning.
    #[diplomat::opaque]
    pub struct PostmanOutcome(PostmanResult);

    impl PostmanOutcome {
        pub fn status(&self) -> FlowStatus {
            self.0.status
        }

        /// The arc ids of the walk in order, each starting where the one before it ends,
        /// and the last ending where the first starts. Arc `2e` runs along edge `e` from
        /// its first end to its second, and arc `2e + 1` back, on a `Graph` only.
        pub fn walk<'a>(&'a self) -> &'a [u32] {
            &self.0.walk
        }

        /// The total weight of the walk.
        pub fn weight(&self) -> i64 {
            self.0.weight
        }

        /// Per node, whether it is in a set that no edge leaves, with edges at it and
        /// away from it.
        pub fn inside<'a>(&'a self) -> &'a [bool] {
            &self.0.inside
        }
    }

    /// Finds a shortest closed walk that takes every edge of `graph` from its first end
    /// to its second at least once, or a set that proves there is none. `weights` has
    /// one weight per edge, indexed by edge id, none of them negative.
    #[diplomat::attr(cpp, rename = "chinese_postman")]
    pub fn chinese_postman_directed(graph: &Digraph, weights: &[i64]) -> Result<Box<PostmanOutcome>, FlowError> {
        guarded(FlowError::Panic, || {
            let instance = Instance::directed(graph.0.clone(), weights.to_vec())?;
            Ok(Box::new(PostmanOutcome(solve_chinese_postman(&instance)?)))
        })
    }

    /// Finds a shortest closed walk as the directed overload does, but along each edge
    /// either way.
    #[diplomat::attr(cpp, rename = "chinese_postman")]
    pub fn chinese_postman_undirected(graph: &Graph, weights: &[i64]) -> Result<Box<PostmanOutcome>, FlowError> {
        guarded(FlowError::Panic, || {
            let instance = Instance::undirected(graph.0.clone(), weights.to_vec())?;
            Ok(Box::new(PostmanOutcome(solve_chinese_postman(&instance)?)))
        })
    }

    /// Finds a minimum-cost flow by network simplex with Block Search pivoting, as `ssp`
    /// takes its input, on `int64_t` costs only.
    pub fn network_simplex(
        graph: &Digraph,
        supplies: &[i64],
        capacities: &[i64],
        costs: &[i64],
        lower_bounds: &[i64],
    ) -> Result<Box<Int64FlowOutcome>, FlowError> {
        guarded(FlowError::Panic, || {
            let network = build_network(&graph.0, supplies, capacities, costs, lower_bounds)?;
            let (status, result) = solve_network_simplex(&network)?;
            Ok(Box::new(Int64FlowOutcome { status, result }))
        })
    }

    #[diplomat::macro_rules]
    macro_rules! bind_flow {
        ($cost:ty, $outcome:ident, $workspace:ident, $ssp:ident) => {
            /// An optimal flow, a cut that proves the network infeasible, or a feasible
            /// flow and a negative cycle that prove it unbounded. After `Optimal`,
            /// `flows`, `potentials` and `cost` have meaning, after `Infeasible` only
            /// `inside`, and after `Unbounded` only `flows` and `cycle`. The others are
            /// empty or zero.
            #[diplomat::opaque]
            pub struct $outcome {
                status: FlowStatus,
                result: FlowResult<$cost>,
            }

            impl $outcome {
                pub fn status(&self) -> FlowStatus {
                    self.status
                }

                /// Per edge, its flow, indexed by edge id.
                pub fn flows<'a>(&'a self) -> &'a [i64] {
                    &self.result.flows
                }

                /// Per node, its potential, under which no residual arc has a negative
                /// reduced cost.
                pub fn potentials<'a>(&'a self) -> &'a [$cost] {
                    &self.result.potentials
                }

                /// The total cost of the flow, summed in ascending edge id order.
                pub fn cost(&self) -> $cost {
                    self.result.cost
                }

                /// Per node, whether it is in a set whose net demand exceeds what can
                /// enter it.
                pub fn inside<'a>(&'a self) -> &'a [bool] {
                    &self.result.inside
                }

                /// The edge ids of a cycle of infinite edges of negative total cost, in
                /// cycle order.
                pub fn cycle<'a>(&'a self) -> &'a [u32] {
                    &self.result.cycle
                }
            }

            /// Finds a minimum-cost flow by successive shortest paths. `supplies` has a
            /// supply per node, positive to send and negative to demand, summing to
            /// zero. `capacities`, `costs` and `lower_bounds` have one value per edge,
            /// indexed by edge id, and a capacity of `campion::graph::INF` is infinite.
            #[diplomat::attr(cpp, rename = "ssp")]
            pub fn $ssp(
                graph: &Digraph,
                supplies: &[i64],
                capacities: &[i64],
                costs: &[$cost],
                lower_bounds: &[i64],
            ) -> Result<Box<$outcome>, FlowError> {
                guarded(FlowError::Panic, || {
                    let network = build_network(&graph.0, supplies, capacities, costs, lower_bounds)?;
                    let (status, result) = solve_ssp(&network)?;
                    Ok(Box::new($outcome { status, result }))
                })
            }

            /// The buffers and potentials of successive shortest paths and its last
            /// result, kept between solves. Its results are as the outcome of `ssp` has
            /// them. Before the first solve they are empty and the cost zero.
            #[diplomat::opaque_mut]
            pub struct $workspace {
                solver: SspWorkspace<$cost>,
                result: FlowResult<$cost>,
            }

            impl $workspace {
                pub fn create() -> Box<$workspace> {
                    Box::new($workspace {
                        solver: SspWorkspace::new(),
                        result: FlowResult::new(),
                    })
                }

                /// Solves a network as `ssp` does, from zero potentials, and replaces the
                /// previous result.
                pub fn solve(
                    &mut self,
                    graph: &Digraph,
                    supplies: &[i64],
                    capacities: &[i64],
                    costs: &[$cost],
                    lower_bounds: &[i64],
                ) -> Result<FlowStatus, FlowError> {
                    guarded(FlowError::Panic, || {
                        let network = NetworkView::new(&graph.0, supplies, lower_bounds, capacities, costs)?;
                        let outcome = self.solver.solve_view(&network)?;
                        self.result.record(costs.iter().copied(), outcome)
                    })
                }

                /// Solves a network as `solve` does, but from the held potentials: those
                /// of the last solve, or those `set_potentials` copied in. Potentials it
                /// cannot use are replaced by zeros, so the outcome and the optimal cost
                /// are those of `solve`, though the flow can be another one of the same
                /// cost.
                pub fn solve_warm(
                    &mut self,
                    graph: &Digraph,
                    supplies: &[i64],
                    capacities: &[i64],
                    costs: &[$cost],
                    lower_bounds: &[i64],
                ) -> Result<FlowStatus, FlowError> {
                    guarded(FlowError::Panic, || {
                        let network = NetworkView::new(&graph.0, supplies, lower_bounds, capacities, costs)?;
                        let outcome = self.solver.solve_warm_view(&network)?;
                        self.result.record(costs.iter().copied(), outcome)
                    })
                }

                /// Solves a network again from the held flow and potentials, those of the
                /// last call whatever it returned, after any change of costs, bounds or
                /// supplies, and replaces the previous result. Each held flow is clamped
                /// into its edge's new bounds, and only what the change left unbalanced is
                /// sent, which after a small change is a few paths. Potentials it cannot
                /// use are replaced by zeros, as in `solve_warm`. Another graph with as
                /// many nodes and edges is solved correctly, with little gain, and one
                /// with another number of edges starts its flows at their lower bounds.
                /// The outcome and the optimal cost are those of `solve`, though the flow
                /// can be another one of the same cost. Nothing checks that the graph is
                /// the same, and no input span is kept.
                pub fn reoptimise(
                    &mut self,
                    graph: &Digraph,
                    supplies: &[i64],
                    capacities: &[i64],
                    costs: &[$cost],
                    lower_bounds: &[i64],
                ) -> Result<FlowStatus, FlowError> {
                    guarded(FlowError::Panic, || {
                        let network = NetworkView::new(&graph.0, supplies, lower_bounds, capacities, costs)?;
                        let outcome = self.solver.reoptimise(&network)?;
                        self.result.record(costs.iter().copied(), outcome)
                    })
                }

                /// Replaces the held potentials with a copy of `potentials`, one per node,
                /// for the next `solve_warm` or `reoptimise`. The last result stays as it
                /// was.
                pub fn set_potentials(&mut self, potentials: &[$cost]) {
                    self.solver.set_potentials(potentials);
                }

                /// Per edge, its flow in the last result.
                pub fn flows<'a>(&'a self) -> &'a [i64] {
                    &self.result.flows
                }

                /// Per node, its potential in the last result.
                pub fn potentials<'a>(&'a self) -> &'a [$cost] {
                    &self.result.potentials
                }

                /// The total cost of the last result's flow.
                pub fn cost(&self) -> $cost {
                    self.result.cost
                }

                /// Per node, whether it is in the cut of the last result.
                pub fn inside<'a>(&'a self) -> &'a [bool] {
                    &self.result.inside
                }

                /// The edge ids of the negative cycle of the last result.
                pub fn cycle<'a>(&'a self) -> &'a [u32] {
                    &self.result.cycle
                }
            }
        };
    }

    #[diplomat::macro_rules]
    macro_rules! bind_bipartite {
        (
            $cost:ty,
            $outcome:ident,
            $transportation:ident,
            $b_matching:ident,
            $semi_assignment:ident
        ) => {
            /// A solution of a transportation, b-matching or semi-assignment problem, or
            /// a cut of its network that proves there is none. After `Optimal`,
            /// `solution`, `cost`, `flows` and `potentials` have meaning, and after
            /// `Infeasible` only `inside`. For R rows, row r is node r of the network,
            /// column c is node R + c, and edge i is link i, from its row to its column.
            #[diplomat::opaque]
            pub struct $outcome(BipartiteResult<$cost>);

            impl $outcome {
                pub fn status(&self) -> FlowStatus {
                    self.0.status
                }

                /// The shipment per link of a transportation problem, the chosen links
                /// of a b-matching in ascending order, or the column per row of a
                /// semi-assignment.
                pub fn solution<'a>(&'a self) -> &'a [i64] {
                    &self.0.solution
                }

                /// The total cost of the solution.
                pub fn cost(&self) -> $cost {
                    self.0.cost
                }

                /// Per edge of the network, its flow in the optimal flow that proves the
                /// solution.
                pub fn flows<'a>(&'a self) -> &'a [i64] {
                    &self.0.flows
                }

                /// Per node of the network, its potential, under which no residual arc
                /// has a negative reduced cost.
                pub fn potentials<'a>(&'a self) -> &'a [$cost] {
                    &self.0.potentials
                }

                /// Per node of the network, whether it is in a set whose net demand
                /// exceeds what can enter it.
                pub fn inside<'a>(&'a self) -> &'a [bool] {
                    &self.0.inside
                }
            }

            /// Builds a transportation problem and solves it by successive shortest
            /// paths. Each row has a supply and each column a demand, with equal totals,
            /// and link i joins `rows[i]` and `columns[i]` at `costs[i]` per unit.
            #[diplomat::attr(cpp, rename = "transportation")]
            pub fn $transportation(
                supplies: &[i64],
                demands: &[i64],
                rows: &[u32],
                columns: &[u32],
                costs: &[$cost],
            ) -> Result<Box<$outcome>, FlowError> {
                guarded(FlowError::Panic, || {
                    let links = read_links(rows, columns, costs)?;
                    Ok(Box::new($outcome(solve_transportation(
                        supplies, demands, &links,
                    )?)))
                })
            }

            /// Builds a perfect bipartite b-matching problem, in which each row and
            /// column lies on exactly its degree of the chosen links, and solves it by
            /// successive shortest paths. The links are as for `transportation`.
            #[diplomat::attr(cpp, rename = "b_matching")]
            pub fn $b_matching(
                row_degrees: &[i64],
                column_degrees: &[i64],
                rows: &[u32],
                columns: &[u32],
                costs: &[$cost],
            ) -> Result<Box<$outcome>, FlowError> {
                guarded(FlowError::Panic, || {
                    let links = read_links(rows, columns, costs)?;
                    Ok(Box::new($outcome(solve_b_matching(
                        row_degrees,
                        column_degrees,
                        &links,
                    )?)))
                })
            }

            /// Builds a semi-assignment problem, which assigns each of `row_count` rows
            /// to exactly one column along a link, with each column's count of rows
            /// between its lower and upper quota, and solves it by successive shortest
            /// paths. An upper quota of `campion::graph::INF` puts no limit on it. The
            /// links are as for `transportation`.
            #[diplomat::attr(cpp, rename = "semi_assignment")]
            pub fn $semi_assignment(
                row_count: u32,
                lower_quotas: &[i64],
                upper_quotas: &[i64],
                rows: &[u32],
                columns: &[u32],
                costs: &[$cost],
            ) -> Result<Box<$outcome>, FlowError> {
                guarded(FlowError::Panic, || {
                    let quotas = read_quotas(lower_quotas, upper_quotas)?;
                    let links = read_links(rows, columns, costs)?;
                    Ok(Box::new($outcome(solve_semi_assignment(
                        row_count, &quotas, &links,
                    )?)))
                })
            }
        };
    }

    bind_flow!(i64, Int64FlowOutcome, Int64SspWorkspace, ssp_int64);
    bind_flow!(f64, Float64FlowOutcome, Float64SspWorkspace, ssp_float64);
    bind_bipartite!(
        i64,
        Int64BipartiteOutcome,
        transportation_int64,
        b_matching_int64,
        semi_assignment_int64
    );
    bind_bipartite!(
        f64,
        Float64BipartiteOutcome,
        transportation_float64,
        b_matching_float64,
        semi_assignment_float64
    );
}
