//! The reductions R0, RE and RI, which shrink a working graph while keeping
//! its optimum.
//!
//! - R0 eliminates a node without live edges, moving its least unary cost
//!   into c₀.
//! - RE disconnects an edge whose live entries all have one cost, moving that
//!   cost into the unary costs of its first endpoint.
//! - RI eliminates a node with one live edge by folding the edge into the
//!   neighbour, an EPT that needs no new matrix.
//!
//! Each rule writes only through the EPT kernel of [`WorkingGraph`], so the
//! trail can undo it and the observer sees every step. Afterwards c₀ plus the
//! optimum over the remaining nodes and live edges equals the optimum before,
//! and [`WorkingGraph::backpropagate`] extends an optimal assignment of the
//! remaining nodes into an optimal assignment of every node.
//!
//! The rules expect every live reparametrised unary and edge cost to be
//! non-negative, as after normalisation, and they keep it so. The kernel
//! panics on the negative move that a violation would cause.

use std::collections::VecDeque;

use campion_core::Cost;

use crate::model::NodeId;
use crate::working::{
    Adjacent, AtFirst, AtSecond, Elimination, EliminationRule, GraphEdge, Observer, Orientation, Reason, Side,
    WorkingGraph,
};

/// A node that a reduction left without live options, so no assignment of
/// the graph has a finite cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Wipeout {
    pub(crate) node: NodeId,
}

/// Applies RE, R0 and RI until none applies, or until a rule empties a domain.
///
/// The order is fixed (D18). Every live edge and every node starts on a FIFO
/// queue in id order. Edges go first: a queued edge that RE applies to is
/// disconnected and its endpoints are queued. With no edge queued, the next
/// node gets R0 or RI if its degree is zero or one, which queues the
/// neighbour of RI, and the neighbour's edges if it lost options. A rule's
/// condition is checked when its edge or node leaves the queue.
///
/// On a [`Wipeout`] the graph is left partly reduced, and the caller can undo
/// to a mark taken before.
pub(crate) fn reduce<C: Cost, Obs: Observer<C>>(graph: &mut WorkingGraph<'_, C, Obs>) -> Result<(), Wipeout> {
    let mut edges = Worklist::full(graph.edge_count());
    let mut nodes = Worklist::full(graph.node_count());
    loop {
        if let Some(index) = edges.pop() {
            let edge = GraphEdge::new(index);
            if graph.is_live(edge) && remove_independent_edge(graph, edge) {
                let (first, second) = graph.endpoints(edge);
                nodes.push(first.index());
                nodes.push(second.index());
            }
        } else if let Some(index) = nodes.pop() {
            let node = NodeId::new(index);
            if graph.is_eliminated(node) {
                continue;
            }
            match graph.degree(node) {
                0 => eliminate_degree_zero(graph, node)?,
                1 => {
                    let used = graph.adjacent(node)[0];
                    let options = graph.domain(used.neighbour).count();
                    eliminate_degree_one(graph, node, used)?;
                    nodes.push(used.neighbour.index());
                    if graph.domain(used.neighbour).count() < options {
                        for entry in graph.adjacent(used.neighbour) {
                            edges.push(entry.edge.index());
                        }
                    }
                }
                _ => {}
            }
        } else {
            return Ok(());
        }
    }
}

/// R0: eliminates `node`, which has no live edges, after moving its least
/// live unary cost into c₀.
fn eliminate_degree_zero<C: Cost, Obs: Observer<C>>(
    graph: &mut WorkingGraph<'_, C, Obs>,
    node: NodeId,
) -> Result<(), Wipeout> {
    remove_infinite_unary(graph, node)?;
    let least = lowest(graph.domain(node).iter().map(|option| graph.unary_cost(node, option)));
    graph.project_unary(node, least);
    graph.eliminate(Elimination {
        node,
        rule: EliminationRule::DegreeZero,
    });
    Ok(())
}

