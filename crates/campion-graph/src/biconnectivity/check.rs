use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::{ArcId, EdgeId, Graph, NodeId, UnionFind};

/// A [`Graph`] as a model, to check the bridges of [`decompose`](super::decompose)
/// against. As [the module](super#checking) says, it uses nothing of the search.
#[derive(Debug, Clone, Copy)]
pub struct Instance<'a> {
    graph: &'a Graph,
}

/// What a claimed result says of an edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Claim {
    Unclaimed,
    Bridge,
    InChain,
}

impl<'a> Instance<'a> {
    pub fn new(graph: &'a Graph) -> Self {
        Self { graph }
    }

    /// Confirms that `bridges` are exactly the bridges of the graph, with `chains` as the
    /// proof that every other edge lies on a cycle, as [the module](super#checking) says.
    /// Together `bridges` and `chains` must name every edge once, and each chain must be
    /// a trail that is closed or starts and ends at nodes that earlier chains join.
    pub fn check_bridges(&self, bridges: &[EdgeId], chains: &[Vec<ArcId>]) -> Result<(), Violation> {
        let mut claims = vec![Claim::Unclaimed; self.graph.edge_count() as usize];
        for &bridge in bridges {
            self.claim(&mut claims, bridge, Claim::Bridge)?;
        }
        for arc in chains.iter().flatten() {
            if arc.edge().index() >= claims.len() {
                return Err(Violation::UnknownArc { arc: *arc });
            }
            self.claim(&mut claims, arc.edge(), Claim::InChain)?;
        }
        if let Some(position) = claims.iter().position(|&claim| claim == Claim::Unclaimed) {
            return Err(Violation::UnclaimedEdge {
                edge: EdgeId::new(position as u32),
            });
        }
        self.confirm_chains_close(chains)?;
        self.confirm_bridges_form_forest(&claims)
    }

    fn claim(&self, claims: &mut [Claim], edge: EdgeId, claim: Claim) -> Result<(), Violation> {
        let slot = claims.get_mut(edge.index()).ok_or(Violation::UnknownEdge { edge })?;
        if *slot != Claim::Unclaimed {
            return Err(Violation::RepeatedEdge { edge });
        }
        *slot = claim;
        Ok(())
    }

    /// Confirms that each chain is a walk that is closed or whose ends earlier chains
    /// join.
    fn confirm_chains_close(&self, chains: &[Vec<ArcId>]) -> Result<(), Violation> {
        let mut joined = UnionFind::new(self.graph.node_count());
        for (position, chain) in chains.iter().enumerate() {
            let (Some(&first), Some(&last)) = (chain.first(), chain.last()) else {
                return Err(Violation::EmptyChain { chain: position });
            };
            for pair in chain.windows(2) {
                if self.graph.head(pair[0]) != self.graph.head(pair[1].rev()) {
                    return Err(Violation::BrokenChain { arc: pair[1] });
                }
            }
            let (start, end) = (self.graph.head(first.rev()), self.graph.head(last));
            if start != end && joined.find(start) != joined.find(end) {
                return Err(Violation::LooseChain { chain: position });
            }
            for &arc in chain {
                joined.union(self.graph.head(arc.rev()), self.graph.head(arc));
            }
        }
        Ok(())
    }

    /// Confirms that the bridges join the components left without them as a forest.
    fn confirm_bridges_form_forest(&self, claims: &[Claim]) -> Result<(), Violation> {
        let labels = self.components_without_bridges(claims);
        let mut joined = UnionFind::new(self.graph.node_count());
        for (edge, &[first, second]) in (0..).map(EdgeId::new).zip(self.graph.edges()) {
            if claims[edge.index()] == Claim::Bridge && !joined.union(labels[first.index()], labels[second.index()]) {
                return Err(Violation::NotABridge { edge });
            }
        }
        Ok(())
    }

    /// Labels each node, by breadth-first search over the edges that are not bridges,
    /// with the first node of its component.
    fn components_without_bridges(&self, claims: &[Claim]) -> Vec<NodeId> {
        let mut labels: Vec<Option<NodeId>> = vec![None; self.graph.node_count() as usize];
        let mut queue = Vec::new();
        for root in (0..self.graph.node_count()).map(NodeId::new) {
            if labels[root.index()].is_some() {
                continue;
            }
            labels[root.index()] = Some(root);
            queue.clear();
            queue.push(root);
            let mut next = 0;
            while let Some(&node) = queue.get(next) {
                next += 1;
                for &arc in self.graph.arcs(node) {
                    let head = self.graph.head(arc);
                    if claims[arc.edge().index()] != Claim::Bridge && labels[head.index()].is_none() {
                        labels[head.index()] = Some(root);
                        queue.push(head);
                    }
                }
            }
        }
        labels
            .into_iter()
            .map(|label| label.expect("every node is searched"))
            .collect()
    }
}

/// The reason claimed bridges and chains do not hold for an [`Instance`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// The graph has no such edge.
    UnknownEdge { edge: EdgeId },
    /// The graph has no such arc.
    UnknownArc { arc: ArcId },
    /// This edge is named twice among the bridges and chains.
    RepeatedEdge { edge: EdgeId },
    /// This edge is neither a bridge nor in a chain.
    UnclaimedEdge { edge: EdgeId },
    /// The chain at this position has no arcs.
    EmptyChain { chain: usize },
    /// This arc does not start where the one before it in its chain ends.
    BrokenChain { arc: ArcId },
    /// The chain at this position is open, and no earlier chains join its ends.
    LooseChain { chain: usize },
    /// Removing this claimed bridge leaves its ends joined, through other edges that
    /// are not claimed bridges.
    NotABridge { edge: EdgeId },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownEdge { edge } => write!(formatter, "the graph has no edge {}", edge.index()),
            Self::UnknownArc { arc } => write!(formatter, "the graph has no arc {}", arc.index()),
            Self::RepeatedEdge { edge } => write!(formatter, "edge {} is named twice", edge.index()),
            Self::UnclaimedEdge { edge } => {
                write!(formatter, "edge {} is neither a bridge nor in a chain", edge.index())
            }
            Self::EmptyChain { chain } => write!(formatter, "chain {chain} has no arcs"),
            Self::BrokenChain { arc } => write!(formatter, "arc {} does not continue its chain", arc.index()),
            Self::LooseChain { chain } => write!(formatter, "no earlier chains join the ends of chain {chain}"),
            Self::NotABridge { edge } => write!(formatter, "edge {} is not a bridge", edge.index()),
        }
    }
}

impl Error for Violation {}
