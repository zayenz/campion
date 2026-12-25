use campion_core::{Cost, Lex, SolutionChecker};
use campion_testkit::property_config;
use proptest::prelude::*;
use proptest::sample::Index;
use proptest::test_runner::TestCaseError;

use super::*;
use crate::bitset::Bitset;
use crate::generators::{Uniform, uniform};
use crate::model::Assignment;
use crate::propagation::Rules;
use crate::testing::{Priced, finite_assignments, generated, is_within_domains};
use crate::working::{
    AtFirst, EdgeEvidence, Elimination, Event, EventKind, Explanation, GraphEdge, Recorded, Recorder,
};

const INF: i64 = i64::MAX;

/// Hard propagation, R0, RE and RI, and both projections.
const BASELINE: Classes = Classes::SEARCH;

/// The baseline with RII and RM, whose created edges leave no certificate.
const ALL_RULES: Classes = Classes {
    reductions: Some(Rules::ALL),
    ..BASELINE
};

/// Hard propagation and both projections, so that no node is eliminated.
const NO_REDUCTIONS: Classes = Classes {
    reductions: None,
    ..BASELINE
};

/// The baseline and the baseline with RII and RM, each also with directional
/// projection, so that FDAC runs over setup and created edges, and with
/// existential projection as well, on a budget of one repair, which falls
/// back to FDAC, and of 10,000.
const CONFIGURATIONS: [Classes; 8] = [
    BASELINE,
    ALL_RULES,
    fdac(BASELINE),
    fdac(ALL_RULES),
    edac(BASELINE, 1),
    edac(ALL_RULES, 1),
    edac(BASELINE, 10_000),
    edac(ALL_RULES, 10_000),
];

/// `classes` with directional projection.
const fn fdac(classes: Classes) -> Classes {
    Classes {
        directional_projection: true,
        ..classes
    }
}

/// `classes` with directional projection and existential projection on
/// `budget` repairs per run.
const fn edac(classes: Classes, budget: u64) -> Classes {
    Classes {
        existential_projection: Some(budget),
        ..fdac(classes)
    }
}

/// A drawn decision: a node, an option, and whether to assign the option or
/// remove it.
type Draw = (Index, Index, bool);

fn decision(node: NodeId, option: usize, assign: bool) -> Decision {
    if assign {
        Decision::Assign { node, option }
    } else {
        Decision::Remove { node, option }
    }
}

/// Returns the path that incremental search under ∞ takes on `instance` with
/// `settings`, propagating after each decision. Each draw picks a node that is
/// not eliminated and has more than one live option, and one of its live
/// options. The path ends when propagation fails or no node can be picked.
fn explored_path<C: PruningTop + Copy>(instance: &Instance<C>, settings: Settings, draws: &[Draw]) -> Vec<Decision> {
    let mut state = SearchState::new(instance, settings, &[]);
    if state.propagate(C::INFINITY, Stop::AtFixpoint) != Ok(Outcome::Stable) {
        return Vec::new();
    }
    for &draw in draws {
        let Some(applied) = apply_draw(&mut state, draw) else {
            break;
        };
        applied.unwrap();
        if state.propagate(C::INFINITY, Stop::AtFixpoint) != Ok(Outcome::Stable) {
            break;
        }
    }
    state.path().to_vec()
}

/// Applies the decision that `draw` picks on `state`, on a node that is not
/// eliminated and has more than one live option, at one of its live options.
/// Returns `None` if no node can be picked.
fn apply_draw<C: PruningTop + Copy, Obs: Observer<C>>(
    state: &mut SearchState<'_, C, Obs>,
    (node, option, assign): Draw,
) -> Option<Result<DecisionId, StateError<C>>> {
    let graph = state.graph();
    let open: Vec<NodeId> = (0..graph.node_count())
        .map(NodeId::new)
        .filter(|&node| !graph.is_eliminated(node) && graph.domain(node).count() > 1)
        .collect();
    if open.is_empty() {
        return None;
    }
    let node = *node.get(&open);
    let options: Vec<usize> = graph.domain(node).iter().collect();
    Some(state.apply(decision(node, *option.get(&options), assign)))
}

/// Returns ∞, then the optimum of `finite` and one above it, if there is an
/// optimum: upper bounds that prune nothing, all but the optimal
/// assignments, and every assignment.
fn upper_bounds(finite: &[Priced<i64>]) -> Vec<i64> {
    let optimum = finite.iter().map(|priced| priced.cost).min();
    [INF]
        .into_iter()
        .chain(optimum.map(|cost| [cost + 1, cost]).into_iter().flatten())
        .collect()
}

fn satisfies(assignment: &[usize], decisions: &[Decision]) -> bool {
    decisions
        .iter()
        .all(|decision| decision.permits(assignment[decision.node().index()]))
}

/// Checks that every assignment in `finite` that satisfies the assumptions
/// and path of `state` and costs less than `upper_bound` lies within its
/// domains, and that `outcome` is a failure only if there is none.
fn check_sound<Obs: Observer<i64>>(
    state: &SearchState<'_, i64, Obs>,
    outcome: Outcome,
    finite: &[Priced<i64>],
    upper_bound: i64,
) -> Result<(), TestCaseError> {
    let decisions: Vec<Decision> = state.assumptions().iter().chain(state.path()).copied().collect();
    let mut kept = finite
        .iter()
        .filter(|priced| priced.cost < upper_bound && satisfies(&priced.assignment, &decisions));
    let is_failed = matches!(outcome, Outcome::Failed { .. });
    prop_assert!(!is_failed || kept.clone().next().is_none());
    prop_assert!(kept.all(|priced| is_within_domains(state.graph(), &priced.assignment)));
    Ok(())
}

/// Checks, if the graph has a certificate, that the independent check
/// accepts it, that it proves c₀, and that c₀ is at most the cost of every
/// assignment in `finite` within the domains.
fn check_certificate(graph: &WorkingGraph<'_, i64>, finite: &[Priced<i64>]) -> Result<(), TestCaseError> {
    let Some(certificate) = graph.certificate() else {
        return Ok(());
    };
    prop_assert_eq!(certificate.bound, graph.constant());
    prop_assert_eq!(certificate.check(graph.instance()), Ok(()));
    let mut within = finite
        .iter()
        .filter(|priced| is_within_domains(graph, &priced.assignment));
    prop_assert!(within.all(|priced| graph.constant() <= priced.cost));
    Ok(())
}

/// Returns every assignment that backpropagation completes from an
/// assignment of the nodes that are not eliminated within their live
/// options.
fn completions<C: Cost + Copy, Obs: Observer<C>>(graph: &WorkingGraph<'_, C, Obs>) -> Vec<Assignment> {
    let mut assignments = vec![vec![0; graph.node_count()]];
    for node in (0..graph.node_count()).map(NodeId::new) {
        if graph.is_eliminated(node) {
            continue;
        }
        assignments = assignments
            .into_iter()
            .flat_map(|assignment| {
                graph.domain(node).iter().map(move |option| {
                    let mut assignment = assignment.clone();
                    assignment[node.index()] = option;
                    assignment
                })
            })
            .collect();
    }
    for assignment in &mut assignments {
        graph.backpropagate(assignment);
    }
    assignments
}

/// Checks that every completion of the graph of `state` lies within its
/// domains and satisfies every decision of `path`.
fn check_completions(state: &SearchState<'_, i64>, path: &[Decision]) -> Result<(), TestCaseError> {
    for assignment in completions(state.graph()) {
        prop_assert!(is_within_domains(state.graph(), &assignment));
        prop_assert!(satisfies(&assignment, path), "{:?} breaks {:?}", assignment, path);
    }
    Ok(())
}

fn build(unary: &[Vec<i64>], edges: &[(usize, usize, usize, usize, Vec<i64>)]) -> Instance<i64> {
    let mut builder = Instance::builder();
    let nodes: Vec<NodeId> = unary
        .iter()
        .map(|costs| builder.add_node(costs.clone()).unwrap())
        .collect();
    for (first, second, rows, cols, costs) in edges {
        let matrix = builder.add_matrix(*rows, *cols, costs.clone()).unwrap();
        builder.add_edge(nodes[*first], nodes[*second], matrix).unwrap();
    }
    builder.build().unwrap()
}

/// A triangle X, A, B. Under an upper bound of 5 the bound prunes option 2
/// of A, and removing option 1 of A then fixes A, which leaves its edges
/// constant, so that RE and RI eliminate X. Under ∞ A keeps two options and
/// X stays.
fn triangle() -> Instance<i64> {
    build(
        &[vec![0, 0], vec![0, 0, 10], vec![0, 0]],
        &[
            (0, 1, 2, 3, vec![0, 1, 1, 1, 0, 0]),
            (1, 2, 3, 2, vec![0, 1, 1, 0, 1, 0]),
            (0, 2, 2, 2, vec![0, 1, 1, 0]),
        ],
    )
}

/// Node X of the triangle and the first node of the chain.
fn x() -> NodeId {
    NodeId::new(0)
}

/// Node A of the triangle and the second node of the chain.
fn a() -> NodeId {
    NodeId::new(1)
}

#[test]
fn replay_retreats_past_a_checkpoint_where_a_target_is_eliminated() {
    let instance = triangle();
    let settings = Settings::new(BASELINE);
    let removal = Decision::Remove { node: a(), option: 1 };
    let path = [removal, Decision::Assign { node: x(), option: 1 }];
    let mut loose = SearchState::new(&instance, settings, &[]);
    loose.propagate(INF, Stop::AtFixpoint).unwrap();
    loose.apply(removal).unwrap();
    assert_eq!(loose.propagate(INF, Stop::AtFixpoint), Ok(Outcome::Stable));
    assert!(!loose.graph().is_eliminated(x()));
    let mut state = SearchState::new(&instance, settings, &[]);
    assert_eq!(state.propagate(5, Stop::AtFixpoint), Ok(Outcome::Stable));
    let root = state.checkpoint().unwrap();
    state.apply(removal).unwrap();
    assert_eq!(state.propagate(5, Stop::AtFixpoint), Ok(Outcome::Stable));
    assert!(state.graph().is_eliminated(x()));
    let decided = state.checkpoint().unwrap();

    let outcome = state.replay(&path, 5, Stop::AtFixpoint);

    assert_eq!(outcome, Ok(Outcome::Stable));
    assert_eq!(state.path(), path);
    check_completions(&state, &path).unwrap();
    check_sound(&state, Outcome::Stable, &finite_assignments(&instance), 5).unwrap();
    assert_eq!(state.undo_to(&decided), Err(StateError::StaleCheckpoint));
    assert_eq!(state.undo_to(&root), Ok(()));
}

