use std::cmp::Ordering;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::{EdgeId, NodeId, SimpleGraph};

/// A [`SimpleGraph`] as a model, to check the results of [`truss`](super) against. As
/// [the module](super#checking) says, it uses nothing of the peeling.
///
/// It keeps a value per neighbour entry, so each pair has one at each end. Entry `i` of
/// node `v` is at position `entry_offsets[v] + i`.
#[derive(Debug, Clone)]
pub struct Instance<'a> {
    graph: &'a SimpleGraph,
    entry_offsets: Vec<usize>,
}

impl<'a> Instance<'a> {
    pub fn new(graph: &'a SimpleGraph) -> Self {
        let mut entry_offsets = Vec::with_capacity(graph.node_count() as usize + 1);
        entry_offsets.push(0);
        for node in nodes(graph) {
            entry_offsets.push(entry_offsets[node.index()] + graph.degree(node) as usize);
        }
        Self { graph, entry_offsets }
    }

    /// Confirms that `truss_numbers` give each input edge its pair's truss number and a
    /// self-loop none, that `order` holds each pair once with truss numbers that never
    /// fall, and that `max_truss` is the largest truss number, or 0 for a graph with no
    /// pair, as [the module](super#checking) proves.
    pub fn check_decomposition(
        &self,
        truss_numbers: &[Option<u32>],
        order: &[[NodeId; 2]],
        max_truss: u32,
    ) -> Result<(), Violation> {
        let entry_truss_numbers = self.entry_truss_numbers(truss_numbers)?;
        self.confirm_support_inside_truss(&entry_truss_numbers)?;
        let positions = self.entry_positions(order)?;
        self.confirm_peeling_order(&entry_truss_numbers, order, &positions)?;
        let largest = entry_truss_numbers.iter().copied().max().unwrap_or(0);
        if max_truss != largest {
            return Err(Violation::WrongMaxTruss {
                claimed: max_truss,
                largest,
            });
        }
        Ok(())
    }

    /// Returns the truss number of each entry's pair, if every edge of a pair has one,
    /// the same, of at least two, and no self-loop has one.
    fn entry_truss_numbers(&self, truss_numbers: &[Option<u32>]) -> Result<Vec<u32>, Violation> {
        let edges = self.graph.input_edge_count();
        if truss_numbers.len() != edges as usize {
            return Err(Violation::EntryCount {
                edges,
                entries: truss_numbers.len(),
            });
        }
        let mut in_pair = vec![false; truss_numbers.len()];
        let mut entry_truss_numbers =
            Vec::with_capacity(*self.entry_offsets.last().expect("one offset per node and one more"));
        for node in nodes(self.graph) {
            for index in 0..self.graph.degree(node) as usize {
                let parallel = self.graph.parallel_edges(node, index);
                let first = parallel[0];
                let truss_number = truss_numbers[first.index()].ok_or(Violation::MissingTrussNumber { edge: first })?;
                if truss_number < 2 {
                    return Err(Violation::TrussNumberBelowTwo { edge: first });
                }
                if let Some(&edge) = parallel
                    .iter()
                    .find(|edge| truss_numbers[edge.index()] != Some(truss_number))
                {
                    return Err(Violation::UnequalParallelEdges { edge });
                }
                for edge in parallel {
                    in_pair[edge.index()] = true;
                }
                entry_truss_numbers.push(truss_number);
            }
        }
        let numbered_loop = (0..edges)
            .map(EdgeId::new)
            .find(|edge| !in_pair[edge.index()] && truss_numbers[edge.index()].is_some());
        match numbered_loop {
            Some(edge) => Err(Violation::TrussNumberOfLoop { edge }),
            None => Ok(entry_truss_numbers),
        }
    }

    /// Confirms that each pair has at least its truss number minus two triangles among
    /// the pairs whose truss numbers are no lower, so that no truss number is too high.
    fn confirm_support_inside_truss(&self, entry_truss_numbers: &[u32]) -> Result<(), Violation> {
        for pair in self.pairs() {
            let truss_number = entry_truss_numbers[self.entry_of(pair).expect("the pair is adjacent")];
            let support = self.count_triangles(pair, |first, second| {
                entry_truss_numbers[first] >= truss_number && entry_truss_numbers[second] >= truss_number
            });
            if support + 2 < truss_number {
                return Err(Violation::TooLittleSupport { pair });
            }
        }
        Ok(())
    }

    /// Returns each entry's position in `order`, if it holds every pair once.
    fn entry_positions(&self, order: &[[NodeId; 2]]) -> Result<Vec<usize>, Violation> {
        let pairs = self.graph.edge_count();
        if order.len() != pairs as usize {
            return Err(Violation::OrderLength {
                pairs,
                entries: order.len(),
            });
        }
        let mut positions = vec![None; *self.entry_offsets.last().expect("one offset per node and one more")];
        for (position, &pair @ [first, second]) in order.iter().enumerate() {
            let unknown = Violation::UnknownPair { pair };
            for entry in [self.entry_of(pair), self.entry_of([second, first])] {
                if positions[entry.ok_or(unknown)?].replace(position).is_some() {
                    return Err(Violation::RepeatedPair { pair });
                }
            }
        }
        Ok(positions
            .into_iter()
            .map(|position| position.expect("as many distinct pairs as there are fill every entry"))
            .collect())
    }

