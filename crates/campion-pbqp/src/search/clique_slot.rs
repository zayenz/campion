//! The LAP clique bound for the colouring core: a redundant global slot in the
//! Δ state, which [`Config::lap`](crate::exact::Config::lap) turns on.
//!
//! The slot reads the residual unary costs c̃ that the Δ state leaves over the
//! live options and adds `Σ_Q LAP_Q(c̃)` to c₀ as a bound, summed over a
//! family of node-disjoint interference cliques. It never moves a cost.
//!
//! **Cliques and resources.** Both come from the instance's ∞ entries, read
//! from the sum of each node pair's normalised matrices, as the certificate
//! and the proof encoding read them:
//!
//! - Two nodes are ∞ neighbours when their summed matrix has an ∞ entry.
//! - Register fragments are the union-find components of the options joined
//!   by an ∞ entry that is the only ∞ in its row and its column.
//! - Within a clique, a fragment's root-live options form a *resource* when
//!   they lie at distinct clique nodes, number at least two, and every two of
//!   them are an ∞ pair. Fragments are disjoint, so no option lies in two
//!   resources. Every other option, whatever its ∞ pattern, is *spill*: the
//!   bound drops its capacity limit, which only weakens it.
//!
//! **The LAP of a clique** with k nodes and R resources is a k × (R + k)
//! assignment: row i is node i, columns R + i its private spill column. A
//! live option puts c̃ in its column; spill options take the least. Dead
//! options and other nodes' spill columns are absent pairs. An eliminated node
//! keeps only its spill column at cost 0, since its cost is already in c₀.
//! Every complete assignment within the live options respects each resource's
//! at-most-one, because its options are pairwise ∞, and its residual edge
//! costs are non-negative, so it costs at least c₀ plus the clique's LAP
//! value. The cliques are node-disjoint, so they read disjoint residuals and
//! their values add.
//!
//! **Selection**, once at the stable root: one greedy candidate clique per
//! live seed node, grown through its live ∞ neighbours by descending ∞
//! degree, then ascending id, with duplicates removed. The gain of a node set
//! is its LAP value less the sum of its nodes' least live residuals, cached
//! by node set. The selection takes the candidate, restricted to the nodes
//! not yet taken, of largest positive gain, ties to the smallest sorted node
//! set, and repeats until none gains.
//!
//! **Evaluation**, at every stable search node: each clique's matrix is
//! refilled from c̃ and solved again from its last result with the rows whose
//! costs fell declared, or from scratch when cold. The duals are normalised to
//! a dual-feasible point: each resource potential capped at 0, each spill
//! potential folded into its row, and each row potential lowered to the least
//! slack of its row. By weak duality their sum bounds the clique whatever the
//! re-solve did, and for an optimal result it equals the LAP value. A matrix
//! whose costs leave the workspace's range contributes 0, which the
//! non-negative residuals allow.
//!
//! **Forced pairs.** With the clique's value and the others', option a of
//! clique node i is pruned when c₀ plus the other cliques' values plus the
//! least LAP cost of the clique with i on a's column, plus a's excess over
//! that column's entry, reaches the pruning top.
//!
//! **Evidence.** A proof log reads what each step rests on through
//! [`evidence`](CliqueSlot::evidence) and
//! [`forced_evidence`](CliqueSlot::forced_evidence): the normalised duals of
//! each clique, or a Hall set of the clique that has no assignment: rows
//! without a finite spill entry whose finite entries lie in fewer resource
//! columns than there are rows. A forced pair's evidence is the clique's
//! matrix with row i held to a's column, solved from scratch in a workspace
//! of the proof's own, so the search's warm state stays as in a plain solve.

use std::collections::{BTreeMap, BTreeSet};

use campion_core::Cost;
use campion_graph::NodeId as MatrixNode;
use campion_graph::assignment::{AssignmentStatus, DenseAssignmentWorkspace, DenseInstance};

use crate::model::{Instance, NodeId};
use crate::propagation::PruningTop;
use crate::working::{Observer, WorkingGraph};

/// The slot's cliques, fixed at the root.
#[derive(Debug, Clone)]
pub(crate) struct CliqueSlot<C> {
    cliques: Vec<Clique<C>>,
    /// The options that the last forced-pair pass prunes, reused.
    pruned: Vec<(NodeId, usize)>,
    /// The clique that the last evaluation found without an assignment.
    infeasible: Option<usize>,
    /// The re-solve of forced pairs for a proof, created at its first use.
    restricted: Option<Box<RestrictedSolve<C>>>,
}

