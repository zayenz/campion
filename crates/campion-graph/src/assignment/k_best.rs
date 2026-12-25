//! The k cheapest assignments by Murty's partitioning, each subproblem re-solved from
//! its parent's matching and potentials, as Miller, Stone and Cox do.

use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;

use campion_core::Cost;

use super::search::Basis;
use super::{AssignmentError, AssignmentOutcome, AssignmentStatus, AssignmentWorkspace, Instance};
use crate::{EdgeId, Graph, NodeId, Sides};

/// One of the cheapest assignments of a [`Graph`], which
/// [`k_best_assignments`] lists.
#[derive(Debug, Clone, PartialEq)]
pub struct CostedAssignment<C> {
    /// The chosen edges, in ascending id order.
    pub edges: Vec<EdgeId>,
    /// The total cost of `edges`, summed in ascending id order.
    pub cost: C,
}

/// Finds the `k` cheapest distinct assignments of `graph`, in non-decreasing order of
/// cost, as the [module documentation](super#k-best-assignments) describes. `costs`
/// has one cost per edge, indexed by [`EdgeId`]. Two assignments are distinct when
/// their sets of edges differ, so parallel edges give distinct assignments. If fewer
/// than `k` exist, the list holds them all. If none exists, whatever `k` is, the
/// outcome is infeasible.
///
/// ```
/// use campion_graph::assignment::{AssignmentOutcome, Instance, k_best_assignments};
/// use campion_graph::{EdgeId, Graph, Sides};
///
/// // Edges 0 and 1 join nodes 0 and 2 at different costs.
/// let graph = Graph::from_edges(4, &[0, 0, 1, 0, 1], &[2, 2, 3, 3, 2])?;
/// let sides = Sides::new(&graph, vec![false, false, true, true])?;
/// let costs = [1_i64, 4, 2, 3, 3];
///
/// let AssignmentOutcome::Optimal(found) = k_best_assignments(&graph, &sides, &costs, 5)? else {
///     panic!("the graph has a perfect matching");
/// };
/// let found_costs: Vec<i64> = found.iter().map(|assignment| assignment.cost).collect();
/// assert_eq!(found_costs, [3, 6, 6]);
/// assert_eq!(found[0].edges, [EdgeId::new(0), EdgeId::new(2)]);
///
/// let instance = Instance::new(&graph, &sides, &costs)?;
/// let claimed: Vec<Vec<EdgeId>> = found.into_iter().map(|assignment| assignment.edges).collect();
/// assert_eq!(instance.check_k_best(&claimed), Ok(found_costs));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn k_best_assignments<C: Cost + Copy>(
    graph: &Graph,
    sides: &Sides,
    costs: &[C],
    k: usize,
) -> Result<AssignmentOutcome<Vec<CostedAssignment<C>>>, AssignmentError> {
    let instance = Instance::new(graph, sides, costs)?;
    Ok(PartitionSearch::new(instance).run(k))
}

/// The state of one partition search: the subproblems in the queue, the bases that
/// their solves start from, and one workspace that solves them all.
struct PartitionSearch<'a, C> {
    instance: Instance<'a, C>,
    workspace: AssignmentWorkspace<C>,
    /// The costs of the subproblem being solved, refilled for each.
    costs: Vec<C>,
    /// The basis of each subproblem whose assignment was listed, which its children
    /// re-solve from.
    parents: Vec<Basis<C>>,
    queue: BinaryHeap<Reverse<Candidate<C>>>,
    /// How many candidates have entered the queue.
    pushed: u64,
    /// Per node, whether a forced edge of the child being bounded ends there.
    is_taken: Vec<bool>,
}

impl<'a, C: Cost + Copy> PartitionSearch<'a, C> {
    fn new(instance: Instance<'a, C>) -> Self {
        Self {
            instance,
            workspace: AssignmentWorkspace::new(),
            costs: Vec::new(),
            parents: Vec::new(),
            queue: BinaryHeap::new(),
            pushed: 0,
            is_taken: vec![false; instance.graph.node_count() as usize],
        }
    }

