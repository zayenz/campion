//! Tier 1: the proofs of `proof::solve_exact`, replayed by a minimal checker
//! on small generated instances that brute force can solve, with assumptions,
//! negative costs and forbidden entries.

mod proof_check;

use campion_core::SolutionChecker;
use campion_pbqp::exact::{Config, Decision, Inputs, SolveError, Solved};
use campion_pbqp::heuristic;
use campion_pbqp::proof::{ProofError, Unsupported, solve_exact};
use campion_pbqp::{Assignment, Instance, NodeId};
use campion_testkit::property_config;
use proptest::prelude::*;

const FORBIDDEN: i64 = i64::MAX;

/// Every exact configuration that proofs support: all but those with RII.
const CONFIGS: [Config; 8] = [
    Config::DFS_BAB,
    Config::DFS_BAB_WDEG,
    Config::DFS_BAB_FDAC,
    Config::DFS_BAB_EDAC,
    Config::DFS_BAB_RATIO,
    Config::DFS_BAB_MAX_DEGREE,
    Config::DFS_BAB_WDEG_FDAC,
    Config::DFS_BAB_WDEG_EDAC,
];

/// Solves with proof logging and returns the result, the model and the proof.
fn solve_logged(instance: &Instance<i64>, config: Config, inputs: &Inputs) -> (Solved<i64>, String, String) {
    let (mut opb, mut proof) = (Vec::new(), Vec::new());
    let solved = solve_exact(instance, config, inputs, &mut opb, &mut proof).unwrap();
    (
        solved,
        String::from_utf8(opb).unwrap(),
        String::from_utf8(proof).unwrap(),
    )
}

fn all_assignments(instance: &Instance<i64>) -> Vec<Assignment> {
    let mut assignments = vec![vec![]];
    for index in 0..instance.node_count() {
        let options = 0..instance.domain_size(NodeId::new(index));
        assignments = assignments
            .iter()
            .flat_map(|prefix: &Assignment| options.clone().map(|option| [prefix.as_slice(), &[option]].concat()))
            .collect();
    }
    assignments
}

/// Returns the least cost among the solutions that satisfy `assumptions`, by
/// brute force.
fn optimum(instance: &Instance<i64>, assumptions: &[Decision]) -> Option<i64> {
    all_assignments(instance)
        .into_iter()
        .filter(|assignment| assumptions.iter().all(|&assumption| permits(assumption, assignment)))
        .filter_map(|assignment| instance.recompute_cost(&assignment).ok())
        .min()
}

fn permits(assumption: Decision, assignment: &Assignment) -> bool {
    match assumption {
        Decision::Assign { node, option } => assignment[node.index()] == option,
        Decision::Remove { node, option } => assignment[node.index()] != option,
    }
}

fn cost() -> impl Strategy<Value = i64> {
    prop_oneof![1 => Just(FORBIDDEN), 5 => -4..=4_i64]
}