/// The clique slot of a cost type, which a search state holds once the LAP
/// clique bound is on: [`CliqueSlot`] for the scalar costs that the
/// assignment solvers take, and an uninhabited slot for costs that
/// [`exact::solve`](crate::exact::solve) refuses the bound for.
pub(crate) trait Slot<C>: Clone + std::fmt::Debug + Send {
    /// Selects the slot's cliques on the stable root `graph`.
    fn select<O: Observer<C>>(graph: &WorkingGraph<'_, C, O>) -> Self;

    /// Returns the slot on `graph`'s residual unary costs.
    fn evaluate<O: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, O>) -> SlotValue<C>;

    /// Records the options that forced-pair costs price at `top` or above,
    /// given `slot_bound`, c₀ plus the slot of the last evaluation.
    fn record_forced_prunes<O: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, O>, slot_bound: C, top: C);

    /// Returns the options that the last forced-pair pass pruned.
    fn pruned(&self) -> &[(NodeId, usize)];

    /// Resets the duals to 0, for a state whose costs moved after the last
    /// evaluation.
    fn forget_duals(&mut self);

    /// Returns what the last evaluation rests on.
    fn evidence(&self) -> SlotEvidence<'_, C>;

    /// Returns what the pruning of `option` of `node` by the last forced-pair
    /// pass rests on.
    fn forced_evidence(&mut self, node: NodeId, option: usize) -> SlotEvidence<'_, C>;
}

/// The slot of a cost type without one. It has no values: the solver
/// refuses the LAP clique bound for such costs, so no slot is ever selected.
/// Only the test cost type uses it so far.
#[cfg(test)]
#[derive(Debug, Clone)]
pub(crate) enum NoSlot {}

#[cfg(test)]
impl<C> Slot<C> for NoSlot {
    fn select<O: Observer<C>>(_graph: &WorkingGraph<'_, C, O>) -> Self {
        unreachable!("the solver refuses the LAP clique bound for costs without a clique slot")
    }

    fn evaluate<O: Observer<C>>(&mut self, _graph: &WorkingGraph<'_, C, O>) -> SlotValue<C> {
        match *self {}
    }

    fn record_forced_prunes<O: Observer<C>>(&mut self, _graph: &WorkingGraph<'_, C, O>, _slot_bound: C, _top: C) {
        match *self {}
    }

    fn pruned(&self) -> &[(NodeId, usize)] {
        match *self {}
    }

    fn forget_duals(&mut self) {
        match *self {}
    }

    fn evidence(&self) -> SlotEvidence<'_, C> {
        match *self {}
    }

    fn forced_evidence(&mut self, _node: NodeId, _option: usize) -> SlotEvidence<'_, C> {
        match *self {}
    }
}

/// What one evaluation of the slot found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum SlotValue<C> {
    /// The sum of the cliques' dual values.
    Bound(C),
    /// Some clique has no assignment, so no completion has a finite cost.
    Infeasible,
}

/// The duals of one clique that prove its value, in the cost type of the
/// search: a potential per node, which may be negative, and a non-positive
/// potential per resource.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CliqueDuals<'d, C> {
    pub(crate) nodes: &'d [NodeId],
    /// Per resource, its options, at most one per clique node.
    pub(crate) resources: &'d [Vec<(NodeId, usize)>],
    pub(crate) node_potentials: &'d [C],
    pub(crate) resource_potentials: &'d [C],
}

/// A Hall set of a clique's matrix: rows without a finite spill entry, and
/// the resources of their finite entries, fewer than the rows.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct HallSet<'d> {
    pub(crate) nodes: Vec<NodeId>,
    /// The options of each resource.
    pub(crate) resources: Vec<&'d [(NodeId, usize)]>,
}