#[test]
fn replay_retreats_to_the_root_when_no_checkpoint_fits() {
    let instance = triangle();
    let settings = Settings::new(BASELINE);
    let removal = Decision::Remove { node: a(), option: 1 };
    let path = [removal, Decision::Assign { node: x(), option: 1 }];
    let mut state = SearchState::new(&instance, settings, &[]);
    state.propagate(5, Stop::AtFixpoint).unwrap();
    state.apply(removal).unwrap();
    state.propagate(5, Stop::AtFixpoint).unwrap();
    let decided = state.checkpoint().unwrap();

    let outcome = state.replay(&path, 5, Stop::AtFixpoint);

    assert_eq!(state.undo_to(&decided), Err(StateError::StaleCheckpoint));
    let mut fresh = SearchState::new(&instance, settings, &[]);
    assert_eq!(fresh.replay(&path, 5, Stop::AtFixpoint), outcome);
    assert!(state.graph() == fresh.graph());
    check_completions(&state, &path).unwrap();
}

/// K4, where fixing D with [`fixing`] leaves each of its edges constant, so that
/// RE removes them and RII then eliminates X, a node of the remaining
/// triangle, with a created edge.
fn k4() -> Instance<i64> {
    k4_with_x_costs([0, 1])
}

/// [`k4`] with `x_costs` as the unary costs of X.
fn k4_with_x_costs(x_costs: [i64; 2]) -> Instance<i64> {
    let swap = vec![0, 2, 1, 0];
    let pairs = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)];
    let edges: Vec<_> = pairs
        .iter()
        .map(|&(first, second)| (first, second, 2, 2, swap.clone()))
        .collect();
    build(&[x_costs.to_vec(), vec![1, 0], vec![0, 0], vec![2, 0]], &edges)
}

/// The decision on D of [`k4`] that makes RII create an edge.
fn fixing() -> Decision {
    Decision::Assign {
        node: NodeId::new(3),
        option: 0,
    }
}

#[test]
fn replay_retreats_past_an_elimination_that_created_an_edge() {
    let instance = k4();
    let settings = Settings::new(ALL_RULES);
    let fixing = fixing();
    let path = [fixing, Decision::Assign { node: x(), option: 1 }];
    let mut state = SearchState::new(&instance, settings, &[]);
    assert_eq!(state.propagate(INF, Stop::AtFixpoint), Ok(Outcome::Stable));
    assert!(!state.graph().is_eliminated(x()));
    let root = state.checkpoint().unwrap();
    state.apply(fixing).unwrap();
    assert_eq!(state.propagate(INF, Stop::AtFixpoint), Ok(Outcome::Stable));
    assert!(state.graph().is_eliminated(x()));
    assert_eq!(state.graph().certificate(), None);
    let decided = state.checkpoint().unwrap();

    let outcome = state.replay(&path, INF, Stop::AtFixpoint);

    assert_eq!(outcome, Ok(Outcome::Stable));
    check_completions(&state, &path).unwrap();
    check_sound(&state, Outcome::Stable, &finite_assignments(&instance), INF).unwrap();
    assert_eq!(state.undo_to(&decided), Err(StateError::StaleCheckpoint));
    assert_eq!(state.undo_to(&root), Ok(()));
}

#[test]
fn a_checkpoint_from_an_abandoned_history_is_rejected_at_the_same_trail_length() {
    let instance = triangle();
    let removal = Decision::Remove { node: a(), option: 1 };
    let mut state = SearchState::new(&instance, Settings::new(BASELINE), &[]);
    state.propagate(INF, Stop::AtFixpoint).unwrap();
    let first = state.checkpoint().unwrap();
    state.apply(removal).unwrap();
    state.propagate(INF, Stop::AtFixpoint).unwrap();
    let second = state.checkpoint().unwrap();
    let length = state.graph().mark();
    state.undo_to(&first).unwrap();

    assert_eq!(state.undo_to(&second), Err(StateError::StaleCheckpoint));
    state.apply(removal).unwrap();
    state.propagate(INF, Stop::AtFixpoint).unwrap();

    assert_eq!(state.graph().mark(), length);
    assert_eq!(state.undo_to(&second), Err(StateError::StaleCheckpoint));
    let third = state.checkpoint().unwrap();
    assert_eq!(state.undo_to(&second), Err(StateError::StaleCheckpoint));
    assert_eq!(state.undo_to(&third), Ok(()));
    assert_eq!(state.undo_to(&first), Ok(()));
}

/// A chain of three nodes, which propagation takes several steps to settle
/// after a decision.
fn chain() -> Instance<i64> {
    build(
        &[vec![1, 2], vec![3, 1], vec![2, 4]],
        &[(0, 1, 2, 2, vec![0, 2, 1, 0]), (1, 2, 2, 2, vec![1, 0, 0, 3])],
    )
}

#[test]
fn a_partial_state_permits_only_undo_to_an_earlier_checkpoint() {
    let instance = chain();
    let settings = Settings::new(NO_REDUCTIONS);
    let removal = Decision::Remove { node: x(), option: 0 };
    let mut state = SearchState::new(&instance, settings, &[]);
    assert_eq!(state.propagate(INF, Stop::AtFixpoint), Ok(Outcome::Stable));
    let stable = state.checkpoint().unwrap();
    state.apply(removal).unwrap();

    assert_eq!(state.propagate(INF, Stop::AfterSteps(1)), Ok(Outcome::Partial));

    assert_eq!(state.apply(removal), Err(StateError::Partial));
    assert_eq!(
        state.replay(&[removal], INF, Stop::AtFixpoint),
        Err(StateError::Partial)
    );
    assert_eq!(state.propagate(INF, Stop::AtFixpoint), Err(StateError::Partial));
    assert_eq!(state.checkpoint().err(), Some(StateError::Partial));
    assert_eq!(state.undo_to(&stable), Ok(()));
    state.apply(removal).unwrap();
    assert_eq!(state.propagate(INF, Stop::AtFixpoint), Ok(Outcome::Stable));
    let mut reference = SearchState::new(&instance, settings, &[]);
    reference.propagate(INF, Stop::AtFixpoint).unwrap();
    reference.apply(removal).unwrap();
    reference.propagate(INF, Stop::AtFixpoint).unwrap();
    assert!(state.graph() == reference.graph());
}

#[test]
fn a_range_fault_leaves_propagation_partial() {
    let mut builder = Instance::builder();
    let node = builder.add_node(vec![Lex::new([0, 0]), Lex::new([1, 0])]).unwrap();
    let instance = builder.build().unwrap();
    let mut state = SearchState::new(&instance, Settings::new(NO_REDUCTIONS), &[]);
    // The projection would take the unary costs' component 1 below -2⁵⁹.
    state.graph.project_unary(node, Lex::new([0, 1 << 60]));

    assert_eq!(state.propagate(Lex::INFINITY, Stop::AtFixpoint), Ok(Outcome::Partial));
}

#[test]
fn only_a_propagated_state_can_be_checkpointed_and_a_failed_one_takes_nothing_more() {
    let instance = chain();
    let settings = Settings::new(NO_REDUCTIONS);
    let mut state = SearchState::new(&instance, settings, &[]);
    assert_eq!(state.checkpoint().err(), Some(StateError::Unpropagated));
    state.propagate(INF, Stop::AtFixpoint).unwrap();
    let root = state.checkpoint().unwrap();
    state.apply(Decision::Assign { node: x(), option: 0 }).unwrap();
    assert_eq!(state.checkpoint().err(), Some(StateError::Unpropagated));
    state.apply(Decision::Remove { node: x(), option: 0 }).unwrap();

    // The removal emptied the domain before any run, so no edge is blamed.
    assert_eq!(
        state.propagate(INF, Stop::AtFixpoint),
        Ok(Outcome::Failed { blamed: None })
    );

    assert!(state.checkpoint().is_ok());
    let removal = Decision::Remove { node: a(), option: 0 };
    assert_eq!(state.apply(removal), Err(StateError::Failed));
    assert_eq!(state.propagate(INF, Stop::AtFixpoint), Err(StateError::Failed));
    state.undo_to(&root).unwrap();
    let constant = state.graph().constant();
    assert!(constant > 0);
    assert!(matches!(
        state.propagate(constant, Stop::AtFixpoint),
        Ok(Outcome::Failed { .. })
    ));
    assert!(state.checkpoint().is_ok());
}

#[test]
fn prefix_cost_is_the_assigned_part_and_not_c0() {
    let instance = chain();
    let mut state = SearchState::new(&instance, Settings::new(NO_REDUCTIONS), &[]);
    state.propagate(INF, Stop::AtFixpoint).unwrap();
    let assign = |node, option| Decision::Assign {
        node: NodeId::new(node),
        option,
    };

    state.apply(assign(0, 1)).unwrap();
    state.propagate(INF, Stop::AtFixpoint).unwrap();
    assert_eq!(state.prefix_cost(), 2);
    assert!(state.graph().constant() > state.prefix_cost());
    state.apply(assign(1, 0)).unwrap();
    assert_eq!(state.prefix_cost(), 2 + 3 + 1);
    state.apply(assign(2, 1)).unwrap();

    assert_eq!(state.prefix_cost(), instance.total_cost(&[1, 0, 1]) - instance.offset());
    let contradictory = SearchState::new(&instance, Settings::new(NO_REDUCTIONS), &[assign(0, 0), assign(0, 1)]);
    assert_eq!(contradictory.prefix_cost(), INF);
}

/// Returns the removals that `recorder` saw, with their explanations.
fn removals(recorder: &[Recorded<i64>]) -> Vec<(NodeId, usize, Explanation<'static, i64>)> {
    recorder
        .iter()
        .filter_map(|recorded| match recorded {
            Recorded::Kernel(event) => match &event.kind {
                EventKind::OptionRemoved {
                    node,
                    option,
                    explanation,
                    ..
                } => Some((*node, *option, explanation.clone())),
                _ => None,
            },
            Recorded::NodeEliminated { .. } => None,
        })
        .collect()
}

