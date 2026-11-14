use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::matching::{self, WeightedInstance};
use campion_graph::{ArcId, Digraph, EdgeId, Graph, NodeId};
use campion_path_search::single_source;

use super::{AnyGraph, Certificate, ClosedSet, Instance, Pairing, Tour, extra_traversal_network, odd_nodes, odd_pairs};
use crate::FlowCost;
use crate::network::{self, OptimalFlow};

impl Instance {
    /// Checks that `tour` is a shortest closed walk over every edge, from its certificate
    /// as [the module documentation](super#certificates) describes, and returns its weight.
    /// Every sum is exact, so this is a proof.
    ///
    /// ```
    /// use campion_flow::chinese_postman::{Instance, PostmanOutcome, Violation, solve};
    /// use campion_graph::{ArcId, Digraph};
    ///
    /// // Two ways round from node 0 to node 1, and one back.
    /// let graph = Digraph::from_edges(2, &[0, 0, 1], &[1, 1, 0])?;
    /// let instance = Instance::directed(graph, vec![1, 1, 5])?;
    /// let PostmanOutcome::Optimal(mut tour) = solve(&instance)? else { panic!("strongly connected") };
    /// assert_eq!(instance.check_tour(&tour), Ok(12));
    ///
    /// tour.walk.truncate(3);
    /// assert_eq!(instance.check_tour(&tour), Err(Violation::OpenWalk));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn check_tour(&self, tour: &Tour) -> Result<i64, Violation> {
        let weight = self.check_walk(&tour.walk)?;
        if weight != tour.weight {
            return Err(Violation::ClaimedWeight);
        }
        let extra = match (&self.graph, &tour.certificate) {
            (AnyGraph::Directed(graph), Certificate::Directed(flow)) => self.check_flow(graph, flow)?,
            (AnyGraph::Undirected(graph), Certificate::Undirected(pairing)) => self.check_pairing(graph, pairing)?,
            _ => return Err(Violation::CertificateKind),
        };
        let edge_total = self
            .weights
            .iter()
            .try_fold(0_i64, |total, &weight| total.checked_plus(weight))
            .ok_or(Violation::Overflow)?;
        let optimum = edge_total.checked_plus(extra).ok_or(Violation::Overflow)?;
        if weight != optimum {
            return Err(Violation::NotShortest { weight, optimum });
        }
        Ok(weight)
    }

    /// Checks that `set` proves that no closed walk traverses every edge: no edge leaves
    /// it, and some edge has an end inside it and some edge an end outside.
    ///
    /// ```
    /// use campion_flow::chinese_postman::{ClosedSet, Instance, Violation};
    /// use campion_graph::Digraph;
    ///
    /// // Nothing leads back from node 1 to node 0.
    /// let graph = Digraph::from_edges(2, &[0], &[1])?;
    /// let instance = Instance::directed(graph, vec![1])?;
    ///
    /// assert_eq!(instance.check_infeasible(&ClosedSet { inside: vec![false, true] }), Ok(()));
    /// let everything = ClosedSet { inside: vec![true, true] };
    /// assert_eq!(instance.check_infeasible(&everything), Err(Violation::NoEdgeOutside));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn check_infeasible(&self, set: &ClosedSet) -> Result<(), Violation> {
        let inside = &set.inside;
        let nodes = self.graph.node_count();
        if inside.len() != nodes as usize {
            return Err(Violation::SetSize {
                nodes,
                flags: inside.len(),
            });
        }
        let is_directed = self.graph.is_directed();
        let (mut has_edge_inside, mut has_edge_outside) = (false, false);
        for (index, &[first, second]) in self.graph.edges().iter().enumerate() {
            let ends = [inside[first.index()], inside[second.index()]];
            let leaves = match ends {
                [true, false] => true,
                [false, true] => !is_directed,
                _ => false,
            };
            if leaves {
                return Err(Violation::EdgeLeaves {
                    edge: EdgeId::new(index as u32),
                });
            }
            has_edge_inside |= ends.contains(&true);
            has_edge_outside |= ends.contains(&false);
        }
        if !has_edge_inside {
            return Err(Violation::NoEdgeInside);
        }
        if !has_edge_outside {
            return Err(Violation::NoEdgeOutside);
        }
        Ok(())
    }

    /// Confirms that `walk` is a closed walk that takes every edge, forward only on a
    /// digraph, and returns its weight.
    fn check_walk(&self, walk: &[ArcId]) -> Result<i64, Violation> {
        let edges = self.graph.edges();
        let ends = |arc: ArcId| -> Result<[NodeId; 2], Violation> {
            let Some(&[first, second]) = edges.get(arc.edge().index()) else {
                return Err(Violation::UnknownArc { arc });
            };
            match (arc.is_forward(), self.graph.is_directed()) {
                (true, _) => Ok([first, second]),
                (false, false) => Ok([second, first]),
                (false, true) => Err(Violation::BackwardArc { arc }),
            }
        };
        let mut is_taken = vec![false; edges.len()];
        let mut weight = 0_i64;
        let mut end = None;
        for &arc in walk {
            let [tail, head] = ends(arc)?;
            if end.is_some_and(|end| end != tail) {
                return Err(Violation::BrokenWalk { arc });
            }
            is_taken[arc.edge().index()] = true;
            weight = weight
                .checked_plus(self.weights[arc.edge().index()])
                .ok_or(Violation::Overflow)?;
            end = Some(head);
        }
        if let (Some(&first), Some(end)) = (walk.first(), end)
            && ends(first)?[0] != end
        {
            return Err(Violation::OpenWalk);
        }
        if let Some(position) = is_taken.iter().position(|&is_taken| !is_taken) {
            return Err(Violation::MissedEdge {
                edge: EdgeId::new(position as u32),
            });
        }
        Ok(weight)
    }

    /// Confirms that `flow` is an optimal flow of the network of
    /// [`Certificate::Directed`], and returns its cost.
    fn check_flow(&self, graph: &Digraph, flow: &OptimalFlow<i64>) -> Result<i64, Violation> {
        let network = extra_traversal_network(graph, &self.weights).map_err(|_| Violation::Overflow)?;
        network.check_optimal(flow).map_err(Violation::Flow)
    }

    /// Confirms the shortest paths and the lightest perfect matching of `pairing`, and
    /// returns the matching's weight.
    fn check_pairing(&self, graph: &Graph, pairing: &Pairing) -> Result<i64, Violation> {
        if pairing.odd_nodes != odd_nodes(graph) {
            return Err(Violation::OddNodes);
        }
        if pairing.paths.len() != pairing.odd_nodes.len() {
            return Err(Violation::PathCount {
                odd_nodes: pairing.odd_nodes.len(),
                paths: pairing.paths.len(),
            });
        }
        for (&source, paths) in pairing.odd_nodes.iter().zip(&pairing.paths) {
            let instance =
                single_source::Instance::undirected(graph, &self.weights, source).map_err(|_| Violation::Overflow)?;
            instance
                .check_shortest_paths(&paths.distances, &paths.parents)
                .map_err(|violation| Violation::Path { source, violation })?;
        }
        let (pairs, distances) = odd_pairs(&pairing.odd_nodes, &pairing.paths);
        let matching = &pairing.matching;
        WeightedInstance::new(&pairs, &distances)
            .map_err(|_| Violation::Overflow)?
            .check_minimum_perfect(&matching.edges, &matching.duals)
            .map_err(Violation::Matching)?;
        matching
            .edges
            .iter()
            .try_fold(0_i64, |total, pair| total.checked_plus(distances[pair.index()]))
            .ok_or(Violation::Overflow)
    }
}

