//! Tier 1: the proofs of `proof::solve_exact`, replayed by a minimal checker
//! on small generated instances that brute force can solve, with assumptions,
//! negative costs and forbidden entries, under both branching modes. The
//! checker must reject a proof whose removal step is mutated.

mod mutation;
mod proof_check;

use campion_core::{Limits, Outcome, SolutionChecker};
use campion_pbqp::exact::{Branching, Config, Decision, Inputs, SolveError, Solved};
use campion_pbqp::generators::{Uniform, uniform};
use campion_pbqp::heuristic;
use campion_pbqp::proof::{ProofError, Unsupported, solve_exact};
use campion_pbqp::{Assignment, Instance, NodeId};
use campion_testkit::property_config;
use proptest::prelude::*;

const FORBIDDEN: i64 = i64::MAX;

/// Every exact configuration that proofs support, all but those with RII,
/// which branch binarily, and d-way variants of two of them.
const CONFIGS: [Config; 10] = [
    Config::DFS_BAB,
    Config::DFS_BAB_WDEG,
    Config::DFS_BAB_FDAC,
    Config::DFS_BAB_EDAC,
    Config::DFS_BAB_RATIO,
    Config::DFS_BAB_MAX_DEGREE,
    Config::DFS_BAB_WDEG_FDAC,
    Config::DFS_BAB_WDEG_EDAC,
    d_way(Config::DFS_BAB),
    d_way(Config::DFS_BAB_WDEG_EDAC),
];