/// RE: if the live entries of `edge` all have one finite cost, moves that
/// cost into the unary costs of the edge's first endpoint and disconnects the
/// edge. Returns whether it did.
///
/// Only live entries count, so the rule can apply although the matrix, and
/// its metadata, is not constant.
fn remove_independent_edge<C: Cost, Obs: Observer<C>>(graph: &mut WorkingGraph<'_, C, Obs>, edge: GraphEdge) -> bool {
    let Some(cost) = live_constant(graph, edge) else {
        return false;
    };
    let (first, _) = graph.endpoints(edge);
    for option in 0..graph.domain(first).len() {
        if graph.domain(first).contains(option) {
            graph.project_edge(edge, Side::First, option, cost);
        }
    }
    graph.disconnect(edge);
    true
}

/// Returns the cost of every live entry of `edge`, if they all have the same
/// finite cost.
fn live_constant<C: Cost, Obs: Observer<C>>(graph: &WorkingGraph<'_, C, Obs>, edge: GraphEdge) -> Option<C> {
    let (first, second) = graph.endpoints(edge);
    let matrix = graph.reparametrised::<AtFirst>(edge);
    let mut costs = graph
        .domain(first)
        .iter()
        .flat_map(|row| graph.domain(second).iter().map(move |col| (row, col)))
        .map(|(row, col)| matrix.cost(row, col));
    let constant = costs.next()?;
    (!constant.is_infinite() && costs.all(|cost| cost == constant)).then_some(constant)
}

/// RI: folds `used`, the only live edge of `node`, into its neighbour,
/// disconnects it and eliminates `node`.
///
/// Returns a [`Wipeout`] if `node` or its neighbour has no live option left.
fn eliminate_degree_one<C: Cost, Obs: Observer<C>>(
    graph: &mut WorkingGraph<'_, C, Obs>,
    node: NodeId,
    used: Adjacent,
) -> Result<(), Wipeout> {
    remove_infinite_unary(graph, node)?;
    match used.side {
        Side::First => fold_into_neighbour::<_, _, AtFirst>(graph, node, used),
        Side::Second => fold_into_neighbour::<_, _, AtSecond>(graph, node, used),
    }
    graph.disconnect(used.edge);
    graph.eliminate(Elimination {
        node,
        rule: EliminationRule::DegreeOne { used },
    });
    if graph.domain(used.neighbour).count() == 0 {
        return Err(Wipeout { node: used.neighbour });
    }
    Ok(())
}

/// Moves the live unary costs of `node` into `used`, its edge at side
/// `O`, then the least cost of each live option of the neighbour over the
/// edge into the neighbour. An option of the neighbour whose costs are all ∞
/// is removed instead.
///
/// Afterwards the live unary costs of `node` are zero, and every live option
/// of the neighbour costs zero with some live option of `node`.
fn fold_into_neighbour<C: Cost, Obs: Observer<C>, O: Orientation>(
    graph: &mut WorkingGraph<'_, C, Obs>,
    node: NodeId,
    used: Adjacent,
) {
    let (edge, neighbour) = (used.edge, used.neighbour);
    for own in 0..graph.domain(node).len() {
        if graph.domain(node).contains(own) {
            let cost = graph.unary_cost(node, own);
            graph.extend_edge(edge, O::SIDE, own, cost);
        }
    }
    // Each least cost reads Δ at `node`, which no longer changes, and Δ at the
    // neighbour's own option, so reads and moves can alternate.
    for other in 0..graph.domain(neighbour).len() {
        if !graph.domain(neighbour).contains(other) {
            continue;
        }
        let matrix = graph.reparametrised::<O>(edge);
        let least = lowest(graph.domain(node).iter().map(|own| matrix.cost(own, other)));
        if least.is_infinite() {
            graph.remove_option(neighbour, other, Reason::InfiniteSupport { edge });
        } else {
            graph.project_edge(edge, O::SIDE.other(), other, least);
        }
    }
}