    /// Confirms that truss numbers never fall along `order` and that each pair has at
    /// most its truss number minus two triangles among the pairs after it, so that no
    /// truss number is too low.
    fn confirm_peeling_order(
        &self,
        entry_truss_numbers: &[u32],
        order: &[[NodeId; 2]],
        positions: &[usize],
    ) -> Result<(), Violation> {
        let mut last_truss_number = 0;
        for (position, &pair) in order.iter().enumerate() {
            let truss_number = entry_truss_numbers[self.entry_of(pair).expect("the order holds only pairs")];
            if truss_number < last_truss_number {
                return Err(Violation::FallingTrussNumber { pair });
            }
            last_truss_number = truss_number;
            let support = self.count_triangles(pair, |first, second| {
                positions[first] > position && positions[second] > position
            });
            if support + 2 > truss_number {
                return Err(Violation::TooMuchSupportWhenRemoved { pair });
            }
        }
        Ok(())
    }

    /// Returns each distinct pair once, lower node first.
    fn pairs(&self) -> impl Iterator<Item = [NodeId; 2]> + '_ {
        nodes(self.graph).flat_map(move |lower| {
            let higher = self.graph.neighbours(lower).iter();
            higher
                .filter(move |&&higher| lower < higher)
                .map(move |&higher| [lower, higher])
        })
    }

    /// Returns the entry of `to` among the neighbours of `from`, or `None` if the graph
    /// has no such node or they are not adjacent.
    fn entry_of(&self, [from, to]: [NodeId; 2]) -> Option<usize> {
        if from.index() >= self.graph.node_count() as usize {
            return None;
        }
        let index = self.graph.neighbours(from).binary_search(&to).ok()?;
        Some(self.entry_offsets[from.index()] + index)
    }

    /// Counts the triangles on the adjacent `pair` whose other two sides, given by their
    /// entries at the ends of `pair`, satisfy `is_counted`.
    fn count_triangles(&self, [first, second]: [NodeId; 2], is_counted: impl Fn(usize, usize) -> bool) -> u32 {
        let (first_neighbours, second_neighbours) = (self.graph.neighbours(first), self.graph.neighbours(second));
        let (first_offset, second_offset) = (self.entry_offsets[first.index()], self.entry_offsets[second.index()]);
        let (mut i, mut j, mut count) = (0, 0, 0);
        while i < first_neighbours.len() && j < second_neighbours.len() {
            match first_neighbours[i].cmp(&second_neighbours[j]) {
                Ordering::Less => i += 1,
                Ordering::Greater => j += 1,
                Ordering::Equal => {
                    count += u32::from(is_counted(first_offset + i, second_offset + j));
                    i += 1;
                    j += 1;
                }
            }
        }
        count
    }
}

fn nodes(graph: &SimpleGraph) -> impl Iterator<Item = NodeId> {
    (0..graph.node_count()).map(NodeId::new)
}

/// The reason a claimed decomposition does not hold for an [`Instance`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// The truss numbers do not have one entry per input edge.
    EntryCount { edges: u32, entries: usize },
    /// This edge joins two nodes but has no truss number.
    MissingTrussNumber { edge: EdgeId },
    /// This edge's truss number is below two, which every pair reaches.
    TrussNumberBelowTwo { edge: EdgeId },
    /// This edge's truss number differs from that of an edge parallel to it.
    UnequalParallelEdges { edge: EdgeId },
    /// This self-loop has a truss number, which no self-loop has.
    TrussNumberOfLoop { edge: EdgeId },
    /// This pair has fewer triangles among the pairs whose truss numbers are no lower
    /// than its truss number minus two, so its truss number is too high.
    TooLittleSupport { pair: [NodeId; 2] },
    /// The order does not have one entry per pair.
    OrderLength { pairs: u32, entries: usize },
    /// The graph has no such pair of adjacent nodes.
    UnknownPair { pair: [NodeId; 2] },
    /// This pair appears twice in the order.
    RepeatedPair { pair: [NodeId; 2] },
    /// This pair's truss number is lower than that of the pair before it in the order.
    FallingTrussNumber { pair: [NodeId; 2] },
    /// This pair has more triangles among the pairs after it in the order than its truss
    /// number minus two, so its truss number is too low.
    TooMuchSupportWhenRemoved { pair: [NodeId; 2] },
    /// The claimed largest truss number is not the largest truss number.
    WrongMaxTruss { claimed: u32, largest: u32 },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let pair_text = |[first, second]: [NodeId; 2]| format!("{}-{}", first.index(), second.index());
        match *self {
            Self::EntryCount { edges, entries } => {
                write!(formatter, "{entries} truss numbers do not match {edges} edges")
            }
            Self::MissingTrussNumber { edge } => write!(formatter, "edge {} has no truss number", edge.index()),
            Self::TrussNumberBelowTwo { edge } => {
                write!(formatter, "the truss number of edge {} is below two", edge.index())
            }
            Self::UnequalParallelEdges { edge } => {
                write!(formatter, "edge {} differs from an edge parallel to it", edge.index())
            }
            Self::TrussNumberOfLoop { edge } => {
                write!(formatter, "the self-loop {} has a truss number", edge.index())
            }
            Self::TooLittleSupport { pair } => {
                write!(formatter, "the truss number of pair {} is too high", pair_text(pair))
            }
            Self::OrderLength { pairs, entries } => {
                write!(formatter, "an order of {entries} entries does not match {pairs} pairs")
            }
            Self::UnknownPair { pair } => write!(formatter, "the graph has no pair {}", pair_text(pair)),
            Self::RepeatedPair { pair } => write!(formatter, "pair {} appears twice", pair_text(pair)),
            Self::FallingTrussNumber { pair } => {
                write!(
                    formatter,
                    "the truss number of pair {} falls along the order",
                    pair_text(pair)
                )
            }
            Self::TooMuchSupportWhenRemoved { pair } => {
                write!(formatter, "the truss number of pair {} is too low", pair_text(pair))
            }
            Self::WrongMaxTruss { claimed, largest } => {
                write!(
                    formatter,
                    "the largest truss number {claimed} is not the largest of them, {largest}"
                )
            }
        }
    }
}

impl Error for Violation {}