/// What a step of the slot rests on, for a proof log.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SlotEvidence<'d, C> {
    /// Every clique's duals from an evaluation that bounds the slot.
    Bound(Vec<CliqueDuals<'d, C>>),
    /// The Hall set of the clique that an evaluation found without an
    /// assignment.
    Infeasible(HallSet<'d>),
    /// The forced-pair pass prunes `option` of `node`: the duals or the Hall
    /// set of `node`'s clique with `node` held to the option's column.
    Forced {
        node: NodeId,
        option: usize,
        restricted: Restricted<'d, C>,
    },
}

/// The solution of a clique's matrix with one row held to one column.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Restricted<'d, C> {
    Duals(CliqueDuals<'d, C>),
    Hall(HallSet<'d>),
}

impl<C: PruningTop + Copy + Send> Slot<C> for CliqueSlot<C> {
    /// Selects the slot's cliques on the stable root `graph`, as the
    /// [module documentation](self) describes.
    fn select<O: Observer<C>>(graph: &WorkingGraph<'_, C, O>) -> Self {
        let conflicts = Conflicts::new(graph.instance());
        let candidates = conflicts.candidates(graph);
        let mut is_taken = vec![false; graph.node_count()];
        let mut gains: BTreeMap<Vec<NodeId>, C> = BTreeMap::new();
        let mut cliques = Vec::new();
        loop {
            // The best gain, its sorted node set and the nodes in growth order.
            let mut best: Option<(C, Vec<NodeId>, Vec<NodeId>)> = None;
            for candidate in &candidates {
                let nodes: Vec<NodeId> = candidate
                    .iter()
                    .copied()
                    .filter(|node| !is_taken[node.index()])
                    .collect();
                if nodes.len() < 2 {
                    continue;
                }
                let mut key = nodes.clone();
                key.sort_unstable();
                let gain = *gains
                    .entry(key.clone())
                    .or_insert_with(|| Clique::new(graph, &conflicts, nodes.clone()).gain(graph));
                let is_better = best
                    .as_ref()
                    .is_none_or(|(most, most_key, _)| gain > *most || (gain == *most && key < *most_key));
                if gain > C::ZERO && is_better {
                    best = Some((gain, key, nodes));
                }
            }
            let Some((_, _, nodes)) = best else {
                break;
            };
            for node in &nodes {
                is_taken[node.index()] = true;
            }
            cliques.push(Clique::new(graph, &conflicts, nodes));
        }
        Self {
            cliques,
            pruned: Vec::new(),
            infeasible: None,
            restricted: None,
        }
    }

    /// Returns the slot on `graph`'s residual unary costs, and keeps each
    /// clique's duals for [`duals`](Self::duals).
    fn evaluate<O: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, O>) -> SlotValue<C> {
        let mut total = C::ZERO;
        self.infeasible = None;
        for (index, clique) in self.cliques.iter_mut().enumerate() {
            match clique.evaluate(graph, Solve::Warm) {
                SlotValue::Bound(value) => total = total.plus(value),
                SlotValue::Infeasible => {
                    self.infeasible = Some(index);
                    return SlotValue::Infeasible;
                }
            }
        }
        SlotValue::Bound(total)
    }

    /// Records, for [`pruned`](Self::pruned), the options of the cliques' live
    /// nodes that forced-pair costs price at `top` or above, given
    /// `slot_bound`, c₀ plus the slot of the last [`evaluate`](Self::evaluate)
    /// on the same `graph`.
    fn record_forced_prunes<O: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, O>, slot_bound: C, top: C) {
        self.pruned.clear();
        for clique in &mut self.cliques {
            clique.append_forced_prunes(graph, slot_bound, top, &mut self.pruned);
        }
    }

    /// Returns the options that the last forced-pair pass pruned.
    fn pruned(&self) -> &[(NodeId, usize)] {
        &self.pruned
    }

    /// Resets every clique's duals to 0, for a state whose costs moved after
    /// the last evaluation. Zero duals prove a value of 0.
    fn forget_duals(&mut self) {
        for clique in &mut self.cliques {
            clique.duals.forget();
        }
    }

    /// Returns what the last evaluation rests on: every clique's duals, or
    /// the Hall set of the clique without an assignment.
    fn evidence(&self) -> SlotEvidence<'_, C> {
        match self.infeasible {
            Some(index) => {
                let clique = &self.cliques[index];
                SlotEvidence::Infeasible(clique.hall_set(&clique.costs, clique.workspace.violator()))
            }
            None => SlotEvidence::Bound(self.duals().collect()),
        }
    }

    /// Returns what the pruning of `option` of `node` by the last forced-pair
    /// pass rests on: the clique's last matrix with `node`'s row held to the
    /// option's column, solved from scratch in the proof's own workspace.
    ///
    /// # Panics
    ///
    /// Panics unless the pass pruned the option.
    fn forced_evidence(&mut self, node: NodeId, option: usize) -> SlotEvidence<'_, C> {
        debug_assert!(self.pruned.contains(&(node, option)), "the pass pruned the option");
        let (clique, row) = self
            .cliques
            .iter()
            .find_map(|clique| Some((clique, clique.nodes.iter().position(|&member| member == node)?)))
            .expect("a pruned option lies at a clique node");
        let solve = self.restricted.get_or_insert_with(|| Box::new(RestrictedSolve::new()));
        let restricted = solve.solve(clique, row, clique.columns[row][option] as usize);
        SlotEvidence::Forced {
            node,
            option,
            restricted,
        }
    }
}

