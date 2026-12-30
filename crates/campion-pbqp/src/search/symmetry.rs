//! Interchangeable registers: the exact value symmetries of an instance that
//! swap two register fragments ([`fragments`](super::fragments)).
//!
//! - **Groups.** Fragments that cover the same nodes form a group.
//! - **Swaps.** Swapping fragments F and F' of a group, σ = swap(F, F'),
//!   maps F(v) to F'(v) and back at each of their nodes v and fixes every
//!   other option. It is an automorphism of the instance's normalised costs
//!   when (i) c_v(F(v)) = c_v(F'(v)) at each such node v, and (ii) for every
//!   edge (v, w) at such a node, C_vw[x][y] = C_vw[σx][σy] for the moved row
//!   x = F(v) and every column y. Condition (ii) at x = F(v) gives it at
//!   x = F'(v) too, since σ is an involution, and the edges between two
//!   nodes of the group are checked from both ends, which covers their moved
//!   columns.
//! - **Classes.** A class is a set of fragments of one group every two of
//!   which swap. Swaps compose by conjugation, swap(F, H) =
//!   swap(F, G) ∘ swap(G, H) ∘ swap(F, G), so a fragment joins a class when
//!   it swaps with the class's first fragment.
//! - **Assumptions.** A fragment that holds an option that an assumption
//!   assigns or removes is in no class, so every swap fixes the assumptions.
//! - **Laziness.** [`RegisterClasses::find`] finds the fragments and their
//!   groups. A group is classified when the search first asks for partners
//!   in it ([`RegisterClasses::unassigned_partners`]), so groups the search
//!   never reaches cost nothing more.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use campion_core::Cost;

use super::Decision;
use super::fragments::{self, FragmentId, Fragments};
use crate::exact::ClassSummary;
use crate::model::{Instance, NodeId};

/// The classes of interchangeable fragments of an instance, classified group
/// by group as the search asks for them.
#[derive(Debug, Clone)]
pub(crate) struct RegisterClasses {
    fragments: Fragments,
    /// Per fragment, its group, or `None` if no class can hold it: an
    /// assumption names one of its options, or no other fragment covers the
    /// same nodes.
    group_of: Vec<Option<usize>>,
    groups: Vec<Group>,
    /// Per fragment, its class once its group is classified, or `None` if
    /// it swaps with no other fragment.
    class_of: Vec<Option<ClassId>>,
    /// Per class, its fragments in ascending order.
    classes: Vec<Vec<FragmentId>>,
    /// Per node, the two options that the swap under test exchanges there,
    /// if it moves the node's options: the work space of
    /// [`swaps`](Self::swaps), which leaves every entry `None`.
    exchanged: Vec<Option<(usize, usize)>>,
    /// The time spent finding the fragments and classifying groups.
    elapsed: Duration,
}

/// The fragments of a group, and whether they are classified yet.
#[derive(Debug, Clone)]
struct Group {
    fragments: Vec<FragmentId>,
    is_classified: bool,
}

/// A class of [`RegisterClasses`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ClassId(usize);

impl RegisterClasses {
    /// Returns the fragments of `instance` in their groups, leaving out the
    /// fragments of the options that `assumptions` name. No group is
    /// classified yet.
    pub(crate) fn find<C: Cost>(instance: &Instance<C>, assumptions: &[Decision]) -> Self {
        let start = Instant::now();
        let fragments = Fragments::new(instance, &fragments::infinities(instance));
        let mut is_assumed = vec![false; fragments.ids().len()];
        for assumption in assumptions {
            let (Decision::Assign { node, option } | Decision::Remove { node, option }) = *assumption;
            if let Some(fragment) = fragments.fragment(node, option) {
                is_assumed[fragment.index()] = true;
            }
        }
        let mut group_by_nodes: HashMap<Vec<NodeId>, usize> = HashMap::new();
        let mut groups: Vec<Group> = Vec::new();
        let mut group_of: Vec<Option<usize>> = Vec::with_capacity(is_assumed.len());
        for fragment in fragments.ids() {
            if is_assumed[fragment.index()] {
                group_of.push(None);
                continue;
            }
            let nodes = fragments.members(fragment).iter().map(|&(node, _)| node).collect();
            let group = *group_by_nodes.entry(nodes).or_insert_with(|| {
                groups.push(Group {
                    fragments: Vec::new(),
                    is_classified: false,
                });
                groups.len() - 1
            });
            groups[group].fragments.push(fragment);
            group_of.push(Some(group));
        }
        for group_id in &mut group_of {
            if group_id.is_some_and(|group| groups[group].fragments.len() < 2) {
                *group_id = None;
            }
        }
        Self {
            class_of: vec![None; group_of.len()],
            fragments,
            group_of,
            groups,
            classes: Vec::new(),
            exchanged: vec![None; instance.node_count()],
            elapsed: start.elapsed(),
        }
    }