/// Removes the live options of `node` whose unary cost is ∞, which no cost
/// move may carry. Returns a [`Wipeout`] if none is left.
fn remove_infinite_unary<C: Cost, Obs: Observer<C>>(
    graph: &mut WorkingGraph<'_, C, Obs>,
    node: NodeId,
) -> Result<(), Wipeout> {
    for option in 0..graph.domain(node).len() {
        if graph.domain(node).contains(option) && graph.unary_cost(node, option).is_infinite() {
            graph.remove_option(node, option, Reason::InfiniteUnary);
        }
    }
    if graph.domain(node).count() == 0 {
        return Err(Wipeout { node });
    }
    Ok(())
}

/// Returns the lowest of `costs`, or ∞ if there are none.
fn lowest<C: Cost>(costs: impl Iterator<Item = C>) -> C {
    costs.fold(C::INFINITY, |lowest, cost| if cost < lowest { cost } else { lowest })
}

/// A FIFO queue of indices below a fixed length, each queued at most once at
/// a time.
struct Worklist {
    queue: VecDeque<usize>,
    queued: Vec<bool>,
}

impl Worklist {
    /// Returns a queue holding every index below `len` in ascending order.
    fn full(len: usize) -> Self {
        Self {
            queue: (0..len).collect(),
            queued: vec![true; len],
        }
    }

    /// Queues `index` unless it is already queued.
    fn push(&mut self, index: usize) {
        if !self.queued[index] {
            self.queued[index] = true;
            self.queue.push_back(index);
        }
    }

    fn pop(&mut self) -> Option<usize> {
        let index = self.queue.pop_front()?;
        self.queued[index] = false;
        Some(index)
    }
}

#[cfg(test)]
mod tests {
    use std::iter::zip;

    use campion_core::{Limits, SolutionChecker};
    use campion_testkit::{property_config, proven_optimum, shuffled};
    use proptest::prelude::*;
    use proptest::sample::Index;
    use proptest::test_runner::TestCaseError;

    use super::*;
    use crate::bitset::Bitset;
    use crate::brute_force;
    use crate::generators::{Uniform, uniform};
    use crate::model::Instance;
    use crate::working::{EventKind, Recorded, Recorder, WorkerId};

    const INF: i64 = i64::MAX;
    const WORKER: WorkerId = WorkerId(3);

    /// An edge to add: the two node indices and the matrix's costs, row by row.
    type EdgeSpec = (usize, usize, Vec<i64>);

    fn build(unary: &[Vec<i64>], edges: &[EdgeSpec]) -> Instance<i64> {
        let mut builder = Instance::builder();
        let nodes: Vec<NodeId> = unary
            .iter()
            .map(|costs| builder.add_node(costs.clone()).unwrap())
            .collect();
        for (from, to, costs) in edges {
            let (rows, cols) = (unary[*from].len(), unary[*to].len());
            let matrix = builder.add_matrix(rows, cols, costs[..rows * cols].to_vec()).unwrap();
            builder.add_edge(nodes[*from], nodes[*to], matrix).unwrap();
        }
        builder.build().unwrap()
    }

    fn cost() -> impl Strategy<Value = i64> {
        prop_oneof![9 => -5..=5_i64, 1 => Just(INF)]
    }

    /// Forests of up to eight nodes. Each node after the first is either a
    /// root or the child of an earlier node, and the nodes are then numbered
    /// in a drawn order, so that a parent's id can be above its child's.
    fn forests() -> impl Strategy<Value = Instance<i64>> {
        (1..=8_usize)
            .prop_flat_map(|nodes| {
                let unary = prop::collection::vec(prop::collection::vec(cost(), 1..=3), nodes);
                let parents = prop::collection::vec(prop::option::of(any::<Index>()), nodes);
                let matrices = prop::collection::vec(prop::collection::vec(cost(), 9), nodes);
                (unary, parents, matrices, any::<u64>())
            })
            .prop_map(|(unary, parents, matrices, salt)| {
                let ids = shuffled(unary.len(), salt);
                let mut unary_by_id = vec![Vec::new(); unary.len()];
                for (costs, &id) in zip(unary, &ids) {
                    unary_by_id[id] = costs;
                }
                let edges: Vec<EdgeSpec> = zip(parents, matrices)
                    .enumerate()
                    .skip(1)
                    .filter_map(|(child, (parent, costs))| Some((ids[child], ids[parent?.index(child)], costs)))
                    .collect();
                build(&unary_by_id, &edges)
            })
    }