    /// Solves the whole instance, and then lists the cheapest candidate of the queue
    /// until it has `k`, solving a bounded candidate when it comes first and
    /// partitioning a solved one when it lists it.
    fn run(mut self, k: usize) -> AssignmentOutcome<Vec<CostedAssignment<C>>> {
        if self.workspace.solve(&self.instance) == AssignmentStatus::Infeasible {
            return AssignmentOutcome::Infeasible {
                violator: self.workspace.violator().to_vec(),
            };
        }
        self.push_solved(Constraints::default());
        let mut found = Vec::new();
        while found.len() < k {
            let Some(Reverse(candidate)) = self.queue.pop() else {
                break;
            };
            match candidate.state {
                State::Bounded { parent } => self.solve_child(candidate.constraints, parent),
                State::Solved { basis, edges } => {
                    if found.len() + 1 < k {
                        self.push_children(&candidate.constraints, basis, &edges);
                    }
                    found.push(CostedAssignment {
                        edges,
                        cost: candidate.key,
                    });
                }
            }
        }
        AssignmentOutcome::Optimal(found)
    }

    /// Solves the subproblem of `constraints` exactly, from the basis of its parent,
    /// and queues its assignment, unless it has none.
    fn solve_child(&mut self, constraints: Constraints, parent: usize) {
        constraints.refill_costs(&self.instance, &mut self.costs);
        let subproblem = self.instance.with_costs(&self.costs);
        if self.workspace.reoptimise_from(&subproblem, &self.parents[parent]) == AssignmentStatus::Optimal {
            self.push_solved(constraints);
        }
    }

    /// Queues the result that the workspace holds, the optimal assignment of the
    /// subproblem of `constraints`.
    fn push_solved(&mut self, constraints: Constraints) {
        let state = State::Solved {
            basis: self.workspace.basis(),
            edges: self.workspace.edges().to_vec(),
        };
        self.push(constraints, self.workspace.cost(), state);
    }

    /// Splits what remains of the subproblem of `constraints` once its assignment,
    /// `edges`, solved from `basis`, is listed, and queues each part with a lower bound.
    /// With e_1 to e_n the edges that it does not force, part t forbids e_t and forces
    /// e_1 to e_(t-1), so the parts share no assignment and miss none but `edges`.
    fn push_children(&mut self, constraints: &Constraints, basis: Basis<C>, edges: &[EdgeId]) {
        let parent = self.load_parent(constraints, basis);
        let free: Vec<EdgeId> = edges
            .iter()
            .copied()
            .filter(|edge| !constraints.forced.contains(edge))
            .collect();
        let mut forced = constraints.forced.clone();
        for &edge in &free {
            let bound = self.child_bound(edge);
            if !bound.is_infinite() {
                let mut forbidden = constraints.forbidden.clone();
                forbidden.push(edge);
                let child = Constraints {
                    forced: forced.clone(),
                    forbidden,
                };
                self.push(child, bound, State::Bounded { parent });
            }
            forced.push(edge);
            let [_, larger] = self.ends(edge);
            self.is_taken[larger.index()] = true;
        }
        for &edge in &free {
            let [_, larger] = self.ends(edge);
            self.is_taken[larger.index()] = false;
        }
    }

    /// Restores `basis` onto the subproblem of `constraints`, which it solves, so that
    /// the workspace holds that subproblem's forced-pair costs, keeps `basis` for the
    /// children's solves, and returns its index in `parents`.
    fn load_parent(&mut self, constraints: &Constraints, basis: Basis<C>) -> usize {
        constraints.refill_costs(&self.instance, &mut self.costs);
        let subproblem = self.instance.with_costs(&self.costs);
        let status = self.workspace.reoptimise_from(&subproblem, &basis);
        debug_assert_eq!(
            status,
            AssignmentStatus::Optimal,
            "a listed basis solves its own subproblem"
        );
        self.workspace.compute_forced_costs(&subproblem);
        self.parents.push(basis);
        self.parents.len() - 1
    }