fn is_recomputation(recorded: &Recorded<i64>) -> bool {
    match recorded {
        Recorded::Kernel(event) => event.is_recomputation,
        Recorded::NodeEliminated { is_recomputation, .. } => *is_recomputation,
    }
}

#[test]
fn removals_made_by_one_decision_share_its_id() {
    let instance = build(&[vec![0; 4], vec![0, 0, 5]], &[]);
    let b = NodeId::new(1);
    let mut state = SearchState::with_observer(
        &instance,
        Settings::new(NO_REDUCTIONS),
        WorkerId::default(),
        Recorder::default(),
        &[],
    );
    state.propagate(INF, Stop::AtFixpoint).unwrap();

    let assigned = state.apply(Decision::Assign { node: x(), option: 1 }).unwrap();
    let removed = state.apply(Decision::Remove { node: b, option: 0 }).unwrap();
    let decided = state.graph().observer().0.len();
    assert_eq!(state.propagate(3, Stop::AtFixpoint), Ok(Outcome::Stable));

    let events = &state.graph().observer().0;
    let by = |id| Explanation::Decision { id };
    assert_ne!(assigned, removed);
    assert_eq!(
        removals(&events[..decided]),
        [
            (x(), 0, by(assigned)),
            (x(), 2, by(assigned)),
            (x(), 3, by(assigned)),
            (b, 0, by(removed))
        ]
    );
    assert_eq!(removals(&events[decided..]), [(b, 2, Explanation::Bound { top: 3 })]);
}

#[test]
fn events_emitted_during_replay_are_marked_as_recomputation() {
    let instance = chain();
    let assumption = Decision::Remove { node: a(), option: 0 };
    let removal = Decision::Remove { node: x(), option: 0 };
    let mut state = SearchState::with_observer(
        &instance,
        Settings::new(NO_REDUCTIONS),
        WorkerId::default(),
        Recorder::default(),
        &[assumption],
    );
    state.propagate(INF, Stop::AtFixpoint).unwrap();
    state.apply(removal).unwrap();
    state.propagate(INF, Stop::AtFixpoint).unwrap();
    let explored = state.graph().observer().0.len();

    state.replay(&[removal], INF, Stop::AtFixpoint).unwrap();

    let replayed = state.graph().observer().0.len();
    state.apply(Decision::Remove { node: x(), option: 1 }).unwrap();
    state.propagate(INF, Stop::AtFixpoint).unwrap();
    let events = &state.graph().observer().0;
    assert!(!events[..explored].iter().any(is_recomputation));
    assert!(events[explored..replayed].iter().all(is_recomputation));
    assert!(removals(&events[explored..replayed]).contains(&(
        a(),
        0,
        Explanation::Assumption { id: DecisionId::new(2) }
    )));
    assert!(replayed < events.len());
    assert!(!events[replayed..].iter().any(is_recomputation));
}

#[test]
fn explanations_name_antecedents_order_and_scope() {
    // Option 0 of Y costs ∞ only with option 0 of X, and option 2 of Z costs
    // more than the upper bound.
    let instance = build(
        &[vec![0; 3], vec![0; 2], vec![0, 0, 5]],
        &[(0, 1, 3, 2, vec![INF, 0, 0, 0, 0, 0])],
    );
    let (y, z) = (NodeId::new(1), NodeId::new(2));
    let mut state = SearchState::with_observer(
        &instance,
        Settings::new(NO_REDUCTIONS),
        WorkerId::default(),
        Recorder::default(),
        &[Decision::Assign { node: x(), option: 0 }],
    );

    assert_eq!(state.propagate(3, Stop::AtFixpoint), Ok(Outcome::Stable));

    let removals: Vec<_> = state
        .graph()
        .observer()
        .0
        .iter()
        .filter_map(|recorded| match recorded {
            Recorded::Kernel(event) => match &event.kind {
                EventKind::OptionRemoved {
                    node,
                    option,
                    inference,
                    explanation,
                    ..
                } => Some(((*node, *option), *inference, explanation.clone())),
                _ => None,
            },
            Recorded::NodeEliminated { .. } => None,
        })
        .collect();
    let find = |literal| removals.iter().find(|(removed, ..)| *removed == literal).unwrap();
    let assumed = [find((x(), 1)), find((x(), 2))];
    for (_, _, explanation) in assumed {
        assert!(matches!(explanation, Explanation::Assumption { .. }));
        assert!(explanation.scope().is_assumed);
    }
    let (_, inference, explanation) = find((y, 0));
    let Explanation::InfiniteSupport(support) = explanation else {
        panic!("Y loses option 0 for lack of support, not {explanation:?}");
    };
    assert_eq!(support.partner, x());
    assert_eq!(support.edge, EdgeEvidence::Setup(GraphEdge::new(0)));
    assert_eq!(support.antecedents().collect::<Vec<_>>(), [1, 2]);
    assert!(assumed.iter().all(|(_, antecedent, _)| antecedent < inference));
    assert_eq!(explanation.scope().cutoff, INF);
    assert!(!explanation.scope().is_assumed);
    let (_, _, bound) = find((z, 2));
    assert_eq!(*bound, Explanation::Bound { top: 3 });
    assert_eq!(bound.scope().cutoff, 3);
}

#[test]
fn decision_levels_open_only_at_decisions() {
    let instance = build(&[vec![0; 3], vec![0; 3], vec![0, 0, 5]], &[]);
    let b = NodeId::new(1);
    let assumption = Decision::Remove { node: x(), option: 0 };
    let first = Decision::Remove { node: a(), option: 0 };
    let second = Decision::Remove { node: b, option: 1 };
    let mut state = SearchState::new(&instance, Settings::new(NO_REDUCTIONS), &[assumption]);
    let start = state.level();
    assert_eq!(start.depth, 0);

    // Propagation and checkpoints open no level, not even under a tighter
    // bound.
    state.propagate(INF, Stop::AtFixpoint).unwrap();
    let loose = state.checkpoint().unwrap();
    state.propagate(4, Stop::AtFixpoint).unwrap();
    let tight = state.checkpoint().unwrap();
    assert_eq!([state.level(), loose.level(), tight.level()], [start; 3]);

    // Each decision opens one, and undo returns to the checkpoint's.
    let ids = [state.apply(first).unwrap()];
    state.propagate(4, Stop::AtFixpoint).unwrap();
    let decided = state.checkpoint().unwrap();
    let ids = [ids[0], state.apply(second).unwrap()];
    assert_ne!(ids[0], ids[1]);
    assert_eq!(decided.level(), DecisionLevel { depth: 1, ..start });
    assert_eq!(state.level(), DecisionLevel { depth: 2, ..start });
    state.propagate(4, Stop::AtFixpoint).unwrap();
    state.undo_to(&decided).unwrap();
    assert_eq!(state.level(), decided.level());
    state.undo_to(&tight).unwrap();
    assert_eq!(state.level(), start);

    // A fork starts a new history, in which its path is level 0.
    state.apply(first).unwrap();
    state.propagate(4, Stop::AtFixpoint).unwrap();
    let mut fork = state.fork(WorkerId(1), NoObserver).unwrap();
    assert_eq!(fork.level().depth, 0);
    assert_ne!(fork.level().history, start.history);
    assert_eq!(fork.checkpoint().unwrap().level(), fork.level());
    fork.apply(second).unwrap();
    assert_eq!(fork.level().depth, 1);

    // Replay starts a new history at level 0, even with no decision left to
    // impose, and a checkpoint it keeps still undoes to its own level.
    let kept = state.checkpoint().unwrap();
    for path in [&[first, second][..], &[first]] {
        let before = state.level();
        state.replay(path, 4, Stop::AtFixpoint).unwrap();
        assert_eq!(state.level().depth, 0);
        assert_ne!(state.level().history, before.history);
        assert_ne!(state.level().history, kept.level().history);
        state.undo_to(&kept).unwrap();
        assert_eq!(state.level(), DecisionLevel { depth: 1, ..start });
    }
}

#[test]
fn f64_pruning_uses_the_configured_tolerance_in_the_normalised_scale() {
    let mut builder = Instance::<f64>::builder();
    let x = builder.add_node(vec![0.1, 0.3]).unwrap();
    let y = builder.add_node(vec![0.2, 0.7]).unwrap();
    let matrix = builder.add_matrix(2, 2, vec![0.1, 0.4, 0.3, 0.0]).unwrap();
    builder.add_edge(x, y, matrix).unwrap();
    let instance = builder.build().unwrap();
    let finite = finite_assignments(&instance);
    let optimal = finite
        .iter()
        .min_by(|first, second| first.cost.total_cmp(&second.cost))
        .unwrap();
    let optimum = optimal.cost;
    let exact = Settings {
        epsilon: 0.0,
        ..Settings::new(NO_REDUCTIONS)
    };
    let mut tolerant = SearchState::new(&instance, Settings::new(NO_REDUCTIONS), &[]);
    let mut strict = SearchState::new(&instance, exact, &[]);

    let outcome = tolerant.propagate(optimum, Stop::AtFixpoint);

    assert_eq!(outcome, Ok(Outcome::Stable));
    assert!(is_within_domains(tolerant.graph(), &optimal.assignment));
    assert!(matches!(
        strict.propagate(optimum, Stop::AtFixpoint),
        Ok(Outcome::Failed { .. })
    ));
    let relaxed = optimum + DEFAULT_EPSILON / 2.0;
    assert_eq!(
        tolerant.propagate(relaxed, Stop::AtFixpoint),
        Err(StateError::RelaxedCutoff { in_force: optimum })
    );
}

/// A step of a random walk through a search state's history.
#[derive(Debug, Clone)]
enum Step {
    /// A decision on a node that is not eliminated, at any of its options.
    Apply(Draw),
    /// Propagation under one of the upper bounds, within an optional budget.
    Propagate {
        bound: Index,
        budget: Option<u64>,
    },
    Checkpoint,
    /// Undo to one of the checkpoints taken, which may be stale.
    Undo(Index),
}

