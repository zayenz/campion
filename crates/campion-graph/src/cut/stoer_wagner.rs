use std::cmp::Reverse;
use std::iter::zip;
use std::mem;

use campion_core::Cost;

use super::{CutOutcome, GlobalCut, Instance};
use crate::{EdgeId, FourAryHeap, NodeId, UnionFind};

/// Finds a global minimum cut of `instance`, as the [module documentation](super)
/// describes.
///
/// ```
/// use campion_core::{Solution, SolutionChecker};
/// use campion_graph::Graph;
/// use campion_graph::cut::{CutOutcome, Instance, global_minimum_cut};
///
/// // Two triangles joined by one light edge.
/// let graph = Graph::from_edges(6, &[0, 1, 2, 3, 4, 5, 2], &[1, 2, 0, 4, 5, 3, 3])?;
/// let weights = [5_i64, 5, 5, 5, 5, 5, 1];
/// let instance = Instance::new(&graph, &weights)?;
///
/// let CutOutcome::Optimal(found) = global_minimum_cut(&instance) else {
///     panic!("every weight is finite");
/// };
/// assert_eq!(found.value, 1);
/// assert_eq!(found.side, [false, false, false, true, true, true]);
///
/// let claimed = Solution::new(found.side, found.value).unwrap();
/// assert_eq!(instance.check(&claimed), Ok(()));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn global_minimum_cut<C: Cost + Copy>(instance: &Instance<'_, C>) -> CutOutcome<C> {
    let (groups, infinite_tree) = Groups::joined_by_infinite_edges(instance);
    if groups.count == 1 {
        return CutOutcome::Infeasible { edges: infinite_tree };
    }
    let side = lightest_side(instance, groups);
    let value = crossing_total(instance, &side);
    CutOutcome::Optimal(GlobalCut { side, value })
}

/// Runs phases until one group is left, and returns the side of the lightest cut. Ties
/// go to the earliest phase.
fn lightest_side<C: Cost + Copy>(instance: &Instance<'_, C>, mut groups: Groups) -> Vec<bool> {
    let mut lightest: Option<(C, Vec<bool>)> = None;
    loop {
        let phase = Phase::run(instance, &groups);
        if phase.added_count < groups.count {
            return groups.side_where(|group| !phase.is_added[group]);
        }
        if lightest.as_ref().is_none_or(|&(weight, _)| phase.attachment < weight) {
            let side = groups.side_where(|group| group == phase.last);
            lightest = Some((phase.attachment, side));
        }
        groups.merge(phase.last, phase.previous);
        if groups.count == 1 {
            let (_, side) = lightest.expect("two groups give at least one phase");
            return side;
        }
    }
}

/// Returns the total weight of the edges that cross `side`, in ascending id order. No
/// infinite edge crosses, because its ends share a group.
fn crossing_total<C: Cost + Copy>(instance: &Instance<'_, C>, side: &[bool]) -> C {
    zip(instance.edges(), instance.weights())
        .filter(|&(&[first, second], _)| side[first.index()] != side[second.index()])
        .fold(C::ZERO, |total, (_, &weight)| total.plus(weight))
}

/// The contraction: which group each node is in. A group's id is an index into
/// `members`, and a merged group stays behind empty.
struct Groups {
    /// Per node, its group.
    labels: Vec<usize>,
    /// Per group, its nodes.
    members: Vec<Vec<NodeId>>,
    /// How many groups have nodes.
    count: u32,
}

impl Groups {
    /// Puts the two ends of every infinite edge in one group, and returns the groups
    /// with the edges that joined them, which are a spanning forest of infinite edges.
    fn joined_by_infinite_edges<C: Cost + Copy>(instance: &Instance<'_, C>) -> (Self, Vec<EdgeId>) {
        let node_count = instance.node_count();
        let mut sets = UnionFind::new(node_count);
        let mut forest = Vec::new();
        for (index, (&[first, second], weight)) in zip(instance.edges(), instance.weights()).enumerate() {
            if weight.is_infinite() && sets.union(first, second) {
                forest.push(EdgeId::new(index as u32));
            }
        }

        let mut members = vec![Vec::new(); node_count as usize];
        let mut labels = Vec::with_capacity(node_count as usize);
        for node in (0..node_count).map(NodeId::new) {
            let group = sets.find(node).index();
            labels.push(group);
            members[group].push(node);
        }
        let count = node_count - forest.len() as u32;
        (Self { labels, members, count }, forest)
    }

    /// Moves the nodes of `group` into `target`.
    fn merge(&mut self, group: usize, target: usize) {
        let moved = mem::take(&mut self.members[group]);
        for node in &moved {
            self.labels[node.index()] = target;
        }
        self.members[target].extend(moved);
        self.count -= 1;
    }

    /// Returns, per node, whether `is_inside` holds for its group.
    fn side_where(&self, is_inside: impl Fn(usize) -> bool) -> Vec<bool> {
        self.labels.iter().map(|&group| is_inside(group)).collect()
    }
}

/// What one maximum adjacency search found.
struct Phase<C> {
    /// Per group, whether the phase added it.
    is_added: Vec<bool>,
    added_count: u32,
    /// The group added last, which is the group of node 0 only if no other was added.
    last: usize,
    /// The group added before `last`.
    previous: usize,
    /// The total weight between `last` and every other group, which is the cut of the
    /// phase.
    attachment: C,
}

impl<C: Cost + Copy> Phase<C> {
    /// Adds groups from the group of node 0 onwards, the most attached first and the
    /// highest id among equals, until no group with an attachment is left. Those not
    /// added then have no edge of positive weight to those added.
    fn run(instance: &Instance<'_, C>, groups: &Groups) -> Self {
        let start = groups.labels[0];
        let mut phase = Self {
            is_added: vec![false; groups.members.len()],
            added_count: 0,
            last: start,
            previous: start,
            attachment: C::ZERO,
        };
        let mut attachments = vec![C::ZERO; groups.members.len()];
        let mut candidates = FourAryHeap::new();
        candidates.push(Reverse((C::ZERO, start)));
        while let Some(Reverse((attachment, group))) = candidates.pop() {
            if phase.is_added[group] {
                continue;
            }
            phase.add(group, attachment);
            for &node in &groups.members[group] {
                for &arc in instance.graph.arcs(node) {
                    let weight = instance.weights[arc.edge().index()];
                    let neighbour = groups.labels[instance.graph.head(arc).index()];
                    if !phase.is_added[neighbour] && weight > C::ZERO {
                        attachments[neighbour] = attachments[neighbour].plus(weight);
                        candidates.push(Reverse((attachments[neighbour], neighbour)));
                    }
                }
            }
        }
        phase
    }

    fn add(&mut self, group: usize, attachment: C) {
        self.is_added[group] = true;
        self.added_count += 1;
        self.previous = self.last;
        self.last = group;
        self.attachment = attachment;
    }
}
