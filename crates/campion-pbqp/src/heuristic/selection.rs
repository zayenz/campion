//! The rules that choose the node of an RN step, which exact search also uses
//! as variable orderings.
//!
//! A rule reads the working graph and picks one of the candidates it is given.
//! It never depends on the order of the candidates: ties go to the lowest id.

use std::cmp::Ordering;

use campion_core::Cost;

use crate::model::NodeId;
use crate::working::{Observer, WorkingGraph};

/// Chooses the next node among candidates.
pub(crate) trait NodeSelection {
    /// Returns the candidate the rule prefers, the lowest id on a tie, or
    /// `None` if there are no candidates.
    fn select<C: Cost, Obs: Observer<C>>(
        &self,
        graph: &WorkingGraph<'_, C, Obs>,
        candidates: impl Iterator<Item = NodeId>,
    ) -> Option<NodeId>;
}

/// LLVM's rule: the lowest conservatively allocatable candidate if there is
/// one, and otherwise the candidate with the lowest spill cost, then the
/// lowest degree.
///
/// LLVM compares spill cost and degree lexicographically, although its source
/// comment speaks of a ratio. Spill cost is the reparametrised unary cost of
/// option 0, or ∞ once option 0 is removed. See
/// [`is_conservatively_allocatable`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct LlvmRule;

/// The candidate with the lowest spill cost per live edge, as
/// [`LlvmRule`] measures spill cost, without preferring conservatively
/// allocatable nodes.
///
/// A candidate without live edges counts as having one. The rule compares
/// a·deg(b) with b·deg(a), because [`Cost`] has no division; an i64 product
/// that overflows saturates to ∞ and then ties with ∞, so with such costs the
/// rule may miss the lowest ratio. Those ties are not transitive, so the rule
/// scans the candidates in id order, which keeps its choice independent of
/// their order.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RatioRule;

/// The candidate with the most live edges.
#[derive(Debug, Clone, Copy)]
pub(crate) struct MaxDegreeRule;

impl NodeSelection for LlvmRule {
    fn select<C: Cost, Obs: Observer<C>>(
        &self,
        graph: &WorkingGraph<'_, C, Obs>,
        candidates: impl Iterator<Item = NodeId>,
    ) -> Option<NodeId> {
        least_by_key(candidates, |node| {
            if is_conservatively_allocatable(graph, node) {
                LlvmKey::Allocatable
            } else {
                LlvmKey::Spill {
                    cost: spill_cost(graph, node),
                    degree: graph.degree(node),
                }
            }
        })
    }
}

impl NodeSelection for RatioRule {
    fn select<C: Cost, Obs: Observer<C>>(
        &self,
        graph: &WorkingGraph<'_, C, Obs>,
        candidates: impl Iterator<Item = NodeId>,
    ) -> Option<NodeId> {
        let mut candidates: Vec<NodeId> = candidates.collect();
        candidates.sort_unstable();
        least_by_key(candidates.into_iter(), |node| SpillRatio {
            cost: spill_cost(graph, node),
            degree: graph.degree(node).max(1),
        })
    }
}

impl NodeSelection for MaxDegreeRule {
    fn select<C: Cost, Obs: Observer<C>>(
        &self,
        graph: &WorkingGraph<'_, C, Obs>,
        candidates: impl Iterator<Item = NodeId>,
    ) -> Option<NodeId> {
        least_by_key(candidates, |node| std::cmp::Reverse(graph.degree(node)))
    }
}

/// How [`LlvmRule`] ranks a candidate: every conservatively allocatable
/// candidate first, then the others by spill cost and degree.
#[derive(Debug, PartialEq, PartialOrd)]
enum LlvmKey<C> {
    Allocatable,
    Spill { cost: C, degree: usize },
}

/// How [`RatioRule`] ranks a candidate: `cost / degree`, with a positive
/// degree.
#[derive(Debug)]
struct SpillRatio<C> {
    cost: C,
    degree: usize,
}

impl<C: Cost> PartialEq for SpillRatio<C> {
    fn eq(&self, other: &Self) -> bool {
        self.partial_cmp(other) == Some(Ordering::Equal)
    }
}

impl<C: Cost> PartialOrd for SpillRatio<C> {
    /// Spill costs are non-negative and degrees positive, so comparing the
    /// cross products orders the ratios. A lexicographic cost times a degree
    /// can leave `i64` within the range rule, so its cross products are
    /// compared exactly, component by component in `i128`.
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        let (Some(left), Some(right)) = (self.cost.components(), other.cost.components()) else {
            return times(self.cost.clone(), other.degree).partial_cmp(&times(other.cost.clone(), self.degree));
        };
        let ordering = match (self.cost.is_infinite(), other.cost.is_infinite()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            (false, false) => {
                let width = left.len().max(right.len());
                scaled(left, other.degree, width).cmp(scaled(right, self.degree, width))
            }
        };
        Some(ordering)
    }
}

