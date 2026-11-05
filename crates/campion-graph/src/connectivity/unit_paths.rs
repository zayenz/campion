use crate::flow::Network;
use crate::{ArcId, NodeId};

/// Splits a flow of 1, 0 or -1 per edge into `value` paths from `source` to `sink`, each
/// of which visits no node twice. A flow can hold cycles, which the paths leave out.
pub(super) fn unit_flow_paths(
    network: Network<'_>,
    flows: &[i64],
    value: i64,
    source: NodeId,
    sink: NodeId,
) -> Vec<Vec<ArcId>> {
    let mut walk = Walk {
        network,
        flows,
        next_positions: vec![0; network.node_count() as usize],
        places: vec![None; network.node_count() as usize],
    };
    (0..value).map(|_| walk.path(source, sink)).collect()
}

/// A walk along the arcs of a flow, which uses up each arc it takes.
struct Walk<'a> {
    network: Network<'a>,
    flows: &'a [i64],
    /// Per node, the position in its arcs of the next arc to try.
    next_positions: Vec<usize>,
    /// Per node on the current path, how many arcs of the path come before it.
    places: Vec<Option<usize>>,
}

impl Walk<'_> {
    /// Follows unused arcs from `source` to `sink`. Coming back to a node of the path
    /// closes a cycle of the flow, which is dropped along with its arcs. What is left of
    /// the flow still balances at every node but the terminals, so a walk that enters a
    /// node can leave it, and the source has an arc left for as long as paths remain.
    fn path(&mut self, source: NodeId, sink: NodeId) -> Vec<ArcId> {
        let mut path = Vec::new();
        let mut node = source;
        while node != sink {
            self.places[node.index()] = Some(path.len());
            let arc = self.take_arc(node);
            path.push(arc);
            node = self.network.head(arc);
            if let Some(place) = self.places[node.index()] {
                self.forget(&path[place..]);
                path.truncate(place);
            }
        }
        self.forget(&path);
        path
    }

    /// Takes the next unused arc out of `node` that carries flow.
    fn take_arc(&mut self, node: NodeId) -> ArcId {
        let arcs = self.network.arcs(node);
        let position = &mut self.next_positions[node.index()];
        while let Some(&arc) = arcs.get(*position) {
            *position += 1;
            let flow = self.flows[arc.edge().index()];
            if flow > 0 && arc.is_forward() || flow < 0 && !arc.is_forward() {
                return arc;
            }
        }
        panic!("a flow that enters a node leaves it");
    }

    /// Clears the places of the tails of `arcs`.
    fn forget(&mut self, arcs: &[ArcId]) {
        for arc in arcs {
            self.places[self.network.head(arc.rev()).index()] = None;
        }
    }
}