impl<C: PruningTop + Copy> CliqueSlot<C> {
    /// Returns the duals of each clique from the last evaluation.
    pub(crate) fn duals(&self) -> impl Iterator<Item = CliqueDuals<'_, C>> {
        self.cliques.iter().map(Clique::duals)
    }
}

/// How an evaluation solves a clique's assignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Solve {
    /// From the last result if the workspace holds one of the same shape.
    Warm,
    /// From scratch.
    Cold,
}

/// One clique of the slot and its assignment matrix: rows are its nodes,
/// columns its resources and then one private spill column per node.
#[derive(Debug, Clone)]
struct Clique<C> {
    nodes: Vec<NodeId>,
    /// Per resource, its options, at most one per clique node.
    resources: Vec<Vec<(NodeId, usize)>>,
    /// Per row and option of its node, the option's column.
    columns: Vec<Vec<u32>>,
    /// The matrix of the last evaluation, row-major, and the one before.
    costs: Vec<C>,
    previous: Vec<C>,
    /// Whether the workspace holds an optimal result for `previous`.
    is_warm: bool,
    /// Whether the last evaluation's matrix left the workspace's range, so
    /// that the clique contributed 0 and has no duals.
    is_out_of_range: bool,
    workspace: DenseAssignmentWorkspace<C>,
    /// The normalised duals of the last evaluation.
    duals: Duals<C>,
    /// The rows whose costs fell since the last evaluation, reused.
    fallen: Vec<MatrixNode>,
}

impl<C: PruningTop + Copy> Clique<C> {
    /// Returns the clique over `nodes`, with its resources recognised among
    /// the options live in `graph`.
    fn new<O: Observer<C>>(graph: &WorkingGraph<'_, C, O>, conflicts: &Conflicts, nodes: Vec<NodeId>) -> Self {
        let mut by_fragment: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
        for (row, &node) in nodes.iter().enumerate() {
            for option in graph.domain(node).iter() {
                by_fragment
                    .entry(conflicts.fragment(node, option))
                    .or_default()
                    .push((row, option));
            }
        }
        let resource_options: Vec<Vec<(usize, usize)>> = by_fragment
            .into_values()
            .filter(|options| is_resource(conflicts, &nodes, options))
            .collect();
        let resource_count = resource_options.len();
        let mut columns: Vec<Vec<u32>> = nodes
            .iter()
            .enumerate()
            .map(|(row, &node)| vec![(resource_count + row) as u32; graph.instance().domain_size(node)])
            .collect();
        for (resource, options) in resource_options.iter().enumerate() {
            for &(row, option) in options {
                columns[row][option] = resource as u32;
            }
        }
        let resources = resource_options
            .into_iter()
            .map(|options| options.into_iter().map(|(row, option)| (nodes[row], option)).collect())
            .collect();
        let rows = nodes.len();
        Self {
            nodes,
            resources,
            columns,
            costs: Vec::new(),
            previous: Vec::new(),
            is_warm: false,
            is_out_of_range: false,
            workspace: DenseAssignmentWorkspace::new(),
            duals: Duals::new(rows, resource_count),
            fallen: Vec::new(),
        }
    }

    fn width(&self) -> usize {
        self.resources.len() + self.nodes.len()
    }