fn steps() -> impl Strategy<Value = Vec<Step>> {
    let step = prop_oneof![
        any::<Draw>().prop_map(Step::Apply),
        (any::<Index>(), proptest::option::of(0..4_u64)).prop_map(|(bound, budget)| Step::Propagate { bound, budget }),
        Just(Step::Checkpoint),
        any::<Index>().prop_map(Step::Undo),
    ];
    proptest::collection::vec(step, 0..16)
}

/// What a [`Step`] did.
#[derive(Debug, PartialEq)]
enum Taken {
    Applied(DecisionId),
    Propagated(Outcome),
    Checkpointed,
    Undone,
    /// No node or checkpoint was left to pick.
    Skipped,
}

/// Takes `step` on `state`, picking upper bounds from `bounds` and
/// checkpoints from `checkpoints`, to which it adds the checkpoints it takes.
fn take_step<C: PruningTop + Copy, Obs: Observer<C>>(
    state: &mut SearchState<'_, C, Obs>,
    step: &Step,
    bounds: &[C],
    checkpoints: &mut Vec<Checkpoint>,
) -> Result<Taken, StateError<C>> {
    match *step {
        Step::Apply((node, option, assign)) => {
            let graph = state.graph();
            let open: Vec<NodeId> = (0..graph.node_count())
                .map(NodeId::new)
                .filter(|&node| !graph.is_eliminated(node))
                .collect();
            if open.is_empty() {
                return Ok(Taken::Skipped);
            }
            let node = *node.get(&open);
            let option = option.index(graph.domain(node).len());
            state.apply(decision(node, option, assign)).map(Taken::Applied)
        }
        Step::Propagate { bound, budget } => {
            let stop = budget.map_or(Stop::AtFixpoint, Stop::AfterSteps);
            state.propagate(*bound.get(bounds), stop).map(Taken::Propagated)
        }
        Step::Checkpoint => {
            let checkpoint = state.checkpoint()?;
            checkpoints.push(checkpoint);
            Ok(Taken::Checkpointed)
        }
        Step::Undo(index) => {
            if checkpoints.is_empty() {
                return Ok(Taken::Skipped);
            }
            state.undo_to(index.get(checkpoints)).map(|()| Taken::Undone)
        }
    }
}

/// Walks `steps` from a checkpoint of the root propagated under the first of
/// `bounds`, ignoring refused steps, then checks that undo to that checkpoint
/// restores the graph, the path, the status and the cutoff.
fn check_undo_restores<C: PruningTop + Copy>(
    instance: &Instance<C>,
    bounds: &[C],
    steps: &[Step],
) -> Result<(), TestCaseError> {
    let mut state = SearchState::new(instance, Settings::new(ALL_RULES), &[]);
    if state.propagate(bounds[0], Stop::AtFixpoint) != Ok(Outcome::Stable) {
        return Ok(());
    }
    let root = state.checkpoint().unwrap();
    let propagated = state.graph().clone();
    let mut checkpoints = vec![root.clone()];
    for step in steps {
        let _ = take_step(&mut state, step, bounds, &mut checkpoints);
    }

    prop_assert_eq!(state.undo_to(&root), Ok(()));

    prop_assert!(state.graph() == &propagated);
    prop_assert!(state.path().is_empty());
    prop_assert!(state.checkpoint().is_ok());
    prop_assert!(state.propagate(bounds[0], Stop::AtFixpoint).is_ok());
    Ok(())
}

/// Checks that replaying the path explored by `draws` with each upper bound
/// gives identical states on two new states, and again on one state that
/// checkpointed its root, replaying twice.
fn check_replay_repeats<C: PruningTop + Copy>(
    instance: &Instance<C>,
    bounds: &[C],
    draws: &[Draw],
) -> Result<(), TestCaseError> {
    for classes in CONFIGURATIONS {
        let settings = Settings::new(classes);
        let path = explored_path(instance, settings, draws);
        for &upper_bound in bounds {
            let replayed = |checkpoint_root: bool| {
                let mut state = SearchState::new(instance, settings, &[]);
                if checkpoint_root && state.propagate(upper_bound, Stop::AtFixpoint) == Ok(Outcome::Stable) {
                    state.checkpoint().unwrap();
                }
                let outcome = state.replay(&path, upper_bound, Stop::AtFixpoint).unwrap();
                (state, outcome)
            };
            let (first, outcome) = replayed(false);
            let (second, second_outcome) = replayed(false);
            prop_assert_eq!(outcome, second_outcome);
            prop_assert_eq!(first.path(), second.path());
            prop_assert!(first.graph() == second.graph());

            let (mut twice, once_outcome) = replayed(true);
            let (once, _) = replayed(true);
            let twice_outcome = twice.replay(&path, upper_bound, Stop::AtFixpoint).unwrap();
            prop_assert_eq!(twice_outcome, once_outcome);
            prop_assert!(twice.graph() == once.graph());
        }
    }
    Ok(())
}

/// Returns the f64 upper bounds of `instance`: ∞ and its optimum.
fn f64_bounds(instance: &Instance<f64>) -> Vec<f64> {
    let optimum = finite_assignments(instance)
        .into_iter()
        .map(|priced| priced.cost)
        .reduce(f64::min);
    [f64::INFINITY].into_iter().chain(optimum).collect()
}

/// Instances from [`generated`], or dense ones from [`uniform`] whose nodes
/// mostly have degree three or more, so that reductions leave nodes to
/// decide and paths can be long enough for retreat.
fn instances<C: Cost + Copy + 'static>(to_cost: fn(i64) -> C) -> impl Strategy<Value = Instance<C>> {
    let dense = (4..=6_usize, 2..=4_usize, 70..=100_u32, 0..=20_u32, any::<u64>()).prop_map(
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
    );
    prop_oneof![generated(to_cost), dense]
}

fn draws() -> impl Strategy<Value = Vec<Draw>> {
    proptest::collection::vec(any::<Draw>(), 0..5)
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn replaying_a_path_twice_with_the_same_upper_bound_gives_identical_states_on_i64(
        instance in instances(|draw| draw),
        draws in draws(),
    ) {
        check_replay_repeats(&instance, &upper_bounds(&finite_assignments(&instance)), &draws)?;
    }

    #[test]
    fn replaying_a_path_twice_with_the_same_upper_bound_gives_identical_states_on_f64(
        instance in instances(|draw| draw as f64 / 10.0),
        draws in draws(),
    ) {
        check_replay_repeats(&instance, &f64_bounds(&instance), &draws)?;
    }

    #[test]
    fn a_replayed_state_keeps_every_assignment_consistent_with_the_path_below_the_cutoff(
        instance in instances(|draw| draw),
        draws in draws(),
        assumed in any::<Index>(),
    ) {
        let finite = finite_assignments(&instance);
        for classes in CONFIGURATIONS {
            let settings = Settings::new(classes);
            let explored = explored_path(&instance, settings, &draws);
            let (assumptions, path) = explored.split_at(assumed.index(explored.len() + 1));
            for upper_bound in upper_bounds(&finite) {
                let mut state = SearchState::new(&instance, settings, assumptions);

                let outcome = state.replay(path, upper_bound, Stop::AtFixpoint).unwrap();

                check_sound(&state, outcome, &finite, upper_bound)?;
                if outcome == Outcome::Stable {
                    check_certificate(state.graph(), &finite)?;
                }
            }
        }
    }

    #[test]
    fn replay_under_changed_cutoffs_reconstructs_only_assignments_that_satisfy_the_saved_path(
        instance in instances(|draw| draw),
        draws in draws(),
    ) {
        let finite = finite_assignments(&instance);
        let settings = Settings::new(ALL_RULES);
        let path = explored_path(&instance, settings, &draws);
        let bounds = upper_bounds(&finite);
        for &explored in &bounds {
            for &replayed in &bounds {
                let mut state = SearchState::new(&instance, settings, &[]);
                if state.propagate(explored, Stop::AtFixpoint) == Ok(Outcome::Stable) {
                    state.checkpoint().unwrap();
                    for &decision in &path {
                        let is_stable = state.apply(decision).is_ok()
                            && state.propagate(explored, Stop::AtFixpoint) == Ok(Outcome::Stable);
                        if !is_stable {
                            break;
                        }
                        state.checkpoint().unwrap();
                    }
                }

                let outcome = state.replay(&path, replayed, Stop::AtFixpoint).unwrap();

                check_sound(&state, outcome, &finite, replayed)?;
                if outcome == Outcome::Stable {
                    check_completions(&state, &path)?;
                }
            }
        }
    }

    #[test]
    fn tightening_the_cutoff_keeps_the_state_and_its_checkpoints(
        instance in instances(|draw| draw),
        draws in draws(),
    ) {
        let finite = finite_assignments(&instance);
        let settings = Settings::new(BASELINE);
        let path = explored_path(&instance, settings, &draws);
        for tighter in upper_bounds(&finite).into_iter().skip(1) {
            let mut state = SearchState::new(&instance, settings, &[]);
            if state.propagate(INF, Stop::AtFixpoint) != Ok(Outcome::Stable) {
                continue;
            }
            let mut checkpoints = vec![state.checkpoint().unwrap()];
            for &decision in &path {
                state.apply(decision).unwrap();
                if state.propagate(INF, Stop::AtFixpoint) != Ok(Outcome::Stable) {
                    break;
                }
                checkpoints.push(state.checkpoint().unwrap());
            }

            if let Ok(outcome) = state.propagate(tighter, Stop::AtFixpoint) {
                check_sound(&state, outcome, &finite, tighter)?;
            }
            let outcome = state.replay(&path, tighter, Stop::AtFixpoint).unwrap();

            check_sound(&state, outcome, &finite, tighter)?;
            for checkpoint in checkpoints.iter().rev() {
                prop_assert_eq!(state.undo_to(checkpoint), Ok(()));
            }
        }
    }

    #[test]
    fn relaxing_the_cutoff_is_rejected_by_propagate_and_rebuilt_by_replay(
        instance in instances(|draw| draw),
        draws in draws(),
    ) {
        let finite = finite_assignments(&instance);
        let settings = Settings::new(BASELINE);
        let path = explored_path(&instance, settings, &draws);
        let Some(&tight) = upper_bounds(&finite).get(1) else {
            return Ok(());
        };
        let mut state = SearchState::new(&instance, settings, &[]);
        prop_assume!(state.propagate(INF, Stop::AtFixpoint) == Ok(Outcome::Stable));
        let root = state.checkpoint().unwrap();
        prop_assume!(state.propagate(tight, Stop::AtFixpoint) == Ok(Outcome::Stable));
        let mut tightened = vec![state.checkpoint().unwrap()];
        for &decision in &path {
            let is_stable = state.apply(decision).is_ok()
                && state.propagate(tight, Stop::AtFixpoint) == Ok(Outcome::Stable);
            if !is_stable {
                break;
            }
            tightened.push(state.checkpoint().unwrap());
        }
        let before = state.graph().clone();

        match state.propagate(INF, Stop::AtFixpoint) {
            Err(StateError::Failed) => {}
            refused => prop_assert_eq!(refused, Err(StateError::RelaxedCutoff { in_force: tight })),
        }
        prop_assert!(state.graph() == &before);
        let outcome = state.replay(&path, INF, Stop::AtFixpoint).unwrap();

        check_sound(&state, outcome, &finite, INF)?;
        for checkpoint in &tightened {
            prop_assert_eq!(state.undo_to(checkpoint), Err(StateError::StaleCheckpoint));
        }
        prop_assert_eq!(state.undo_to(&root), Ok(()));
    }

    #[test]
    fn assumptions_stay_in_force_and_scope_their_checkpoints(
        instance in instances(|draw| draw),
        draws in draws(),
    ) {
        let finite = finite_assignments(&instance);
        let settings = Settings::new(BASELINE);
        let explored = explored_path(&instance, settings, &draws);
        let Some((&assumed, path)) = explored.split_first() else {
            return Ok(());
        };
        let mut states = [vec![], vec![assumed]].map(|assumptions| {
            let mut state = SearchState::new(&instance, settings, &assumptions);
            let outcome = state.replay(path, INF, Stop::AtFixpoint).unwrap();
            (state, outcome, assumptions)
        });
        for (state, outcome, assumptions) in &states {
            prop_assert_eq!(state.assumptions(), assumptions.as_slice());
            check_sound(state, *outcome, &finite, INF)?;
        }

        let [(free, ..), (assuming, ..)] = &mut states;
        let free_checkpoint = free.checkpoint().unwrap();
        let assuming_checkpoint = assuming.checkpoint().unwrap();
        prop_assert_eq!(free.undo_to(&assuming_checkpoint), Err(StateError::StaleCheckpoint));
        prop_assert_eq!(assuming.undo_to(&free_checkpoint), Err(StateError::StaleCheckpoint));
    }

    #[test]
    fn child_bounds_bound_every_assignment_of_their_value(
        instance in instances(|draw| draw),
        draws in draws(),
    ) {
        let finite = finite_assignments(&instance);
        for classes in CONFIGURATIONS {
            let settings = Settings::new(classes);
            let path = explored_path(&instance, settings, &draws);
            for upper_bound in upper_bounds(&finite) {
                let mut state = SearchState::new(&instance, settings, &[]);
                if state.replay(&path, upper_bound, Stop::AtFixpoint) != Ok(Outcome::Stable) {
                    continue;
                }
                let graph = state.graph();
                let kept: Vec<&Priced<i64>> = finite
                    .iter()
                    .filter(|priced| priced.cost < upper_bound && satisfies(&priced.assignment, &path))
                    .collect();
                for node in (0..graph.node_count()).map(NodeId::new) {
                    if graph.is_eliminated(node) {
                        continue;
                    }
                    for option in graph.domain(node).iter() {
                        let bound = state.child_bound(node, option);
                        let mut valued = kept.iter().filter(|priced| priced.assignment[node.index()] == option);
                        prop_assert!(valued.all(|priced| bound <= priced.cost), "{:?} = {}", node, option);
                    }
                }
            }
        }
    }

    #[test]
    fn undo_to_a_checkpoint_restores_the_state_exactly_on_i64(
        instance in instances(|draw| draw),
        steps in steps(),
    ) {
        let bounds = upper_bounds(&finite_assignments(&instance));
        check_undo_restores(&instance, &bounds, &steps)?;
    }

    #[test]
    fn undo_to_a_checkpoint_restores_the_state_exactly_on_f64(
        instance in instances(|draw| draw as f64 / 3.0),
        steps in steps(),
    ) {
        check_undo_restores(&instance, &f64_bounds(&instance), &steps)?;
    }
}