    /// Returns a lower bound on the cost of the child that forbids `edge` and forces the
    /// earlier free edges, whose ends on the larger side `is_taken` marks. An infinite
    /// bound shows that the child has no assignment. Every assignment of the child gives
    /// `edge`'s end on the smaller side another edge, and so costs at least that edge's
    /// forced cost in the parent, which the workspace holds. For the first child the
    /// least of those is exact.
    fn child_bound(&self, edge: EdgeId) -> C {
        let graph = self.instance.graph;
        let forced_costs = self.workspace.forced_costs();
        let [smaller, _] = self.ends(edge);
        graph
            .arcs(smaller)
            .iter()
            .filter(|&&arc| arc.edge() != edge && !self.is_taken[graph.head(arc).index()])
            .map(|arc| forced_costs[arc.edge().index()])
            .fold(C::INFINITY, |lowest, cost| if cost < lowest { cost } else { lowest })
    }

    /// Returns the ends of an edge of an assignment, the end on the smaller side first.
    fn ends(&self, edge: EdgeId) -> [NodeId; 2] {
        self.instance.oriented(self.instance.graph.ends(edge))
    }

    fn push(&mut self, constraints: Constraints, key: C, state: State<C>) {
        self.queue.push(Reverse(Candidate {
            constraints,
            key,
            sequence: self.pushed,
            state,
        }));
        self.pushed += 1;
    }
}

/// What a subproblem demands of its assignments beyond the whole instance.
#[derive(Debug, Clone, Default)]
struct Constraints {
    /// The edges that every assignment of the subproblem uses.
    forced: Vec<EdgeId>,
    /// The edges that no assignment of the subproblem uses.
    forbidden: Vec<EdgeId>,
}

impl Constraints {
    /// Refills `costs` with those of the subproblem: the costs of `instance`, with
    /// every forbidden edge infinite, and every other edge at either end of a forced
    /// edge infinite, parallel edges included. Costs only rise, so the checks of
    /// [`Instance::new`] still hold.
    fn refill_costs<C: Cost + Copy>(&self, instance: &Instance<'_, C>, costs: &mut Vec<C>) {
        costs.clear();
        costs.extend_from_slice(instance.costs);
        for &edge in &self.forbidden {
            costs[edge.index()] = C::INFINITY;
        }
        let graph = instance.graph;
        for &edge in &self.forced {
            for end in graph.ends(edge) {
                for &arc in graph.arcs(end) {
                    if arc.edge() != edge {
                        costs[arc.edge().index()] = C::INFINITY;
                    }
                }
            }
        }
    }
}

/// A subproblem in the queue.
struct Candidate<C> {
    constraints: Constraints,
    /// The cost of the subproblem's assignment once solved, and a lower bound on it
    /// before.
    key: C,
    /// How many candidates entered the queue before it, which breaks the last ties.
    sequence: u64,
    state: State<C>,
}

/// Whether a candidate is solved.
enum State<C> {
    /// Not yet solved, and the index in `parents` of the basis that its solve starts
    /// from.
    Bounded { parent: usize },
    /// Solved, with the basis of its optimal assignment and that assignment's edges.
    Solved { basis: Basis<C>, edges: Vec<EdgeId> },
}

impl<C> State<C> {
    /// Returns the rank of the state on equal keys. A solved candidate comes first,
    /// because no bounded one of that key can cost less.
    fn rank(&self) -> u8 {
        match self {
            Self::Solved { .. } => 0,
            Self::Bounded { .. } => 1,
        }
    }
}

/// Candidates order by key, then solved before bounded, then by sequence, so the least
/// comes first. Validated costs are never NaN, so the keys are ordered.
impl<C: Cost + Copy> Ord for Candidate<C> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key
            .partial_cmp(&other.key)
            .expect("validated costs are ordered")
            .then(self.state.rank().cmp(&other.state.rank()))
            .then(self.sequence.cmp(&other.sequence))
    }
}

impl<C: Cost + Copy> PartialOrd for Candidate<C> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<C: Cost + Copy> PartialEq for Candidate<C> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl<C: Cost + Copy> Eq for Candidate<C> {}