    /// Returns the clique's LAP value less its nodes' least live residuals,
    /// solved from scratch.
    fn gain<O: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, O>) -> C {
        let value = match self.evaluate(graph, Solve::Cold) {
            SlotValue::Bound(value) => value,
            SlotValue::Infeasible => C::INFINITY,
        };
        let least = self
            .nodes
            .iter()
            .filter(|&&node| !graph.is_eliminated(node))
            .map(|&node| {
                graph
                    .domain(node)
                    .iter()
                    .map(|option| graph.unary_cost(node, option))
                    .fold(C::INFINITY, lower)
            })
            .fold(C::ZERO, C::plus);
        value.minus(least)
    }

    /// Returns the clique's dual value on `graph`, solved as `solve` says,
    /// and keeps the normalised duals.
    fn evaluate<O: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, O>, solve: Solve) -> SlotValue<C> {
        std::mem::swap(&mut self.costs, &mut self.previous);
        self.fill(graph);
        let (rows, columns) = (self.nodes.len() as u32, self.width() as u32);
        let Ok(instance) = DenseInstance::new(rows, columns, &self.costs) else {
            self.is_warm = false;
            self.is_out_of_range = true;
            // Zero duals prove 0, since the residuals are non-negative.
            self.duals.forget();
            return SlotValue::Bound(C::ZERO);
        };
        self.is_out_of_range = false;
        let status = if solve == Solve::Warm && self.is_warm {
            self.workspace
                .reoptimise(&instance, &self.fallen)
                .expect("the fallen rows lie in the matrix")
        } else {
            self.workspace.solve(&instance)
        };
        self.is_warm = status == AssignmentStatus::Optimal;
        if status == AssignmentStatus::Infeasible {
            // Finite duals cannot prove infeasibility; zero ones prove 0.
            self.duals.forget();
            return SlotValue::Infeasible;
        }
        let value = self.duals.normalise(&self.costs, &self.workspace);
        #[cfg(debug_assertions)]
        self.assert_optimal(value);
        SlotValue::Bound(value)
    }

    /// Refills `costs` from `graph` and lists in `fallen` the rows with an
    /// entry below the same entry of `previous`, which a re-solve declares.
    fn fill<O: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, O>) {
        let width = self.width();
        let spill = self.resources.len();
        self.costs.clear();
        self.costs.resize(self.nodes.len() * width, C::INFINITY);
        for (row, &node) in self.nodes.iter().enumerate() {
            let entries = &mut self.costs[row * width..(row + 1) * width];
            if graph.is_eliminated(node) {
                entries[spill + row] = C::ZERO;
                continue;
            }
            for option in graph.domain(node).iter() {
                let cost = graph.unary_cost(node, option);
                debug_assert!(
                    cost >= C::ZERO,
                    "a stable state's residual unary costs are non-negative"
                );
                let entry = &mut entries[self.columns[row][option] as usize];
                *entry = lower(*entry, cost);
            }
        }
        self.fallen.clear();
        if self.previous.len() != self.costs.len() {
            return;
        }
        for row in 0..self.nodes.len() {
            let range = row * width..(row + 1) * width;
            let has_fallen = self.costs[range.clone()]
                .iter()
                .zip(&self.previous[range])
                .any(|(now, before)| now < before);
            if has_fallen {
                self.fallen.push(MatrixNode::new(row as u32));
            }
        }
    }

    /// Asserts that the normalised duals prove the optimum of a solve from
    /// scratch, within the f64 pruning tolerance.
    #[cfg(debug_assertions)]
    fn assert_optimal(&self, value: C) {
        let (rows, columns) = (self.nodes.len() as u32, self.width() as u32);
        let instance = DenseInstance::new(rows, columns, &self.costs).expect("the evaluation accepted the matrix");
        let mut fresh = DenseAssignmentWorkspace::new();
        assert_eq!(
            fresh.solve(&instance),
            AssignmentStatus::Optimal,
            "a re-solve and a solve agree on feasibility"
        );
        let expected = fresh.cost();
        let within = |low: C, high: C| low <= C::pruning_top(high, 1e-9);
        assert!(
            within(value, expected) && within(expected, value),
            "the normalised duals prove the LAP optimum: {value:?} against {expected:?}"
        );
    }

    /// Appends to `pruned` the options of the clique's live nodes whose
    /// forced-pair cost, with c₀ and the other cliques' values, reaches `top`,
    /// given `slot_bound`, c₀ plus every clique's value.
    fn append_forced_prunes<O: Observer<C>>(
        &mut self,
        graph: &WorkingGraph<'_, C, O>,
        slot_bound: C,
        top: C,
        pruned: &mut Vec<(NodeId, usize)>,
    ) {
        if self.is_out_of_range || top.is_infinite() {
            return;
        }
        let value = self.duals.value(&self.workspace);
        let outside = slot_bound.minus(value);
        let (rows, columns) = (self.nodes.len() as u32, self.width() as u32);
        let instance = DenseInstance::new(rows, columns, &self.costs).expect("the last evaluation accepted the matrix");
        self.workspace.compute_forced_costs(&instance);
        let width = self.width();
        let forced_costs = self.workspace.forced_costs();
        for (row, &node) in self.nodes.iter().enumerate() {
            if graph.is_eliminated(node) {
                continue;
            }
            for option in graph.domain(node).iter() {
                let column = self.columns[row][option] as usize;
                let index = row * width + column;
                let excess = graph.unary_cost(node, option).minus(self.costs[index]);
                let bound = outside.plus(forced_costs[index]).plus(excess);
                if bound >= top {
                    pruned.push((node, option));
                }
            }
        }
    }

    fn duals(&self) -> CliqueDuals<'_, C> {
        self.duals.of(self)
    }

    /// Returns the Hall set of `costs`, a matrix of the clique's shape
    /// without an assignment, from the `violator` of its solve: the
    /// violator's rows without a finite spill entry, and the resources of
    /// their finite entries. Dropping a row with a finite spill entry drops
    /// at least that private column too, so the rest stays a violator.
    fn hall_set(&self, costs: &[C], violator: &[MatrixNode]) -> HallSet<'_> {
        let width = self.width();
        let spill = self.resources.len();
        let rows: Vec<usize> = violator
            .iter()
            .map(|node| node.index())
            .filter(|&row| row < self.nodes.len() && costs[row * width + spill + row].is_infinite())
            .collect();
        let resources: Vec<&[(NodeId, usize)]> = (0..spill)
            .filter(|&column| rows.iter().any(|&row| !costs[row * width + column].is_infinite()))
            .map(|column| self.resources[column].as_slice())
            .collect();
        debug_assert!(resources.len() < rows.len(), "a Hall set has fewer resources than rows");
        HallSet {
            nodes: rows.into_iter().map(|row| self.nodes[row]).collect(),
            resources,
        }
    }
}