    /// Instances from [`uniform`], small enough for brute force.
    fn generated<C: Cost>(to_cost: fn(i64) -> C) -> impl Strategy<Value = Instance<C>> {
        (1..=6_usize, 1..=3_usize, 0..=70_u32, 0..=25_u32, any::<u64>()).prop_map(
            move |(nodes, max_options, edge_percent, forbidden_percent, seed)| {
                let parameters = Uniform {
                    nodes,
                    max_options,
                    edge_percent,
                    forbidden_percent,
                    max_magnitude: 5,
                };
                uniform(&parameters, seed, to_cost).unwrap()
            },
        )
    }

    fn optimum<C: Cost>(instance: &Instance<C>) -> Option<C> {
        let report = brute_force::solve(instance, Limits::default()).unwrap();
        proven_optimum(instance, &report.outcome)
    }

    fn graph_edges<C: Cost, Obs: Observer<C>>(graph: &WorkingGraph<'_, C, Obs>) -> impl Iterator<Item = GraphEdge> {
        (0..graph.edge_count()).map(GraphEdge::new)
    }

    /// Returns what remains of `graph` as an instance, with the graph's id of
    /// each of its nodes. Its nodes are the uneliminated nodes in id order,
    /// with their reparametrised unary costs, and its edges are the live
    /// edges, with their reparametrised matrices. Removed options cost ∞.
    fn residual<C: Cost>(graph: &WorkingGraph<'_, C>) -> (Instance<C>, Vec<NodeId>) {
        let remaining: Vec<NodeId> = (0..graph.node_count())
            .map(NodeId::new)
            .filter(|&node| !graph.is_eliminated(node))
            .collect();
        let is_live = |node: NodeId, option| graph.domain(node).contains(option);
        let mut builder = Instance::builder();
        for &node in &remaining {
            let costs = (0..graph.domain(node).len())
                .map(|option| {
                    if is_live(node, option) {
                        graph.unary_cost(node, option)
                    } else {
                        C::INFINITY
                    }
                })
                .collect();
            builder.add_node(costs).unwrap();
        }
        let residual_id = |node| NodeId::new(remaining.binary_search(&node).unwrap());
        for edge in graph_edges(graph).filter(|&edge| graph.is_live(edge)) {
            let (first, second) = graph.endpoints(edge);
            let matrix = graph.reparametrised::<AtFirst>(edge);
            let (rows, cols) = (graph.domain(first).len(), graph.domain(second).len());
            let costs = (0..rows)
                .flat_map(|row| (0..cols).map(move |col| (row, col)))
                .map(|(row, col)| {
                    if is_live(first, row) && is_live(second, col) {
                        matrix.cost(row, col)
                    } else {
                        C::INFINITY
                    }
                })
                .collect();
            let matrix = builder.add_matrix(rows, cols, costs).unwrap();
            builder
                .add_edge(residual_id(first), residual_id(second), matrix)
                .unwrap();
        }
        (builder.build().unwrap(), remaining)
    }

