use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::{Cost, Direction, SolutionChecker};

use super::{Instance, checked_total};
use crate::{EdgeId, UnionFind};

/// Decides whether a claimed set of edges is a minimum spanning forest, from the
/// claim and the model alone.
///
/// This builds no forest of its own and shares neither the candidates nor the
/// order of the algorithms. Minimality uses comparison only: a spanning forest is
/// minimum exactly when the ends of every edge are joined by forest edges no
/// heavier than it.
///
/// The cost is summed in id order, however the claim is ordered, so an `f64`
/// solver must add in that order to pass the exact comparison in
/// [`SolutionChecker::check`].
impl<C: Cost + Copy> SolutionChecker for Instance<'_, C> {
    type Cost = C;
    type Assignment = Vec<EdgeId>;
    type Violation = Violation;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn recompute_cost(&self, forest: &Vec<EdgeId>) -> Result<C, Violation> {
        let mut claimed = forest.clone();
        claimed.sort_unstable();

        let sets = self.sets_of_forest(&claimed)?;
        let finite = self.finite_edges();
        self.confirm_spanning(sets, &finite)?;
        self.confirm_minimum(&claimed, finite)?;
        checked_total(claimed.iter().map(|edge| self.weights[edge.index()])).ok_or(Violation::Overflow)
    }
}

impl<C: Cost + Copy> Instance<'_, C> {
    /// Returns the sets that `claimed` joins, if it is a forest of usable edges.
    fn sets_of_forest(&self, claimed: &[EdgeId]) -> Result<UnionFind, Violation> {
        let mut sets = UnionFind::new(self.graph.node_count());
        for &edge in claimed {
            let weight = *self.weights.get(edge.index()).ok_or(Violation::UnknownEdge { edge })?;
            if weight.is_infinite() {
                return Err(Violation::InfiniteEdge { edge });
            }
            let [first, second] = self.graph.ends(edge);
            if !sets.union(first, second) {
                return Err(Violation::Cycle { edge });
            }
        }
        Ok(sets)
    }

    /// Returns the edges that exist for a forest, which are all but the infinite
    /// ones. Self-loops stay, because they are trivially spanned.
    fn finite_edges(&self) -> Vec<EdgeId> {
        (0..self.graph.edge_count())
            .map(EdgeId::new)
            .filter(|edge| !self.weights[edge.index()].is_infinite())
            .collect()
    }

    fn confirm_spanning(&self, mut sets: UnionFind, finite: &[EdgeId]) -> Result<(), Violation> {
        for &edge in finite {
            if !self.joins_ends(&mut sets, edge) {
                return Err(Violation::NotSpanning { edge });
            }
        }
        Ok(())
    }

    /// Sweeps the edges by rising cost. After each group of equal cost, the
    /// forest edges so far must join the ends of every edge in the group.
    fn confirm_minimum(&self, claimed: &[EdgeId], mut finite: Vec<EdgeId>) -> Result<(), Violation> {
        let cost = |edge: EdgeId| self.weights[edge.index()];
        finite.sort_unstable_by(|&first, &second| {
            cost(first)
                .partial_cmp(&cost(second))
                .expect("the order is total on validated costs")
        });

        let mut sets = UnionFind::new(self.graph.node_count());
        for group in finite.chunk_by(|&first, &second| cost(first) == cost(second)) {
            for &edge in group {
                if claimed.binary_search(&edge).is_ok() {
                    let [first, second] = self.graph.ends(edge);
                    sets.union(first, second);
                }
            }
            if let Some(&edge) = group.iter().find(|&&edge| !self.joins_ends(&mut sets, edge)) {
                return Err(Violation::NotMinimum { edge });
            }
        }
        Ok(())
    }

    /// Returns whether `edge`'s ends are in one of `sets`.
    fn joins_ends(&self, sets: &mut UnionFind, edge: EdgeId) -> bool {
        let [first, second] = self.graph.ends(edge);
        sets.find(first) == sets.find(second)
    }
}

/// The reason a set of edges is not a minimum spanning forest of an [`Instance`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// The graph has no such edge.
    UnknownEdge { edge: EdgeId },
    /// The edge has an infinite weight, so it is absent.
    InfiniteEdge { edge: EdgeId },
    /// The edge closes a cycle, which a repeated edge or a self-loop also does.
    Cycle { edge: EdgeId },
    /// The set does not join the ends of this edge.
    NotSpanning { edge: EdgeId },
    /// Only edges heavier than this edge join its ends, so swapping it in would
    /// lower the total.
    NotMinimum { edge: EdgeId },
    /// The total weight does not fit in the cost type.
    Overflow,
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownEdge { edge } => write!(formatter, "there is no edge {}", edge.index()),
            Self::InfiniteEdge { edge } => write!(formatter, "edge {} has an infinite weight", edge.index()),
            Self::Cycle { edge } => write!(formatter, "edge {} closes a cycle", edge.index()),
            Self::NotSpanning { edge } => {
                write!(formatter, "the forest does not join the ends of edge {}", edge.index())
            }
            Self::NotMinimum { edge } => write!(formatter, "swapping in edge {} would lower the total", edge.index()),
            Self::Overflow => write!(formatter, "the total weight overflows the cost type"),
        }
    }
}

impl Error for Violation {}