/// What a graph shows through its queries, which compares the graphs of
/// states whose histories, workers and observers differ.
#[derive(Debug, PartialEq)]
struct Observed<C> {
    nodes: Vec<ObservedNode<C>>,
    constant: C,
    eliminations: Vec<Elimination>,
    edges: Vec<ObservedEdge<C>>,
    completions: Vec<Assignment>,
}

#[derive(Debug, PartialEq)]
struct ObservedNode<C> {
    domain: Bitset,
    is_eliminated: bool,
    /// The reparametrised unary cost of every option, live or not.
    unary: Vec<C>,
}

#[derive(Debug, PartialEq)]
struct ObservedEdge<C> {
    is_live: bool,
    endpoints: (NodeId, NodeId),
    /// The reparametrised costs, row by row.
    costs: Vec<C>,
}

impl<C: Cost + Copy> Observed<C> {
    fn of<Obs: Observer<C>>(graph: &WorkingGraph<'_, C, Obs>) -> Self {
        let nodes = (0..graph.node_count())
            .map(NodeId::new)
            .map(|node| ObservedNode {
                domain: graph.domain(node).clone(),
                is_eliminated: graph.is_eliminated(node),
                unary: (0..graph.domain(node).len())
                    .map(|option| graph.unary_cost(node, option))
                    .collect(),
            })
            .collect();
        let edges = (0..graph.edge_count())
            .map(GraphEdge::new)
            .map(|edge| {
                let (first, second) = graph.endpoints(edge);
                let matrix = graph.reparametrised::<AtFirst>(edge);
                let cols = graph.domain(second).len();
                ObservedEdge {
                    is_live: graph.is_live(edge),
                    endpoints: (first, second),
                    costs: (0..graph.domain(first).len())
                        .flat_map(|row| (0..cols).map(move |col| (row, col)))
                        .map(|(row, col)| matrix.cost(row, col))
                        .collect(),
                }
            })
            .collect();
        Self {
            nodes,
            constant: graph.constant(),
            eliminations: graph.eliminations().to_vec(),
            edges,
            completions: completions(graph),
        }
    }
}

/// Checks that every completion of the graph of `state` lies within its
/// domains, satisfies its assumptions and path, and has the cost that
/// `finite` gives it according to the independent checker.
fn check_completions_independently<Obs: Observer<i64>>(
    state: &SearchState<'_, i64, Obs>,
    finite: &[Priced<i64>],
) -> Result<(), TestCaseError> {
    let instance = state.graph().instance();
    let decisions: Vec<Decision> = state.assumptions().iter().chain(state.path()).copied().collect();
    for assignment in completions(state.graph()) {
        prop_assert!(is_within_domains(state.graph(), &assignment));
        prop_assert!(
            satisfies(&assignment, &decisions),
            "{:?} breaks {:?}",
            assignment,
            decisions
        );
        let price = finite
            .iter()
            .find(|priced| priced.assignment == assignment)
            .map(|priced| priced.cost.plus(instance.offset()));
        prop_assert_eq!(instance.recompute_cost(&assignment).ok(), price);
    }
    Ok(())
}

fn worker(recorded: &Recorded<i64>) -> WorkerId {
    match recorded {
        Recorded::Kernel(event) => event.worker,
        Recorded::NodeEliminated { worker, .. } => *worker,
    }
}

#[test]
fn a_fork_keeps_created_edges_after_its_parent_undoes_and_drops() {
    let instance = k4();
    let finite = finite_assignments(&instance);
    let setup_edges = WorkingGraph::new(&instance).edge_count();
    let mut parent = SearchState::new(&instance, Settings::new(ALL_RULES), &[]);
    parent.propagate(INF, Stop::AtFixpoint).unwrap();
    let root = parent.checkpoint().unwrap();
    parent.apply(fixing()).unwrap();
    assert_eq!(parent.propagate(INF, Stop::AtFixpoint), Ok(Outcome::Stable));

    let mut fork = parent.fork(WorkerId(1), NoObserver).unwrap();

    assert!(fork.graph().edge_count() > setup_edges);
    assert!(fork.graph().is_eliminated(x()));
    let observed = Observed::of(fork.graph());
    parent.undo_to(&root).unwrap();
    parent.apply(Decision::Assign { node: x(), option: 0 }).unwrap();
    parent.propagate(INF, Stop::AtFixpoint).unwrap();
    drop(parent);
    assert_eq!(Observed::of(fork.graph()), observed);
    check_completions_independently(&fork, &finite).unwrap();
    let best = finite
        .iter()
        .filter(|priced| satisfies(&priced.assignment, fork.path()))
        .map(|priced| priced.cost)
        .min()
        .unwrap();
    for upper_bound in [best + 1, best] {
        let outcome = fork.propagate(upper_bound, Stop::AtFixpoint).unwrap();
        check_sound(&fork, outcome, &finite, upper_bound).unwrap();
    }
}

#[test]
fn a_fork_has_no_history_and_rebinds_its_worker_and_observer() {
    let instance = chain();
    let settings = Settings::new(NO_REDUCTIONS);
    let mut parent = SearchState::with_observer(&instance, settings, WorkerId(1), Recorder::default(), &[]);
    parent.propagate(INF, Stop::AtFixpoint).unwrap();
    parent.apply(Decision::Remove { node: x(), option: 0 }).unwrap();
    parent.propagate(INF, Stop::AtFixpoint).unwrap();
    assert!(!parent.graph().observer().0.is_empty());

    let mut fork = parent.fork(WorkerId(2), Recorder::default()).unwrap();

    assert!(fork.graph().observer().0.is_empty());
    assert_eq!(fork.graph().pending_changes().count(), 0);
    assert_eq!(fork.graph().mark(), WorkingGraph::new(&instance).mark());
    assert_eq!(fork.path(), parent.path());
    let at_fork = Observed::of(fork.graph());
    let fork_point = fork.checkpoint().unwrap();
    let parent_events = parent.graph().observer().0.len();
    fork.apply(Decision::Remove { node: a(), option: 0 }).unwrap();
    fork.propagate(INF, Stop::AtFixpoint).unwrap();
    let fork_events = &fork.graph().observer().0;
    assert!(!fork_events.is_empty());
    assert!(
        fork_events
            .iter()
            .all(|recorded| worker(recorded) == WorkerId(2) && !is_recomputation(recorded))
    );
    assert_eq!(parent.graph().observer().0.len(), parent_events);
    let fork_events = fork_events.len();
    parent.apply(Decision::Remove { node: a(), option: 1 }).unwrap();
    parent.propagate(INF, Stop::AtFixpoint).unwrap();
    let parent_events = &parent.graph().observer().0[parent_events..];
    assert!(!parent_events.is_empty());
    assert!(parent_events.iter().all(|recorded| worker(recorded) == WorkerId(1)));
    assert_eq!(fork.graph().observer().0.len(), fork_events);
    assert_eq!(fork.undo_to(&fork_point), Ok(()));
    assert_eq!(Observed::of(fork.graph()), at_fork);
}

