//! Certificates of improving-substitution pruning, and their check.
//!
//! A [`SubstitutionCertificate`] proves that no assignment of least cost
//! within the root's live options uses an option that
//! [`substitution`](crate::search::substitution) removed. It holds the root
//! certificate just before the pass, the nodes N of the residual problem R,
//! the test labelling y, the substituted sets Y, the factor K of the
//! difference instance, if any, and the certificate of that instance's dual.
//!
//! [`SubstitutionCertificate::check`] reads only the instance and the
//! certificate, and sums in i128. It confirms, in turn:
//!
//! 1. **The root.** The root certificate checks and has no cliques. Its
//!    reparametrisation gives, for every assignment x within its live
//!    options, K·cost(x) = bound + Σ c̃ᵤ(xᵤ) + Σ C̃ᵤᵥ(xᵤ, xᵥ) over every node
//!    and every node pair, with each term non-negative.
//! 2. **The eliminated region.** A pair whose live entries are all 0
//!    contributes nothing and is dropped. The other nodes W form components
//!    over the remaining pairs. A component with no pair to N adds a
//!    constant to every assignment, which no choice in N changes. A component
//!    with pairs to N must be a tree with exactly one such pair, and the
//!    tree's costs must be able to reach 0 below every live option of its N
//!    endpoint: a live option of the W endpoint and, below it, of each W
//!    node, each with c̃ of 0 and a C̃ of 0 to its parent's. All the terms
//!    are non-negative, so a yes/no recursion over the tree decides it
//!    exactly, without marginalising costs. The reductions that search runs
//!    (R0, RI and RE) leave such a region; RII and RM do not run under
//!    improving substitutions. Then the least cost of an assignment that
//!    extends x of N is (bound + E_R(x))/K plus a constant, so an option in
//!    no optimum of R is in no optimum of the instance.
//! 3. **R.** R's costs fit in i64 and its live unary costs are finite, as
//!    the solver read them.
//! 4. **The map.** Each yᵤ is live and outside Yᵤ, Yᵤ holds only live
//!    options, and no pair of finite C̃ maps to an ∞ pair.
//! 5. **ḡ ≤ g.** It rebuilds ḡ as the solver did, then checks every entry of
//!    ḡ's tables against g, computed afresh in i128: ḡᵤ(i) ≤ c̃ᵤ(i) −
//!    c̃ᵤ(pᵤ(i)), and ḡᵤᵥ(i, j) ≤ C̃ᵤᵥ(i, j) − C̃ᵤᵥ(pᵤ(i), pᵥ(j)) wherever
//!    C̃ᵤᵥ(i, j) is finite, with an absent table as 0. So E_ḡ(x) ≤ E_R(x) −
//!    E_R(p(x)) for every x of finite E_R, and soundness does not rest on
//!    the construction of ḡ.
//! 6. **The dual.** The dual certificate checks against ḡ scaled by K and
//!    keeps every option live. With B its bound plus the scaled instance's
//!    offset, K·E_ḡ(x) is B plus the reparametrised costs of x, each
//!    non-negative. For every option i ∈ Yᵤ, either B + c̃ᵤ(i) > 0, or
//!    B ≥ 0 and i is not active: arc consistency on the options and pairs
//!    of zero reparametrised cost ([`zero_closure`]) removes it. An
//!    assignment of cost B has only zero terms, so it uses only active
//!    options. Either way K·E_ḡ(x) > 0 for every x that uses an option of
//!    Y. So E_R(p(x)) < E_R(x): p is strictly improving, and no optimum of
//!    R uses Y.

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use campion_core::Cost;

use super::{Certificate, Pair, Rejection, SummedMatrix, summed_matrices};
use crate::bitset::Bitset;
use crate::model::{Instance, NodeId};
use crate::search::residual::{Residual, ResidualEdge};
use crate::search::substitution::scaled_difference;

/// What proves the removals of one run of improving-substitution pruning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SubstitutionCertificate {
    /// The root certificate just before the pass.
    pub(crate) base: Certificate,
    /// N, the nodes that no reduction eliminated.
    pub(crate) nodes: Bitset,
    /// yᵤ, one option per node of N, in id order.
    pub(crate) test: Vec<usize>,
    /// Yᵤ, the options removed, one set per node of N, in id order.
    pub(crate) substituted: Vec<Bitset>,
    /// The certificate of the dual of ḡ scaled by `scale`, of that
    /// instance's own tables.
    pub(crate) dual: Certificate,
    /// K, if the dual is of ḡ scaled by it.
    pub(crate) scale: Option<NonZeroU32>,
}

