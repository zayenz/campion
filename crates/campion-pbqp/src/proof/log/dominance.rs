//! The `red` step that removes an option by dead-end elimination, as the
//! [log's documentation](super) describes.
//!
//! DEE removes option b of node i, with witness a, when every completion
//! that b extends below the top costs no less with a. The proof derives
//! ¬P ∨ ¬x_ib by redundance-based strengthening, under
//! `strengthening_to_core`, with a witness ω that moves i from b to a and
//! keeps every other node's option:
//!
//! - x_ib ↦ 0 and x_ia ↦ 1;
//! - on each pair of i with a node outside the region below, y(a, t) ↦
//!   y(b, t) and y(b, t) ↦ 0, so every marginal still holds;
//! - the region: the nodes that RI folded into i, and into those, through
//!   any chain. Each takes its best response to its parent's new option, a
//!   constant, chosen bottom-up as RI chose its folded costs, and its pairs
//!   inside the region take the constant entry of the new options. A pair
//!   from a region node k to an outside node m, which RE disconnected, maps
//!   row img(k)'s y(img(k), u) to x_mu and its other rows to 0.
//!
//! VeriPB proves most goals itself: the marginals, clauses and definitions
//! that ω changes follow from the database and P ∧ x_ib by unit
//! propagation. When ω touches the objective, the subproof proves the
//! objective goal, f↾ω ≤ f, and the goal of each logged solution,
//! f↾ω ≤ cost − 1, in the same way: a `pol` adds to the negated goal
//! (with the solution's own constraint for a solution goal) multiples of
//! marginals and exactly-ones in the original costs, and a RUP over P ∧ x_ib,
//! the `pol` and the reasons of the false literals refutes it.
//!
//! - On each pair of i outside the region, row b's marginal times μ, the
//!   most that C(a, t) exceeds C(b, t) over b's open partners t: the live
//!   ones that b can take below the top.
//! - On the fold of k into p, k's column s times −w(s), with w(s) k's own
//!   cost plus what its subtree and separable pairs add, and p's row v
//!   times BR(v), the least C(v, s) + w(s). For p = i only row b.
//! - On a separable pair, which RE disconnected, its cost r(s) + q(u) over
//!   live options is split by line, and an outside node's exactly-one takes
//!   r(img(k)) out.
//!
//! The reparametrisation cancels in the difference, so the pol leaves
//! c(a) − c(b) + Σ μ + Σ (BR(a) − BR(b)), which DEE's test keeps at most 0.
//! A partner is open when c₀ plus the residuals of x_ib, x_jt and their
//! entry stays below the top, all as the kernel sees them. If b has no open
//! partner on some swapped pair, no `red` is needed: ¬P ∨ ¬x_ib follows by
//! RUP from row b's marginal and a helper or reason for each partner.
//! Before the step, a helper ¬P ∨ ¬x_ib ∨ ¬x_jt, from C, removes each live
//! partner t that b cannot take below the top and that the goals need
//! false; the helpers are deleted after it. The step's clause is in the core
//! and stays for the whole proof, since VeriPB checks a core deletion
//! against the whole core.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::iter;

use campion_proof::{ConstraintId, Image, Literal, Pol, ProofGoal};

use super::search::refutation;
use super::{State, checked, order_failure};
use crate::model::NodeId;
use crate::proof::encoding::Equality;
use crate::proof::{LoggedCost, ProofError, Variable};
use crate::search::Decision;

/// How the witness treats one pair of the region's nodes.
enum Role {
    /// A pair from i, at `side`, to a node outside the region.
    Swap { set: usize, side: usize },
    /// The fold of `child` into its parent.
    Fold { set: usize, child: NodeId },
    /// A pair that RE disconnected, between two region nodes, or from one at
    /// `side` to a node outside if `outer`. `costs` splits its costs over
    /// live options by side and option.
    Separable {
        set: usize,
        outer: Option<usize>,
        costs: [Vec<Option<i128>>; 2],
    },
}

/// A constraint that the certificate multiplies: the marginal of `option`
/// at `side` of the literal set `set`, or the exactly-one of `node`. A
/// positive multiplier takes its `at_least` constraint and a negative one
/// its `at_most`.
#[derive(Clone, Copy)]
enum Line {
    Marginal { set: usize, side: usize, option: usize },
    ExactlyOne { node: NodeId },
}

/// A map from each node's live options to a cost, `None` for a removed one.
type Costs = BTreeMap<NodeId, Vec<Option<i128>>>;