    /// Returns the options of `node` that register symmetry removes beside
    /// `option`, in the order of their fragments: those whose fragments share
    /// a class with the fragment of `option`. A fragment that an `Assign` of
    /// `path` takes an option of is left out, and if that is the fragment of
    /// `option`, so are all, since a swap of it would move the assignment.
    /// Classifies the group of `option`'s fragment on `instance`, the
    /// instance the classes were found on, if this is the first call for it.
    pub(crate) fn unassigned_partners<C: Cost>(
        &mut self,
        instance: &Instance<C>,
        path: &[Decision],
        node: NodeId,
        option: usize,
    ) -> Vec<usize> {
        let Some(fragment) = self.fragments.fragment(node, option) else {
            return Vec::new();
        };
        let Some(class) = self.class_of(instance, fragment) else {
            return Vec::new();
        };
        let assigned: Vec<FragmentId> = path
            .iter()
            .filter_map(|&decision| match decision {
                Decision::Assign { node, option } => self.fragments.fragment(node, option),
                Decision::Remove { .. } => None,
            })
            .filter(|assigned| self.class_of[assigned.index()] == Some(class))
            .collect();
        if assigned.contains(&fragment) {
            return Vec::new();
        }
        self.classes[class.0]
            .iter()
            .filter(|&&partner| partner != fragment && !assigned.contains(&partner))
            .map(|&partner| self.option_at(partner, node))
            .collect()
    }

    /// Returns the class of `fragment`, classifying its group on `instance`
    /// if this is the first time the group is asked for. `None` if it swaps
    /// with no other fragment.
    fn class_of<C: Cost>(&mut self, instance: &Instance<C>, fragment: FragmentId) -> Option<ClassId> {
        let group = self.group_of[fragment.index()]?;
        if !self.groups[group].is_classified {
            self.classify(instance, group);
        }
        self.class_of[fragment.index()]
    }

    /// Returns the option of `fragment` at `node`, which it covers.
    fn option_at(&self, fragment: FragmentId, node: NodeId) -> usize {
        let members = self.fragments.members(fragment);
        let position = members
            .binary_search_by_key(&node, |&(member, _)| member)
            .expect("the fragments of a class cover the same nodes");
        members[position].1
    }

    /// Returns the classes found so far, their fragments, the largest one
    /// and the time spent.
    pub(crate) fn summary(&self) -> ClassSummary {
        ClassSummary {
            classes: self.classes.len(),
            fragments: self.classes.iter().map(Vec::len).sum(),
            largest: self.classes.iter().map(Vec::len).max().unwrap_or(0),
            elapsed: self.elapsed,
        }
    }

    /// Splits `group` into classes: each fragment joins the first class
    /// whose first fragment it swaps with, or starts one. Classes of one
    /// fragment are dropped.
    fn classify<C: Cost>(&mut self, instance: &Instance<C>, group: usize) {
        let start = Instant::now();
        let members = std::mem::take(&mut self.groups[group].fragments);
        let mut found: Vec<Vec<FragmentId>> = Vec::new();
        for &fragment in &members {
            match found.iter_mut().find(|class| self.swaps(instance, class[0], fragment)) {
                Some(class) => class.push(fragment),
                None => found.push(vec![fragment]),
            }
        }
        for class in found.into_iter().filter(|class| class.len() > 1) {
            let id = ClassId(self.classes.len());
            for fragment in &class {
                self.class_of[fragment.index()] = Some(id);
            }
            self.classes.push(class);
        }
        self.groups[group] = Group {
            fragments: members,
            is_classified: true,
        };
        self.elapsed += start.elapsed();
    }