/// Returns each of `width` components times `factor`, exactly: a component is
/// below 2⁶³ in magnitude and `factor` below 2⁶⁴, so the product fits `i128`.
/// The components that a widthless cost lacks are zero.
fn scaled(components: &[i64], factor: usize, width: usize) -> impl Iterator<Item = i128> + '_ {
    components
        .iter()
        .chain(std::iter::repeat(&0))
        .take(width)
        .map(move |&component| i128::from(component) * factor as i128)
}

/// Returns `cost` added to itself `count` times, by doubling, which saturates
/// as [`Cost::plus`] does.
fn times<C: Cost>(cost: C, count: usize) -> C {
    let (mut product, mut power, mut count) = (C::ZERO, cost, count);
    while count > 0 {
        if count & 1 == 1 {
            product = product.plus(power.clone());
        }
        power = power.clone().plus(power);
        count >>= 1;
    }
    product
}

/// Returns the candidate with the least key, the lowest id among equal keys.
fn least_by_key<K: PartialOrd>(candidates: impl Iterator<Item = NodeId>, key: impl Fn(NodeId) -> K) -> Option<NodeId> {
    let mut best: Option<(NodeId, K)> = None;
    for node in candidates {
        let node_key = key(node);
        let is_better = best
            .as_ref()
            .is_none_or(|(best_node, best_key)| node_key < *best_key || (node_key == *best_key && node < *best_node));
        if is_better {
            best = Some((node, node_key));
        }
    }
    best.map(|(node, _)| node)
}

/// Returns the reparametrised unary cost of option 0 at `node`, the cost of
/// spilling in register allocation, or ∞ if option 0 is removed.
fn spill_cost<C: Cost, Obs: Observer<C>>(graph: &WorkingGraph<'_, C, Obs>, node: NodeId) -> C {
    if graph.domain(node).contains(0) {
        graph.unary_cost(node, 0)
    } else {
        C::INFINITY
    }
}