/// The normalised duals of a clique's matrix: a potential per row, which may
/// be negative, and a non-positive potential per resource.
#[derive(Debug, Clone)]
struct Duals<C> {
    rows: Vec<C>,
    resources: Vec<C>,
    /// Per resource, whether the workspace's assignment takes it, reused.
    is_matched: Vec<bool>,
}

impl<C: PruningTop + Copy> Duals<C> {
    fn new(rows: usize, resources: usize) -> Self {
        Self {
            rows: vec![C::ZERO; rows],
            resources: vec![C::ZERO; resources],
            is_matched: Vec::new(),
        }
    }

    /// Sets every potential to 0, which proves a value of 0 since the
    /// residuals are non-negative.
    fn forget(&mut self) {
        self.rows.fill(C::ZERO);
        self.resources.fill(C::ZERO);
    }

    /// Turns the potentials of `workspace`, which solved `costs`, a matrix
    /// of the shape of these duals, into a dual-feasible point of `costs` and
    /// returns its value: each resource potential capped at 0, each spill
    /// potential taken as 0, and each row potential the least of its row's
    /// entries less their column potentials. For an optimal result these
    /// are the workspace's potentials with each spill potential folded into
    /// its row, of value the LAP optimum.
    fn normalise(&mut self, costs: &[C], workspace: &DenseAssignmentWorkspace<C>) -> C {
        let width = self.rows.len() + self.resources.len();
        let column_potentials = workspace.column_potentials();
        for (potential, &raw) in self.resources.iter_mut().zip(column_potentials) {
            *potential = lower(raw, C::ZERO);
        }
        for (row, potential) in self.rows.iter_mut().enumerate() {
            let entries = &costs[row * width..(row + 1) * width];
            let column_potential = |column: usize| self.resources.get(column).copied().unwrap_or(C::ZERO);
            *potential = entries
                .iter()
                .enumerate()
                .filter(|(_, entry)| !entry.is_infinite())
                .map(|(column, &entry)| entry.minus(column_potential(column)))
                .fold(C::INFINITY, lower);
        }
        if self.rows.iter().any(|potential| potential.is_infinite()) {
            // A row potential saturated; zero duals still prove 0.
            self.forget();
            return C::ZERO;
        }
        self.value(workspace)
    }