/// One dominance removal: `removed` of `node`, which `witness` replaces.
#[derive(Clone, Copy)]
struct Removal {
    node: NodeId,
    removed: usize,
    witness: usize,
}

/// A linear combination `Σ terms + constant >= degree` with the constraint
/// multiples that sum to it.
#[derive(Default)]
struct Combination {
    terms: BTreeMap<Variable, i128>,
    constant: i128,
    degree: i128,
    multiples: Vec<(ConstraintId, u128)>,
}

impl Combination {
    fn add(&mut self, variable: Variable, coefficient: i128) -> Result<(), ProofError> {
        let term = self.terms.entry(variable).or_default();
        *term = checked::add(*term, coefficient)?;
        Ok(())
    }
}

/// What a step knows of a variable under P ∧ x_ib.
enum Value {
    True,
    /// False by unit propagation over these constraints.
    False(Vec<ConstraintId>),
    Unknown,
}

impl<W: Write, C: LoggedCost> State<'_, W, C> {
    /// Logs the removal of `removed` of `node` by dead-end elimination with
    /// `witness`, under c₀ `constant` and the pruning top `top`, as the
    /// [module documentation](self) describes, and returns its clause.
    ///
    /// # Panics
    ///
    /// Panics if the certificate does not refute a goal, which DEE's test
    /// rules out.
    pub(super) fn log_dominance(
        &mut self,
        node: NodeId,
        removed: usize,
        witness: usize,
        constant: i128,
        top: C,
    ) -> Result<ConstraintId, ProofError> {
        let removal = Removal { node, removed, witness };
        let region = self.region(node);
        let members: BTreeSet<NodeId> = iter_with(node, &region).collect();
        let roles = self.pair_roles(removal, &region, &members)?;
        for role in &roles {
            if let Role::Swap { set, side } = *role
                && !self.has_open_partner(removal, set, constant, top)?
            {
                return self.log_closed(removal, set, side, top);
            }
        }
        let costs = self.subtree_costs(removal, &region, &roles)?;
        let images = self.images(removal, &region, &costs.0)?;
        let swaps = self.swap_multipliers(removal, &roles, constant, top)?;
        let helpers = self.write_helpers(removal, &roles, &swaps, constant, top)?;
        let mut lines = Vec::new();
        for (role, &mu) in roles.iter().zip(&swaps) {
            self.role_lines(removal, role, mu, &costs, &images, &mut lines)?;
        }
        for &(line, multiplier) in &lines {
            if let (Line::Marginal { set, .. }, true) = (line, multiplier != 0) {
                self.ensure_introduced(set)?;
            }
        }
        let witness = self.witness(removal, &region, &roles, &images);
        let combination = self.combination(&witness, &lines)?;
        let hints = self.refutation_hints(removal, &combination, &helpers)?;
        let clause_terms: Vec<(i128, Literal<Variable>)> = refutation(&self.path)
            .chain([(1, Literal::negative(option_variable(node, removed)))])
            .collect();
        let images = witness.iter().map(|&(variable, image, _)| (variable, image));
        let touches_objective = witness.iter().any(|&(_, _, cost)| cost != 0);
        let clause = if touches_objective {
            let negated = self.proof.begin_red(clause_terms, 1, images)?;
            let goals = iter::once((ProofGoal::Internal(2), None))
                .chain(self.solutions.iter().map(|&id| (ProofGoal::Constraint(id), Some(id))));
            for (goal, solution) in goals.collect::<Vec<_>>() {
                let negated_goal = self.proof.begin_proofgoal(goal)?;
                let first = iter::once((negated_goal, 1)).chain(solution.map(|id| (id, 1)));
                let sum = self
                    .proof
                    .pol(&Pol::sum(first.chain(combination.multiples.iter().copied())))?;
                let rup_hints = [negated, sum].into_iter().chain(hints.iter().copied());
                let contradiction = self
                    .proof
                    .rup_hinted(iter::empty::<(i128, Literal<Variable>)>(), 1, rup_hints)?;
                self.proof.end_proofgoal(contradiction)?;
            }
            self.proof.end_red()?
        } else {
            self.proof.red(clause_terms, 1, images)?
        };
        self.proof.delete(helpers.into_values())?;
        Ok(clause)
    }

    /// Logs the removal of b when b has no open partner on the swapped pair
    /// `set`, where i is at `side`: then ¬P ∨ ¬x_ib follows by RUP from
    /// row b's marginal, a helper for each live partner that b can take and
    /// the reasons of the dead ones, with no `red`.
    fn log_closed(&mut self, removal: Removal, set: usize, side: usize, top: C) -> Result<ConstraintId, ProofError> {
        let (partner, partners) = self.partner(set, removal.node);
        let taken: Vec<usize> = (0..partners)
            .filter(|&t| self.entry_cost(set, removal.node, removal.removed, t).is_some())
            .collect();
        let needed = taken
            .iter()
            .filter(|&&t| self.deaths.get(partner, t).is_none())
            .map(|&t| (set, side, partner, t))
            .collect();
        let helpers = self.write_helper_clauses(removal, needed, top)?;
        self.ensure_introduced(set)?;
        let layout = &self.encoding.layout;
        let mut hints = vec![self.introduced.marginal(layout, set, side, removal.removed).at_least];
        for t in taken {
            let reasons = match helpers.get(&(partner, t)) {
                Some(&helper) => vec![helper],
                None => match self.value(removal, &helpers, option_variable(partner, t)) {
                    Value::False(reasons) => reasons,
                    Value::True | Value::Unknown => panic!("a partner of the removed option without a helper is dead"),
                },
            };
            hints.extend(reasons);
            hints.push(self.introduced.marginal(layout, set, 1 - side, t).at_most);
        }
        let terms =
            refutation(&self.path).chain([(1, Literal::negative(option_variable(removal.node, removal.removed)))]);
        let clause = self.proof.rup_hinted(terms, 1, hints)?;
        self.proof.delete(helpers.into_values())?;
        Ok(clause)
    }

    /// Returns the nodes that RI folded into `node`, through any chain,
    /// parents first.
    fn region(&self, node: NodeId) -> Vec<NodeId> {
        let mut region = self.folds.children(node).to_vec();
        let mut next = 0;
        while next < region.len() {
            region.extend_from_slice(self.folds.children(region[next]));
            next += 1;
        }
        region
    }

    /// Returns the role of every pair of the region's nodes.
    fn pair_roles(
        &self,
        removal: Removal,
        region: &[NodeId],
        members: &BTreeSet<NodeId>,
    ) -> Result<Vec<Role>, ProofError> {
        let fold = |child: NodeId| self.folds.parent(child).expect("a region node is folded");
        let mut roles: Vec<Role> = region
            .iter()
            .map(|&child| Role::Fold {
                set: fold(child).set,
                child,
            })
            .collect();
        let fold_sets: BTreeSet<usize> = region.iter().map(|&child| fold(child).set).collect();
        for k in iter_with(removal.node, region) {
            for &set in &self.pairs_of[k.index()] {
                if fold_sets.contains(&set) {
                    continue;
                }
                let pair = &self.encoding.pairs[set];
                let side = usize::from(pair.second == k);
                let other = if side == 0 { pair.second } else { pair.first };
                let is_inner = members.contains(&other);
                if is_inner && side == 1 {
                    // The pair's first node lists it.
                    continue;
                }
                if !is_inner && k == removal.node {
                    roles.push(Role::Swap { set, side });
                    continue;
                }
                let outer = (!is_inner).then_some(side);
                let costs = self.separate(set)?;
                roles.push(Role::Separable { set, outer, costs });
            }
        }
        Ok(roles)
    }

    /// Splits the costs of the pair `set` over live options into r(s) + q(u),
    /// by side.
    ///
    /// # Panics
    ///
    /// Panics unless every entry of live options is finite and the split
    /// holds on each: RE disconnects only such a pair.
    fn separate(&self, set: usize) -> Result<[Vec<Option<i128>>; 2], ProofError> {
        let pair = &self.encoding.pairs[set];
        let rows: Vec<usize> = self.live(pair.first).collect();
        let cols: Vec<usize> = self.live(pair.second).collect();
        let cost = |row, col| {
            self.entry_cost(set, pair.first, row, col)
                .expect("RE disconnects a pair whose live entries are finite")
        };
        let mut costs = [vec![None; pair.rows()], vec![None; pair.cols()]];
        let (Some(&row0), Some(&col0)) = (rows.first(), cols.first()) else {
            return Ok(costs);
        };
        for &row in &rows {
            costs[0][row] = Some(cost(row, col0));
        }
        for &col in &cols {
            costs[1][col] = Some(checked::sub(cost(row0, col), cost(row0, col0))?);
        }
        for &row in &rows {
            for &col in &cols {
                assert_eq!(
                    Some(cost(row, col)),
                    costs[0][row]
                        .unwrap_or_default()
                        .checked_add(costs[1][col].unwrap_or_default()),
                    "RE disconnects a pair that is separable over live options"
                );
            }
        }
        Ok(costs)
    }

    /// Returns w(s) of every region node's live options, and BR(v) of each
    /// region node by its parent's option: for i's children at a and b, and
    /// otherwise at every live option of the parent.
    fn subtree_costs(&self, removal: Removal, region: &[NodeId], roles: &[Role]) -> Result<(Costs, Costs), ProofError> {
        let mut own: Costs = region
            .iter()
            .map(|&k| {
                let costs = (0..self.domain_size(k))
                    .map(|s| self.deaths.get(k, s).is_none().then(|| self.option_cost(k, s)))
                    .collect();
                (k, costs)
            })
            .collect();
        for role in roles {
            let Role::Separable { set, outer, costs } = role else {
                continue;
            };
            let pair = &self.encoding.pairs[*set];
            for (side, (k, split)) in [pair.first, pair.second].into_iter().zip(costs).enumerate() {
                if k == removal.node || outer.is_some_and(|outer| outer != side) {
                    continue;
                }
                let w = own.get_mut(&k).expect("a separable pair's inner node is in the region");
                for (s, cost) in split.iter().enumerate() {
                    if let (Some(w), Some(cost)) = (&mut w[s], cost) {
                        *w = checked::add(*w, *cost)?;
                    }
                }
            }
        }
        let mut best = BTreeMap::new();
        for &k in region.iter().rev() {
            let fold = self.folds.parent(k).expect("a region node is folded");
            let parent = fold.parent;
            let values: Vec<usize> = if parent == removal.node {
                vec![removal.witness, removal.removed]
            } else {
                self.live(parent).collect()
            };
            let mut response = vec![None; self.domain_size(parent)];
            for v in values {
                let least = self
                    .responses(fold.set, k, v, &own[&k])?
                    .into_iter()
                    .map(|(_, cost)| cost)
                    .min()
                    .expect("RI removes an option of the parent without a finite partner");
                response[v] = Some(least);
                if parent != removal.node
                    && let Some(w) = &mut own.get_mut(&parent).expect("the parent is in the region")[v]
                {
                    *w = checked::add(*w, least)?;
                }
            }
            best.insert(k, response);
        }
        Ok((own, best))
    }

    /// Returns each live option s of `child` that the option `value` of its
    /// parent can take over the fold `set`, with C(value, s) + w(s).
    fn responses(
        &self,
        set: usize,
        child: NodeId,
        value: usize,
        w: &[Option<i128>],
    ) -> Result<Vec<(usize, i128)>, ProofError> {
        w.iter()
            .enumerate()
            .filter_map(|(s, w)| {
                let cost = self.entry_cost(set, child, s, value)?;
                Some(checked::add(cost, (*w)?).map(|total| (s, total)))
            })
            .collect()
    }

    /// Returns the option of i and of each region node under the witness:
    /// the witness for i, and each node's lowest best response to its
    /// parent's.
    fn images(&self, removal: Removal, region: &[NodeId], own: &Costs) -> Result<BTreeMap<NodeId, usize>, ProofError> {
        let mut images = BTreeMap::from([(removal.node, removal.witness)]);
        for &k in region {
            let fold = self.folds.parent(k).expect("a region node is folded");
            let value = images[&fold.parent];
            let (image, _) = self
                .responses(fold.set, k, value, &own[&k])?
                .into_iter()
                .min_by_key(|&(s, cost)| (cost, s))
                .expect("the parent's option has a finite live partner");
            images.insert(k, image);
        }
        Ok(images)
    }

    /// Returns μ of each role, the most that C(a, t) exceeds C(b, t) over the
    /// open partners t of b on a swapped pair, 0 for one without any or for
    /// another role.
    ///
    /// # Panics
    ///
    /// Panics if an open partner forbids a, which DEE's test rules out, unless
    /// the costs are lexicographic: their fold may open a partner that the
    /// test closed, and that stops the log with [`ProofError::FoldReach`].
    fn swap_multipliers(
        &self,
        removal: Removal,
        roles: &[Role],
        constant: i128,
        top: C,
    ) -> Result<Vec<i128>, ProofError> {
        let mut swaps = Vec::with_capacity(roles.len());
        for role in roles {
            let mut mu: Option<i128> = None;
            if let Role::Swap { set, .. } = *role {
                let (partner, partners) = self.partner(set, removal.node);
                for t in 0..partners {
                    if !self.is_open(removal, set, partner, t, constant, top)? {
                        continue;
                    }
                    let witness = self.entry_cost(set, removal.node, removal.witness, t).ok_or_else(|| {
                        order_failure::<C>(format_args!(
                            "an open partner of the removed option is finite with the witness"
                        ))
                    })?;
                    let removed = self
                        .entry_cost(set, removal.node, removal.removed, t)
                        .expect("an open partner is finite with the removed option");
                    let excess = checked::sub(witness, removed)?;
                    mu = Some(mu.map_or(excess, |mu| mu.max(excess)));
                }
            }
            swaps.push(mu.unwrap_or(0));
        }
        Ok(swaps)
    }

    /// Writes the helper ¬P ∨ ¬x_ib ∨ ¬x_jt of each live partner t of b on a
    /// swapped pair that b cannot take below the top, and that the goals
    /// need false: t forbids a, or C(a, t) − C(b, t) exceeds μ. Returns them
    /// by partner node and option.
    fn write_helpers(
        &mut self,
        removal: Removal,
        roles: &[Role],
        swaps: &[i128],
        constant: i128,
        top: C,
    ) -> Result<BTreeMap<(NodeId, usize), ConstraintId>, ProofError> {
        let mut needed = Vec::new();
        for (role, &mu) in roles.iter().zip(swaps) {
            let Role::Swap { set, side } = *role else {
                continue;
            };
            let (partner, partners) = self.partner(set, removal.node);
            for t in 0..partners {
                let Some(removed) = self.entry_cost(set, removal.node, removal.removed, t) else {
                    continue;
                };
                if self.deaths.get(partner, t).is_some() || self.is_open(removal, set, partner, t, constant, top)? {
                    continue;
                }
                let is_needed = match self.entry_cost(set, removal.node, removal.witness, t) {
                    None => true,
                    Some(witness) => checked::sub(witness, removed)? > mu,
                };
                if is_needed {
                    needed.push((set, side, partner, t));
                }
            }
        }
        self.write_helper_clauses(removal, needed, top)
    }

    /// Writes the helper ¬P ∨ ¬x_ib ∨ ¬x_jt of each `needed` pair `set`,
    /// with i at `side`, partner node j and option t, from C. Returns them
    /// by partner node and option.
    fn write_helper_clauses(
        &mut self,
        removal: Removal,
        needed: Vec<(usize, usize, NodeId, usize)>,
        top: C,
    ) -> Result<BTreeMap<(NodeId, usize), ConstraintId>, ProofError> {
        let mut helpers = BTreeMap::new();
        if needed.is_empty() {
            return Ok(helpers);
        }
        let solution = self.solution_at(top);
        let bound = self.derive_bound_step(solution)?;
        let layout = &self.encoding.layout;
        let i = removal.node;
        for (set, side, partner, t) in needed {
            let literals = self.sets.get(self.encoding, set);
            let mut hints = vec![bound];
            if !self.introduced.is_missing(set, &literals) {
                hints.push(self.introduced.marginal(layout, set, 1 - side, t).at_least);
                hints.push(layout.exactly_one(i).at_most);
                let rows = (0..self.domain_size(i)).filter(|&s| s != removal.removed);
                let rows = rows.filter(|&s| self.entry_cost(set, i, s, t).is_some());
                hints.extend(rows.map(|s| self.introduced.marginal(layout, set, side, s).at_most));
            }
            let assigned = self.path.contains(&Decision::Assign {
                node: partner,
                option: t,
            });
            let partner_literal = (!assigned).then(|| (1, Literal::negative(option_variable(partner, t))));
            let terms = refutation(&self.path)
                .chain([(1, Literal::negative(option_variable(i, removal.removed)))])
                .chain(partner_literal);
            helpers.insert((partner, t), self.proof.rup_hinted(terms, 1, hints)?);
        }
        Ok(helpers)
    }

    /// Returns whether b has an open partner on the swapped pair `set`.
    fn has_open_partner(&self, removal: Removal, set: usize, constant: i128, top: C) -> Result<bool, ProofError> {
        let (partner, partners) = self.partner(set, removal.node);
        for t in 0..partners {
            if self.is_open(removal, set, partner, t, constant, top)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Returns whether b can take the live option `t` of `partner` on the
    /// pair `set` below the top: c₀ plus the residuals of x_ib, x_jt and
    /// their entry stays below it.
    fn is_open(
        &self,
        removal: Removal,
        set: usize,
        partner: NodeId,
        t: usize,
        constant: i128,
        top: C,
    ) -> Result<bool, ProofError> {
        if self.deaths.get(partner, t).is_some() || self.entry_cost(set, removal.node, removal.removed, t).is_none() {
            return Ok(false);
        }
        if top.is_infinite() {
            return Ok(true);
        }
        let pair = &self.encoding.pairs[set];
        let entry = if pair.first == removal.node {
            (removal.removed, t)
        } else {
            (t, removal.removed)
        };
        let cost = checked::sum([
            constant,
            self.residuals.kernel_option(removal.node, removal.removed)?,
            self.residuals.kernel_option(partner, t)?,
            self.residuals.entry(set, entry)?.unwrap_or(0),
        ])?;
        Ok(cost < self.encoding.try_scalar(top)?)
    }

    /// Pushes the constraints that `role` adds to the combination, with
    /// their multipliers.
    fn role_lines(
        &self,
        removal: Removal,
        role: &Role,
        mu: i128,
        (own, best): &(Costs, Costs),
        images: &BTreeMap<NodeId, usize>,
        lines: &mut Vec<(Line, i128)>,
    ) -> Result<(), ProofError> {
        let marginal = |set, side, option| Line::Marginal { set, side, option };
        let i = removal.node;
        // The options of a region node whose lines take a multiple: i's
        // removed option alone, since i takes it under P ∧ x_ib.
        let options = |node: NodeId| -> Vec<usize> {
            if node == i {
                vec![removal.removed]
            } else {
                self.live(node).collect()
            }
        };
        match *role {
            Role::Swap { set, side } => lines.push((marginal(set, side, removal.removed), checked::neg(mu)?)),
            Role::Fold { set, child } => {
                let pair = &self.encoding.pairs[set];
                let child_side = usize::from(pair.second == child);
                let parent = if child_side == 0 { pair.second } else { pair.first };
                for s in self.live(child) {
                    let w = own[&child][s].expect("a live option has w");
                    lines.push((marginal(set, child_side, s), checked::neg(w)?));
                }
                for v in options(parent) {
                    let response = best[&child][v].expect("a live option of the parent has a best response");
                    lines.push((marginal(set, 1 - child_side, v), response));
                }
            }
            Role::Separable { set, outer, ref costs } => {
                let pair = &self.encoding.pairs[set];
                for (side, (node, split)) in [pair.first, pair.second].into_iter().zip(costs).enumerate() {
                    let options = if outer.is_some_and(|outer| outer != side) {
                        self.live(node).collect()
                    } else {
                        options(node)
                    };
                    for s in options {
                        let cost = split[s].expect("a live option has a split cost");
                        lines.push((marginal(set, side, s), cost));
                    }
                }
                if let Some(side) = outer {
                    let (k, m) = if side == 0 {
                        (pair.first, pair.second)
                    } else {
                        (pair.second, pair.first)
                    };
                    let cost = costs[side][images[&k]].expect("an image is live");
                    lines.push((Line::ExactlyOne { node: m }, checked::neg(cost)?));
                }
            }
        }
        Ok(())
    }

    /// Returns the witness as (variable, image, objective coefficient).
    fn witness(
        &self,
        removal: Removal,
        region: &[NodeId],
        roles: &[Role],
        images: &BTreeMap<NodeId, usize>,
    ) -> Vec<(Variable, Image<Variable>, i128)> {
        let i = removal.node;
        let constant = |value: bool| if value { Image::True } else { Image::False };
        let mut witness = vec![
            (
                option_variable(i, removal.removed),
                Image::False,
                self.option_cost(i, removal.removed),
            ),
            (
                option_variable(i, removal.witness),
                Image::True,
                self.option_cost(i, removal.witness),
            ),
        ];
        for &k in region {
            for s in 0..self.domain_size(k) {
                witness.push((option_variable(k, s), constant(s == images[&k]), self.option_cost(k, s)));
            }
        }
        for role in roles {
            let set = match *role {
                Role::Swap { set, .. } | Role::Fold { set, .. } | Role::Separable { set, .. } => set,
            };
            let literals = self.sets.get(self.encoding, set);
            if self.introduced.is_missing(set, &literals) {
                continue;
            }
            let pair = &self.encoding.pairs[set];
            let cost = |row, col| self.entry_cost(set, pair.first, row, col).unwrap_or(0);
            match *role {
                Role::Swap { side, .. } => {
                    let (_, partners) = self.partner(set, i);
                    let entry = |own, t| {
                        let (row, col) = if side == 0 { (own, t) } else { (t, own) };
                        literals.entry(row, col).map(|y| (y, cost(row, col)))
                    };
                    for t in 0..partners {
                        let removed = entry(removal.removed, t);
                        if let Some((y, cost)) = entry(removal.witness, t) {
                            let image = removed.map_or(Image::False, |(z, _)| Image::Literal(Literal::positive(z)));
                            witness.push((y, image, cost));
                        }
                        if let Some((y, cost)) = removed {
                            witness.push((y, Image::False, cost));
                        }
                    }
                }
                Role::Fold { .. } | Role::Separable { outer: None, .. } => {
                    let (row_image, col_image) = (images[&pair.first], images[&pair.second]);
                    for (row, col) in entries(pair.rows(), pair.cols()) {
                        if let Some(y) = literals.entry(row, col) {
                            witness.push((y, constant(row == row_image && col == col_image), cost(row, col)));
                        }
                    }
                }
                Role::Separable { outer: Some(side), .. } => {
                    let k = if side == 0 { pair.first } else { pair.second };
                    let m = if side == 0 { pair.second } else { pair.first };
                    for (row, col) in entries(pair.rows(), pair.cols()) {
                        let Some(y) = literals.entry(row, col) else {
                            continue;
                        };
                        let (own, other) = if side == 0 { (row, col) } else { (col, row) };
                        let image = if own == images[&k] {
                            Image::Literal(Literal::positive(option_variable(m, other)))
                        } else {
                            Image::False
                        };
                        witness.push((y, image, cost(row, col)));
                    }
                }
            }
        }
        witness
    }

    /// Returns the negated objective goal f↾ω − f ≥ 1, plus the `lines`.
    fn combination(
        &self,
        witness: &[(Variable, Image<Variable>, i128)],
        lines: &[(Line, i128)],
    ) -> Result<Combination, ProofError> {
        let mut combination = Combination {
            degree: 1,
            ..Combination::default()
        };
        for &(variable, image, cost) in witness {
            if cost == 0 {
                continue;
            }
            combination.add(variable, checked::neg(cost)?)?;
            match image {
                Image::True => combination.constant = checked::add(combination.constant, cost)?,
                Image::False => {}
                Image::Literal(literal) => combination.add(literal.variable, cost)?,
            }
        }
        let layout = &self.encoding.layout;
        for &(line, multiplier) in lines {
            if multiplier == 0 {
                continue;
            }
            let pick = |equality: Equality| {
                if multiplier > 0 {
                    equality.at_least
                } else {
                    equality.at_most
                }
            };
            let (set, side, option) = match line {
                Line::Marginal { set, side, option } => (set, side, option),
                Line::ExactlyOne { node } => {
                    for s in 0..self.domain_size(node) {
                        combination.add(option_variable(node, s), multiplier)?;
                    }
                    combination.degree = checked::add(combination.degree, multiplier)?;
                    combination
                        .multiples
                        .push((pick(layout.exactly_one(node)), multiplier.unsigned_abs()));
                    continue;
                }
            };
            let literals = self.sets.get(self.encoding, set);
            let partners = if side == 0 { literals.cols } else { literals.rows };
            for partner in 0..partners {
                let (row, col) = if side == 0 {
                    (option, partner)
                } else {
                    (partner, option)
                };
                if let Some(y) = literals.entry(row, col) {
                    combination.add(y, multiplier)?;
                }
            }
            combination.add(option_variable(literals.node(side), option), checked::neg(multiplier)?)?;
            let marginal = self.introduced.marginal(layout, set, side, option);
            combination.multiples.push((pick(marginal), multiplier.unsigned_abs()));
        }
        Ok(combination)
    }

    /// Returns the hints, besides ¬C and the sum, that refute `combination`
    /// under P ∧ x_ib: the reasons of its false literals with a positive
    /// coefficient.
    ///
    /// # Panics
    ///
    /// Panics unless every such literal is false and the rest leaves the
    /// combination below its degree, or returns [`ProofError::FoldReach`]
    /// instead for lexicographic costs, whose fold may not keep the order
    /// that DEE's test relied on.
    fn refutation_hints(
        &self,
        removal: Removal,
        combination: &Combination,
        helpers: &BTreeMap<(NodeId, usize), ConstraintId>,
    ) -> Result<Vec<ConstraintId>, ProofError> {
        let mut value = combination.constant;
        let mut hints = BTreeSet::new();
        for (&variable, &coefficient) in &combination.terms {
            match self.value(removal, helpers, variable) {
                Value::True => value = checked::add(value, coefficient)?,
                Value::False(reasons) => {
                    if coefficient > 0 {
                        hints.extend(reasons);
                    }
                }
                Value::Unknown => {
                    if coefficient > 0 {
                        return Err(order_failure::<C>(format_args!(
                            "dead-end elimination's certificate leaves {variable} unbounded"
                        )));
                    }
                }
            }
        }
        if value >= combination.degree {
            return Err(order_failure::<C>(format_args!(
                "dead-end elimination's certificate leaves {value} against {}",
                combination.degree
            )));
        }
        Ok(hints.into_iter().collect())
    }

    /// Returns what the step knows of `variable` under P ∧ x_ib.
    fn value(&self, removal: Removal, helpers: &BTreeMap<(NodeId, usize), ConstraintId>, variable: Variable) -> Value {
        let layout = &self.encoding.layout;
        match variable {
            Variable::Node { node, option } => {
                if node == removal.node {
                    return if option == removal.removed {
                        Value::True
                    } else {
                        Value::False(vec![layout.exactly_one(node).at_most])
                    };
                }
                if self.path.contains(&Decision::Assign { node, option }) {
                    return Value::True;
                }
                if let Some(death) = self.deaths.get(node, option) {
                    return Value::False(death.reason(layout).into_iter().collect());
                }
                match helpers.get(&(node, option)) {
                    Some(&helper) => Value::False(vec![helper]),
                    None => Value::Unknown,
                }
            }
            Variable::Edge {
                edge,
                first_option,
                second_option,
            } => {
                // The pairs are in order of their lowest edge id, which names
                // their literals.
                let set = self
                    .encoding
                    .pairs
                    .binary_search_by_key(&edge, |pair| pair.id)
                    .expect("a literal names its pair");
                let literals = self.sets.get(self.encoding, set);
                for (side, option) in [(0, first_option), (1, second_option)] {
                    let x = option_variable(literals.node(side), option);
                    if let Value::False(mut reasons) = self.value(removal, helpers, x) {
                        reasons.push(self.introduced.marginal(layout, set, side, option).at_most);
                        return Value::False(reasons);
                    }
                }
                Value::Unknown
            }
            _ => Value::Unknown,
        }
    }

    /// Returns the other node of the pair `set` of `node` and its domain size.
    fn partner(&self, set: usize, node: NodeId) -> (NodeId, usize) {
        let pair = &self.encoding.pairs[set];
        if pair.first == node {
            (pair.second, pair.cols())
        } else {
            (pair.first, pair.rows())
        }
    }

    /// Returns the objective coefficient of the entry of the pair `set` where
    /// `node` takes `own` and the other node `other`, 0 for a clause pair's,
    /// or `None` if the entry is forbidden.
    fn entry_cost(&self, set: usize, node: NodeId, own: usize, other: usize) -> Option<i128> {
        let pair = &self.encoding.pairs[set];
        let (row, col) = if pair.first == node { (own, other) } else { (other, own) };
        pair.finite_entry(row, col)?;
        Some(if pair.is_clause_pair() {
            0
        } else {
            self.encoding.scalar(pair.cost(row, col))
        })
    }

    /// Returns the objective coefficient of `option` of `node`, 0 for a
    /// forbidden one.
    fn option_cost(&self, node: NodeId, option: usize) -> i128 {
        let instance = self.encoding.instance;
        let cost = instance.vector(instance.nodes()[node.index()].original_costs())[option];
        if cost.is_infinite() {
            0
        } else {
            self.encoding.scalar(cost)
        }
    }

    fn domain_size(&self, node: NodeId) -> usize {
        self.encoding.instance.domain_size(node)
    }

    /// Returns the live options of `node`.
    fn live(&self, node: NodeId) -> impl Iterator<Item = usize> + '_ {
        (0..self.domain_size(node)).filter(move |&option| self.deaths.get(node, option).is_none())
    }
}

/// Returns `first` and then `rest`.
fn iter_with(first: NodeId, rest: &[NodeId]) -> impl Iterator<Item = NodeId> + '_ {
    iter::once(first).chain(rest.iter().copied())
}

/// Returns every (row, column) of a table, row-major.
fn entries(rows: usize, cols: usize) -> impl Iterator<Item = (usize, usize)> {
    (0..rows).flat_map(move |row| (0..cols).map(move |col| (row, col)))
}

fn option_variable(node: NodeId, option: usize) -> Variable {
    Variable::Node { node, option }
}