#[test]
fn fork_refuses_a_partial_or_unpropagated_state() {
    let instance = chain();
    let removal = Decision::Remove { node: x(), option: 0 };
    let mut state = SearchState::new(&instance, Settings::new(NO_REDUCTIONS), &[]);
    assert_eq!(
        state.fork(WorkerId(1), NoObserver).err(),
        Some(StateError::Unpropagated)
    );
    state.propagate(INF, Stop::AtFixpoint).unwrap();
    let stable = state.checkpoint().unwrap();
    state.apply(removal).unwrap();
    assert_eq!(state.propagate(INF, Stop::AfterSteps(1)), Ok(Outcome::Partial));

    assert_eq!(state.fork(WorkerId(1), NoObserver).err(), Some(StateError::Partial));

    state.undo_to(&stable).unwrap();
    state.apply(Decision::Assign { node: x(), option: 0 }).unwrap();
    state.apply(removal).unwrap();
    assert!(matches!(
        state.propagate(INF, Stop::AtFixpoint),
        Ok(Outcome::Failed { .. })
    ));
    let mut failed = state.fork(WorkerId(1), NoObserver).unwrap();
    assert_eq!(failed.apply(removal), Err(StateError::Failed));
    assert_eq!(failed.propagate(INF, Stop::AtFixpoint), Err(StateError::Failed));
    assert_eq!(failed.replay(&[], INF, Stop::AtFixpoint), Err(StateError::Failed));
}

#[test]
fn checkpoints_of_the_parent_are_stale_on_the_fork() {
    let instance = chain();
    let mut parent = SearchState::new(&instance, Settings::new(NO_REDUCTIONS), &[]);
    parent.propagate(INF, Stop::AtFixpoint).unwrap();
    let parent_checkpoint = parent.checkpoint().unwrap();
    let mut fork = parent.fork(WorkerId(1), NoObserver).unwrap();
    let mut sibling = parent.fork(WorkerId(2), NoObserver).unwrap();

    assert_eq!(fork.undo_to(&parent_checkpoint), Err(StateError::StaleCheckpoint));
    let fork_checkpoint = fork.checkpoint().unwrap();
    assert_eq!(parent.undo_to(&fork_checkpoint), Err(StateError::StaleCheckpoint));
    assert_eq!(sibling.undo_to(&fork_checkpoint), Err(StateError::StaleCheckpoint));
    assert_eq!(parent.undo_to(&parent_checkpoint), Ok(()));
}

#[test]
fn replay_on_a_fork_rebuilds_from_the_fork_point() {
    let instance = chain();
    let removal = Decision::Remove { node: x(), option: 0 };
    let cutoff = 100;
    let mut parent = SearchState::new(&instance, Settings::new(NO_REDUCTIONS), &[]);
    parent.propagate(cutoff, Stop::AtFixpoint).unwrap();
    parent.apply(removal).unwrap();
    assert_eq!(parent.propagate(cutoff, Stop::AtFixpoint), Ok(Outcome::Stable));
    let mut fork = parent.fork(WorkerId(1), NoObserver).unwrap();
    let extension = [removal, Decision::Remove { node: a(), option: 0 }];

    let outcome = fork.replay(&extension, cutoff, Stop::AtFixpoint).unwrap();

    assert_eq!(fork.path(), extension);
    let finite = finite_assignments(&instance);
    check_sound(&fork, outcome, &finite, cutoff).unwrap();
    check_completions_independently(&fork, &finite).unwrap();
    let replayed = Observed::of(fork.graph());
    let diverging = [Decision::Remove { node: x(), option: 1 }];
    assert_eq!(
        fork.replay(&diverging, cutoff, Stop::AtFixpoint),
        Err(StateError::OutsideRoot)
    );
    assert_eq!(fork.replay(&[], cutoff, Stop::AtFixpoint), Err(StateError::OutsideRoot));
    assert_eq!(
        fork.replay(&extension, INF, Stop::AtFixpoint),
        Err(StateError::RelaxedCutoff { in_force: cutoff })
    );
    assert_eq!(Observed::of(fork.graph()), replayed);
    assert_eq!(fork.path(), extension);
    assert_eq!(fork.replay(&[removal], cutoff, Stop::AtFixpoint), Ok(Outcome::Stable));
    assert_eq!(fork.path(), [removal]);
}

#[test]
fn replay_on_a_fork_refuses_a_decision_on_a_node_eliminated_at_the_fork() {
    let instance = k4();
    let mut parent = SearchState::new(&instance, Settings::new(ALL_RULES), &[]);
    parent.propagate(INF, Stop::AtFixpoint).unwrap();
    parent.apply(fixing()).unwrap();
    parent.propagate(INF, Stop::AtFixpoint).unwrap();
    let mut fork = parent.fork(WorkerId(1), NoObserver).unwrap();
    let observed = Observed::of(fork.graph());
    let path = [fixing(), Decision::Assign { node: x(), option: 1 }];

    let refused = fork.replay(&path, INF, Stop::AtFixpoint);

    assert_eq!(refused, Err(StateError::Eliminated { node: x() }));
    assert_eq!(Observed::of(fork.graph()), observed);
    assert_eq!(parent.replay(&path, INF, Stop::AtFixpoint), Ok(Outcome::Stable));
}

/// Returns `path` with its last decision negated, if it has one.
fn sibling(path: &[Decision]) -> Vec<Decision> {
    let mut sibling = path.to_vec();
    if let Some(last) = sibling.last_mut() {
        *last = match *last {
            Decision::Assign { node, option } => Decision::Remove { node, option },
            Decision::Remove { node, option } => Decision::Assign { node, option },
        };
    }
    sibling
}

/// Every elimination rule with EDAC and dead-end elimination, which keeps
/// no hints for a fork.
const DEE: Classes = Classes {
    dead_end_elimination: true,
    ..edac(ALL_RULES, 10_000)
};

/// Walks `before` on a state of `classes` from a checkpoint of its root,
/// forks it, and walks `after` on both, checking that each step gives the
/// same result and leaves the same graph.
fn check_fork_behaves_as_its_parent<C: PruningTop + Copy>(
    instance: &Instance<C>,
    classes: Classes,
    bounds: &[C],
    before: &[Step],
    after: &[Step],
) -> Result<(), TestCaseError> {
    let mut parent = SearchState::new(instance, Settings::new(classes), &[]);
    parent.propagate(bounds[0], Stop::AtFixpoint).unwrap();
    let mut checkpoints: Vec<Checkpoint> = parent.checkpoint().into_iter().collect();
    for step in before {
        let _ = take_step(&mut parent, step, bounds, &mut checkpoints);
    }
    let Ok(mut fork) = parent.fork(WorkerId(1), NoObserver) else {
        return Ok(());
    };
    prop_assert_eq!(Observed::of(fork.graph()), Observed::of(parent.graph()));
    let (mut parent_checkpoints, mut fork_checkpoints) = (Vec::new(), Vec::new());
    for step in after {
        let by_parent = take_step(&mut parent, step, bounds, &mut parent_checkpoints);
        let by_fork = take_step(&mut fork, step, bounds, &mut fork_checkpoints);
        prop_assert_eq!(by_fork, by_parent);
        prop_assert_eq!(Observed::of(fork.graph()), Observed::of(parent.graph()));
    }
    Ok(())
}