    /// Returns whether swapping `first` and `second`, fragments over the
    /// same nodes, is an automorphism of `instance`'s normalised costs.
    fn swaps<C: Cost>(&mut self, instance: &Instance<C>, first: FragmentId, second: FragmentId) -> bool {
        let pairs = || {
            let firsts = self.fragments.members(first).iter();
            firsts
                .zip(self.fragments.members(second))
                .map(|(&(node, option), &(_, other))| (node, option, other))
        };
        let has_equal_unaries = pairs().all(|(node, option, other)| {
            let costs = instance.vector(instance.node(node).costs());
            costs[option] == costs[other]
        });
        if !has_equal_unaries {
            return false;
        }
        for (node, option, other) in pairs() {
            self.exchanged[node.index()] = Some((option, other));
        }
        let is_automorphism =
            pairs().all(|(node, option, other)| edges_agree(instance, &self.exchanged, node, option, other));
        for (node, _, _) in pairs() {
            self.exchanged[node.index()] = None;
        }
        is_automorphism
    }
}

/// Returns whether every edge at `node` keeps its costs in the row of
/// `option`, which σ exchanges with `other`, under σ, whose exchanged options
/// per node are `exchanged`.
fn edges_agree<C: Cost>(
    instance: &Instance<C>,
    exchanged: &[Option<(usize, usize)>],
    node: NodeId,
    option: usize,
    other: usize,
) -> bool {
    let image = |node: NodeId, option: usize| match exchanged[node.index()] {
        Some((first, second)) if option == first => second,
        Some((first, second)) if option == second => first,
        _ => option,
    };
    instance.node(node).edges().iter().all(|&edge| {
        let edge = instance.edge(edge);
        let matrix = instance.matrix(edge.matrix());
        let costs = matrix.costs();
        let cols = matrix.cols();
        if edge.first() == node {
            let neighbour = edge.second();
            (0..cols).all(|col| costs[option * cols + col] == costs[other * cols + image(neighbour, col)])
        } else {
            let neighbour = edge.first();
            (0..matrix.rows()).all(|row| costs[row * cols + option] == costs[image(neighbour, row) * cols + other])
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const INF: i64 = i64::MAX;

    /// K4 whose nodes spill at option 0 and take one of three registers at
    /// options 1 to 3, with the unary costs `unary` and an edge between
    /// nodes 0 and 1 of `matrix`, and of equal registers forbidden elsewhere;
    /// with `outside`, a fifth node of two options joined to node 0 by that
    /// matrix.
    fn registers(unary: [[i64; 4]; 4], matrix: [i64; 16], outside: Option<[i64; 8]>) -> Instance<i64> {
        let mut builder = Instance::builder();
        let nodes: Vec<NodeId> = unary
            .iter()
            .map(|costs| builder.add_node(costs.to_vec()).unwrap())
            .collect();
        let differ: Vec<i64> = (0..16)
            .map(|entry| {
                let (row, col) = (entry / 4, entry % 4);
                if row > 0 && row == col { INF } else { 0 }
            })
            .collect();
        let differ = builder.add_matrix(4, 4, differ).unwrap();
        let first = builder.add_matrix(4, 4, matrix.to_vec()).unwrap();
        for (index, &node) in nodes.iter().enumerate() {
            for &other in &nodes[index + 1..] {
                let matrix = if (node, other) == (nodes[0], nodes[1]) {
                    first
                } else {
                    differ
                };
                builder.add_edge(node, other, matrix).unwrap();
            }
        }
        if let Some(costs) = outside {
            let node = builder.add_node(vec![0, 0]).unwrap();
            let matrix = builder.add_matrix(4, 2, costs.to_vec()).unwrap();
            builder.add_edge(nodes[0], node, matrix).unwrap();
        }
        builder.build().unwrap()
    }

    const FREE: [[i64; 4]; 4] = [[1, 0, 0, 0]; 4];
    const DIFFER: [i64; 16] = [0, 0, 0, 0, 0, INF, 0, 0, 0, 0, INF, 0, 0, 0, 0, INF];

    /// The partners of each option at node 0 of `instance` under
    /// `assumptions`, after `path`.
    fn partners_at_node_0(instance: &Instance<i64>, assumptions: &[Decision], path: &[Decision]) -> Vec<Vec<usize>> {
        let node = NodeId::new(0);
        let mut classes = RegisterClasses::find(instance, assumptions);
        (0..instance.domain_size(node))
            .map(|option| classes.unassigned_partners(instance, path, node, option))
            .collect()
    }

    fn assign(node: usize, option: usize) -> Decision {
        Decision::Assign {
            node: NodeId::new(node),
            option,
        }
    }

    fn remove(node: usize, option: usize) -> Decision {
        Decision::Remove {
            node: NodeId::new(node),
            option,
        }
    }

    #[test]
    fn the_registers_of_a_clique_form_one_class() {
        let instance = registers(FREE, DIFFER, None);
        assert_eq!(
            partners_at_node_0(&instance, &[], &[]),
            [vec![], vec![2, 3], vec![1, 3], vec![1, 2]]
        );
        let mut classes = RegisterClasses::find(&instance, &[]);
        assert_eq!(
            classes.summary().classes,
            0,
            "no group is classified before the first call"
        );
        classes.unassigned_partners(&instance, &[], NodeId::new(2), 3);
        let summary = classes.summary();
        assert_eq!((summary.classes, summary.fragments, summary.largest), (1, 3, 3));
    }

    #[test]
    fn a_differing_cost_splits_a_class() {
        let mut unary = FREE;
        unary[1][2] = 1;
        let mut inside = DIFFER;
        inside[2] = 1;
        let outside = [0, 0, 0, 0, 1, 0, 0, 0];
        for instance in [
            registers(unary, DIFFER, None),
            registers(FREE, inside, None),
            registers(FREE, DIFFER, Some(outside)),
        ] {
            assert_eq!(
                partners_at_node_0(&instance, &[], &[]),
                [vec![], vec![3], vec![], vec![1]]
            );
        }
        // Costs that every register shares keep the class.
        let outside = [5, 0, 1, 1, 1, 1, 1, 1];
        assert_eq!(
            partners_at_node_0(&registers(FREE, DIFFER, Some(outside)), &[], &[]),
            [vec![], vec![2, 3], vec![1, 3], vec![1, 2]]
        );
    }

    #[test]
    fn an_assumption_leaves_its_fragment_out() {
        let instance = registers(FREE, DIFFER, None);
        for assumption in [remove(1, 2), assign(1, 2)] {
            assert_eq!(
                partners_at_node_0(&instance, &[assumption], &[]),
                [vec![], vec![3], vec![], vec![1]]
            );
        }
        // The spill options swap with nothing, so an assumption on one
        // leaves the class whole.
        assert_eq!(
            partners_at_node_0(&instance, &[assign(3, 0)], &[]),
            [vec![], vec![2, 3], vec![1, 3], vec![1, 2]]
        );
    }

    #[test]
    fn an_assignment_on_the_path_leaves_its_fragment_out() {
        let instance = registers(FREE, DIFFER, None);
        assert_eq!(
            partners_at_node_0(&instance, &[], &[assign(1, 2)]),
            [vec![], vec![3], vec![], vec![1]]
        );
        // Neither a removal nor a spill moves under a swap of registers.
        assert_eq!(
            partners_at_node_0(&instance, &[], &[remove(1, 2), assign(2, 0)]),
            [vec![], vec![2, 3], vec![1, 3], vec![1, 2]]
        );
    }
}