    /// Returns the value of the normalised duals, Σ uᵢ + Σ v_r, summed so
    /// that saturation can only lower it.
    ///
    /// The potentials may drift far from their costs: raising every row
    /// potential and lowering every taken resource's by the same amount keeps
    /// them dual-feasible and their value unchanged. So each row potential is
    /// added together with the potential of the column the workspace's
    /// assignment gives its row, which cancels the drift. Each such term is at
    /// most its row's entry in that column, and the untaken resources'
    /// potentials are at most 0, so the non-negative terms go first and the
    /// rest after them.
    fn value(&mut self, workspace: &DenseAssignmentWorkspace<C>) -> C {
        let resources = self.resources.len();
        self.is_matched.clear();
        self.is_matched.resize(resources, false);
        let column_of_row = workspace.columns();
        let mut positive = C::ZERO;
        let mut negative = C::ZERO;
        let mut add = |term: C| {
            if term >= C::ZERO {
                positive = positive.plus(term);
            } else {
                negative = negative.plus(term);
            }
        };
        for (&potential, &column) in self.rows.iter().zip(column_of_row) {
            let column = column
                .map(|column| column as usize)
                .filter(|&column| column < resources);
            let resource_potential = column.map_or(C::ZERO, |column| {
                self.is_matched[column] = true;
                self.resources[column]
            });
            add(potential.plus(resource_potential));
        }
        for (&potential, &is_matched) in self.resources.iter().zip(&self.is_matched) {
            if !is_matched {
                add(potential);
            }
        }
        positive.plus(negative)
    }

    /// Returns the duals with the nodes and resources of `clique`, whose
    /// shape they have.
    fn of<'d>(&'d self, clique: &'d Clique<C>) -> CliqueDuals<'d, C> {
        CliqueDuals {
            nodes: &clique.nodes,
            resources: &clique.resources,
            node_potentials: &self.rows,
            resource_potentials: &self.resources,
        }
    }
}

/// The re-solve of a clique's matrix with one row held to one column, for a
/// proof, in a workspace of its own.
#[derive(Debug, Clone)]
struct RestrictedSolve<C> {
    workspace: DenseAssignmentWorkspace<C>,
    costs: Vec<C>,
    duals: Duals<C>,
}

impl<C: PruningTop + Copy> RestrictedSolve<C> {
    fn new() -> Self {
        Self {
            workspace: DenseAssignmentWorkspace::new(),
            costs: Vec::new(),
            duals: Duals::new(0, 0),
        }
    }

    /// Solves the last matrix of `clique` with `row` held to `column` from
    /// scratch, and returns its duals, or its Hall set if it has no
    /// assignment.
    fn solve<'d>(&'d mut self, clique: &'d Clique<C>, row: usize, column: usize) -> Restricted<'d, C> {
        let width = clique.width();
        self.costs.clone_from(&clique.costs);
        for (index, entry) in self.costs[row * width..(row + 1) * width].iter_mut().enumerate() {
            if index != column {
                *entry = C::INFINITY;
            }
        }
        let (rows, columns) = (clique.nodes.len() as u32, width as u32);
        let instance = DenseInstance::new(rows, columns, &self.costs)
            .expect("forbidding entries keeps an accepted matrix in range");
        if self.workspace.solve(&instance) == AssignmentStatus::Infeasible {
            return Restricted::Hall(clique.hall_set(&self.costs, self.workspace.violator()));
        }
        self.duals = Duals::new(clique.nodes.len(), clique.resources.len());
        self.duals.normalise(&self.costs, &self.workspace);
        Restricted::Duals(self.duals.of(clique))
    }
}

/// Returns whether `options`, the root-live options of one fragment at the
/// clique's rows, form a resource: at least two, at distinct rows, and every
/// two an ∞ pair.
fn is_resource(conflicts: &Conflicts, nodes: &[NodeId], options: &[(usize, usize)]) -> bool {
    options.len() >= 2
        && options.windows(2).all(|pair| pair[0].0 != pair[1].0)
        && options.iter().enumerate().all(|(index, &(row, option))| {
            options[index + 1..]
                .iter()
                .all(|&(other_row, other)| conflicts.is_infinite(nodes[row], option, nodes[other_row], other))
        })
}

fn lower<C: Cost>(first: C, second: C) -> C {
    if second < first { second } else { first }
}