/// Why a substitution certificate does not prove its removals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SubstitutionRejection {
    /// The root certificate does not check.
    Base(Rejection),
    /// The fields do not match the instance or each other, or the root
    /// certificate has cliques.
    Shape,
    /// A component of the eliminated nodes is not a tree joined to N by one
    /// pair, or its costs cannot reach 0 below some option of N.
    Region,
    /// A cost of R does not fit in i64, or a live unary cost of R is ∞.
    Range,
    /// The map sends a pair of finite cost to an ∞ pair.
    Closure,
    /// ḡ cannot be built or scaled, or an entry of ḡ exceeds g.
    Difference,
    /// The dual certificate does not check, has cliques, keeps an option
    /// out, or is of a scaled instance.
    Dual(Rejection),
    /// The dual does not prove that an option of Y makes ḡ positive.
    NotImproving { node: NodeId, option: usize },
}

impl SubstitutionCertificate {
    /// Checks that the certificate proves that no assignment of least cost
    /// within the root certificate's live options uses an option of Y, as
    /// the [module documentation](self) describes.
    pub(crate) fn check(&self, instance: &Instance<i64>) -> Result<(), SubstitutionRejection> {
        let base = &self.base;
        base.check(instance).map_err(SubstitutionRejection::Base)?;
        if !base.cliques.is_empty() || self.nodes.len() != instance.node_count() {
            return Err(SubstitutionRejection::Shape);
        }
        let matrices = summed_matrices(instance, base.scale);
        let deltas = base
            .deltas_by_pair(instance, &matrices)
            .expect("the root certificate checked");
        let unary = base.reparametrised_unary(instance, &deltas);
        let pairs = live_pairs(base, &matrices, &deltas);
        self.check_region(&unary, &pairs)?;
        let residual = self.residual(&unary, &pairs)?;
        let (test, substituted) = self.compressed(&residual)?;
        if !residual.unsafe_options(&test, &substituted).is_empty() {
            return Err(SubstitutionRejection::Closure);
        }
        let difference = residual
            .reduced_difference(&test, &substituted)
            .map_err(|_| SubstitutionRejection::Difference)?;
        check_below_difference(&residual, &test, &substituted, &difference)?;
        let scaled = match self.scale {
            Some(scale) => scaled_difference(&difference, scale).ok_or(SubstitutionRejection::Difference)?,
            None => difference,
        };
        self.check_dual(&residual, &substituted, &scaled)
    }

    /// Checks the components of the nodes outside N (step 2).
    fn check_region(
        &self,
        unary: &[Vec<Option<i128>>],
        pairs: &BTreeMap<Pair, SummedMatrix>,
    ) -> Result<(), SubstitutionRejection> {
        let domains = &self.base.domains;
        let count = domains.len();
        let mut neighbours: Vec<Vec<NodeId>> = vec![Vec::new(); count];
        for &(first, second) in pairs.keys() {
            neighbours[first.index()].push(second);
            neighbours[second.index()].push(first);
        }
        let is_eliminated = |node: NodeId| !self.nodes.contains(node.index());
        let mut is_seen = vec![false; count];
        for start in (0..count).map(NodeId::new).filter(|&node| is_eliminated(node)) {
            if is_seen[start.index()] {
                continue;
            }
            // The component, its pairs within W, and its pairs to N.
            let mut component = vec![start];
            is_seen[start.index()] = true;
            let (mut inner, mut attachments) = (0, Vec::new());
            let mut next = 0;
            while let Some(&node) = component.get(next) {
                next += 1;
                for &neighbour in &neighbours[node.index()] {
                    if !is_eliminated(neighbour) {
                        attachments.push((neighbour, node));
                    } else {
                        inner += 1;
                        if !is_seen[neighbour.index()] {
                            is_seen[neighbour.index()] = true;
                            component.push(neighbour);
                        }
                    }
                }
            }
            let [(attached, root)] = attachments[..] else {
                if attachments.is_empty() {
                    continue;
                }
                return Err(SubstitutionRejection::Region);
            };
            // Each inner pair was counted from both ends.
            if inner != 2 * (component.len() - 1) {
                return Err(SubstitutionRejection::Region);
            }
            // Breadth first from the root, so children come after parents.
            let mut order = vec![(root, None)];
            let mut next = 0;
            while let Some(&(node, parent)) = order.get(next) {
                next += 1;
                let children = neighbours[node.index()]
                    .iter()
                    .filter(|&&neighbour| is_eliminated(neighbour) && Some(neighbour) != parent);
                order.extend(children.map(|&child| (child, Some(node))));
            }
            // The options of each node whose subtree can reach 0.
            let mut reaches_zero: Vec<Option<Bitset>> = vec![None; count];
            for &(node, parent) in order.iter().rev() {
                let mut options = Bitset::new(domains[node.index()].len());
                for option in domains[node.index()].iter() {
                    let children = neighbours[node.index()]
                        .iter()
                        .filter(|&&child| is_eliminated(child) && Some(child) != parent);
                    let is_zero = unary[node.index()][option] == Some(0)
                        && children
                            .clone()
                            .all(|&child| has_zero_partner(pairs, (node, option), child, &reaches_zero));
                    if is_zero {
                        options.insert(option);
                    }
                }
                reaches_zero[node.index()] = Some(options);
            }
            let is_attached = domains[attached.index()]
                .iter()
                .all(|option| has_zero_partner(pairs, (attached, option), root, &reaches_zero));
            if !is_attached {
                return Err(SubstitutionRejection::Region);
            }
        }
        Ok(())
    }

