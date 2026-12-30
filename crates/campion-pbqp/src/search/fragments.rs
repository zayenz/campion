//! Register fragments: the options of an instance that one-to-one ∞ entries
//! join.
//!
//! The ∞ entries come from the sum of each node pair's normalised matrices.
//! Options (u, a) and (v, b) join when the summed entry (a, b) is ∞ and is
//! the only ∞ in its row and in its column. The union-find components of
//! this relation are the *sets* of options. On register-allocation instances
//! a set is one register over the nodes that can take it.
//!
//! The LAP clique bound reads the sets as they are
//! ([`clique_slot`](super::clique_slot)). Register symmetry
//! ([`symmetry`](super::symmetry)) reads only the *fragments*: the sets that
//! hold at most one option per node.

use std::collections::BTreeMap;

use campion_core::Cost;

use crate::model::{Instance, NodeId};

/// Per node pair, the lower node first, the ∞ entries of the pair's summed
/// matrix, row-major with rows the lower node's options.
pub(crate) type Infinities = BTreeMap<(NodeId, NodeId), Vec<bool>>;

/// Returns the ∞ entries of each node pair of `instance` that has an edge.
pub(crate) fn infinities<C: Cost>(instance: &Instance<C>) -> Infinities {
    let mut infinities = Infinities::new();
    for edge in instance.edges() {
        let matrix = instance.matrix(edge.matrix());
        let entries = infinities
            .entry((edge.first(), edge.second()))
            .or_insert_with(|| vec![false; matrix.costs().len()]);
        for (entry, cost) in entries.iter_mut().zip(matrix.costs()) {
            *entry |= cost.is_infinite();
        }
    }
    infinities
}

/// The sets and fragments of an instance's options.
#[derive(Debug, Clone)]
pub(crate) struct Fragments {
    /// Per node, the index of its first option in the flat option numbering,
    /// and the option count last.
    first_option: Vec<usize>,
    /// Per option in the flat numbering, its set's representative.
    sets: Vec<usize>,
    /// Per option in the flat numbering, its fragment, if its set is one.
    fragment_of: Vec<Option<FragmentId>>,
    /// Per fragment, its options in ascending node order.
    members: Vec<Vec<(NodeId, usize)>>,
}

/// A fragment of [`Fragments`], numbered in the order of its first option.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FragmentId(usize);

impl FragmentId {
    pub(crate) fn index(self) -> usize {
        self.0
    }
}

impl Fragments {
    /// Returns the sets and fragments of `instance`, whose ∞ entries are
    /// `infinities`.
    pub(crate) fn new<C: Cost>(instance: &Instance<C>, infinities: &Infinities) -> Self {
        let mut first_option = Vec::with_capacity(instance.node_count() + 1);
        let mut total = 0;
        for node in 0..instance.node_count() {
            first_option.push(total);
            total += instance.domain_size(NodeId::new(node));
        }
        first_option.push(total);
        let mut parents: Vec<usize> = (0..total).collect();
        for (&(first, second), entries) in infinities {
            let cols = instance.domain_size(second);
            let rows = instance.domain_size(first);
            if !entries.contains(&true) {
                continue;
            }
            let row_count = |row: usize| entries[row * cols..(row + 1) * cols].iter().filter(|&&is| is).count();
            let col_count = |col: usize| (0..rows).filter(|&row| entries[row * cols + col]).count();
            for row in 0..rows {
                for col in 0..cols {
                    if entries[row * cols + col] && row_count(row) == 1 && col_count(col) == 1 {
                        union(
                            &mut parents,
                            first_option[first.index()] + row,
                            first_option[second.index()] + col,
                        );
                    }
                }
            }
        }
        let sets: Vec<usize> = (0..total).map(|option| find(&mut parents, option)).collect();
        let members = fragment_members(&first_option, &sets);
        let mut fragment_of = vec![None; total];
        for (id, options) in members.iter().enumerate() {
            for &(node, option) in options {
                fragment_of[first_option[node.index()] + option] = Some(FragmentId(id));
            }
        }
        Self {
            first_option,
            sets,
            fragment_of,
            members,
        }
    }

    /// Returns the representative of the set that holds `option` of `node`.
    pub(crate) fn set(&self, node: NodeId, option: usize) -> usize {
        self.sets[self.flat(node, option)]
    }

    /// Returns the fragment that holds `option` of `node`, or `None` if its
    /// set holds two options of some node.
    pub(crate) fn fragment(&self, node: NodeId, option: usize) -> Option<FragmentId> {
        self.fragment_of[self.flat(node, option)]
    }

    /// Returns the options of `fragment`, in ascending node order.
    pub(crate) fn members(&self, fragment: FragmentId) -> &[(NodeId, usize)] {
        &self.members[fragment.0]
    }

    /// Returns every fragment, in ascending order.
    pub(crate) fn ids(&self) -> impl ExactSizeIterator<Item = FragmentId> + use<> {
        (0..self.members.len()).map(FragmentId)
    }

    /// Returns how many options `node` has.
    pub(crate) fn domain_size(&self, node: NodeId) -> usize {
        self.first_option[node.index() + 1] - self.first_option[node.index()]
    }

    fn flat(&self, node: NodeId, option: usize) -> usize {
        self.first_option[node.index()] + option
    }
}

/// Returns the options of each fragment, in the order of their first
/// options, from the set representative of each option in the flat numbering
/// that `first_option` gives.
fn fragment_members(first_option: &[usize], sets: &[usize]) -> Vec<Vec<(NodeId, usize)>> {
    let mut members_of_set: Vec<Vec<(NodeId, usize)>> = vec![Vec::new(); sets.len()];
    for (node, options) in first_option.windows(2).enumerate() {
        for flat in options[0]..options[1] {
            members_of_set[sets[flat]].push((NodeId::new(node), flat - options[0]));
        }
    }
    // A set's representative is its smallest flat option, so the sets come
    // in the order of their first options, and their members in node order.
    members_of_set
        .into_iter()
        .filter(|set| !set.is_empty() && set.windows(2).all(|pair| pair[0].0 != pair[1].0))
        .collect()
}

fn find(parents: &mut [usize], mut element: usize) -> usize {
    while parents[element] != element {
        parents[element] = parents[parents[element]];
        element = parents[element];
    }
    element
}

fn union(parents: &mut [usize], first: usize, second: usize) {
    let (first, second) = (find(parents, first), find(parents, second));
    if first != second {
        parents[first.max(second)] = first.min(second);
    }
}