/// Propagates `state` at its root under ∞, checkpoints the root if it is
/// stable, and replays `path`, an explored path, from it. Returns the outcome
/// of the replay and the checkpoint, which replay keeps, or `None` if the
/// root failed.
fn replayed_from_root(state: &mut SearchState<'_, i64>, path: &[Decision]) -> Option<(Outcome, Checkpoint)> {
    if state.propagate(INF, Stop::AtFixpoint) != Ok(Outcome::Stable) {
        return None;
    }
    let root = state.checkpoint().unwrap();
    let outcome = state.replay(path, INF, Stop::AtFixpoint).unwrap();
    Some((outcome, root))
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn a_fork_is_unaffected_by_its_parent_and_siblings(
        instance in instances(|draw| draw),
        draws in draws(),
    ) {
        let finite = finite_assignments(&instance);
        for classes in CONFIGURATIONS {
            let settings = Settings::new(classes);
            let path = explored_path(&instance, settings, &draws);
            let mut parent = SearchState::new(&instance, settings, &[]);
            let Some((outcome, root)) = replayed_from_root(&mut parent, &path) else {
                continue;
            };
            let fork = parent.fork(WorkerId(1), NoObserver).unwrap();
            let mut sibling_fork = parent.fork(WorkerId(2), NoObserver).unwrap();
            let observed = Observed::of(fork.graph());

            parent.undo_to(&root).unwrap();
            parent.replay(&sibling(&path), INF, Stop::AtFixpoint).unwrap();
            for &draw in &draws {
                let _ = apply_draw(&mut sibling_fork, draw);
                let _ = sibling_fork.propagate(INF, Stop::AtFixpoint);
            }
            drop(parent);
            drop(sibling_fork);

            prop_assert_eq!(Observed::of(fork.graph()), observed);
            check_completions_independently(&fork, &finite)?;
            check_sound(&fork, outcome, &finite, INF)?;
            check_certificate(fork.graph(), &finite)?;
        }
    }

    #[test]
    fn a_fork_behaves_as_its_parent_under_the_same_steps_on_i64(
        instance in instances(|draw| draw),
        before in steps(),
        after in steps(),
    ) {
        let bounds = upper_bounds(&finite_assignments(&instance));
        for classes in [ALL_RULES, DEE] {
            check_fork_behaves_as_its_parent(&instance, classes, &bounds, &before, &after)?;
        }
    }

    #[test]
    fn a_fork_behaves_as_its_parent_under_the_same_steps_on_f64(
        instance in instances(|draw| draw as f64 / 3.0),
        before in steps(),
        after in steps(),
    ) {
        for classes in [ALL_RULES, DEE] {
            check_fork_behaves_as_its_parent(&instance, classes, &f64_bounds(&instance), &before, &after)?;
        }
    }

    #[test]
    fn certificates_extract_equivalently_after_fork_and_after_undo(
        instance in instances(|draw| draw),
        draws in draws(),
        draw in any::<Draw>(),
    ) {
        let finite = finite_assignments(&instance);
        let setup_edges = WorkingGraph::new(&instance).edge_count();
        for classes in CONFIGURATIONS {
            let settings = Settings::new(classes);
            let path = explored_path(&instance, settings, &draws);
            let mut parent = SearchState::new(&instance, settings, &[]);
            let Some((Outcome::Stable, root)) = replayed_from_root(&mut parent, &path) else {
                continue;
            };
            let mut fork = parent.fork(WorkerId(1), NoObserver).unwrap();
            let certificate = parent.graph().certificate();

            prop_assert_eq!(fork.graph().certificate(), certificate.clone());
            prop_assert_eq!(
                certificate.is_none(),
                fork.graph().edge_count() > setup_edges
            );
            check_certificate(fork.graph(), &finite)?;
            let fork_point = fork.checkpoint().unwrap();
            if apply_draw(&mut fork, draw).is_some() {
                let _ = fork.propagate(INF, Stop::AtFixpoint);
            }
            fork.undo_to(&fork_point).unwrap();
            prop_assert_eq!(fork.graph().certificate(), certificate.clone());
            check_certificate(fork.graph(), &finite)?;
            parent.undo_to(&root).unwrap();
            drop(parent);
            prop_assert_eq!(fork.graph().certificate(), certificate);
            check_certificate(fork.graph(), &finite)?;
        }
    }

    #[test]
    fn a_replayed_fork_keeps_every_assignment_consistent_with_its_path_below_the_cutoff(
        instance in instances(|draw| draw),
        draws in draws(),
        forked_at in any::<Index>(),
    ) {
        let finite = finite_assignments(&instance);
        for classes in CONFIGURATIONS {
            let settings = Settings::new(classes);
            let path = explored_path(&instance, settings, &draws);
            let prefix = &path[..forked_at.index(path.len() + 1)];
            let mut parent = SearchState::new(&instance, settings, &[]);
            let forked = parent.replay(prefix, INF, Stop::AtFixpoint).unwrap();
            for upper_bound in upper_bounds(&finite) {
                let mut fork = parent.fork(WorkerId(1), NoObserver).unwrap();

                match fork.replay(&path, upper_bound, Stop::AtFixpoint) {
                    Ok(outcome) => {
                        check_sound(&fork, outcome, &finite, upper_bound)?;
                        if outcome == Outcome::Stable {
                            check_completions(&fork, &path)?;
                        }
                    }
                    Err(StateError::Eliminated { node }) => prop_assert!(parent.graph().is_eliminated(node)),
                    Err(StateError::Failed) => {
                        let is_failed = matches!(forked, Outcome::Failed { .. });
                        prop_assert!(is_failed);
                    }
                    Err(refused) => prop_assert!(false, "replay refused with {:?}", refused),
                }
            }
        }
    }
}

/// Returns the cost moves among `events`, oldest first.
fn cost_moves(events: &[Recorded<i64>]) -> Vec<CostMove<i64>> {
    events
        .iter()
        .filter_map(|recorded| match recorded {
            Recorded::Kernel(Event {
                kind: EventKind::CostMoved(cost_move),
                ..
            }) => Some(*cost_move),
            _ => None,
        })
        .collect()
}

#[test]
fn dropping_the_root_history_keeps_the_root_baseline_and_rejects_old_handles() {
    // X costs 1 more than in k4, which root propagation moves into c₀.
    let instance = k4_with_x_costs([1, 2]);
    let settings = Settings {
        move_journal: true,
        ..Settings::new(ALL_RULES)
    };
    let mut state = SearchState::with_observer(&instance, settings, WorkerId(3), Recorder::default(), &[]);
    let mut kept = SearchState::new(&instance, Settings::new(ALL_RULES), &[]);
    assert_eq!(state.propagate(INF, Stop::AtFixpoint), Ok(Outcome::Stable));
    kept.propagate(INF, Stop::AtFixpoint).unwrap();
    let root = state.checkpoint().unwrap();
    let (certificate, constant, history) = (
        state.graph().certificate(),
        state.graph().constant(),
        state.graph().history(),
    );
    let at_root = Observed::of(state.graph());

    let moves = state.drop_root_history().unwrap().unwrap();

    let events = state.graph().observer().0.clone();
    assert!(!moves.is_empty());
    assert_eq!(moves, cost_moves(&events));
    let dropped = Recorded::Kernel(Event {
        worker: WorkerId(3),
        is_recomputation: false,
        kind: EventKind::HistoryDropped { constant },
    });
    assert_eq!(events.last(), Some(&dropped));
    assert_eq!(state.undo_to(&root), Err(StateError::StaleCheckpoint));
    assert_eq!(state.moves_since(&root), Err(StateError::StaleCheckpoint));
    assert_eq!(Observed::of(state.graph()), at_root);
    assert_eq!(state.graph().certificate(), certificate);
    assert_ne!(state.graph().history(), history);
    let mut empty = WorkingGraph::new(&instance);
    empty.drop_history();
    assert_eq!(state.graph().mark(), empty.mark(), "the trail is empty");

    // Propagation, move listing and undo work above the new root.
    let recorded = events.len();
    let reset = state.checkpoint().unwrap();
    state.apply(fixing()).unwrap();
    kept.apply(fixing()).unwrap();
    assert_eq!(state.propagate(INF, Stop::AtFixpoint), Ok(Outcome::Stable));
    kept.propagate(INF, Stop::AtFixpoint).unwrap();
    assert!(state.graph().is_eliminated(x()));
    assert!(state.graph().edge_count() > empty.edge_count(), "RII created an edge");
    assert_eq!(Observed::of(state.graph()), Observed::of(kept.graph()));
    let listed = cost_moves(&state.graph().observer().0[recorded..]);
    assert!(!listed.is_empty());
    assert_eq!(state.moves_since(&reset), Ok(listed.as_slice()));
    assert_eq!(state.undo_to(&reset), Ok(()));
    assert_eq!(Observed::of(state.graph()), at_root);
    assert_eq!(state.moves_since(&reset), Ok(&[][..]));

    // Replay rebuilds from the new root.
    state.apply(fixing()).unwrap();
    state.propagate(INF, Stop::AtFixpoint).unwrap();
    assert_eq!(state.replay(&[fixing()], INF, Stop::AtFixpoint), Ok(Outcome::Stable));
    let finite = finite_assignments(&instance);
    check_completions_independently(&state, &finite).unwrap();
    check_sound(&state, Outcome::Stable, &finite, INF).unwrap();
}

#[test]
fn only_a_stable_state_at_its_root_drops_its_history() {
    let instance = chain();
    let settings = Settings::new(NO_REDUCTIONS);
    let removal = Decision::Remove { node: x(), option: 0 };
    let mut state = SearchState::new(&instance, settings, &[]);
    assert_eq!(state.drop_root_history(), Err(StateError::Unpropagated));
    assert_eq!(state.propagate(INF, Stop::AfterSteps(1)), Ok(Outcome::Partial));
    assert_eq!(state.drop_root_history(), Err(StateError::Partial));

    let mut state = SearchState::new(&instance, settings, &[]);
    state.propagate(INF, Stop::AtFixpoint).unwrap();
    let root = state.checkpoint().unwrap();
    state.apply(removal).unwrap();
    state.propagate(INF, Stop::AtFixpoint).unwrap();
    assert_eq!(state.drop_root_history(), Err(StateError::NotAtRoot));
    state.undo_to(&root).unwrap();
    let constant = state.graph().constant();
    assert!(matches!(
        state.propagate(constant, Stop::AtFixpoint),
        Ok(Outcome::Failed { .. })
    ));
    assert_eq!(state.drop_root_history(), Err(StateError::Failed));
}

#[test]
fn without_a_move_journal_no_moves_are_listed() {
    let instance = chain();
    let mut state = SearchState::new(&instance, Settings::new(NO_REDUCTIONS), &[]);
    state.propagate(INF, Stop::AtFixpoint).unwrap();
    let root = state.checkpoint().unwrap();

    assert_eq!(state.moves_since(&root), Err(StateError::NoMoveJournal));
    assert_eq!(state.graph().moves_since(state.graph().mark()), None);
    assert_eq!(state.drop_root_history(), Ok(None));
}

/// X and A each joined to B, with B's options free under ∞: B must equal X
/// across edge 0 and differ from A across edge 1.
fn equal_and_different() -> Instance<i64> {
    build(
        &[vec![0, 0], vec![0, 0], vec![0, 0]],
        &[(0, 2, 2, 2, vec![0, INF, INF, 0]), (1, 2, 2, 2, vec![INF, 0, 0, INF])],
    )
}

#[test]
fn a_hard_support_wipeout_blames_the_edge_that_removed_the_last_option() {
    let instance = equal_and_different();
    let mut state = SearchState::new(&instance, Settings::new(NO_REDUCTIONS), &[]);
    assert_eq!(state.propagate(INF, Stop::AtFixpoint), Ok(Outcome::Stable));
    state.apply(Decision::Assign { node: x(), option: 0 }).unwrap();
    state.apply(Decision::Assign { node: a(), option: 0 }).unwrap();

    // Edge 0 leaves B option 0, and edge 1 then removes it.
    let blamed = Some(GraphEdge::new(1));
    assert_eq!(state.propagate(INF, Stop::AtFixpoint), Ok(Outcome::Failed { blamed }));
}

