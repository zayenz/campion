//! Lexicographic solves whose working graph meets a range fault end with
//! [`SolveError::ComponentRange`]. No instance that the builder accepts is
//! known to drift that far, so each instance here has a unary cost whose
//! component 1 the builder would refuse, 2⁶⁰, beyond the working range of
//! 2⁵⁹: the first move that touches it faults.

use std::num::NonZeroUsize;

use campion_core::{Cost, Lex};

use super::*;
use crate::lns::repair::{self, Repair};
use crate::propagation::Classes;
use crate::search::{Control, Outcome as Propagation, SearchState, Settings};

const BEYOND: i64 = 1 << 60;

const FAULT: SolveError = SolveError::ComponentRange { component: 1 };

/// `instance` with the unary costs of node `node` replaced by `costs`,
/// which the builder would refuse.
fn with_unary(mut instance: Instance<Lex<2>>, node: usize, costs: Vec<Lex<2>>) -> Instance<Lex<2>> {
    let vector = instance.nodes[node].costs.0;
    instance.vectors[vector] = costs;
    instance
}

/// One node whose least option costs 2⁶⁰ in component 1, which the root's
/// first unary projection moves into c₀.
fn faulting_at_the_root() -> Instance<Lex<2>> {
    let mut builder = Instance::builder();
    builder.add_node(vec![Lex::new([0, 0]), Lex::new([1, 0])]).unwrap();
    with_unary(
        builder.build().unwrap(),
        0,
        vec![Lex::new([0, BEYOND]), Lex::new([1, 0])],
    )
}

/// K4, so that no reduction applies at the root, of two options per node.
/// Option b of node 0 costs (1, 2⁶⁰); option a is cheaper but forbids
/// option x of node 1, whose other option y costs (5, 0). AC* leaves the
/// root alone, and the optimum takes b, so the search reaches a node where
/// b is node 0's only option and projecting it faults.
fn faulting_below_the_root() -> Instance<Lex<2>> {
    let zero = Lex::ZERO;
    let small = Lex::new([0, 1]);
    let mut builder = Instance::builder();
    let nodes: Vec<NodeId> = [
        [zero, Lex::new([1, 0])],
        [zero, Lex::new([5, 0])],
        [zero, zero],
        [zero, zero],
    ]
    .into_iter()
    .map(|costs| builder.add_node(costs.to_vec()).unwrap())
    .collect();
    let forbidding = builder
        .add_matrix(2, 2, vec![Lex::INFINITY, zero, zero, small])
        .unwrap();
    let crossing = builder.add_matrix(2, 2, vec![zero, small, small, zero]).unwrap();
    builder.add_edge(nodes[0], nodes[1], forbidding).unwrap();
    for (first, second) in [(0, 2), (0, 3), (1, 2), (1, 3), (2, 3)] {
        builder.add_edge(nodes[first], nodes[second], crossing).unwrap();
    }
    with_unary(builder.build().unwrap(), 0, vec![zero, Lex::new([1, BEYOND])])
}

fn unseeded(config: Config) -> Config {
    Config { seed: None, ..config }
}

#[test]
fn a_fault_at_the_root_ends_every_exact_strategy_with_the_range_error() {
    let instance = faulting_at_the_root();
    let two = Inputs {
        threads: NonZeroUsize::new(2).unwrap(),
        ..Inputs::default()
    };
    let solves = [
        (Config::DFS_BAB, Inputs::default()),
        (Config::DFS_BAB_WDEG_EDAC, Inputs::default()),
        (Config::HBFS_WDEG_EDAC, Inputs::default()),
        (Config::DHBFS_WDEG_EDAC, two.clone()),
        (Config::PHBFS_WDEG_EDAC, two),
    ];
    for (config, inputs) in solves {
        let solved = solve(&instance, unseeded(config), &inputs);
        assert_eq!(solved.err(), Some(FAULT), "under {config:?}");
    }
}

#[test]
fn a_fault_below_the_root_ends_the_solve_with_the_range_error() {
    let instance = faulting_below_the_root();
    let mut root = SearchState::new(&instance, Settings::new(Classes::SEARCH), &[]);
    assert_eq!(
        root.propagate(Lex::INFINITY, Stop::AtFixpoint),
        Ok(Propagation::Stable),
        "the root propagates without a fault"
    );
    let config = unseeded(Config::DFS_BAB);

    assert_eq!(solve(&instance, config, &Inputs::default()).err(), Some(FAULT));
    let shared = solve_shared(
        &instance,
        config,
        Stop::AtFixpoint,
        &Inputs::default(),
        &Incumbent::new(),
        &mut NoObserver,
        &mut Unobserved,
        NoObserver,
    );
    assert_eq!(shared.err(), Some(FAULT));
}

#[test]
fn a_repair_that_faults_stops_and_passes_the_fault_to_its_parent() {
    let instance = faulting_at_the_root();
    let parent = Control::new(Limits::default(), CancelSignal::default());
    let repair = Repair {
        assumptions: Vec::new(),
        warm_start: None,
        rii: false,
        discrepancy_limit: None,
        limits: Limits::default(),
        parent: Some(&parent),
    };

    let repaired = repair::repair(&instance, repair, None, &mut Unobserved);

    assert!(repaired.is_stopped);
    assert!(repaired.solution.is_none());
    assert!(parent.is_stopped());
    assert_eq!(parent.range_fault(), Some(crate::working::RangeFault { component: 1 }));
}