    /// Checks that after reducing `instance`, c₀ plus the optimum of what
    /// remains is its optimum, and that backpropagating an optimal assignment
    /// of what remains gives an optimal assignment. Then checks that undo
    /// restores the graph exactly, and that reducing again gives the same
    /// graph.
    fn check_reduction<C: Cost>(instance: &Instance<C>) -> Result<(), TestCaseError> {
        let optimum = optimum(instance);
        let mut graph = WorkingGraph::new(instance);
        let (start, unreduced) = (graph.mark(), graph.clone());

        let reduced = reduce(&mut graph);

        if reduced.is_err() {
            prop_assert_eq!(optimum, None);
        } else {
            let (residual, remaining) = residual(&graph);
            let outcome = brute_force::solve(&residual, Limits::default()).unwrap().outcome;
            let residual_optimum = proven_optimum(&residual, &outcome);
            let total = residual_optimum.map(|cost| instance.offset().plus(graph.constant()).plus(cost));
            prop_assert_eq!(total, optimum);
            if let Some(solution) = outcome.solution() {
                let mut assignment = vec![0; instance.node_count()];
                for (node, &option) in zip(&remaining, solution.assignment()) {
                    assignment[node.index()] = option;
                }
                graph.backpropagate(&mut assignment);
                prop_assert_eq!(instance.recompute_cost(&assignment).ok(), optimum);
            }
        }
        let reduced_graph = graph.clone();
        graph.undo_to(start);
        prop_assert_eq!(&graph, &unreduced);
        prop_assert_eq!(reduce(&mut graph), reduced);
        prop_assert_eq!(graph, reduced_graph);
        Ok(())
    }

    /// Checks that a forest reduces to the empty graph unless it has no
    /// assignment of finite cost, that backpropagation then gives an optimal
    /// assignment, and that the observer saw one event per elimination.
    fn check_forest(instance: &Instance<i64>) -> Result<(), TestCaseError> {
        let optimum = optimum(instance);
        let mut graph = WorkingGraph::with_observer(instance, WORKER, Recorder::default());

        let reduced = reduce(&mut graph);

        prop_assert_eq!(reduced.is_err(), optimum.is_none());
        if reduced.is_err() {
            return Ok(());
        }
        prop_assert_eq!(graph.eliminations().len(), instance.node_count());
        prop_assert!(graph_edges(&graph).all(|edge| !graph.is_live(edge)));
        prop_assert_eq!(Some(instance.offset().plus(graph.constant())), optimum);
        let mut assignment = vec![0; instance.node_count()];
        graph.backpropagate(&mut assignment);
        prop_assert_eq!(instance.recompute_cost(&assignment).ok(), optimum);
        check_elimination_events(&graph)
    }

    /// Checks that the recorded elimination events are the graph's
    /// eliminations in order, each with the node's domain, and that each used
    /// edge is disconnected and joins the node to the named neighbour.
    fn check_elimination_events(graph: &WorkingGraph<'_, i64, Recorder<i64>>) -> Result<(), TestCaseError> {
        let events = elimination_events(graph.observer());
        prop_assert_eq!(events.len(), graph.eliminations().len());
        for ((worker, elimination, domain), expected) in zip(events, graph.eliminations()) {
            prop_assert_eq!(worker, WORKER);
            prop_assert_eq!(elimination, expected);
            prop_assert_eq!(domain, graph.domain(elimination.node));
            for used in elimination.used() {
                prop_assert!(!graph.is_live(used.edge));
                prop_assert_eq!(graph.endpoint(used.edge, used.side), elimination.node);
                prop_assert_eq!(graph.endpoint(used.edge, used.side.other()), used.neighbour);
            }
        }
        Ok(())
    }

    fn elimination_events(recorder: &Recorder<i64>) -> Vec<(WorkerId, &Elimination, &Bitset)> {
        recorder
            .0
            .iter()
            .filter_map(|event| match event {
                Recorded::NodeEliminated {
                    worker,
                    elimination,
                    domain,
                } => Some((*worker, elimination, domain)),
                Recorded::Kernel(_) => None,
            })
            .collect()
    }

