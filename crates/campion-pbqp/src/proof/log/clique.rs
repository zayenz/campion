//! The steps of the LAP clique slot in the proof log, from the evidence that
//! [`clique_slot`](crate::search::clique_slot) reports, as the [log's
//! documentation](super) describes.
//!
//! A resource r of a clique holds options of distinct clique nodes, every two
//! forbidden together, so their literals satisfy AMO_r, −Σ_{l∈r} l ≥ −1.
//! [`State::amo`] derives it from the pairwise clauses by the induction of
//! Dold, Katsirelos et al.: AMO_2 is the clause, and AMO_m is
//! ((m − 2)·AMO_{m−1} + Σ_{k<m} clause(l_k, l_m)) divided by m − 1, rounding
//! up. A clause pair has the clauses in the model; for a tuple pair, a RUP
//! step derives each from the first node's `at_most` exactly-one and the
//! pair's marginals, since the forbidden entry has no `y`. The AMO rests on
//! the model alone, so it stays for the whole proof, and the steps that led
//! to it go.
//!
//! For normalised duals u′ ≥ 0 per clique node and v ≤ 0 per resource, adding
//! u′·EO and −v·AMO_r to D lowers every residual of a clique node by its u′,
//! raises every resource option's by −v, and raises the bound by Σ u′ + Σ v,
//! the clique's dual value. Dual feasibility keeps each live option's
//! residual non-negative, and the deaths cancel what the removed options
//! lose, as for a move, so with K·S the step refutes every node whose floor,
//! c₀ plus the cliques' values, reaches the top. The step is written when a
//! refutation needs it, and goes after it: D itself never takes the terms in.
//!
//! A forced pair (i, a) uses the duals u″, v″ of i's clique with row i held
//! to a's column. The step takes the other cliques' terms, u″·EO for every
//! node of the clique but i and −v″·AMO, so that x_ia keeps its residual
//! plus −v″ of its column, and refutes ¬P ∨ ¬x_ia: under x_ia its bound is c₀
//! plus the other cliques' values plus the restricted value plus a's excess
//! over its matrix entry, which the search priced at the top.
//!
//! A Hall set S of rows without a spill, whose finite entries lie in the
//! resources N with |N| < |S|, refutes ¬P by Σ_{k∈S} EO_k + Σ_{r∈N} AMO_r:
//! every positive literal that it leaves is an option of S that the node
//! removed, and its degree is |S| − |N| ≥ 1. For a forced pair, row i is in S,
//! and i's `at_most` exactly-one sets its other options false under x_ia.

use campion_proof::{ConstraintId, Literal, Pol};

use super::{LoggedSolution, Moves, Multiplied, PROPAGATING, State, checked, require_order};
use crate::model::NodeId;
use crate::proof::{LoggedCost, ProofError, Variable};
use crate::search::clique_slot::{CliqueDuals, HallSet, Restricted, SlotEvidence};

/// What a slot evaluation rests on, in the proof's numbers.
#[derive(Debug, Clone)]
pub(super) enum SlotRecord {
    /// The terms of each clique's duals.
    Bound(Vec<CliqueTerms>),
    /// The Hall set of a clique without an assignment.
    Infeasible(HallRecord),
}

/// The terms of one clique's duals.
#[derive(Debug, Clone)]
pub(super) struct CliqueTerms {
    /// Each clique node with its potential u′ ≥ 0, the factor of its
    /// exactly-one.
    nodes: Vec<(NodeId, i128)>,
    /// Each resource with a potential v < 0, with its options and −v, the
    /// factor of its AMO.
    resources: Vec<(Vec<(NodeId, usize)>, i128)>,
}

impl CliqueTerms {
    /// Returns the clique's dual value, Σ u′ + Σ v.
    fn value(&self) -> Result<i128, ProofError> {
        let nodes = checked::sum(self.nodes.iter().map(|&(_, potential)| potential))?;
        let resources = checked::sum(self.resources.iter().map(|&(_, factor)| factor))?;
        checked::sub(nodes, resources)
    }

    fn contains(&self, node: NodeId) -> bool {
        self.nodes.iter().any(|&(member, _)| member == node)
    }
}

/// A Hall set: its rows' nodes and the options of its resources.
#[derive(Debug, Clone)]
pub(super) struct HallRecord {
    nodes: Vec<NodeId>,
    resources: Vec<Vec<(NodeId, usize)>>,
}

impl From<&HallSet<'_>> for HallRecord {
    fn from(hall: &HallSet<'_>) -> Self {
        Self {
            nodes: hall.nodes.clone(),
            resources: hall.resources.iter().map(|options| options.to_vec()).collect(),
        }
    }
}

