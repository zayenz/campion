use std::error::Error;
use std::fmt::{self, Display, Formatter};

use super::Instance;
use crate::{ArcId, EdgeId, NodeId};

impl Instance<'_> {
    /// Checks that `paths` are as many paths as there can be that share no edge, and that
    /// `source_side` is a smallest cut: each path must visit no node twice, the paths must
    /// share no edge, and as many edges as there are paths must cross the cut. The
    /// [module documentation](super#checking) says why that is a proof.
    ///
    /// ```
    /// use campion_graph::connectivity::{Instance, Violation};
    /// use campion_graph::{ArcId, Digraph, NodeId};
    ///
    /// let graph = Digraph::from_edges(2, &[0, 0], &[1, 1])?;
    /// let instance = Instance::directed(&graph, NodeId::new(0), NodeId::new(1))?;
    /// let side = [true, false];
    ///
    /// let paths = [vec![ArcId::new(0)], vec![ArcId::new(2)]];
    /// assert_eq!(instance.check_edge_disjoint(&paths, &side), Ok(()));
    ///
    /// let short = [vec![ArcId::new(0)]];
    /// assert_eq!(
    ///     instance.check_edge_disjoint(&short, &side),
    ///     Err(Violation::CutSize { paths: 1, cut: 2 })
    /// );
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn check_edge_disjoint(&self, paths: &[Vec<ArcId>], source_side: &[bool]) -> Result<(), Violation> {
        let mut is_used = vec![false; self.network.edges().len()];
        for path in paths {
            self.confirm_path(path)?;
            for arc in path {
                mark(
                    &mut is_used,
                    arc.edge().index(),
                    Violation::RepeatedEdge { edge: arc.edge() },
                )?;
            }
        }
        self.confirm_sides(source_side)?;
        confirm_size(paths.len(), self.crossing_count(source_side))
    }

    /// Checks that `paths` are as many paths as there can be that share no inner node,
    /// and that `separator` and `direct_edges` are a smallest cut: the paths must share
    /// no inner node and no edge from the source straight to the sink, the cut must leave
    /// no path, and it must be as large as the paths are many. The
    /// [module documentation](super#checking) says why that is a proof.
    ///
    /// ```
    /// use campion_graph::connectivity::{Instance, Violation};
    /// use campion_graph::{ArcId, Graph, NodeId};
    ///
    /// let graph = Graph::from_edges(3, &[0, 1], &[1, 2])?;
    /// let instance = Instance::undirected(&graph, NodeId::new(0), NodeId::new(2))?;
    /// let path = [vec![ArcId::new(0), ArcId::new(2)]];
    ///
    /// assert_eq!(instance.check_vertex_disjoint(&path, &[NodeId::new(1)], &[]), Ok(()));
    /// assert_eq!(instance.check_vertex_disjoint(&path, &[], &[]), Err(Violation::NotSeparated));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn check_vertex_disjoint(
        &self,
        paths: &[Vec<ArcId>],
        separator: &[NodeId],
        direct_edges: &[EdgeId],
    ) -> Result<(), Violation> {
        self.confirm_vertex_disjoint(paths)?;
        let is_removed = self.removed_nodes(separator)?;
        let is_cut = self.cut_edges(direct_edges)?;
        if self.reaches_sink(&is_removed, &is_cut) {
            return Err(Violation::NotSeparated);
        }
        confirm_size(paths.len(), separator.len() + direct_edges.len())
    }

    /// Confirms that `path` leads from the source to the sink along arcs of the graph,
    /// and visits no node twice.
    fn confirm_path(&self, path: &[ArcId]) -> Result<(), Violation> {
        let mut node = self.source;
        for &arc in path {
            if arc.edge().index() >= self.network.edges().len() {
                return Err(Violation::UnknownArc { arc });
            }
            if !self.is_usable(arc) {
                return Err(Violation::BackwardArc { arc });
            }
            if self.network.head(arc.rev()) != node {
                return Err(Violation::BrokenPath { arc });
            }
            node = self.network.head(arc);
        }
        if path.is_empty() || node != self.sink {
            return Err(Violation::PathEnds);
        }
        let mut nodes: Vec<NodeId> = path.iter().map(|&arc| self.network.head(arc)).collect();
        nodes.push(self.source);
        nodes.sort_unstable();
        match nodes.windows(2).find(|pair| pair[0] == pair[1]) {
            Some(pair) => Err(Violation::RepeatedNode { node: pair[0] }),
            None => Ok(()),
        }
    }

    /// Returns whether a path may run along `arc`. The backward arc of a directed edge
    /// points against the edge.
    fn is_usable(&self, arc: ArcId) -> bool {
        arc.is_forward() || !self.network.is_directed()
    }

    /// Confirms that each of `paths` is a path, that no node is inside two of them or
    /// twice inside one, that no terminal is inside any, and that no two paths are one
    /// edge.
    fn confirm_vertex_disjoint(&self, paths: &[Vec<ArcId>]) -> Result<(), Violation> {
        let mut is_used = vec![false; self.network.node_count() as usize];
        is_used[self.source.index()] = true;
        is_used[self.sink.index()] = true;
        let mut is_direct_edge_used = vec![false; self.network.edges().len()];
        for path in paths {
            self.confirm_path(path)?;
            let (&last, inner) = path.split_last().expect("a confirmed path has an arc");
            for &arc in inner {
                let node = self.network.head(arc);
                mark(&mut is_used, node.index(), Violation::RepeatedNode { node })?;
            }
            if inner.is_empty() {
                let edge = last.edge();
                mark(&mut is_direct_edge_used, edge.index(), Violation::RepeatedEdge { edge })?;
            }
        }
        Ok(())
    }

    /// Returns a flag per node that is set on `separator`, which must hold known nodes
    /// other than the terminals, once each.
    fn removed_nodes(&self, separator: &[NodeId]) -> Result<Vec<bool>, Violation> {
        let mut is_removed = vec![false; self.network.node_count() as usize];
        for &node in separator {
            if node.index() >= is_removed.len() {
                return Err(Violation::UnknownNode { node });
            }
            if node == self.source || node == self.sink {
                return Err(Violation::TerminalInCut { node });
            }
            mark(&mut is_removed, node.index(), Violation::RepeatedNode { node })?;
        }
        Ok(is_removed)
    }

    /// Returns a flag per edge that is set on `direct_edges`, which must each run from
    /// the source straight to the sink, once each.
    fn cut_edges(&self, direct_edges: &[EdgeId]) -> Result<Vec<bool>, Violation> {
        let ends = self.network.edges();
        let mut is_cut = vec![false; ends.len()];
        for &edge in direct_edges {
            let Some(&[first, second]) = ends.get(edge.index()) else {
                return Err(Violation::UnknownEdge { edge });
            };
            let runs_forward = first == self.source && second == self.sink;
            let runs_backward = first == self.sink && second == self.source;
            if !runs_forward && (self.network.is_directed() || !runs_backward) {
                return Err(Violation::NotDirect { edge });
            }
            mark(&mut is_cut, edge.index(), Violation::RepeatedEdge { edge })?;
        }
        Ok(is_cut)
    }

    /// Returns whether the source still reaches the sink, by a search of its own.
    fn reaches_sink(&self, is_removed: &[bool], is_cut: &[bool]) -> bool {
        let mut is_seen = is_removed.to_vec();
        is_seen[self.source.index()] = true;
        let mut pending = vec![self.source];
        while let Some(node) = pending.pop() {
            for &arc in self.network.arcs(node) {
                let head = self.network.head(arc);
                if self.is_usable(arc) && !is_cut[arc.edge().index()] && !is_seen[head.index()] {
                    is_seen[head.index()] = true;
                    pending.push(head);
                }
            }
        }
        is_seen[self.sink.index()]
    }

    fn confirm_sides(&self, source_side: &[bool]) -> Result<(), Violation> {
        let nodes = self.network.node_count();
        if source_side.len() != nodes as usize {
            return Err(Violation::SideCount {
                nodes,
                flags: source_side.len(),
            });
        }
        if !source_side[self.source.index()] {
            return Err(Violation::SourceOutside);
        }
        if source_side[self.sink.index()] {
            return Err(Violation::SinkInside);
        }
        Ok(())
    }

    /// Returns how many edges cross out of `source_side`, in either direction on a
    /// [`Graph`](crate::Graph).
    fn crossing_count(&self, source_side: &[bool]) -> usize {
        let crosses = |&&[first, second]: &&[NodeId; 2]| {
            let [first_inside, second_inside] = [first, second].map(|node| source_side[node.index()]);
            if self.network.is_directed() {
                first_inside && !second_inside
            } else {
                first_inside != second_inside
            }
        };
        self.network.edges().iter().filter(crosses).count()
    }
}

