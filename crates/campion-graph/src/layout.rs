use std::ops::Range;

use crate::{ArcId, EdgeId, NodeId};

/// The storage `Graph` and `Digraph` share: the edge list, and every arc
/// grouped into segments, each sorted by head, then arc id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Layout {
    node_count: u32,
    ends: Vec<[NodeId; 2]>,
    /// Segment `s` holds the positions `offsets[s]..offsets[s + 1]`.
    offsets: Vec<u32>,
    arcs: Vec<ArcId>,
    /// The head of each arc in `arcs`.
    heads: Vec<NodeId>,
}

impl Layout {
    /// Groups the arcs into `segment_count` segments. `segment` picks an arc's
    /// segment from its tail and its id.
    ///
    /// The caller guarantees that the ends are valid nodes and that every arc
    /// id fits in a `u32`.
    pub(crate) fn new(
        node_count: u32,
        ends: Vec<[NodeId; 2]>,
        segment_count: usize,
        segment: impl Fn(NodeId, ArcId) -> usize,
    ) -> Self {
        let arc_count = 2 * ends.len() as u32;
        let ids: Vec<ArcId> = (0..arc_count).map(ArcId::new).collect();
        // Two stable passes: the first leaves arcs in (head, id) order, and the
        // second keeps that order within each segment.
        let (by_head, _) = group_arcs(&ids, node_count as usize, |arc| head_of(&ends, arc).index());
        let (arcs, offsets) = group_arcs(&by_head, segment_count, |arc| segment(head_of(&ends, arc.rev()), arc));
        let heads = arcs.iter().map(|&arc| head_of(&ends, arc)).collect();
        Self {
            node_count,
            ends,
            offsets,
            arcs,
            heads,
        }
    }

    pub(crate) fn node_count(&self) -> u32 {
        self.node_count
    }

    pub(crate) fn edge_count(&self) -> u32 {
        self.ends.len() as u32
    }

    pub(crate) fn ends(&self, edge: EdgeId) -> [NodeId; 2] {
        self.ends[edge.index()]
    }

    pub(crate) fn edges(&self) -> &[[NodeId; 2]] {
        &self.ends
    }

    pub(crate) fn head(&self, arc: ArcId) -> NodeId {
        head_of(&self.ends, arc)
    }

    /// Returns the arcs of a run of adjacent segments.
    pub(crate) fn arcs(&self, segments: Range<usize>) -> &[ArcId] {
        &self.arcs[self.positions(segments)]
    }

    /// Returns the heads of the arcs that [`Self::arcs`] returns.
    pub(crate) fn heads(&self, segments: Range<usize>) -> &[NodeId] {
        &self.heads[self.positions(segments)]
    }

    fn positions(&self, segments: Range<usize>) -> Range<usize> {
        self.offsets[segments.start] as usize..self.offsets[segments.end] as usize
    }
}

fn head_of(ends: &[[NodeId; 2]], arc: ArcId) -> NodeId {
    ends[arc.edge().index()][usize::from(arc.is_forward())]
}

/// Sorts arcs by group with a stable counting sort, and returns them with the
/// offset of each group.
fn group_arcs(arcs: &[ArcId], group_count: usize, group: impl Fn(ArcId) -> usize) -> (Vec<ArcId>, Vec<u32>) {
    let mut offsets = vec![0_u32; group_count + 1];
    for &arc in arcs {
        offsets[group(arc) + 1] += 1;
    }
    for index in 1..offsets.len() {
        offsets[index] += offsets[index - 1];
    }
    let mut next_positions = offsets.clone();
    let mut grouped = vec![ArcId::new(0); arcs.len()];
    for &arc in arcs {
        let position = &mut next_positions[group(arc)];
        grouped[*position as usize] = arc;
        *position += 1;
    }
    (grouped, offsets)
}