/// Returns whether `node` is conservatively allocatable, LLVM's test that
/// some live option other than 0 stays finite whatever its neighbours choose
/// among their options other than 0.
///
/// Each live edge denies at most its [`denied_options`] options of the node,
/// so that holds if their sum is below the number of live options other than
/// 0, or if some such option is forbidden by no live edge, in none of its
/// [`unsafe_options`]. Only live options count, so the test stays sound after
/// options are removed, and it is LLVM's while none are.
///
/// Each part stops at the edge that settles it, because finding the metadata
/// of the remaining edges is most of the cost of the test on large graphs.
///
/// [`denied_options`]: WorkingGraph::denied_options
/// [`unsafe_options`]: WorkingGraph::unsafe_options
fn is_conservatively_allocatable<C: Cost, Obs: Observer<C>>(graph: &WorkingGraph<'_, C, Obs>, node: NodeId) -> bool {
    let mut safe_options = graph.domain(node).clone();
    if safe_options.len() > 0 {
        safe_options.remove(0);
    }
    let mut undenied = safe_options.count();
    for &entry in graph.adjacent(node) {
        if undenied == 0 {
            break;
        }
        undenied = undenied.saturating_sub(graph.denied_options(entry));
    }
    if undenied > 0 {
        return true;
    }
    for &entry in graph.adjacent(node) {
        if safe_options.count() == 0 {
            return false;
        }
        safe_options.subtract(graph.unsafe_options(entry));
    }
    safe_options.count() > 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Instance;

    const INF: i64 = i64::MAX;

    /// Two register options, 1 and 2, that interfering nodes cannot share.
    /// Option 0 is the spill option, which interferes with nothing.
    const INTERFERENCE: [i64; 9] = [0, 0, 0, 0, INF, 0, 0, 0, INF];

    /// Builds nodes with three options and the given unary costs, joined by
    /// the given edges, each a node pair and the matrix's costs row by row.
    fn build(unary: &[[i64; 3]], edges: &[(usize, usize, [i64; 9])]) -> Instance<i64> {
        let mut builder = Instance::builder();
        let nodes: Vec<NodeId> = unary
            .iter()
            .map(|costs| builder.add_node(costs.to_vec()).unwrap())
            .collect();
        for &(from, to, costs) in edges {
            let matrix = builder.add_matrix(3, 3, costs.to_vec()).unwrap();
            builder.add_edge(nodes[from], nodes[to], matrix).unwrap();
        }
        builder.build().unwrap()
    }

    /// Returns the node that `rule` picks among `candidates`.
    fn pick(rule: impl NodeSelection, instance: &Instance<i64>, candidates: &[usize]) -> usize {
        let graph = WorkingGraph::new(instance);
        let candidates = candidates.iter().map(|&index| NodeId::new(index));
        rule.select(&graph, candidates).unwrap().index()
    }

    /// Node 0 spills cheaply but interferes with three nodes, so it has two
    /// registers and three neighbours that may take them. Node 1 spills
    /// expensively and interferes only with node 5, so a register is always
    /// left for it.
    #[test]
    fn llvm_prefers_an_allocatable_node_to_a_cheap_spill() {
        let edges = [
            (0, 2, INTERFERENCE),
            (0, 3, INTERFERENCE),
            (0, 4, INTERFERENCE),
            (1, 5, INTERFERENCE),
        ];
        let instance = build(&[[1, 0, 0], [5, 0, 0], [0; 3], [0; 3], [0; 3], [0; 3]], &edges);

        assert_eq!(pick(LlvmRule, &instance, &[0, 1]), 1);
        assert_eq!(pick(RatioRule, &instance, &[0, 1]), 0);
        assert_eq!(pick(MaxDegreeRule, &instance, &[0, 1]), 0);
    }

    /// Node 1's two edges each deny it one register, as many as it has, but
    /// only ever register 1, so register 2 is always left for it. Once an
    /// edge can also deny register 2, node 1 is no longer allocatable and the
    /// cheaper spill of node 0 wins.
    #[test]
    fn llvm_counts_a_register_that_no_edge_denies_as_allocatable() {
        let deny_one = [0, 0, 0, 0, INF, INF, 0, 0, 0];
        let deny_both = [0, 0, 0, 0, INF, 0, 0, 0, INF];
        let unary = [[1, 0, 0], [5, 0, 0], [0; 3], [0; 3], [0; 3], [0; 3], [0; 3]];
        let to_node_zero = [(0, 4, INTERFERENCE), (0, 5, INTERFERENCE), (0, 6, INTERFERENCE)];
        let with_node_one = |second| [to_node_zero.as_slice(), &[(1, 2, deny_one), (1, 3, second)]].concat();

        assert_eq!(pick(LlvmRule, &build(&unary, &with_node_one(deny_one)), &[0, 1]), 1);
        assert_eq!(pick(LlvmRule, &build(&unary, &with_node_one(deny_both)), &[0, 1]), 0);
    }

    /// Neither node is allocatable and both spill at the same cost. LLVM
    /// then takes the lower degree, while the ratio and max-degree rules take
    /// the higher one.
    #[test]
    fn llvm_breaks_a_spill_cost_tie_by_the_lower_degree() {
        let to_node_zero = [2, 3, 4, 5].map(|other| (0, other, INTERFERENCE));
        let to_node_one = [2, 3, 4].map(|other| (1, other, INTERFERENCE));
        let edges = [to_node_zero.as_slice(), &to_node_one].concat();
        let instance = build(&[[2, 0, 0], [2, 0, 0], [0; 3], [0; 3], [0; 3], [0; 3]], &edges);

        assert_eq!(pick(LlvmRule, &instance, &[0, 1]), 1);
        assert_eq!(pick(RatioRule, &instance, &[0, 1]), 0);
        assert_eq!(pick(MaxDegreeRule, &instance, &[0, 1]), 0);
    }

    /// The cross products of nodes 0 and 1 both saturate and tie, although
    /// node 1's ratio is lower, while node 2 beats node 0 but ties with node
    /// 1. Scanning in id order gives the same choice in either order.
    #[test]
    fn ratio_choice_ignores_candidate_order_when_products_saturate() {
        const HIGH: i64 = 3_689_348_814_741_910_322;
        const LOW: i64 = 922_337_203_685_477_581;
        let zero = [0; 9];
        let to_node_zero = (3..6).map(|other| (0, other, zero));
        let to_nodes_one_and_two = (3..13).flat_map(|other| [(1, other, zero), (2, other, zero)]);
        let edges: Vec<_> = to_node_zero.chain(to_nodes_one_and_two).collect();
        let mut unary = vec![[HIGH, 0, 0], [HIGH, 0, 0], [LOW, 0, 0]];
        unary.resize(13, [0; 3]);
        let instance = build(&unary, &edges);

        assert_eq!(pick(RatioRule, &instance, &[0, 1, 2]), 2);
        assert_eq!(pick(RatioRule, &instance, &[2, 1, 0]), 2);
    }

    #[test]
    fn ties_go_to_the_lowest_id_in_any_candidate_order() {
        let instance = build(&[[0; 3], [0; 3], [0; 3]], &[]);
        for candidates in [[0, 1, 2], [2, 1, 0]] {
            assert_eq!(pick(LlvmRule, &instance, &candidates), 0);
            assert_eq!(pick(RatioRule, &instance, &candidates), 0);
            assert_eq!(pick(MaxDegreeRule, &instance, &candidates), 0);
        }
    }

    #[test]
    fn lexicographic_ratios_compare_exactly_beyond_i64() {
        use campion_core::Lex;

        let ratio = |cost: [i64; 2], degree| SpillRatio {
            cost: Lex::new(cost),
            degree,
        };
        let large = [0, 1 << 47];
        assert!(ratio(large, 1 << 16) < ratio(large, 1 << 15));
        assert!(ratio([1, -5], 1 << 20) > ratio(large, 1));
        assert!(ratio([i64::MAX, 0], 1 << 20) > ratio(large, 1));
        assert_eq!(ratio(large, 2), ratio([0, 1 << 46], 1));
    }

    #[test]
    fn a_widthless_zero_ties_with_a_wide_zero() {
        use campion_core::HeapLex;

        let ratio = |cost, degree| SpillRatio { cost, degree };
        assert_eq!(ratio(HeapLex::ZERO, 1), ratio(HeapLex::new(vec![0, 0]), 2));
        assert!(ratio(HeapLex::ZERO, 1) < ratio(HeapLex::new(vec![0, 1]), 2));
    }
}