/// Sets `flags[index]`, or returns `repeated` if it was set already.
fn mark(flags: &mut [bool], index: usize, repeated: Violation) -> Result<(), Violation> {
    if flags[index] {
        return Err(repeated);
    }
    flags[index] = true;
    Ok(())
}

fn confirm_size(paths: usize, cut: usize) -> Result<(), Violation> {
    if paths != cut {
        return Err(Violation::CutSize { paths, cut });
    }
    Ok(())
}

/// The reason claimed paths or a claimed cut were refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// There is no such arc.
    UnknownArc { arc: ArcId },
    /// This arc points against its directed edge.
    BackwardArc { arc: ArcId },
    /// This arc does not leave the node the path has reached.
    BrokenPath { arc: ArcId },
    /// A path is empty, or it does not run from the source to the sink.
    PathEnds,
    /// This edge is on two paths, or it appears twice in a cut.
    RepeatedEdge { edge: EdgeId },
    /// A path visits this node twice, or it is inside two paths, or it is a terminal
    /// inside a path, or it appears twice in a separator.
    RepeatedNode { node: NodeId },
    /// There is not exactly one flag per node.
    SideCount { nodes: u32, flags: usize },
    /// The source is not on the source side.
    SourceOutside,
    /// The sink is on the source side.
    SinkInside,
    /// A separator holds a node that is not in the graph.
    UnknownNode { node: NodeId },
    /// A separator holds this terminal.
    TerminalInCut { node: NodeId },
    /// A cut holds an edge that is not in the graph.
    UnknownEdge { edge: EdgeId },
    /// This edge does not run from the source straight to the sink.
    NotDirect { edge: EdgeId },
    /// A path from the source to the sink survives the cut.
    NotSeparated,
    /// The paths and the cut differ in size.
    CutSize { paths: usize, cut: usize },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownArc { arc } => write!(formatter, "there is no arc {}", arc.index()),
            Self::BackwardArc { arc } => write!(formatter, "arc {} points against its edge", arc.index()),
            Self::BrokenPath { arc } => write!(formatter, "arc {} does not leave the end of the path", arc.index()),
            Self::PathEnds => write!(formatter, "a path does not run from the source to the sink"),
            Self::RepeatedEdge { edge } => write!(formatter, "edge {} is used twice", edge.index()),
            Self::RepeatedNode { node } => write!(formatter, "node {} is used twice", node.index()),
            Self::SideCount { nodes, flags } => write!(formatter, "{flags} flags do not match {nodes} nodes"),
            Self::SourceOutside => write!(formatter, "the source is not on the source side"),
            Self::SinkInside => write!(formatter, "the sink is on the source side"),
            Self::UnknownNode { node } => write!(formatter, "there is no node {}", node.index()),
            Self::TerminalInCut { node } => write!(formatter, "the separator holds the terminal {}", node.index()),
            Self::UnknownEdge { edge } => write!(formatter, "there is no edge {}", edge.index()),
            Self::NotDirect { edge } => {
                write!(formatter, "edge {} does not join the source to the sink", edge.index())
            }
            Self::NotSeparated => write!(formatter, "a path survives the cut"),
            Self::CutSize { paths, cut } => write!(formatter, "{paths} paths do not match a cut of {cut}"),
        }
    }
}

impl Error for Violation {}