const fn d_way(config: Config) -> Config {
    Config {
        branching: Branching::DWay,
        ..config
    }
}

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

            // A finished solve proves the optimum, or infeasibility as
            // INF : INF.
            let cost = solved.report.outcome.solution().map(|solution| i128::from(solution.cost()));
            prop_assert_eq!(cost, optimum.map(i128::from), "{:?}", config);
            prop_assert_eq!((lower, upper), (cost, cost), "{:?}", config);

            let (_, opb_again, proof_again) = solve_logged(&instance, config, &inputs);
            prop_assert_eq!(&opb, &opb_again);
            prop_assert_eq!(&proof, &proof_again);
        }
    }

    #[test]
    fn a_stopped_solve_proves_no_more_than_it_reports((instance, assumptions) in instances(), nodes in 0..4_u64) {
        let inputs = Inputs {
            assumptions,
            limits: Limits { nodes: Some(nodes), ..Limits::default() },
            ..Inputs::default()
        };
        for config in [Config::DFS_BAB, d_way(Config::DFS_BAB)] {
            let (solved, opb, proof) = solve_logged(&instance, config, &inputs);
            let (lower, upper) = proof_check::check(&opb, &proof).map_err(|error| {
                TestCaseError::fail(format!("{config:?}: {error}\n{opb}\n{proof}"))
            })?;

            let outcome = &solved.report.outcome;
            let cost = outcome.solution().map(|solution| i128::from(solution.cost()));
            prop_assert_eq!(upper, cost, "{:?}", config);
            match outcome {
                Outcome::Optimal(_) | Outcome::Infeasible => prop_assert_eq!(lower, upper, "{:?}", config),
                Outcome::Feasible { lower_bound, .. } | Outcome::Unknown { lower_bound } => {
                    // The root's bound, or the offset before the root.
                    let root = solved.certificate.as_ref().map_or(0, |certificate| certificate.bound());
                    let expected = i128::from(root) + i128::from(instance.offset());
                    prop_assert_eq!(lower, Some(expected), "{:?}", config);
                    if let Some(reported) = lower_bound {
                        prop_assert!(expected <= i128::from(*reported), "{:?}: {} above {}", config, expected, reported);
                    }
                }
            }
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
fn proofs_of_searches_that_prune_branches_check() {
    // Larger than the property's instances, and without the RN seed, so
    // that a solution found below a node lowers the bound enough to prune
    // its later branches.
    for seed in 0..20 {
        let instance = pruning_instance(seed);
        let optimum = optimum(&instance, &[]).map(i128::from);
        for config in [Config::DFS_BAB, d_way(Config::DFS_BAB)] {
            let config = Config { seed: None, ..config };
            let (_, opb, proof) = solve_logged(&instance, config, &Inputs::default());

            let bounds = proof_check::check(&opb, &proof);

            assert_eq!(bounds, Ok((optimum, optimum)), "seed {seed}, {config:?}");
        }
    }
}

/// A triangle that two colours cannot colour, which root propagation does
/// not refute.
fn uncolourable_triangle() -> Instance<i64> {
    let mut builder = Instance::builder();
    let nodes: Vec<NodeId> = (0..3).map(|_| builder.add_node(vec![0, 0]).unwrap()).collect();
    let different = builder.add_matrix(2, 2, vec![FORBIDDEN, 0, 0, FORBIDDEN]).unwrap();
    for (first, second) in [(0, 1), (1, 2), (0, 2)] {
        builder.add_edge(nodes[first], nodes[second], different).unwrap();
    }
    builder.build().unwrap()
}

#[test]
fn search_proves_infeasibility_below_the_root() {
    let instance = uncolourable_triangle();
    assert_eq!(optimum(&instance, &[]), None);
    for config in [Config::DFS_BAB, d_way(Config::DFS_BAB)] {
        let config = Config { seed: None, ..config };

        let (solved, opb, proof) = solve_logged(&instance, config, &Inputs::default());

        assert_eq!(solved.report.outcome, Outcome::Infeasible, "{config:?}");
        assert!(solved.report.statistics.nodes > 1, "{config:?}: the root refuted it");
        assert_eq!(
            proof_check::check(&opb, &proof),
            Ok((None, None)),
            "{config:?}\n{proof}"
        );
    }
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

/// The instance of `proofs_of_searches_that_prune_branches_check` for
/// `seed`.
fn pruning_instance(seed: u64) -> Instance<i64> {
    let parameters = Uniform {
        nodes: 8,
        max_options: 3,
        edge_percent: 50,
        forbidden_percent: 5,
        max_magnitude: 9,
    };
    uniform(&parameters, seed, |draw| draw).unwrap()
}

#[test]
fn the_checker_rejects_a_mutated_removal() {
    let config = Config {
        seed: None,
        ..Config::DFS_BAB
    };
    let (_, opb, proof) = solve_logged(&pruning_instance(0), config, &Inputs::default());
    proof_check::check(&opb, &proof).unwrap();

    let mutated = mutation::flip_first_search_removal(&proof).expect("the search removes an option by the bound");

    let error = proof_check::check(&opb, &mutated).unwrap_err();
    assert!(error.contains("unit propagation finds no conflict"), "{error}");
}

#[test]
fn the_checker_propagates_a_hinted_rup_only_over_its_hints() {
    // Constraint 2 says that x0_0 and x0_1 are not both true; constraint 1
    // says nothing about it.
    let opb = "* #variable= 2 #constraint= 2\nmin: 2 x0_0 1 x0_1 ;\n1 x0_0 1 x0_1 >= 1 ;\n-1 x0_0 -1 x0_1 >= -1 ;\n";
    let proof = |hints: &str| {
        format!(
            "pseudo-Boolean proof version 3.0\nsoli x0_1 : 1 ;\nrup 1 ~x0_0 1 ~x0_1 >= 1{hints} ;\n\
             output NONE ;\nconclusion BOUNDS INF : 3 1 ;\nend pseudo-Boolean proof ;\n"
        )
    };

    let accepted = proof_check::check(opb, &proof(" : 2"));
    let under_hinted = proof_check::check(opb, &proof(" : 1")).unwrap_err();
    let unknown = proof_check::check(opb, &proof(" : 9")).unwrap_err();

    assert!(
        !accepted.as_ref().is_err_and(|error| error.contains("rup")),
        "{accepted:?}"
    );
    assert!(
        under_hinted.contains("unit propagation finds no conflict"),
        "{under_hinted}"
    );
    assert!(unknown.contains("not a live constraint"), "{unknown}");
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