/// X joined to B by edge 0, which costs 5 unless B equals X, and to A by a
/// free edge 1. B's option 1 costs 5.
fn costly_mismatch() -> Instance<i64> {
    build(
        &[vec![0, 0], vec![0, 5], vec![0, 0]],
        &[(0, 1, 2, 2, vec![5, 0, 0, 5]), (0, 2, 2, 2, vec![0; 4])],
    )
}

#[test]
fn a_bound_failure_blames_the_latest_edge_step() {
    let instance = costly_mismatch();
    let mut state = SearchState::new(&instance, Settings::new(NO_REDUCTIONS), &[]);
    assert_eq!(state.propagate(INF, Stop::AtFixpoint), Ok(Outcome::Stable));
    state.apply(Decision::Assign { node: x(), option: 0 }).unwrap();

    // Hard propagation revises both edges and the bound removes B's option
    // 1. Edge projection on edge 0 then moves 5 into B's option 0, which
    // unary projection prunes against the bound of 5 before any later edge
    // step.
    let blamed = Some(GraphEdge::new(0));
    assert_eq!(state.propagate(5, Stop::AtFixpoint), Ok(Outcome::Failed { blamed }));
}

/// Walks `steps` from the root of `instance` propagated with `classes` under
/// the first of `bounds`, ignoring refused steps, and propagates the node it
/// reaches under the first bound that the state accepts. If that node is
/// stable, checks that a checkpoint, a VAC pass and undo restore the graph
/// and the path exactly, and that the pass then ends and leaves the graph as
/// the first did.
fn check_vac_undoes_exactly_and_repeats(
    instance: &Instance<i64>,
    classes: Classes,
    bounds: &[i64],
    steps: &[Step],
) -> Result<(), TestCaseError> {
    let mut state = SearchState::new(instance, Settings::new(classes), &[]);
    if state.propagate(bounds[0], Stop::AtFixpoint) != Ok(Outcome::Stable) {
        return Ok(());
    }
    let mut checkpoints = vec![state.checkpoint().unwrap()];
    for step in steps {
        let _ = take_step(&mut state, step, bounds, &mut checkpoints);
    }
    let accepted = bounds.iter().find_map(|&upper_bound| {
        let outcome = state.propagate(upper_bound, Stop::AtFixpoint).ok()?;
        Some((upper_bound, outcome))
    });
    let Some((upper_bound, Outcome::Stable)) = accepted else {
        return Ok(());
    };
    let checkpoint = state.checkpoint().unwrap();
    let before = state.graph().clone();
    let path = state.path().to_vec();

    let outcome = state.enforce_virtual_arc_consistency(upper_bound, Stop::AtFixpoint);
    let after = state.graph().clone();
    prop_assert_eq!(state.undo_to(&checkpoint), Ok(()));

    prop_assert!(state.graph() == &before);
    prop_assert_eq!(state.path(), &path[..]);
    prop_assert_eq!(
        state.enforce_virtual_arc_consistency(upper_bound, Stop::AtFixpoint),
        outcome
    );
    prop_assert!(state.graph() == &after);
    Ok(())
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn a_vac_pass_undoes_exactly_and_repeats(
        // Costs in thousands leave VAC room for steps below one unit.
        instance in instances(|draw| draw * 1000),
        steps in steps(),
    ) {
        let bounds = upper_bounds(&finite_assignments(&instance));
        for classes in CONFIGURATIONS {
            check_vac_undoes_exactly_and_repeats(&instance, classes, &bounds, &steps)?;
        }
    }
}

/// Three Boolean nodes on a cycle that two edges want equal and one
/// different, with a bias on the first node, in thousands, and a fourth node
/// joined to the first by a free edge. Every assignment breaks one edge of
/// the cycle, which EDAC does not see and VAC does.
fn frustrated_cycle() -> Instance<i64> {
    let equal = vec![-1000, 0, 0, -1000];
    let different = vec![0, -1000, -1000, 0];
    build(
        &[vec![0, 1000], vec![0, 0], vec![0, 0], vec![0, 0]],
        &[
            (0, 1, 2, 2, equal.clone()),
            (1, 2, 2, 2, equal),
            (2, 0, 2, 2, different),
            (3, 0, 2, 2, vec![0; 4]),
        ],
    )
}

#[test]
fn undo_takes_back_the_bound_that_a_vac_pass_raised_below_the_root() {
    let instance = frustrated_cycle();
    // Without reductions, so that the fourth node stays to be decided.
    let mut state = SearchState::new(&instance, Settings::new(edac(NO_REDUCTIONS, 10_000)), &[]);
    assert_eq!(state.propagate(INF, Stop::AtFixpoint), Ok(Outcome::Stable));
    state.checkpoint().unwrap();
    state
        .apply(Decision::Assign {
            node: NodeId::new(3),
            option: 0,
        })
        .unwrap();
    assert_eq!(state.propagate(INF, Stop::AtFixpoint), Ok(Outcome::Stable));
    let checkpoint = state.checkpoint().unwrap();
    let before = state.graph().clone();
    assert_eq!(before.constant(), 0);

    assert_eq!(
        state.enforce_virtual_arc_consistency(INF, Stop::AtFixpoint),
        Ok(Outcome::Stable)
    );
    // The local polytope's bound is half an edge's cost.
    assert_eq!(state.graph().constant(), 500);

    state.undo_to(&checkpoint).unwrap();
    assert!(state.graph() == &before);
    assert_eq!(state.path().len(), 1);
}

/// A restriction of `option` of `node` under a guard of `cutoff`, outside the
/// assumptions.
fn restriction(node: NodeId, option: usize, cutoff: i64) -> Restriction<i64> {
    Restriction {
        node,
        option,
        guard: Scope {
            cutoff,
            is_assumed: false,
        },
    }
}

#[test]
fn an_undo_past_an_adoption_imposes_the_restriction_again() {
    let instance = triangle();
    let mut state = SearchState::new(&instance, Settings::new(NO_REDUCTIONS), &[]);
    state.propagate(INF, Stop::AtFixpoint).unwrap();
    let root = state.checkpoint().unwrap();
    assert!(state.adopt(restriction(x(), 1, INF)));
    assert!(!state.adopt(restriction(x(), 1, INF)));
    assert_eq!(state.propagate(INF, Stop::AtFixpoint), Ok(Outcome::Stable));
    assert!(!state.graph().domain(x()).contains(1));

    state.undo_to(&root).unwrap();
    assert!(state.graph().domain(x()).contains(1));
    state.apply(Decision::Remove { node: a(), option: 0 }).unwrap();
    assert_eq!(state.propagate(INF, Stop::AtFixpoint), Ok(Outcome::Stable));

    assert!(!state.graph().domain(x()).contains(1));
}

#[test]
fn replay_imposes_an_adopted_restriction() {
    let instance = triangle();
    let mut state = SearchState::new(&instance, Settings::new(NO_REDUCTIONS), &[]);
    state.propagate(INF, Stop::AtFixpoint).unwrap();
    state.adopt(restriction(x(), 1, INF));
    assert!(state.graph().domain(x()).contains(1));

    let path = [Decision::Remove { node: a(), option: 0 }];
    assert_eq!(state.replay(&path, INF, Stop::AtFixpoint), Ok(Outcome::Stable));

    assert!(!state.graph().domain(x()).contains(1));
    assert!(!state.graph().domain(a()).contains(0));
}

#[test]
fn replay_skips_a_restriction_on_an_eliminated_node_but_refuses_its_decision() {
    let instance = triangle();
    let removal = Decision::Remove { node: a(), option: 1 };
    let mut state = SearchState::new(&instance, Settings::new(BASELINE), &[removal]);
    assert_eq!(state.propagate(5, Stop::AtFixpoint), Ok(Outcome::Stable));
    assert!(state.graph().is_eliminated(x()));
    state.drop_root_history().unwrap();
    state.adopt(restriction(x(), 0, INF));

    assert_eq!(state.replay(&[], 5, Stop::AtFixpoint), Ok(Outcome::Stable));

    let decided = [Decision::Assign { node: x(), option: 1 }];
    assert_eq!(
        state.replay(&decided, 5, Stop::AtFixpoint),
        Err(StateError::Eliminated { node: x() })
    );
}

#[test]
fn a_bound_above_a_guard_is_refused() {
    let instance = triangle();
    let mut state = SearchState::new(&instance, Settings::new(NO_REDUCTIONS), &[]);
    state.propagate(INF, Stop::AtFixpoint).unwrap();
    state.adopt(restriction(x(), 1, 5));
    let path = [Decision::Remove { node: a(), option: 0 }];

    let refused = Err(StateError::RelaxedCutoff { in_force: 5 });
    assert_eq!(state.propagate(6, Stop::AtFixpoint), refused);
    assert_eq!(state.replay(&path, 6, Stop::AtFixpoint), refused);
    assert_eq!(state.propagate(5, Stop::AtFixpoint), Ok(Outcome::Stable));
    assert!(!state.graph().domain(x()).contains(1));
}

#[test]
fn a_fork_keeps_the_adopted_restrictions() {
    let instance = triangle();
    let mut state = SearchState::new(&instance, Settings::new(NO_REDUCTIONS), &[]);
    state.propagate(INF, Stop::AtFixpoint).unwrap();
    state.adopt(restriction(x(), 1, INF));
    state.propagate(INF, Stop::AtFixpoint).unwrap();
    state.adopt(restriction(a(), 0, INF));

    let mut fork = state.fork(WorkerId(1), NoObserver).unwrap();
    assert!(!fork.graph().domain(x()).contains(1));
    let checkpoint = fork.checkpoint().unwrap();
    fork.apply(Decision::Remove { node: a(), option: 2 }).unwrap();
    assert_eq!(fork.propagate(INF, Stop::AtFixpoint), Ok(Outcome::Stable));
    assert!(!fork.graph().domain(a()).contains(0));
    fork.undo_to(&checkpoint).unwrap();
    assert!(fork.graph().domain(a()).contains(0));
    assert_eq!(fork.propagate(INF, Stop::AtFixpoint), Ok(Outcome::Stable));

    assert!(!fork.graph().domain(a()).contains(0));
    assert!(!fork.graph().domain(x()).contains(1));
}