/// The ∞ structure of an instance, from the sum of each node pair's
/// matrices: each option's fragment, the ∞ neighbours of each node and the ∞
/// entries of each pair.
struct Conflicts {
    /// Per node, the index of its first option in the flat option numbering,
    /// and the option count last.
    first_option: Vec<usize>,
    /// Per option in the flat numbering, its fragment's representative.
    fragments: Vec<usize>,
    /// Per node, its ∞ neighbours, ascending.
    neighbours: Vec<Vec<NodeId>>,
    /// Per node pair, the lower first, the ∞ entries of its summed matrix,
    /// row-major with rows the lower node's options.
    infinities: BTreeMap<(NodeId, NodeId), Vec<bool>>,
}

impl Conflicts {
    fn new<C: Cost>(instance: &Instance<C>) -> Self {
        let mut first_option = Vec::with_capacity(instance.node_count() + 1);
        let mut total = 0;
        for node in 0..instance.node_count() {
            first_option.push(total);
            total += instance.domain_size(NodeId::new(node));
        }
        first_option.push(total);
        let mut infinities: BTreeMap<(NodeId, NodeId), Vec<bool>> = BTreeMap::new();
        for edge in instance.edges() {
            let matrix = instance.matrix(edge.matrix());
            let entries = infinities
                .entry((edge.first(), edge.second()))
                .or_insert_with(|| vec![false; matrix.costs().len()]);
            for (entry, cost) in entries.iter_mut().zip(matrix.costs()) {
                *entry |= cost.is_infinite();
            }
        }
        let mut parents: Vec<usize> = (0..total).collect();
        let mut neighbours: Vec<BTreeSet<NodeId>> = vec![BTreeSet::new(); instance.node_count()];
        for (&(first, second), entries) in &infinities {
            let cols = instance.domain_size(second);
            let rows = instance.domain_size(first);
            if !entries.contains(&true) {
                continue;
            }
            neighbours[first.index()].insert(second);
            neighbours[second.index()].insert(first);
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
        let fragments = (0..total).map(|option| find(&mut parents, option)).collect();
        Self {
            first_option,
            fragments,
            neighbours: neighbours.into_iter().map(|set| set.into_iter().collect()).collect(),
            infinities,
        }
    }

    fn fragment(&self, node: NodeId, option: usize) -> usize {
        self.fragments[self.first_option[node.index()] + option]
    }

    fn is_adjacent(&self, first: NodeId, second: NodeId) -> bool {
        self.neighbours[first.index()].binary_search(&second).is_ok()
    }

    /// Returns whether the summed matrix of `first` and `second` forbids
    /// their options `option` and `other`.
    fn is_infinite(&self, first: NodeId, option: usize, second: NodeId, other: usize) -> bool {
        let (low, low_option, high, high_option) = if first < second {
            (first, option, second, other)
        } else {
            (second, other, first, option)
        };
        let cols = self.first_option[high.index() + 1] - self.first_option[high.index()];
        self.infinities
            .get(&(low, high))
            .is_some_and(|entries| entries[low_option * cols + high_option])
    }

    /// Returns the distinct greedy cliques of two or more live nodes, one per
    /// live seed node in ascending order, each grown through the seed's live
    /// ∞ neighbours by descending ∞ degree, then ascending id.
    fn candidates<C: Cost, O: Observer<C>>(&self, graph: &WorkingGraph<'_, C, O>) -> Vec<Vec<NodeId>> {
        let mut seen: BTreeSet<Vec<NodeId>> = BTreeSet::new();
        let mut cliques = Vec::new();
        for seed in (0..graph.node_count()).map(NodeId::new) {
            if graph.is_eliminated(seed) {
                continue;
            }
            let mut by_degree: Vec<NodeId> = self.neighbours[seed.index()]
                .iter()
                .copied()
                .filter(|&node| !graph.is_eliminated(node))
                .collect();
            by_degree.sort_by_key(|&node| (std::cmp::Reverse(self.neighbours[node.index()].len()), node));
            let mut clique = vec![seed];
            for node in by_degree {
                if clique.iter().all(|&member| self.is_adjacent(node, member)) {
                    clique.push(node);
                }
            }
            if clique.len() < 2 {
                continue;
            }
            let mut key = clique.clone();
            key.sort_unstable();
            if seen.insert(key) {
                cliques.push(clique);
            }
        }
        cliques
    }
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
