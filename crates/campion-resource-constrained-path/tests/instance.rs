//! Validation, repricing and the checker of `Instance`.

use campion_core::{CheckError, Limits, Outcome, Solution, SolutionChecker};
use campion_graph::{Digraph, EdgeId, NodeId};
use campion_resource_constrained_path::{
    CostError, Instance, InstanceError, MAX_NODES, PathReport, Violation, bidirectional, labelling,
};

/// Every solver of the crate.
const SOLVERS: [fn(&Instance, Limits) -> PathReport; 2] = [labelling::solve, bidirectional::solve];

/// Node 0 reaches the sink, node 2, through node 1 at cost 5 and the whole budget, or
/// directly at cost 10 and over budget. Edge 3 leads from node 2 back to node 1.
fn diamond() -> Instance {
    let graph = Digraph::from_edges(3, &[0, 1, 0, 2], &[1, 2, 2, 1]).unwrap();
    Instance::new(
        graph,
        NodeId::new(0),
        NodeId::new(2),
        vec![1, 1, 3, 0],
        vec![2],
        vec![2, 3, 10, 0],
    )
    .unwrap()
}

fn path(ids: &[u32]) -> Vec<EdgeId> {
    ids.iter().copied().map(EdgeId::new).collect()
}

#[test]
fn new_refuses_each_invalid_input() {
    let line = || Digraph::from_edges(3, &[0, 1], &[1, 2]).unwrap();
    let new = |graph, source, consumption, costs| {
        Instance::new(graph, NodeId::new(source), NodeId::new(2), consumption, vec![4], costs)
    };
    let large = Digraph::from_edges(MAX_NODES + 1, &[], &[]).unwrap();
    assert_eq!(
        new(large, 0, vec![], vec![]),
        Err(InstanceError::TooManyNodes { nodes: MAX_NODES + 1 })
    );
    assert_eq!(
        new(line(), 3, vec![1, 1], vec![1, 1]),
        Err(InstanceError::UnknownNode { node: NodeId::new(3) })
    );
    assert_eq!(
        new(line(), 0, vec![1], vec![1, 1]),
        Err(InstanceError::ConsumptionLength {
            edges: 2,
            resources: 1,
            found: 1
        })
    );
    assert_eq!(
        new(line(), 0, vec![1, 1], vec![1]),
        Err(InstanceError::Costs(CostError::Count { expected: 2, found: 1 }))
    );
}

#[test]
fn costs_must_keep_every_path_sum_exact() {
    let mut instance = diamond();
    assert_eq!(instance.set_costs(&[i64::MAX - 1, 1, 0, 0]), Err(CostError::OutOfRange));
    assert_eq!(instance.set_costs(&[i64::MIN, -1, 0, 0]), Err(CostError::OutOfRange));
    assert_eq!(
        instance.set_costs(&[1, 2, 3]),
        Err(CostError::Count { expected: 4, found: 3 })
    );
    assert_eq!(instance.costs(), &[2, 3, 10, 0]);

    // Sums at the ends of the range are exact, and so are the solvers' comparisons.
    assert_eq!(instance.set_costs(&[i64::MIN, 0, i64::MAX - 1, 0]), Ok(()));
    for solve in SOLVERS {
        let report = solve(&instance, Limits::default());
        let solution = report.outcome.solution().unwrap();
        assert_eq!(solution.cost(), i64::MIN);
        assert_eq!(instance.check(solution), Ok(()));
    }
}

#[test]
fn refused_costs_leave_the_solve_unchanged() {
    for solve in SOLVERS {
        let mut instance = diamond();
        let before = solve(&instance, Limits::default()).outcome;
        assert!(instance.set_costs(&[0, 0, i64::MAX, 0]).is_err());
        assert_eq!(solve(&instance, Limits::default()).outcome, before);
    }
}

#[test]
fn checker_accepts_a_path_at_exactly_the_budget() {
    assert_eq!(diamond().recompute_cost(&path(&[0, 1])), Ok(5));
}

#[test]
fn checker_reports_each_violation() {
    let instance = diamond();
    let cases = [
        (path(&[9]), Violation::UnknownEdge { position: 0 }),
        (path(&[1]), Violation::Disconnected { position: 0 }),
        (path(&[0, 2]), Violation::Disconnected { position: 1 }),
        (path(&[0, 1, 3]), Violation::RepeatedNode { node: NodeId::new(1) }),
        (path(&[0]), Violation::WrongEnd { node: NodeId::new(1) }),
        (path(&[]), Violation::WrongEnd { node: NodeId::new(0) }),
        (path(&[2]), Violation::OverBudget { resource: 0 }),
    ];
    for (path, violation) in cases {
        assert_eq!(instance.recompute_cost(&path), Err(violation), "{path:?}");
    }
    let claimed = Solution::new(path(&[0, 1]), 4).unwrap();
    assert_eq!(
        instance.check(&claimed),
        Err(CheckError::WrongCost {
            claimed: 4,
            recomputed: 5
        })
    );
}

#[test]
fn a_resource_sum_that_overflows_exceeds_the_budget() {
    let graph = Digraph::from_edges(3, &[0, 1], &[1, 2]).unwrap();
    let half = u64::MAX / 2 + 1;
    let instance = Instance::new(
        graph,
        NodeId::new(0),
        NodeId::new(2),
        vec![half, half],
        vec![u64::MAX],
        vec![1, 1],
    )
    .unwrap();
    assert_eq!(
        instance.recompute_cost(&path(&[0, 1])),
        Err(Violation::OverBudget { resource: 0 })
    );
    for solve in SOLVERS {
        assert_eq!(solve(&instance, Limits::default()).outcome, Outcome::Infeasible);
    }
}
