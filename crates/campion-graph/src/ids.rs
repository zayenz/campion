/// Identifies a node. Node ids are dense, from zero up to the node count.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(u32);

impl NodeId {
    /// Creates the id `id`, whether or not that node exists.
    pub const fn new(id: u32) -> Self {
        Self(id)
    }

    /// Returns the id as an index into per-node arrays.
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

/// Identifies an edge. Edge ids are dense and follow input order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EdgeId(u32);

impl EdgeId {
    /// Creates the id `id`, whether or not that edge exists.
    pub const fn new(id: u32) -> Self {
        Self(id)
    }

    /// Returns the id as an index into per-edge arrays.
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

/// Identifies one direction of an edge. Edge `e` has the forward arc `2e`,
/// which runs from its first end to its second, and the backward arc `2e + 1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArcId(u32);

impl ArcId {
    /// Creates the id `id`, whether or not that arc exists.
    pub const fn new(id: u32) -> Self {
        Self(id)
    }

    /// Returns the id as an index into per-arc arrays.
    pub const fn index(self) -> usize {
        self.0 as usize
    }

    /// Returns the edge this arc belongs to, which is `a >> 1`.
    pub const fn edge(self) -> EdgeId {
        EdgeId(self.0 >> 1)
    }

    /// Returns the same edge's arc in the other direction, which is `a ^ 1`.
    pub const fn rev(self) -> ArcId {
        ArcId(self.0 ^ 1)
    }

    /// Returns whether this arc runs from the edge's first end to its second.
    pub const fn is_forward(self) -> bool {
        self.0 & 1 == 0
    }
}