/// Instances of up to 5 nodes with up to 3 options and up to 7 edges, some
/// parallel and some all zeros, with up to 2 assumptions.
fn instances() -> impl Strategy<Value = (Instance<i64>, Vec<Decision>)> {
    prop::collection::vec(1..=3_usize, 1..=5)
        .prop_flat_map(|domains| {
            let nodes = domains.len();
            let node_costs: Vec<_> = domains
                .iter()
                .map(|&options| prop::collection::vec(cost(), options))
                .collect();
            let edge = (0..nodes, 0..nodes, prop::collection::vec(cost(), 9), any::<bool>());
            let edges = prop::collection::vec(edge, 0..=7);
            let assumption = (0..nodes, 0..3_usize, any::<bool>());
            let assumptions = prop::collection::vec(assumption, 0..=2);
            (Just(domains), node_costs, edges, assumptions)
        })
        .prop_map(|(domains, node_costs, edges, assumptions)| {
            let mut builder = Instance::builder();
            let nodes: Vec<NodeId> = node_costs
                .into_iter()
                .map(|costs| builder.add_node(costs).unwrap())
                .collect();
            for (first, second, costs, zeros) in edges {
                if first == second {
                    continue;
                }
                let entries = domains[first] * domains[second];
                let costs = if zeros {
                    vec![0; entries]
                } else {
                    costs[..entries].to_vec()
                };
                let matrix = builder.add_matrix(domains[first], domains[second], costs).unwrap();
                builder.add_edge(nodes[first], nodes[second], matrix).unwrap();
            }
            let assumptions = assumptions
                .into_iter()
                .map(|(node, option, assign)| {
                    let (node, option) = (NodeId::new(node), option % domains[node]);
                    if assign {
                        Decision::Assign { node, option }
                    } else {
                        Decision::Remove { node, option }
                    }
                })
                .collect();
            (builder.build().unwrap(), assumptions)
        })
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn every_proof_checks_and_bounds_the_optimum((instance, assumptions) in instances()) {
        let optimum = optimum(&instance, &assumptions);
        let inputs = Inputs { assumptions: assumptions.clone(), ..Inputs::default() };
        for config in CONFIGS {
            let (solved, opb, proof) = solve_logged(&instance, config, &inputs);
            let (lower, upper) = proof_check::check(&opb, &proof).map_err(|error| {
                TestCaseError::fail(format!("{config:?}: {error}\n{opb}\n{proof}"))
            })?;

            let cost = solved.report.outcome.solution().map(|solution| i128::from(solution.cost()));
            prop_assert_eq!(upper, cost, "{:?}", config);
            prop_assert_eq!(cost, optimum.map(i128::from), "{:?}", config);
            match optimum {
                Some(optimum) => prop_assert!(lower.is_some_and(|lower| lower <= i128::from(optimum)), "{:?}", config),
                None => prop_assert_eq!(upper, None),
            }
            // A stable root proves its certificate's bound, and a failed one
            // the last solution's cost.
            let certificate = solved.certificate.as_ref().unwrap();
            let root = i128::from(certificate.bound()) + i128::from(instance.offset());
            prop_assert!(lower == Some(root) || lower == upper, "{:?}: {:?} {}", config, lower, root);

            let (_, opb_again, proof_again) = solve_logged(&instance, config, &inputs);
            prop_assert_eq!(&opb, &opb_again);
            prop_assert_eq!(&proof, &proof_again);
        }
    }

    #[test]
    fn a_warm_start_is_logged_as_the_first_solution((instance, _) in instances()) {
        let Some(warm_start) = all_assignments(&instance).into_iter().find(|a| instance.recompute_cost(a).is_ok()) else {
            return Ok(());
        };
        let inputs = Inputs { warm_start: Some(warm_start.clone()), ..Inputs::default() };
        let (_, opb, proof) = solve_logged(&instance, Config::DFS_BAB_WDEG_EDAC, &inputs);

        proof_check::check(&opb, &proof).map_err(TestCaseError::fail)?;
        let first = proof.lines().find(|line| line.starts_with("soli")).unwrap();
        let cost = instance.recompute_cost(&warm_start).unwrap();
        prop_assert!(first.ends_with(&format!(": {cost} ;")), "{}", first);
    }
}

fn two_nodes() -> Instance<i64> {
    let mut builder = Instance::builder();
    let first = builder.add_node(vec![1, -2]).unwrap();
    let second = builder.add_node(vec![0, 3]).unwrap();
    let matrix = builder.add_matrix(2, 2, vec![0, 4, FORBIDDEN, 1]).unwrap();
    builder.add_edge(first, second, matrix).unwrap();
    builder.build().unwrap()
}

#[test]
fn a_proof_concludes_with_bounds_in_the_callers_scale() {
    let instance = two_nodes();
    let inputs = Inputs::default();

    let (solved, opb, proof) = solve_logged(&instance, Config::DFS_BAB, &inputs);

    let cost = solved.report.outcome.solution().unwrap().cost();
    let (lower, upper) = proof_check::check(&opb, &proof).unwrap();
    assert!(lower.is_some_and(|lower| lower <= i128::from(cost)));
    assert_eq!(upper, Some(i128::from(cost)));
    let conclusion = proof.lines().rev().nth(1).unwrap();
    assert!(
        conclusion.starts_with("conclusion BOUNDS ") && conclusion.ends_with(&format!(" {cost} ;")),
        "{conclusion}"
    );
}

