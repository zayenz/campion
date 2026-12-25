use std::ops::ControlFlow;

use campion_core::{Cost, SolutionChecker, Status};
use campion_testkit::{property_config, proven_optimum};
use proptest::prelude::*;
use proptest::test_runner::TestCaseError;

use super::*;
use crate::brute_force;
use crate::generators::{Uniform, uniform};
use crate::heuristic;

const INF: i64 = i64::MAX;

/// What a solve reported to its observer.
#[derive(Debug, PartialEq)]
struct Observed<C> {
    solutions: Vec<(C, Assignment)>,
    bounds: Vec<C>,
}

impl<C> Observer<C> for Observed<C> {
    fn on_solution(&mut self, cost: C, assignment: &[usize]) -> ControlFlow<()> {
        self.solutions.push((cost, assignment.to_vec()));
        ControlFlow::Continue(())
    }

    fn on_bound(&mut self, bound: C) -> ControlFlow<()> {
        self.bounds.push(bound);
        ControlFlow::Continue(())
    }
}

fn observed_solve<C: ExactCost + Copy>(
    instance: &Instance<C>,
    config: Config,
    limits: Limits,
) -> (Solved<C>, Observed<C>) {
    let mut observed = Observed {
        solutions: Vec::new(),
        bounds: Vec::new(),
    };
    let solved = solve_observed(instance, config, limits, &mut observed);
    (solved, observed)
}

fn node_limit(nodes: u64) -> Limits {
    Limits {
        nodes: Some(nodes),
        ..Limits::default()
    }
}

/// Instances from [`uniform`], small enough for brute force, with forbidden
/// entries so that some are infeasible and RN can end on an infinite cost.
fn generated<C: Cost + Copy>(to_cost: fn(i64) -> C) -> impl Strategy<Value = Instance<C>> {
    (4..=8_usize, 2..=4_usize, 40..=100_u32, 0..=30_u32, any::<u64>()).prop_map(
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

/// Checks every claim of a solve under a node limit against brute force and
/// the checker, that a second run repeats it, and that an unlimited run ends
/// at the optimum, or without a solution if there is none.
fn check_solve<C: ExactCost + Copy>(instance: &Instance<C>, config: Config, nodes: u64) -> Result<(), TestCaseError> {
    let optimum = proven_optimum(
        instance,
        &brute_force::solve(instance, Limits::default()).unwrap().outcome,
    );
    let (solved, observed) = observed_solve(instance, config, node_limit(nodes));
    let report = &solved.report;

    for (cost, assignment) in &observed.solutions {
        let solution = Solution::new(assignment.clone(), *cost).unwrap();
        prop_assert!(instance.check(&solution).is_ok());
    }
    prop_assert!(observed.solutions.windows(2).all(|pair| pair[1].0 < pair[0].0));
    prop_assert!(observed.bounds.is_empty());
    let solution = report.outcome.solution();
    // The result has the last reported cost; an unreported tie may have
    // replaced the assignment with a lexicographically smaller one.
    let last = observed.solutions.last();
    prop_assert_eq!(solution.map(Solution::cost), last.map(|(cost, _)| *cost));
    if let (Some(solution), Some((_, reported))) = (solution, last) {
        prop_assert!(solution.assignment() <= reported);
    }
    if let Some(solution) = solution {
        prop_assert!(instance.check(solution).is_ok());
        prop_assert!(optimum.is_some_and(|optimum| optimum <= solution.cost()));
    }
    prop_assert!(matches!(report.outcome.status(), Status::Feasible | Status::Unknown));
    prop_assert!(report.outcome.bound().is_none());
    prop_assert!(report.statistics.nodes <= nodes);

    let (again, observed_again) = observed_solve(instance, config, node_limit(nodes));
    prop_assert_eq!(&again.report.outcome, &report.outcome);
    prop_assert_eq!(again.report.statistics.nodes, report.statistics.nodes);
    prop_assert_eq!(again.repairs, solved.repairs);
    prop_assert_eq!(observed_again, observed);

    let unlimited = solve(instance, config, Limits::default()).report.outcome;
    match optimum {
        Some(optimum) => {
            prop_assert_eq!(unlimited.status(), Status::Feasible);
            prop_assert_eq!(unlimited.solution().map(Solution::cost), Some(optimum));
        }
        None => prop_assert_eq!(unlimited.status(), Status::Unknown),
    }
    Ok(())
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn claims_hold_and_repeat_on_i64(instance in generated(|draw| draw), seed in any::<u64>(), nodes in 0..300_u64) {
        check_solve(&instance, Config { seed }, nodes)?;
    }

    #[test]
    fn claims_hold_and_repeat_on_dyadic_f64(
        instance in generated(|draw| draw as f64 / 8.0),
        seed in any::<u64>(),
        nodes in 0..300_u64,
    ) {
        check_solve(&instance, Config { seed }, nodes)?;
    }
}

/// Eight nodes on which neither RN nor descent finds the optimum, which is
/// above the offset, so a search must grow its neighbourhood to improve.
fn growing_instance() -> Instance<i64> {
    let parameters = Uniform {
        nodes: 8,
        max_options: 3,
        edge_percent: 70,
        forbidden_percent: 0,
        max_magnitude: 9,
    };
    uniform(&parameters, 3, |draw| draw).unwrap()
}

#[test]
fn an_exhausted_search_of_the_whole_graph_stays_feasible() {
    let instance = growing_instance();
    let optimum = proven_optimum(
        &instance,
        &brute_force::solve(&instance, Limits::default()).unwrap().outcome,
    )
    .unwrap();
    let rn = heuristic::solve(&instance, heuristic::Config::RN_LLVM).outcome;
    let descent = local_search::solve(&instance, local_search::Config::default(), Limits::default()).outcome;
    assert_eq!(rn.status(), Status::Feasible);
    assert!(descent.solution().unwrap().cost() > optimum);
    assert!(optimum > instance.offset());

    // Without limits the search ends only once a repair of every movable node
    // under the largest discrepancy limit is exhausted.
    let (solved, observed) = observed_solve(&instance, Config::default(), Limits::default());
    assert_eq!(solved.report.outcome.status(), Status::Feasible);
    assert_eq!(solved.report.outcome.solution().unwrap().cost(), optimum);
    assert!(observed.solutions.len() >= 2, "a repair improved on descent");
    assert!(observed.bounds.is_empty());
}

#[test]
fn an_infeasible_instance_gives_unknown() {
    // The complete graph on four nodes has no colouring with three colours.
    let mut builder = Instance::<i64>::builder();
    let nodes: Vec<_> = (0..4).map(|_| builder.add_node(vec![0; 3]).unwrap()).collect();
    let differ: Vec<i64> = (0..9).map(|entry| if entry % 4 == 0 { INF } else { 0 }).collect();
    let differ = builder.add_matrix(3, 3, differ).unwrap();
    for (first, second) in [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)] {
        builder.add_edge(nodes[first], nodes[second], differ).unwrap();
    }
    let instance = builder.build().unwrap();

    let (solved, observed) = observed_solve(&instance, Config::default(), Limits::default());
    assert_eq!(solved.report.outcome, Outcome::Unknown { bound: None });
    assert!(observed.solutions.is_empty());
    assert!(solved.repairs > 0, "the repairs, not RN, ran into the infeasibility");
}

#[test]
fn an_equal_cost_repair_keeps_the_lexicographically_smaller_assignment() {
    // The module example with f64 costs: RN and descent end at [1, 1, 0, 0]
    // for cost 12, and every balanced assignment ties with it. Under the
    // warm start the f64 repair reports the smaller tie [0, 0, 1, 1].
    let mut builder = Instance::<f64>::builder();
    let nodes: Vec<_> = (0..4).map(|_| builder.add_node(vec![0.0, 1.0]).unwrap()).collect();
    let differ = builder.add_matrix(2, 2, vec![5.0, 0.0, 0.0, 5.0]).unwrap();
    for (first, second) in [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)] {
        builder.add_edge(nodes[first], nodes[second], differ).unwrap();
    }
    let instance = builder.build().unwrap();

    let (solved, observed) = observed_solve(&instance, Config::default(), Limits::default());
    let solution = solved.report.outcome.solution().unwrap();
    assert_eq!(solution.cost(), 12.0);
    assert_eq!(solution.assignment(), &vec![0, 0, 1, 1]);
    // The tie did not improve the cost, so the observer heard only of the start.
    assert_eq!(observed.solutions, vec![(12.0, vec![1, 1, 0, 0])]);
}