/// The evidence of the forced-pair removal of `option` of `node` that the
/// kernel is about to make: the record of the restricted clique.
#[derive(Debug, Clone)]
pub(super) struct ForcedRecord {
    node: NodeId,
    option: usize,
    restricted: SlotRecord,
}

impl<W: std::io::Write, C: LoggedCost> State<'_, W, C> {
    /// Keeps `evidence`: an evaluation's as the propagating node's record, a
    /// forced pair's until its removal.
    pub(super) fn observe_slot(&mut self, evidence: SlotEvidence<'_, C>) -> Result<(), ProofError> {
        let record = match evidence {
            SlotEvidence::Bound(duals) => SlotRecord::Bound(self.clique_terms(&duals)?),
            SlotEvidence::Infeasible(hall) => SlotRecord::Infeasible(HallRecord::from(&hall)),
            SlotEvidence::Forced {
                node,
                option,
                restricted,
            } => {
                let restricted = match restricted {
                    Restricted::Duals(duals) => SlotRecord::Bound(self.clique_terms(&[duals])?),
                    Restricted::Hall(hall) => SlotRecord::Infeasible(HallRecord::from(&hall)),
                };
                self.forced = Some(ForcedRecord {
                    node,
                    option,
                    restricted,
                });
                return Ok(());
            }
        };
        if let Some(node) = &mut self.node {
            node.slot = Some(record);
        }
        Ok(())
    }

    fn clique_terms(&self, cliques: &[CliqueDuals<'_, C>]) -> Result<Vec<CliqueTerms>, ProofError> {
        let scalar = |cost: C| self.encoding.try_scalar(cost);
        cliques
            .iter()
            .map(|duals| {
                let nodes = duals
                    .nodes
                    .iter()
                    .zip(duals.node_potentials)
                    .map(|(&node, &potential)| Ok((node, scalar(potential)?)))
                    .collect::<Result<_, ProofError>>()?;
                let mut resources = Vec::new();
                for (options, &potential) in duals.resources.iter().zip(duals.resource_potentials) {
                    let factor = checked::neg(scalar(potential)?)?;
                    if factor > 0 {
                        resources.push((options.clone(), factor));
                    }
                }
                Ok(CliqueTerms { nodes, resources })
            })
            .collect()
    }

    /// Returns the hints that refute the decisions P of a node whose slot
    /// `record` says that it fails, with c₀ `constant` in the proof's numbers
    /// and D `derived`, and the step to delete after the refutation: the
    /// slot's step under the last solution, or the Hall step.
    pub(super) fn slot_refutation(
        &mut self,
        record: &SlotRecord,
        derived: ConstraintId,
        constant: i128,
    ) -> Result<(Vec<ConstraintId>, Option<ConstraintId>), ProofError> {
        match record {
            SlotRecord::Bound(cliques) => {
                let Some(solution) = self.solution else {
                    missing_evidence("a slot that reaches the top follows a logged solution");
                    return Ok((Vec::new(), None));
                };
                require_order::<C>("the slot's floor reached the top", || {
                    let values = checked::sum(cliques.iter().map(CliqueTerms::value).collect::<Result<Vec<_>, _>>()?)?;
                    Ok(checked::add(constant, values)? >= self.scaled_top(solution)?)
                })?;
                let cliques: Vec<&CliqueTerms> = cliques.iter().collect();
                let step = self.write_slot_step(derived, &cliques, None, solution)?;
                Ok((vec![step], Some(step)))
            }
            SlotRecord::Infeasible(hall) => self.hall_refutation(hall, None),
        }
    }

    /// Writes the clause ¬P ∨ ¬x of the forced-pair removal of `option` of
    /// `node` under the pruning top `top`, by `forced`, its evidence, and
    /// returns it. c₀ was `constant` and the option's reparametrised cost
    /// `unary` when it was removed.
    pub(super) fn log_forced_removal(
        &mut self,
        node: NodeId,
        option: usize,
        forced: Option<ForcedRecord>,
        (constant, unary, top): (C, C, C),
    ) -> Result<ConstraintId, ProofError> {
        let Some(forced) = forced.filter(|forced| forced.node == node && forced.option == option) else {
            missing_evidence("a forced-pair removal follows its evidence");
            return Ok(self.log_removal_clause(node, option, Vec::new())?);
        };
        let restricted = match forced.restricted {
            SlotRecord::Infeasible(hall) => {
                let (hints, step) = self.hall_refutation(&hall, Some(node))?;
                let clause = self.log_removal_clause(node, option, hints)?;
                self.proof.delete(step)?;
                return Ok(clause);
            }
            SlotRecord::Bound(restricted) => restricted,
        };
        let solution = self.solution_at(top);
        let derived = self.derive_current()?;
        let scope = self.node.as_mut().expect(PROPAGATING);
        let Some(SlotRecord::Bound(cliques)) = scope.slot.take() else {
            missing_evidence("a forced-pair removal follows an evaluation that bounds the slot");
            return Ok(self.log_removal_clause(node, option, Vec::new())?);
        };
        let terms: Vec<&CliqueTerms> = cliques
            .iter()
            .filter(|clique| !clique.contains(node))
            .chain(&restricted)
            .collect();
        let result = self
            .check_forced_bound(&terms, node, option, (constant, unary, top))
            .and_then(|()| self.write_slot_step(derived, &terms, Some(node), solution));
        self.node.as_mut().expect(PROPAGATING).slot = Some(SlotRecord::Bound(cliques));
        let step = result?;
        let clause = self.log_removal_clause(node, option, vec![step])?;
        self.proof.delete([step])?;
        Ok(clause)
    }

    /// Checks the order fact of a forced pair's step over `terms`: under
    /// x_ia, c₀ plus the terms' values without node i's potential, plus the
    /// option's reparametrised cost and its resource's factor, reaches the
    /// top.
    fn check_forced_bound(
        &self,
        terms: &[&CliqueTerms],
        node: NodeId,
        option: usize,
        (constant, unary, top): (C, C, C),
    ) -> Result<(), ProofError> {
        require_order::<C>("a forced pair's restricted bound reached the top", || {
            let mut bound = checked::add(self.encoding.try_scalar(constant)?, self.encoding.try_scalar(unary)?)?;
            for clique in terms {
                bound = checked::add(bound, clique.value()?)?;
                for &(member, potential) in &clique.nodes {
                    if member == node {
                        bound = checked::sub(bound, potential)?;
                    }
                }
                for (options, factor) in &clique.resources {
                    if options.contains(&(node, option)) {
                        bound = checked::add(bound, *factor)?;
                    }
                }
            }
            Ok(bound >= self.encoding.try_scalar(top)?)
        })
    }

    /// Takes the moves since the propagating node's D into a new D and
    /// returns its id.
    pub(super) fn derive_current(&mut self) -> Result<ConstraintId, ProofError> {
        let terms = self.take_moves()?;
        let node = self.node.as_mut().expect(PROPAGATING);
        node.take_moves(&mut self.proof, terms)?;
        Ok(node.derived.id)
    }

    /// Writes D `derived` plus the terms of `cliques`, without the
    /// exactly-one of `skipped`, the cancellations that keep it clean and K
    /// times `solution`'s S, and returns its id. The residuals stay those of
    /// D.
    fn write_slot_step(
        &mut self,
        derived: ConstraintId,
        cliques: &[&CliqueTerms],
        skipped: Option<NodeId>,
        solution: LoggedSolution,
    ) -> Result<ConstraintId, ProofError> {
        let mut amos = Vec::new();
        for (options, factor) in cliques.iter().flat_map(|clique| &clique.resources) {
            amos.push((self.amo(options)?, options, *factor));
        }
        let mark = self.trail.mark();
        let mut terms = Moves::default();
        let result = (|| {
            for &(node, potential) in cliques.iter().flat_map(|clique| &clique.nodes) {
                if Some(node) != skipped && potential != 0 {
                    let multiplied = Multiplied::ExactlyOne { node: node.index() };
                    terms.add(multiplied, potential)?;
                    self.residuals.record(multiplied, potential, &mut self.trail)?;
                }
            }
            for &(id, options, factor) in &amos {
                terms.add(Multiplied::Constraint { id }, factor)?;
                for &(node, option) in options {
                    self.residuals.raise_option(node, option, factor, &mut self.trail)?;
                }
            }
            let touched: Vec<Multiplied> = terms.touched().collect();
            for (multiplied, amount) in self.residuals.cancellations(touched, &self.deaths, &mut self.trail)? {
                terms.add(multiplied, amount)?;
            }
            debug_assert!(self.residuals.is_clean(&self.deaths), "the slot's terms leave D clean");
            Ok::<_, ProofError>(())
        })();
        self.trail
            .undo_to(mark, &mut self.residuals, &mut self.deaths, &mut self.folds);
        result?;
        let terms = terms.take(&self.encoding.layout, &self.introduced);
        // VeriPB adds each term to the sum so far, so the dense D and S go
        // last.
        let sum = if terms.is_empty() {
            Pol::from(derived)
        } else {
            Pol::sum(terms).plus(derived)
        };
        let scaled_solution = Pol::from(solution.id).times(u128::from(self.scale.get()));
        Ok(self.proof.pol(&sum.plus(scaled_solution))?)
    }

    /// Writes the Hall step of `hall`, and returns the hints that refute ¬P
    /// with it, or ¬P ∨ ¬x for a forced pair of `held`, and the step.
    fn hall_refutation(
        &mut self,
        hall: &HallRecord,
        held: Option<NodeId>,
    ) -> Result<(Vec<ConstraintId>, Option<ConstraintId>), ProofError> {
        if hall.nodes.is_empty() {
            missing_evidence("a Hall set has a row");
            return Ok((Vec::new(), None));
        }
        let layout = &self.encoding.layout;
        let mut terms: Vec<(ConstraintId, u128)> = hall
            .nodes
            .iter()
            .map(|&node| (layout.exactly_one(node).at_least, 1))
            .collect();
        for options in &hall.resources {
            terms.push((self.amo(options)?, 1));
        }
        let step = self.proof.pol(&Pol::sum(terms))?;
        let mut hints = vec![step];
        for &node in &hall.nodes {
            hints.extend(self.exactly_one_hints(node));
        }
        hints.extend(held.map(|node| self.encoding.layout.exactly_one(node).at_most));
        hints.sort_unstable();
        hints.dedup();
        Ok((hints, Some(step)))
    }

    /// Returns AMO over `options`, at distinct nodes and every two forbidden
    /// together, which it derives unless an earlier step did, as the [module
    /// documentation](self) describes.
    fn amo(&mut self, options: &[(NodeId, usize)]) -> Result<ConstraintId, ProofError> {
        let mut options = options.to_vec();
        options.sort_unstable();
        if let Some(&id) = self.amos.get(&options) {
            return Ok(id);
        }
        let &[first, second, ..] = options.as_slice() else {
            unreachable!("a resource holds options of at least two clique nodes");
        };
        let mut derived = Vec::new();
        let mut id = self.conflict_clause(first, second, &mut derived)?;
        for last in 2..options.len() {
            let mut sum = Pol::from(id).times(last as u128 - 1);
            for &earlier in &options[..last] {
                sum = sum.plus(self.conflict_clause(earlier, options[last], &mut derived)?);
            }
            id = self.proof.pol(&sum.divided_by(last as u128))?;
            derived.push(id);
        }
        derived.retain(|&step| step != id);
        self.proof.delete(derived)?;
        self.amos.insert(options, id);
        Ok(id)
    }

    /// Returns the clause ~x ∨ ~x′ of the forbidden options `first` and
    /// `second`, `first`'s node the lower: the model's for a clause pair, and
    /// otherwise a RUP step, which it adds to `derived`, from the first
    /// node's `at_most` exactly-one, which sets its other options false,
    /// their rows' `at_most` marginals, which set their `y` false, and the
    /// column's `at_least` marginal, which then has no `y` left.
    fn conflict_clause(
        &mut self,
        (first, row): (NodeId, usize),
        (second, col): (NodeId, usize),
        derived: &mut Vec<ConstraintId>,
    ) -> Result<ConstraintId, ProofError> {
        let pair = self.sets.of_nodes(first, second);
        let node_pair = &self.encoding.pairs[pair];
        if node_pair.is_clause_pair() {
            return Ok(self.encoding.clause(pair, row, col));
        }
        let layout = &self.encoding.layout;
        let rows = (0..node_pair.rows()).filter(|&other| other != row && node_pair.finite_entry(other, col).is_some());
        let hints: Vec<ConstraintId> = std::iter::once(layout.exactly_one(first).at_most)
            .chain(rows.map(|other| layout.row(pair, other).at_most))
            .chain(std::iter::once(layout.column(pair, col).at_least))
            .collect();
        let literal = |node: NodeId, option: usize| (1, Literal::negative(Variable::Node { node, option }));
        let clause = self
            .proof
            .rup_hinted([literal(first, row), literal(second, col)], 1, hints)?;
        derived.push(clause);
        Ok(clause)
    }
}

/// Marks a slot step whose evidence is missing: a bug that panics in a debug
/// build. A release build writes the step without its hints, and VeriPB
/// accepts it only if it can derive the step by itself.
fn missing_evidence(fact: &str) {
    if cfg!(debug_assertions) {
        panic!("missing clique-slot evidence: {fact}");
    }
}
