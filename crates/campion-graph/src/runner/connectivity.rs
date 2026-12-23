//! The adapters of flows, cuts, components and dominators.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use campion_core::{Direction, Limits, Report};
use campion_runner::{Adapter, CostRole, FamilyError, SolverInfo};

use super::{finite_cost, infeasible_report, optimal_report, solver_info};
use crate::cut::{self, CutOutcome};
use crate::cut_tree;
use crate::flow::{self, FlowOutcome, Selection};
use crate::formats::edge::{self, WeightedGraph};
use crate::formats::{self, max, sp};
use crate::{Digraph, NodeId, dominators, scc};

/// Runs [`flow::maximum_flow`] on `p max` files. Validating the capacities counts
/// towards the solve's time.
#[derive(Debug, Clone, Copy, Default)]
pub struct Dinic;

impl Adapter for Dinic {
    type Instance = max::FlowNetwork;
    type Cost = i64;
    type Assignment = Vec<i64>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Maximise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("graph.dinic")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<max::FlowNetwork, FamilyError> {
        Ok(max::read(bytes)?)
    }

    fn digits(&self, _instance: &max::FlowNetwork) -> u32 {
        0
    }

    fn solve(&self, network: &max::FlowNetwork, _limits: Limits) -> Result<Report<i64, Vec<i64>>, FamilyError> {
        let start = Instant::now();
        let instance = flow::Instance::directed(&network.graph, &network.capacities, network.source, network.sink)?;
        let outcome = flow::maximum_flow(&instance);
        Ok(flow_report(outcome, start.elapsed()))
    }
}

/// Runs [`flow::push_relabel`] on `p max` files, with one of its two selection rules.
/// Its id is the same with both, and the record's solver configuration holds the rule.
/// Validating the capacities counts towards the solve's time.
#[derive(Debug, Clone, Copy, Default)]
pub enum PushRelabel {
    /// Runs [`Selection::HighestLabel`].
    #[default]
    HighestLabel,
    /// Runs [`Selection::Fifo`].
    Fifo,
}

impl Adapter for PushRelabel {
    type Instance = max::FlowNetwork;
    type Cost = i64;
    type Assignment = Vec<i64>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Maximise
    }

    fn solver(&self) -> SolverInfo {
        let mode = match self {
            Self::HighestLabel => "highest_label",
            Self::Fifo => "fifo",
        };
        SolverInfo {
            configuration: BTreeMap::from([("mode".to_owned(), mode.to_owned())]),
            ..solver_info("graph.push_relabel")
        }
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<max::FlowNetwork, FamilyError> {
        Ok(max::read(bytes)?)
    }

    fn digits(&self, _instance: &max::FlowNetwork) -> u32 {
        0
    }

    fn solve(&self, network: &max::FlowNetwork, _limits: Limits) -> Result<Report<i64, Vec<i64>>, FamilyError> {
        let selection = match self {
            Self::HighestLabel => Selection::HighestLabel,
            Self::Fifo => Selection::Fifo,
        };
        let start = Instant::now();
        let instance = flow::Instance::directed(&network.graph, &network.capacities, network.source, network.sink)?;
        let outcome = flow::push_relabel(&instance, selection);
        Ok(flow_report(outcome, start.elapsed()))
    }
}

/// Reports a maximum flow, with the flow on each edge as the certificate, or a proof of
/// infeasibility, which has no place for the path.
fn flow_report(outcome: FlowOutcome<i64>, elapsed: Duration) -> Report<i64, Vec<i64>> {
    match outcome {
        FlowOutcome::Optimal(found) => optimal_report(found.flows, found.value, elapsed),
        FlowOutcome::Infeasible { .. } => infeasible_report(elapsed),
    }
}

/// Runs [`cut::global_minimum_cut`] on `p edge` files. Validating the weights counts
/// towards the solve's time.
#[derive(Debug, Clone, Copy, Default)]
pub struct StoerWagner;

impl Adapter for StoerWagner {
    type Instance = WeightedGraph;
    type Cost = i64;
    type Assignment = Vec<bool>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("graph.stoer_wagner")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<WeightedGraph, FamilyError> {
        Ok(edge::read(bytes)?)
    }

    fn digits(&self, _instance: &WeightedGraph) -> u32 {
        0
    }

    fn solve(&self, file: &WeightedGraph, _limits: Limits) -> Result<Report<i64, Vec<bool>>, FamilyError> {
        let start = Instant::now();
        let instance = cut::Instance::new(&file.graph, &file.weights)?;
        let outcome = cut::global_minimum_cut(&instance);
        Ok(cut_report(outcome, start.elapsed()))
    }
}

/// A file that [`HaoOrlin`] reads: a digraph whose weights are capacities, or a graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GlobalCutFile {
    /// A `p sp` file.
    Directed(sp::WeightedDigraph),
    /// A `p edge` file.
    Undirected(WeightedGraph),
}

/// Runs [`cut::hao_orlin`] on `p sp` files as digraphs and `p edge` files as graphs.
/// Validating the capacities counts towards the solve's time.
#[derive(Debug, Clone, Copy, Default)]
pub struct HaoOrlin;