    /// Returns R in i64, as the solver reads it (step 3).
    fn residual(
        &self,
        unary: &[Vec<Option<i128>>],
        pairs: &BTreeMap<Pair, SummedMatrix>,
    ) -> Result<Residual<i64>, SubstitutionRejection> {
        let domains = &self.base.domains;
        let nodes: Vec<NodeId> = self.nodes.iter().map(NodeId::new).collect();
        let mut positions = vec![usize::MAX; domains.len()];
        for (position, node) in nodes.iter().enumerate() {
            positions[node.index()] = position;
        }
        let options: Vec<Vec<usize>> = nodes
            .iter()
            .map(|node| domains[node.index()].iter().collect())
            .collect();
        let unary = nodes
            .iter()
            .zip(&options)
            .map(|(node, options)| {
                options
                    .iter()
                    .map(|&option| {
                        unary[node.index()][option]
                            .and_then(to_finite)
                            .ok_or(SubstitutionRejection::Range)
                    })
                    .collect::<Result<Vec<i64>, _>>()
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut edges = Vec::new();
        for (&(first, second), matrix) in pairs {
            if !(self.nodes.contains(first.index()) && self.nodes.contains(second.index())) {
                continue;
            }
            let (first, second) = (positions[first.index()], positions[second.index()]);
            let costs = options[first]
                .iter()
                .flat_map(|&row| options[second].iter().map(move |&col| (row, col)))
                .map(|(row, col)| match matrix.costs[row * matrix.cols + col] {
                    None => Ok(i64::INFINITY),
                    Some(cost) => to_finite(cost).ok_or(SubstitutionRejection::Range),
                })
                .collect::<Result<Vec<i64>, _>>()?;
            edges.push(ResidualEdge { first, second, costs });
        }
        Ok(Residual {
            nodes,
            options,
            unary,
            edges,
        })
    }

    /// Returns y and Y numbered as R numbers options, after checking that
    /// each yᵤ is live and outside Yᵤ and that Y holds only live options
    /// (step 4).
    fn compressed(&self, residual: &Residual<i64>) -> Result<(Vec<usize>, Vec<Bitset>), SubstitutionRejection> {
        let count = residual.nodes.len();
        if self.test.len() != count || self.substituted.len() != count {
            return Err(SubstitutionRejection::Shape);
        }
        let mut test = Vec::with_capacity(count);
        let mut substituted = Vec::with_capacity(count);
        for (position, options) in residual.options.iter().enumerate() {
            let set = &self.substituted[position];
            let index_of = |option: usize| options.binary_search(&option).ok();
            let target = index_of(self.test[position]).ok_or(SubstitutionRejection::Shape)?;
            let domain = self.base.domains[residual.nodes[position].index()].len();
            if set.len() != domain || set.contains(self.test[position]) {
                return Err(SubstitutionRejection::Shape);
            }
            let mut compressed = Bitset::new(options.len());
            for option in set.iter() {
                compressed.insert(index_of(option).ok_or(SubstitutionRejection::Shape)?);
            }
            test.push(target);
            substituted.push(compressed);
        }
        Ok((test, substituted))
    }

    /// Checks the dual of the scaled ḡ, `difference` (step 6).
    fn check_dual(
        &self,
        residual: &Residual<i64>,
        substituted: &[Bitset],
        difference: &Instance<i64>,
    ) -> Result<(), SubstitutionRejection> {
        let dual = &self.dual;
        dual.check(difference).map_err(SubstitutionRejection::Dual)?;
        let is_whole = dual.domains.iter().all(|domain| domain.count() == domain.len());
        if dual.scale != NonZeroU32::MIN || !dual.cliques.is_empty() || !is_whole {
            return Err(SubstitutionRejection::Shape);
        }
        let matrices = summed_matrices(difference, dual.scale);
        let deltas = dual
            .deltas_by_pair(difference, &matrices)
            .expect("the dual certificate checked");
        let unary = dual.reparametrised_unary(difference, &deltas);
        let floor = i128::from(dual.bound) + i128::from(difference.offset());
        let zeros = unary
            .iter()
            .map(|costs| {
                let mut zeros = Bitset::new(costs.len());
                (0..costs.len())
                    .filter(|&option| costs[option] == Some(0))
                    .for_each(|option| zeros.insert(option));
                zeros
            })
            .collect();
        let pairs = live_pairs(dual, &matrices, &deltas);
        let matrices: Vec<&SummedMatrix> = pairs.values().collect();
        let ends: Vec<(usize, usize)> = pairs
            .keys()
            .map(|&(first, second)| (first.index(), second.index()))
            .collect();
        let active = zero_closure(zeros, &ends, |index, row, col| {
            matrices[index].costs[row * matrices[index].cols + col] == Some(0)
        });
        for (position, set) in substituted.iter().enumerate() {
            for index in set.iter() {
                // An ∞ cost makes ḡ ∞, so positive.
                let is_positive = |cost: i128| floor + cost > 0 || (floor >= 0 && !active[position].contains(index));
                if !unary[position][index].is_none_or(is_positive) {
                    return Err(SubstitutionRejection::NotImproving {
                        node: residual.nodes[position],
                        option: residual.options[position][index],
                    });
                }
            }
        }
        Ok(())
    }
}

/// Returns, per node, the options that survive arc consistency on the
/// options and pairs of zero cost of a reparametrisation: `zeros` holds each
/// node's options of zero cost, `edges` the node pairs that have edges, and
/// `is_zero` says whether the pair of options `row` and `col` across the
/// edge at that index costs zero. An option survives while it costs zero and
/// each edge at its node joins it to a surviving option by a pair of zero
/// cost. An assignment whose every option and pair costs zero uses only
/// surviving options, so with c₀ plus the offset at least 0, an assignment
/// that uses any other option costs more than 0.
pub(crate) fn zero_closure(
    mut zeros: Vec<Bitset>,
    edges: &[(usize, usize)],
    is_zero: impl Fn(usize, usize, usize) -> bool,
) -> Vec<Bitset> {
    let mut is_changed = true;
    while is_changed {
        is_changed = false;
        for (index, &(first, second)) in edges.iter().enumerate() {
            for own in zeros[first].iter().collect::<Vec<_>>() {
                if !zeros[second].iter().any(|other| is_zero(index, own, other)) {
                    zeros[first].remove(own);
                    is_changed = true;
                }
            }
            for other in zeros[second].iter().collect::<Vec<_>>() {
                if !zeros[first].iter().any(|own| is_zero(index, own, other)) {
                    zeros[second].remove(other);
                    is_changed = true;
                }
            }
        }
    }
    zeros
}

/// Returns C̃ = K·ΣC − Δ − Δ of each node pair of `matrices` under `base`,
/// with `None` for ∞, leaving out the pairs whose entries over live options
/// are all 0.
fn live_pairs(
    base: &Certificate,
    matrices: &BTreeMap<Pair, SummedMatrix>,
    deltas: &BTreeMap<Pair, &[Vec<i64>; 2]>,
) -> BTreeMap<Pair, SummedMatrix> {
    let mut pairs = BTreeMap::new();
    for (pair, matrix) in matrices {
        let (first, second) = *pair;
        let delta = |side: usize, option: usize| deltas.get(pair).map_or(0, |deltas| i128::from(deltas[side][option]));
        let rows = base.domains[first.index()].len();
        let costs: Vec<Option<i128>> = (0..rows)
            .flat_map(|row| (0..matrix.cols).map(move |col| (row, col)))
            .map(|(row, col)| matrix.costs[row * matrix.cols + col].map(|cost| cost - delta(0, row) - delta(1, col)))
            .collect();
        let is_zero = base.domains[first.index()].iter().all(|row| {
            base.domains[second.index()]
                .iter()
                .all(|col| costs[row * matrix.cols + col] == Some(0))
        });
        if !is_zero {
            pairs.insert(
                *pair,
                SummedMatrix {
                    cols: matrix.cols,
                    costs,
                },
            );
        }
    }
    pairs
}

/// Returns C̃ between `own`, an option of a node, and `other` of another,
/// with `None` for ∞, and 0 for a pair that `pairs` leaves out.
fn pair_cost(pairs: &BTreeMap<Pair, SummedMatrix>, own: (NodeId, usize), other: (NodeId, usize)) -> Option<i128> {
    let (low, high) = if own.0 < other.0 { (own, other) } else { (other, own) };
    pairs
        .get(&(low.0, high.0))
        .map_or(Some(0), |matrix| matrix.costs[low.1 * matrix.cols + high.1])
}

/// Returns whether some option of `child` whose subtree can reach 0 has a C̃
/// of 0 with `own`.
fn has_zero_partner(
    pairs: &BTreeMap<Pair, SummedMatrix>,
    own: (NodeId, usize),
    child: NodeId,
    reaches_zero: &[Option<Bitset>],
) -> bool {
    let options = reaches_zero[child.index()].as_ref().expect("children come first");
    options
        .iter()
        .any(|option| pair_cost(pairs, own, (child, option)) == Some(0))
}

/// Returns `cost` as a finite i64, if it is one.
fn to_finite(cost: i128) -> Option<i64> {
    i64::try_from(cost).ok().filter(|cost| !cost.is_infinite())
}

/// Checks that every entry of the tables of `difference`, as built, is at
/// most the entry of g (step 5).
fn check_below_difference(
    residual: &Residual<i64>,
    test: &[usize],
    substituted: &[Bitset],
    difference: &Instance<i64>,
) -> Result<(), SubstitutionRejection> {
    let rejection = SubstitutionRejection::Difference;
    let image = |position: usize, index: usize| {
        if substituted[position].contains(index) {
            test[position]
        } else {
            index
        }
    };
    let wide = |cost: i64| (!cost.is_infinite()).then_some(i128::from(cost));
    if difference.node_count() != residual.nodes.len() {
        return Err(rejection);
    }
    for (position, node) in difference.nodes().iter().enumerate() {
        let costs = difference.vector(node.original_costs());
        let unary = &residual.unary[position];
        if costs.len() != unary.len() {
            return Err(rejection);
        }
        for (index, &cost) in costs.iter().enumerate() {
            let bound = i128::from(unary[index]) - i128::from(unary[image(position, index)]);
            if wide(cost).is_none_or(|cost| cost > bound) {
                return Err(rejection);
            }
        }
    }
    // ḡ of each pair, summed over its edges; a pair with none is 0.
    let mut tables: BTreeMap<(usize, usize), Vec<Option<i128>>> = BTreeMap::new();
    for edge in difference.edges() {
        let pair = (edge.first().index(), edge.second().index());
        let matrix = difference.matrix(edge.original_matrix());
        let table = tables
            .entry(pair)
            .or_insert_with(|| vec![Some(0); matrix.costs().len()]);
        for (sum, &cost) in table.iter_mut().zip(matrix.costs()) {
            *sum = sum.zip(wide(cost)).map(|(sum, cost)| sum + cost);
        }
    }
    let edges: BTreeMap<(usize, usize), &ResidualEdge<i64>> = residual
        .edges
        .iter()
        .map(|edge| ((edge.first, edge.second), edge))
        .collect();
    let pairs: Vec<(usize, usize)> = {
        let mut pairs: Vec<_> = tables.keys().chain(edges.keys()).copied().collect();
        pairs.sort_unstable();
        pairs.dedup();
        pairs
    };
    for (first, second) in pairs {
        let (rows, cols) = (residual.options[first].len(), residual.options[second].len());
        let table = tables.get(&(first, second));
        let edge = edges.get(&(first, second));
        for row in 0..rows {
            for col in 0..cols {
                let reduced = table.map_or(Some(0), |table| table[row * cols + col]);
                // g, with ∞ where C̃ is ∞, which bounds nothing.
                let bound = match edge {
                    None => Some(0),
                    Some(edge) => wide(edge.costs[row * cols + col]).map(|cost| {
                        let mapped = edge.costs[image(first, row) * cols + image(second, col)];
                        cost - i128::from(mapped)
                    }),
                };
                let Some(bound) = bound else {
                    continue;
                };
                if reduced.is_none_or(|reduced| reduced > bound) {
                    return Err(rejection);
                }
            }
        }
    }
    Ok(())
}