#[test]
fn an_unseeded_search_stopped_at_once_proves_the_offset() {
    let instance = two_nodes();
    let config = Config {
        seed: None,
        ..Config::DFS_BAB
    };
    let inputs = Inputs {
        limits: campion_core::Limits {
            nodes: Some(0),
            ..Default::default()
        },
        ..Inputs::default()
    };

    let (_, opb, proof) = solve_logged(&instance, config, &inputs);

    let (lower, upper) = proof_check::check(&opb, &proof).unwrap();
    assert!(lower.is_some_and(|lower| lower >= i128::from(instance.offset())));
    assert_eq!(upper, None);
}

#[test]
fn the_checker_rejects_a_lower_bound_above_the_upper_bound() {
    let opb = "* #variable= 2 #constraint= 2\nmin: 2 x0_0 1 x0_1 ;\n1 x0_0 1 x0_1 >= 1 ;\n-1 x0_0 -1 x0_1 >= -1 ;\n";
    let proof = "pseudo-Boolean proof version 3.0\nsoli x0_1 : 1 ;\nrup 1 ~x0_1 >= 1 ;\npol 1 2 * 4 + ;\n\
                 output NONE ;\nconclusion BOUNDS 2 : 5 1 ;\nend pseudo-Boolean proof ;\n";

    let error = proof_check::check(opb, proof).unwrap_err();

    assert!(error.contains("exceeds the upper bound"), "{error}");
}

#[test]
fn f64_costs_are_refused_before_writing() {
    let mut builder = Instance::<f64>::builder();
    builder.add_node(vec![0.5, 1.0]).unwrap();
    let instance = builder.build().unwrap();
    let (mut opb, mut proof) = (Vec::new(), Vec::new());

    let result = solve_exact(&instance, Config::DFS_BAB, &Inputs::default(), &mut opb, &mut proof);

    assert!(matches!(result, Err(ProofError::InexactCosts)), "{result:?}");
    assert!(opb.is_empty() && proof.is_empty());
}

#[test]
fn rii_is_refused_before_writing() {
    let (mut opb, mut proof) = (Vec::new(), Vec::new());

    let result = solve_exact(
        &two_nodes(),
        Config::DFS_BAB_RII,
        &Inputs::default(),
        &mut opb,
        &mut proof,
    );

    assert!(
        matches!(result, Err(ProofError::Unsupported(Unsupported::Rii))),
        "{result:?}"
    );
    assert!(opb.is_empty() && proof.is_empty());
    assert_eq!(
        ProofError::Unsupported(Unsupported::Rii).to_string(),
        "RII needs red steps, which proofs do not log yet"
    );
}

#[test]
fn an_invalid_assumption_is_refused_before_writing() {
    let assumption = Decision::Assign {
        node: NodeId::new(5),
        option: 0,
    };
    let inputs = Inputs {
        assumptions: vec![assumption],
        ..Inputs::default()
    };
    let (mut opb, mut proof) = (Vec::new(), Vec::new());

    let result = solve_exact(&two_nodes(), Config::DFS_BAB, &inputs, &mut opb, &mut proof);

    assert!(
        matches!(result, Err(ProofError::Solve(SolveError::InvalidAssumption(refused))) if refused == assumption),
        "{result:?}"
    );
    assert!(opb.is_empty() && proof.is_empty());
}

#[test]
fn the_heuristic_seed_is_logged() {
    let instance = two_nodes();
    let seed = heuristic::solve(&instance, heuristic::Config::RN_LLVM);
    let seed_cost = seed.outcome.solution().unwrap().cost();

    let (_, _, proof) = solve_logged(&instance, Config::DFS_BAB, &Inputs::default());

    let first = proof.lines().find(|line| line.starts_with("soli")).unwrap();
    assert!(first.ends_with(&format!(": {seed_cost} ;")), "{first}");
}