impl Adapter for HaoOrlin {
    type Instance = GlobalCutFile;
    type Cost = i64;
    type Assignment = Vec<bool>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("graph.hao_orlin")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<GlobalCutFile, FamilyError> {
        match formats::read(bytes)? {
            formats::Instance::ShortestPath(file) => Ok(GlobalCutFile::Directed(file)),
            formats::Instance::Edge(file) => Ok(GlobalCutFile::Undirected(file)),
            _ => Err("expected a `p sp` or `p edge` file".into()),
        }
    }

    fn digits(&self, _instance: &GlobalCutFile) -> u32 {
        0
    }

    fn solve(&self, file: &GlobalCutFile, _limits: Limits) -> Result<Report<i64, Vec<bool>>, FamilyError> {
        let start = Instant::now();
        let network = match file {
            GlobalCutFile::Directed(file) => cut::Network::directed(&file.graph, &file.weights)?,
            GlobalCutFile::Undirected(file) => cut::Network::undirected(&file.graph, &file.weights)?,
        };
        let outcome = cut::hao_orlin(&network);
        Ok(cut_report(outcome, start.elapsed()))
    }
}

/// Reports a global minimum cut, with its side as the certificate, or a proof of
/// infeasibility, which has no place for the infinite edges.
fn cut_report(outcome: CutOutcome<i64>, elapsed: Duration) -> Report<i64, Vec<bool>> {
    match outcome {
        CutOutcome::Optimal(found) => optimal_report(found.side, found.value, elapsed),
        CutOutcome::Infeasible { .. } => infeasible_report(elapsed),
    }
}

/// Runs [`cut_tree::minimum_cut_tree`] on `p edge` files. Validating the weights counts
/// towards the solve's time.
#[derive(Debug, Clone, Copy, Default)]
pub struct Gusfield;

impl Adapter for Gusfield {
    type Instance = WeightedGraph;
    type Cost = i64;
    type Assignment = Vec<i64>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn cost_role(&self) -> CostRole {
        CostRole::Summary
    }

    fn solver(&self) -> SolverInfo {
        solver_info("graph.cut_tree")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<WeightedGraph, FamilyError> {
        Ok(edge::read(bytes)?)
    }

    fn digits(&self, _instance: &WeightedGraph) -> u32 {
        0
    }

    fn solve(&self, file: &WeightedGraph, _limits: Limits) -> Result<Report<i64, Vec<i64>>, FamilyError> {
        let start = Instant::now();
        let instance = cut_tree::Instance::new(&file.graph, &file.weights)?;
        let tree = cut_tree::minimum_cut_tree(&instance);
        let elapsed = start.elapsed();
        let certificate = tree
            .edges
            .iter()
            .flat_map(|edge| [edge.parent.index() as i64, edge.value])
            .collect();
        Ok(optimal_report(certificate, tree.total, elapsed))
    }
}

/// Runs [`scc::strongly_connected_components`] on `p sp` files.
#[derive(Debug, Clone, Copy, Default)]
pub struct Tarjan;

impl Adapter for Tarjan {
    type Instance = Digraph;
    type Cost = i64;
    type Assignment = Vec<u32>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn cost_role(&self) -> CostRole {
        CostRole::Summary
    }

    fn solver(&self) -> SolverInfo {
        solver_info("graph.scc")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Digraph, FamilyError> {
        Ok(sp::read(bytes)?.graph)
    }

    fn digits(&self, _instance: &Digraph) -> u32 {
        0
    }

    fn solve(&self, graph: &Digraph, _limits: Limits) -> Result<Report<i64, Vec<u32>>, FamilyError> {
        let start = Instant::now();
        let components = scc::strongly_connected_components(graph);
        let elapsed = start.elapsed();
        Ok(optimal_report(components.labels, i64::from(components.count), elapsed))
    }
}

/// Runs [`dominators::dominator_tree`] on `p sp` files, from `root`.
#[derive(Debug, Clone, Copy)]
pub struct LengauerTarjan {
    /// The root, counting nodes from zero. The default is the file's first node.
    pub root: NodeId,
}

impl Default for LengauerTarjan {
    fn default() -> Self {
        Self { root: NodeId::new(0) }
    }
}

impl Adapter for LengauerTarjan {
    type Instance = Digraph;
    type Cost = i64;
    type Assignment = Vec<i64>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn cost_role(&self) -> CostRole {
        CostRole::Summary
    }

    fn solver(&self) -> SolverInfo {
        let root = (self.root.index() + 1).to_string();
        SolverInfo {
            configuration: BTreeMap::from([("root".to_owned(), root)]),
            ..solver_info("graph.dominators")
        }
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Digraph, FamilyError> {
        Ok(sp::read(bytes)?.graph)
    }

    fn digits(&self, _instance: &Digraph) -> u32 {
        0
    }

    fn solve(&self, graph: &Digraph, _limits: Limits) -> Result<Report<i64, Vec<i64>>, FamilyError> {
        let start = Instant::now();
        let instance = dominators::Instance::new(graph, self.root)?;
        let tree = dominators::dominator_tree(&instance);
        let elapsed = start.elapsed();
        let dominators = tree
            .immediate_dominators
            .iter()
            .map(|dominator| dominator.map_or(-1, |node| node.index() as i64));
        let order = tree.low_high_order.iter().map(|node| node.index() as i64);
        Ok(optimal_report(
            dominators.chain(order).collect(),
            finite_cost(tree.depth_sum)?,
            elapsed,
        ))
    }
}