#[test]
fn a_seed_and_node_limit_repeat_a_long_run() {
    let parameters = Uniform {
        nodes: 40,
        max_options: 4,
        edge_percent: 30,
        forbidden_percent: 0,
        max_magnitude: 100,
    };
    let instance = uniform(&parameters, 2, |draw| draw).unwrap();
    let limits = node_limit(1_000);
    let config = Config { seed: 11 };
    let (solved, observed) = observed_solve(&instance, config, limits);
    // Repairs ran until the limit, and improved on descent's solution.
    assert_eq!(solved.report.statistics.nodes, 1_000);
    assert!(observed.solutions.len() > 2);

    let (again, observed_again) = observed_solve(&instance, config, limits);
    assert_eq!(again.report.outcome, solved.report.outcome);
    assert_eq!(again.report.statistics.nodes, solved.report.statistics.nodes);
    assert_eq!(again.repairs, solved.repairs);
    assert_eq!(observed_again, observed);
}

#[cfg(feature = "proof")]
mod proof {
    use super::*;
    use crate::proof::{ProofError, solve_lns};

    #[test]
    fn a_proof_logs_the_solutions_and_concludes_bounds_not_optimality() {
        let instance = growing_instance();
        let (mut opb, mut proof) = (Vec::new(), Vec::new());
        let solved = solve_lns(&instance, Config::default(), Limits::default(), &mut opb, &mut proof).unwrap();
        let cost = solved.report.outcome.solution().unwrap().cost();

        let proof = String::from_utf8(proof).unwrap();
        let solutions = proof.lines().filter(|line| line.starts_with("soli ")).count();
        assert!(solutions >= 2, "{proof}");
        let conclusion = proof
            .lines()
            .find_map(|line| line.strip_prefix("conclusion BOUNDS "))
            .unwrap();
        let tokens: Vec<&str> = conclusion.split(' ').collect();
        assert_eq!(tokens[0], instance.offset().to_string());
        assert_eq!(tokens[tokens.len() - 2], cost.to_string());
        assert_ne!(tokens[0], tokens[tokens.len() - 2]);
    }

    #[test]
    fn f64_costs_are_refused() {
        let instance = uniform(
            &Uniform {
                nodes: 4,
                max_options: 2,
                edge_percent: 50,
                forbidden_percent: 0,
                max_magnitude: 5,
            },
            1,
            |draw| draw as f64,
        )
        .unwrap();
        let result = solve_lns(&instance, Config::default(), Limits::default(), Vec::new(), Vec::new());
        assert!(matches!(result, Err(ProofError::InexactCosts)));
    }
}
