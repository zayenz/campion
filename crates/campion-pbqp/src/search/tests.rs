use campion_core::Cost;
use campion_testkit::property_config;
use proptest::prelude::*;
use proptest::sample::Index;
use proptest::test_runner::TestCaseError;

use super::*;
use crate::generators::{Uniform, uniform};
use crate::model::Assignment;
use crate::propagation::Rules;
use crate::testing::{Priced, finite_assignments, generated, is_within_domains};
use crate::working::{EventKind, Reason, Recorded, Recorder};

const INF: i64 = i64::MAX;

/// R0, RE and RI alone, the rules search runs by default.
const SEARCH_RULES: Rules = Rules {
    degree_two: false,
    merge: false,
};

/// Hard propagation, R0, RE and RI, and both projections.
const BASELINE: Classes = Classes {
    hard: true,
    reductions: Some(SEARCH_RULES),
    unary_projection: true,
    edge_projection: true,
};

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

const CONFIGURATIONS: [Classes; 2] = [BASELINE, ALL_RULES];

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
fn explored_path<C: PruningTop>(instance: &Instance<C>, settings: Settings, draws: &[Draw]) -> Vec<Decision> {
    let mut state = SearchState::new(instance, settings, &[]);
    if state.propagate(C::INFINITY, Stop::AtFixpoint) != Ok(Outcome::Stable) {
        return Vec::new();
    }
    for &(node, option, assign) in draws {
        let graph = state.graph();
        let open: Vec<NodeId> = (0..graph.node_count())
            .map(NodeId::new)
            .filter(|&node| !graph.is_eliminated(node) && graph.domain(node).count() > 1)
            .collect();
        if open.is_empty() {
            break;
        }
        let node = *node.get(&open);
        let options: Vec<usize> = graph.domain(node).iter().collect();
        state.apply(decision(node, *option.get(&options), assign)).unwrap();
        if state.propagate(C::INFINITY, Stop::AtFixpoint) != Ok(Outcome::Stable) {
            break;
        }
    }
    state.path().to_vec()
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
    prop_assert!(outcome != Outcome::Failed || kept.clone().next().is_none());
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
fn completions<C: Cost, Obs: Observer<C>>(graph: &WorkingGraph<'_, C, Obs>) -> Vec<Assignment> {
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

/// K4, where fixing D leaves each of its edges constant, so that RE removes
/// them and RII then eliminates a node of the remaining triangle with a
/// created edge.
#[test]
fn replay_retreats_past_an_elimination_that_created_an_edge() {
    let swap = vec![0, 2, 1, 0];
    let pairs = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)];
    let edges: Vec<_> = pairs
        .iter()
        .map(|&(first, second)| (first, second, 2, 2, swap.clone()))
        .collect();
    let instance = build(&[vec![0, 1], vec![1, 0], vec![0, 0], vec![2, 0]], &edges);
    let settings = Settings::new(ALL_RULES);
    let fixing = Decision::Assign {
        node: NodeId::new(3),
        option: 0,
    };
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

    assert_eq!(state.propagate(INF, Stop::AtFixpoint), Ok(Outcome::Failed));

    assert!(state.checkpoint().is_ok());
    let removal = Decision::Remove { node: a(), option: 0 };
    assert_eq!(state.apply(removal), Err(StateError::Failed));
    assert_eq!(state.propagate(INF, Stop::AtFixpoint), Err(StateError::Failed));
    state.undo_to(&root).unwrap();
    let constant = state.graph().constant();
    assert!(constant > 0);
    assert_eq!(state.propagate(constant, Stop::AtFixpoint), Ok(Outcome::Failed));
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

/// Returns the removals that `recorder` saw, with their reasons.
fn removals(recorder: &[Recorded<i64>]) -> Vec<(NodeId, usize, Reason<i64>)> {
    recorder
        .iter()
        .filter_map(|recorded| match recorded {
            Recorded::Kernel(event) => match event.kind {
                EventKind::OptionRemoved {
                    node, option, reason, ..
                } => Some((node, option, reason)),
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
    let by = |id| Reason::Decision { id };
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
    assert_eq!(removals(&events[decided..]), [(b, 2, Reason::Bound { top: 3 })]);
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
    assert!(removals(&events[explored..replayed]).contains(&(a(), 0, Reason::Decision { id: DecisionId::new(2) })));
    assert!(replayed < events.len());
    assert!(!events[replayed..].iter().any(is_recomputation));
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
    assert_eq!(strict.propagate(optimum, Stop::AtFixpoint), Ok(Outcome::Failed));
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

/// Walks `steps` from a checkpoint of the root propagated under the first of
/// `bounds`, ignoring refused steps, then checks that undo to that checkpoint
/// restores the graph, the path, the status and the cutoff.
fn check_undo_restores<C: PruningTop>(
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
        match *step {
            Step::Apply((node, option, assign)) => {
                let graph = state.graph();
                let open: Vec<NodeId> = (0..graph.node_count())
                    .map(NodeId::new)
                    .filter(|&node| !graph.is_eliminated(node))
                    .collect();
                if let Some(&node) = (!open.is_empty()).then(|| node.get(&open)) {
                    let option = option.index(instance.domain_size(node));
                    let _ = state.apply(decision(node, option, assign));
                }
            }
            Step::Propagate { bound, budget } => {
                let stop = budget.map_or(Stop::AtFixpoint, Stop::AfterSteps);
                let _ = state.propagate(*bound.get(bounds), stop);
            }
            Step::Checkpoint => checkpoints.extend(state.checkpoint()),
            Step::Undo(index) => {
                let _ = state.undo_to(index.get(&checkpoints));
            }
        }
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
fn check_replay_repeats<C: PruningTop>(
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
fn instances<C: Cost + 'static>(to_cost: fn(i64) -> C) -> impl Strategy<Value = Instance<C>> {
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