/// The reason a check refused a claimed result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// The graph has no edge for `arc`.
    UnknownArc { arc: ArcId },
    /// `arc` runs against its edge on a digraph.
    BackwardArc { arc: ArcId },
    /// `arc` does not start where the arc before it ends.
    BrokenWalk { arc: ArcId },
    /// The last arc of the walk does not end where the first starts.
    OpenWalk,
    /// The walk never takes `edge`.
    MissedEdge { edge: EdgeId },
    /// The tour's weight is not the weight of its walk.
    ClaimedWeight,
    /// The certificate is for the other kind of graph.
    CertificateKind,
    /// A weight total, or a weight that the path search or the matching works with, is not
    /// a finite `i64`.
    Overflow,
    /// The flow of a digraph's certificate fails its check.
    Flow(network::Violation),
    /// The nodes of a pairing are not the nodes of odd degree in ascending order.
    OddNodes,
    /// A pairing does not have one set of paths per odd node.
    PathCount { odd_nodes: usize, paths: usize },
    /// The paths from `source` fail their check.
    Path {
        source: NodeId,
        violation: single_source::Violation,
    },
    /// The matching of a pairing fails its check.
    Matching(matching::Violation),
    /// The walk weighs `weight`, but the certificate proves that the shortest weighs
    /// `optimum`.
    NotShortest { weight: i64, optimum: i64 },
    /// There is not one flag per node.
    SetSize { nodes: u32, flags: usize },
    /// `edge` leaves the set.
    EdgeLeaves { edge: EdgeId },
    /// No edge has an end in the set.
    NoEdgeInside,
    /// No edge has an end outside the set.
    NoEdgeOutside,
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownArc { arc } => write!(formatter, "the graph has no arc {}", arc.index()),
            Self::BackwardArc { arc } => write!(formatter, "arc {} runs against its edge", arc.index()),
            Self::BrokenWalk { arc } => write!(formatter, "arc {} does not continue the walk", arc.index()),
            Self::OpenWalk => write!(formatter, "the walk does not close"),
            Self::MissedEdge { edge } => write!(formatter, "the walk misses edge {}", edge.index()),
            Self::ClaimedWeight => write!(formatter, "the tour's weight is not its walk's"),
            Self::CertificateKind => write!(formatter, "the certificate is for the other kind of graph"),
            Self::Overflow => write!(formatter, "a weight is not a finite i64"),
            Self::Flow(violation) => write!(formatter, "the flow of extra traversals: {violation}"),
            Self::OddNodes => write!(formatter, "the pairing's nodes are not the odd ones"),
            Self::PathCount { odd_nodes, paths } => {
                write!(
                    formatter,
                    "the graph has {odd_nodes} odd nodes but {paths} sets of paths"
                )
            }
            Self::Path { source, violation } => {
                write!(formatter, "the paths from node {}: {violation}", source.index())
            }
            Self::Matching(violation) => write!(formatter, "the matching of odd nodes: {violation}"),
            Self::NotShortest { weight, optimum } => {
                write!(formatter, "the walk weighs {weight}, but the shortest weighs {optimum}")
            }
            Self::SetSize { nodes, flags } => write!(formatter, "the graph has {nodes} nodes but {flags} flags"),
            Self::EdgeLeaves { edge } => write!(formatter, "edge {} leaves the set", edge.index()),
            Self::NoEdgeInside => write!(formatter, "no edge has an end in the set"),
            Self::NoEdgeOutside => write!(formatter, "no edge has an end outside the set"),
        }
    }
}

impl Error for Violation {}