    proptest! {
        #![proptest_config(property_config())]

        #[test]
        fn forests_reduce_to_an_optimal_assignment(instance in forests()) {
            check_forest(&instance)?;
            check_reduction(&instance)?;
        }

        #[test]
        fn reductions_keep_the_optimum_on_i64(instance in generated(|draw| draw)) {
            check_reduction(&instance)?;
        }

        #[test]
        fn reductions_keep_the_optimum_on_dyadic_f64(instance in generated(|draw| draw as f64 / 8.0)) {
            check_reduction(&instance)?;
        }
    }

    fn full_domain(size: usize) -> Bitset {
        let mut domain = Bitset::new(size);
        for option in 0..size {
            domain.insert(option);
        }
        domain
    }

    #[test]
    fn each_elimination_emits_one_event_in_the_driver_order() {
        // The path 0–1–2 and the isolated node 3, with no constant matrix.
        let instance = build(
            &[vec![0, 2], vec![1, 0], vec![0, 0], vec![3, 1]],
            &[(0, 1, vec![0, 1, 1, 0]), (1, 2, vec![2, 0, 0, 2])],
        );
        let mut graph = WorkingGraph::with_observer(&instance, WORKER, Recorder::default());

        reduce(&mut graph).unwrap();

        let degree_one = |node, neighbour, edge| Elimination {
            node: NodeId::new(node),
            rule: EliminationRule::DegreeOne {
                used: Adjacent {
                    neighbour: NodeId::new(neighbour),
                    edge: GraphEdge::new(edge),
                    side: Side::First,
                },
            },
        };
        let degree_zero = |node| Elimination {
            node: NodeId::new(node),
            rule: EliminationRule::DegreeZero,
        };
        let expected = [degree_one(0, 1, 0), degree_one(1, 2, 1), degree_zero(2), degree_zero(3)];
        let domain = full_domain(2);
        let events: Vec<_> = expected
            .iter()
            .map(|elimination| (WORKER, elimination, &domain))
            .collect();
        assert_eq!(elimination_events(graph.observer()), events);
        assert_eq!(graph.eliminations(), expected);
    }

    /// The triangle a–b–c, where only RE can apply, and only to ab once b
    /// loses option 1.
    fn triangle() -> Instance<i64> {
        build(
            &[vec![0, 1], vec![0, 0], vec![2, 0]],
            &[
                (0, 1, vec![1, 0, 1, 3]),
                (1, 2, vec![0, 2, 2, 0]),
                (0, 2, vec![0, 1, 3, 0]),
            ],
        )
    }

    #[test]
    fn re_removes_an_edge_whose_live_entries_are_constant() {
        let instance = triangle();
        let ab = GraphEdge::new(0);
        assert!(!instance.metadata(instance.edges()[0].matrix()).is_constant);
        let mut graph = WorkingGraph::with_observer(&instance, WORKER, Recorder::default());
        graph.remove_option(NodeId::new(1), 1, Reason::Decision);

        reduce(&mut graph).unwrap();

        let events = &graph.observer().0;
        let disconnected = events.iter().position(
            |event| matches!(event, Recorded::Kernel(event) if event.kind == EventKind::EdgeDisconnected { edge: ab }),
        );
        let first_elimination = events
            .iter()
            .position(|event| matches!(event, Recorded::NodeEliminated { .. }));
        assert!(disconnected.unwrap() < first_elimination.unwrap());
        assert_eq!(graph.eliminations().len(), 3);
        // With b at option 0, a = 0 and c = 0 cost 0 + 1 + 0 + 0 + 2.
        assert_eq!(instance.offset().plus(graph.constant()), 3);
        let mut assignment = vec![0; 3];
        graph.backpropagate(&mut assignment);
        assert_eq!(instance.recompute_cost(&assignment), Ok(3));
    }

    #[test]
    fn re_leaves_an_edge_whose_live_entries_differ() {
        let instance = triangle();
        let mut graph = WorkingGraph::new(&instance);

        reduce(&mut graph).unwrap();

        assert_eq!(graph, WorkingGraph::new(&instance));
    }
}
