use campion_core::{SolutionChecker, Status};
use campion_testkit::{property_config, proven_optimum};
use proptest::prelude::*;
use proptest::test_runner::TestCaseError;

use super::*;
use crate::brute_force;
use crate::generators::{Uniform, uniform};

const INF: i64 = i64::MAX;

/// What a solve reported to its observer.
#[derive(Debug, PartialEq)]
struct Observed<C> {
    solutions: Vec<(C, Assignment)>,
    bounds: Vec<C>,
}

impl<C> Default for Observed<C> {
    fn default() -> Self {
        Self {
            solutions: Vec::new(),
            bounds: Vec::new(),
        }
    }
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
    let mut observed = Observed::default();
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
/// the checker, and that a second run repeats it.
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
    match (solution, optimum) {
        (Some(solution), Some(optimum)) => {
            prop_assert!(instance.check(solution).is_ok());
            prop_assert!(optimum <= solution.cost());
        }
        (Some(_), None) => prop_assert!(false, "a solution of an infeasible instance"),
        (None, _) => prop_assert_eq!(report.outcome.status(), Status::Unknown),
    }
    prop_assert!(matches!(report.outcome.status(), Status::Feasible | Status::Unknown));
    prop_assert!(report.outcome.bound().is_none());
    prop_assert!(report.statistics.nodes <= nodes);

    let (again, observed_again) = observed_solve(instance, config, node_limit(nodes));
    prop_assert_eq!(work(&again), work(&solved));
    prop_assert_eq!(observed_again, observed);
    Ok(())
}

/// Returns what a node limit fixes of `solved`: everything but the time.
fn work<C: Clone>(solved: &Solved<C>) -> (Outcome<C, Assignment>, u64, u64, u64) {
    (
        solved.report.outcome.clone(),
        solved.report.statistics.nodes,
        solved.fusions,
        solved.refills,
    )
}

/// Returns the assignment that `seed` draws uniformly over every node's
/// options, as a solution, or `None` if it has an infinite cost.
fn drawn_solution<C: ExactCost + Copy>(instance: &Instance<C>, seed: u64) -> Option<Solution<C, Assignment>> {
    let mut random = SplitMix64::new(seed);
    let assignment: Assignment = (0..instance.node_count())
        .map(|node| random.below(instance.domain_size(NodeId::new(node)) as u64) as usize)
        .collect();
    let cost = instance.total_cost(&assignment);
    Solution::new(assignment, cost)
}

/// Returns the cheapest cost among the assignments that take, at each node,
/// the option of `first` or of `second`.
fn fusion_optimum(instance: &Instance<i64>, first: &[usize], second: &[usize]) -> Option<i64> {
    let differing: Vec<usize> = (0..first.len()).filter(|&node| first[node] != second[node]).collect();
    (0..1_u32 << differing.len())
        .map(|choice| {
            let mut assignment = first.to_vec();
            for (bit, &node) in differing.iter().enumerate() {
                if choice >> bit & 1 == 1 {
                    assignment[node] = second[node];
                }
            }
            instance.total_cost(&assignment)
        })
        .filter(|&cost| cost != INF)
        .min()
}

/// Checks that a fusion of two drawn solutions takes one of their options at
/// every node, never costs more than the better input, and, when it exhausts
/// its restricted instance, finds that instance's optimum.
fn check_fusion(instance: &Instance<i64>, seeds: [u64; 2], nodes: u64) -> Result<(), TestCaseError> {
    let [Some(first), Some(second)] = seeds.map(|seed| drawn_solution(instance, seed)) else {
        return Ok(());
    };
    let structure = Structure::new(instance, None).unwrap();
    let mut observed = Observed::default();
    let fused = fuse(
        instance,
        &structure,
        [&first, &second],
        node_limit(nodes),
        None,
        None,
        &mut observed,
    );

    let solution = &fused.solution;
    prop_assert!(instance.check(solution).is_ok());
    prop_assert!(solution.cost() <= first.cost().min(second.cost()));
    for (node, &option) in solution.assignment().iter().enumerate() {
        prop_assert!(option == first.assignment()[node] || option == second.assignment()[node]);
    }
    prop_assert!(fused.nodes <= nodes.min(FUSION_NODES));
    if fused.exhausted {
        let optimum = fusion_optimum(instance, first.assignment(), second.assignment());
        prop_assert_eq!(Some(solution.cost()), optimum);
    }
    Ok(())
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn claims_hold_and_repeat_on_i64(instance in generated(|draw| draw), seed in any::<u64>(), nodes in 0..3_000_u64) {
        check_solve(&instance, Config { seed }, nodes)?;
    }

    #[test]
    fn claims_hold_and_repeat_on_dyadic_f64(
        instance in generated(|draw| draw as f64 / 8.0),
        seed in any::<u64>(),
        nodes in 0..3_000_u64,
    ) {
        check_solve(&instance, Config { seed }, nodes)?;
    }

    #[test]
    fn a_fusion_is_never_worse_than_its_better_input(
        instance in generated(|draw| draw),
        seeds in any::<[u64; 2]>(),
        nodes in 0..50_u64,
    ) {
        check_fusion(&instance, seeds, nodes)?;
    }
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
    assert_eq!(solved.fusions, 0);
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
    let limits = node_limit(200_000);
    let config = Config { seed: 11 };
    let (solved, observed) = observed_solve(&instance, config, limits);
    // Fusions and refills ran until the limit or the stall rule.
    assert!(solved.fusions > 10, "{} fusions", solved.fusions);
    assert!(solved.refills > 1, "{} refills", solved.refills);
    assert!(!observed.solutions.is_empty());

    let (again, observed_again) = observed_solve(&instance, config, limits);
    assert_eq!(work(&again), work(&solved));
    assert_eq!(observed_again, observed);
}

#[cfg(feature = "proof")]
mod proof {
    use super::*;
    use crate::proof::{ProofError, solve_fusion};

    #[test]
    fn a_proof_logs_the_solutions_and_concludes_bounds_not_optimality() {
        let parameters = Uniform {
            nodes: 8,
            max_options: 3,
            edge_percent: 70,
            forbidden_percent: 0,
            max_magnitude: 9,
        };
        let instance = uniform(&parameters, 3, |draw| draw).unwrap();
        let (mut opb, mut proof) = (Vec::new(), Vec::new());
        let solved = solve_fusion(&instance, Config::default(), node_limit(5_000), &mut opb, &mut proof).unwrap();
        let cost = solved.report.outcome.solution().unwrap().cost();

        let proof = String::from_utf8(proof).unwrap();
        assert!(proof.lines().any(|line| line.starts_with("soli ")), "{proof}");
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
        let result = solve_fusion(&instance, Config::default(), Limits::default(), Vec::new(), Vec::new());
        assert!(matches!(result, Err(ProofError::InexactCosts)));
    }
}
