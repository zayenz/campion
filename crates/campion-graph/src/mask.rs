use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::{EdgeId, NodeId};

/// One flag per node or per edge of a graph, which hides some of them from an
/// algorithm without changing the graph. Ask for a node's or an edge's flag by its
/// [`index`](NodeId::index).
///
/// A caller keeps a mask and flips its flags between calls, so a change costs O(1)
/// and needs no rebuilding of the graph.
///
/// The methods that take an index panic if it is not below [`len`](Self::len).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mask {
    /// A set bit shows its node or edge. Bits from `len` up are never read.
    words: Vec<u64>,
    len: u32,
}

impl Mask {
    /// Creates a mask of `len` flags that shows everything.
    pub fn showing_all(len: u32) -> Self {
        Self {
            words: vec![u64::MAX; len.div_ceil(u64::BITS) as usize],
            len,
        }
    }

    /// Makes this a mask of `len` flags that shows everything, in the words it already
    /// has if they are enough.
    pub(crate) fn reset(&mut self, len: u32) {
        self.words.clear();
        self.words.resize(len.div_ceil(u64::BITS) as usize, u64::MAX);
        self.len = len;
    }

    /// Returns the number of flags.
    pub fn len(&self) -> u32 {
        self.len
    }

    /// Returns whether the mask has no flags.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Returns whether flag `index` shows its node or edge.
    pub fn shows(&self, index: usize) -> bool {
        let (word, bit) = self.position(index);
        self.words[word] & bit != 0
    }

    pub fn hide(&mut self, index: usize) {
        let (word, bit) = self.position(index);
        self.words[word] &= !bit;
    }

    pub fn show(&mut self, index: usize) {
        let (word, bit) = self.position(index);
        self.words[word] |= bit;
    }

    /// Returns the word that holds flag `index`, and that flag's bit in it.
    fn position(&self, index: usize) -> (usize, u64) {
        assert!(
            index < self.len as usize,
            "flag {index} is outside a mask of {}",
            self.len
        );
        (index / u64::BITS as usize, 1 << (index % u64::BITS as usize))
    }
}

/// What an algorithm may see of a graph. `None` shows everything of its kind.
///
/// An edge with a hidden end is hidden, whatever the edge mask says of it.
#[derive(Debug, Clone, Copy)]
pub struct View<'a> {
    /// One flag per node.
    pub nodes: Option<&'a Mask>,
    /// One flag per edge.
    pub edges: Option<&'a Mask>,
}

impl View<'_> {
    /// Shows the whole graph.
    pub const ALL: Self = Self {
        nodes: None,
        edges: None,
    };

    /// Confirms that each mask has one flag per node or per edge of a graph with
    /// these counts.
    pub(crate) fn confirm_fits(self, node_count: u32, edge_count: u32) -> Result<(), ViewError> {
        if let Some(mask) = self.nodes.filter(|mask| mask.len() != node_count) {
            return Err(ViewError::NodeCount {
                nodes: node_count,
                flags: mask.len(),
            });
        }
        if let Some(mask) = self.edges.filter(|mask| mask.len() != edge_count) {
            return Err(ViewError::EdgeCount {
                edges: edge_count,
                flags: mask.len(),
            });
        }
        Ok(())
    }

    pub(crate) fn shows_node(self, node: NodeId) -> bool {
        self.nodes.is_none_or(|mask| mask.shows(node.index()))
    }

    /// Returns whether `edge`, with these `ends`, is visible.
    pub(crate) fn shows_edge(self, edge: EdgeId, ends: [NodeId; 2]) -> bool {
        self.edges.is_none_or(|mask| mask.shows(edge.index())) && ends.into_iter().all(|end| self.shows_node(end))
    }
}

/// The reason a [`View`] does not fit a graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewError {
    /// The node mask does not have one flag per node.
    NodeCount { nodes: u32, flags: u32 },
    /// The edge mask does not have one flag per edge.
    EdgeCount { edges: u32, flags: u32 },
}

impl Display for ViewError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NodeCount { nodes, flags } => write!(formatter, "{flags} mask flags do not match {nodes} nodes"),
            Self::EdgeCount { edges, flags } => write!(formatter, "{flags} mask flags do not match {edges} edges"),
        }
    }
}

impl Error for ViewError {}
