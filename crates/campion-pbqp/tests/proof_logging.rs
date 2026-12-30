//! Tier 1: the proofs of `proof::solve_exact`, replayed by a minimal checker
//! on small generated instances that brute force can solve, with assumptions,
//! negative costs and forbidden entries, under both branching modes, with
//! RII, also over the edges it created, with RM, with VAC on scaled costs,
//! and under discrepancy limits. The checker must reject a proof whose
//! removal step or triple definition is mutated. Each finished solve's proof
//! must also keep what makes VeriPB fast: full solutions and hinted clauses.

mod clique_fixtures;
mod mutation;
mod proof_check;

use campion_core::{Bound, Cost, Lex, Limits, Outcome, SolutionChecker};
use campion_pbqp::exact::{self, Branching, Config, Decision, Inputs, Rii, SolveError, Solved};
use campion_pbqp::generators::{Regalloc, Uniform, regalloc, uniform};
use campion_pbqp::heuristic;
use campion_pbqp::lex::Fold;
use campion_pbqp::proof::{ProofCost, ProofError, solve_exact, solve_fusion, solve_lns, write_opb};
use campion_pbqp::{Assignment, Instance, NodeId};
use campion_pbqp::{fusion, lns};
use campion_testkit::property_config;
use proptest::prelude::*;
use std::collections::BTreeSet;
use std::iter;
use std::num::{NonZeroU32, NonZeroU64, NonZeroUsize};

const FORBIDDEN: i64 = i64::MAX;

/// The exact configurations with RII.
const RII_CONFIGS: [Config; 4] = [
    Config::DFS_BAB_RII,
    Config::DFS_BAB_WDEG_FDAC_RII,
    Config::DFS_BAB_WDEG_EDAC_RII,
    Config::DFS_BAB_WDEG_EDAC_RII_ROOT,
];

/// The configurations with RII, with RM on and without the seed, so that
/// more of the solve happens below the root, and RM alone.
const RM_CONFIGS: [Config; 4] = [
    with_rm(Config::DFS_BAB),
    with_rm(Config::DFS_BAB_RII),
    with_rm(Config::DFS_BAB_WDEG_FDAC_RII),
    with_rm(Config::DFS_BAB_WDEG_EDAC_RII),
];

const fn with_rm(config: Config) -> Config {
    Config {
        rm: true,
        seed: None,
        ..config
    }
}

/// Every exact configuration, and d-way variants of two configurations
/// without RII.
const CONFIGS: [Config; 14] = [
    Config::DFS_BAB,
    Config::DFS_BAB_WDEG,
    Config::DFS_BAB_FDAC,
    Config::DFS_BAB_EDAC,
    Config::DFS_BAB_RATIO,
    Config::DFS_BAB_MAX_DEGREE,
    Config::DFS_BAB_WDEG_FDAC,
    Config::DFS_BAB_WDEG_EDAC,
    Config::DFS_BAB_RII,
    Config::DFS_BAB_WDEG_FDAC_RII,
    Config::DFS_BAB_WDEG_EDAC_RII,
    Config::DFS_BAB_WDEG_EDAC_RII_ROOT,
    d_way(Config::DFS_BAB),
    d_way(Config::DFS_BAB_WDEG_EDAC),
];

const fn d_way(config: Config) -> Config {
    Config {
        branching: Branching::DWay,
        ..config
    }
}

const fn hbfs(config: Config) -> Config {
    Config {
        strategy: exact::Strategy::Hbfs,
        ..config
    }
}

const fn unseeded(config: Config) -> Config {
    Config { seed: None, ..config }
}

/// HBFS configurations, most without the seed, so that the search suspends,
/// restores and discards even on small instances: with RII and RM, binary
/// and d-way.
const HBFS_CONFIGS: [Config; 5] = [
    hbfs(unseeded(Config::DFS_BAB)),
    Config::HBFS_WDEG_EDAC,
    hbfs(unseeded(d_way(Config::DFS_BAB_WDEG_EDAC))),
    hbfs(unseeded(Config::DFS_BAB_WDEG_EDAC_RII)),
    hbfs(with_rm(Config::DFS_BAB_WDEG_EDAC_RII)),
];

const fn luby(config: Config) -> Config {
    Config {
        strategy: exact::Strategy::LubyDfs { unit: NonZeroU64::MIN },
        ..config
    }
}

/// Configurations that restart after one failure, most without the seed,
/// so that small instances restart: with RII and RM, binary and d-way, and
/// the named one.
const LUBY_CONFIGS: [Config; 5] = [
    luby(unseeded(Config::DFS_BAB)),
    Config::DFS_BAB_WDEG_EDAC_LUBY,
    luby(unseeded(d_way(Config::DFS_BAB_WDEG_EDAC))),
    luby(unseeded(Config::DFS_BAB_WDEG_EDAC_RII)),
    luby(with_rm(Config::DFS_BAB_WDEG_EDAC_RII)),
];

const fn dee(config: Config) -> Config {
    Config {
        dee: exact::Dee::Restricted,
        ..config
    }
}

/// Configurations with dead-end elimination: the named ones, and, without
/// the seed so that more of it fires below the root, d-way and over each
/// soft consistency.
const DEE_CONFIGS: [Config; 6] = [
    Config::DFS_BAB_WDEG_EDAC_DEE,
    Config::DFS_BAB_WDEG_EDAC_DEE_SNS,
    unseeded(Config::DFS_BAB_WDEG_EDAC_DEE),
    d_way(unseeded(Config::DFS_BAB_WDEG_EDAC_DEE)),
    dee(unseeded(Config::DFS_BAB)),
    dee(unseeded(Config::DFS_BAB_WDEG_FDAC)),
];

/// Configurations with VAC: the named ones, and, without the seed, a small
/// scale at every depth so that the division by K rounds, with DEE, and
/// with restarts.
const VAC_CONFIGS: [Config; 5] = [
    Config::DFS_BAB_WDEG_VAC_ROOT,
    Config::DFS_BAB_WDEG_VAC,
    Config {
        vac: Some(exact::Vac {
            scale: NonZeroU32::new(3).unwrap(),
            depth: u32::MAX,
        }),
        ..unseeded(Config::DFS_BAB_WDEG_VAC)
    },
    dee(unseeded(Config::DFS_BAB_WDEG_VAC)),
    luby(unseeded(Config::DFS_BAB_WDEG_VAC)),
];

/// Solves with proof logging and returns the result, the model and the proof.
fn solve_logged<C: ProofCost>(instance: &Instance<C>, config: Config, inputs: &Inputs) -> (Solved<C>, String, String) {
    let (mut opb, mut proof) = (Vec::new(), Vec::new());
    let solved = solve_exact(instance, config, inputs, &mut opb, &mut proof).unwrap();
    (
        solved,
        String::from_utf8(opb).unwrap(),
        String::from_utf8(proof).unwrap(),
    )
}

fn all_assignments<C: Cost + Copy>(instance: &Instance<C>) -> Vec<Assignment> {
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
fn optimum<C: Cost + Copy + Ord>(instance: &Instance<C>, assumptions: &[Decision]) -> Option<C> {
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

/// Draws the costs of a 3 × 3 matrix: general, all zeros, or pure, with one
/// common cost and each entry forbidden with probability ¼. A smaller
/// matrix takes a prefix, which stays pure.
fn matrix_costs() -> impl Strategy<Value = Vec<i64>> {
    let pure = (-3..=3_i64, prop::collection::vec(prop::bool::weighted(0.25), 9)).prop_map(|(common, forbidden)| {
        let cost = |is_forbidden| if is_forbidden { FORBIDDEN } else { common };
        forbidden.into_iter().map(cost).collect()
    });
    prop_oneof![prop::collection::vec(cost(), 9), Just(vec![0; 9]), pure]
}

/// Instances of up to 5 nodes with up to 3 options and up to 7 edges, some
/// parallel, some all zeros and some pure, so that clause pairs with and
/// without a common cost above their shift occur, with up to 2 assumptions.
fn instances() -> impl Strategy<Value = (Instance<i64>, Vec<Decision>)> {
    prop::collection::vec(1..=3_usize, 1..=5)
        .prop_flat_map(|domains| {
            let nodes = domains.len();
            let node_costs: Vec<_> = domains
                .iter()
                .map(|&options| prop::collection::vec(cost(), options))
                .collect();
            let edge = (0..nodes, 0..nodes, matrix_costs());
            let edges = prop::collection::vec(edge, 0..=7);
            let assumption = (0..nodes, 0..3_usize, any::<bool>());
            let assumptions = prop::collection::vec(assumption, 0..=2);
            (Just(domains), node_costs, edges, assumptions)
        })
        .prop_map(|(domains, node_costs, edges, assumptions)| build(&domains, node_costs, edges, assumptions))
}

/// Instances of up to 6 nodes with up to 3 options and up to 8 edges, whose
/// unary costs spread wider than the edge costs, so that dead-end
/// elimination finds dominated options, also next to leaves that RI folds,
/// with up to 2 assumptions.
fn dee_instances() -> impl Strategy<Value = (Instance<i64>, Vec<Decision>)> {
    let unary = || prop_oneof![1 => Just(FORBIDDEN), 8 => -20..=20_i64];
    let pairwise = prop::collection::vec(prop_oneof![1 => Just(FORBIDDEN), 8 => -1..=1_i64], 16);
    prop::collection::vec(2..=4_usize, 2..=6)
        .prop_flat_map(move |domains| {
            let nodes = domains.len();
            let node_costs: Vec<_> = domains
                .iter()
                .map(|&options| prop::collection::vec(unary(), options))
                .collect();
            let edges = prop::collection::vec((0..nodes, 0..nodes, pairwise.clone()), 1..=8);
            let assumptions = prop::collection::vec((0..nodes, 0..3_usize, any::<bool>()), 0..=2);
            (Just(domains), node_costs, edges, assumptions)
        })
        .prop_map(|(domains, node_costs, edges, assumptions)| build(&domains, node_costs, edges, assumptions))
}

/// Uniform instances of 6 nodes with up to 3 options, half the edges and some
/// forbidden entries, drawn by seed, with up to 2 assumptions. They are
/// dense enough to need search and sparse enough that RII eliminates nodes
/// at the root, during search and over the edges it created.
fn rii_instances() -> impl Strategy<Value = (Instance<i64>, Vec<Decision>)> {
    let parameters = Uniform {
        nodes: 6,
        max_options: 3,
        edge_percent: 50,
        forbidden_percent: 15,
        max_magnitude: 9,
    };
    let assumption = (0..6_usize, 0..3_usize, any::<bool>());
    (any::<u64>(), prop::collection::vec(assumption, 0..=2)).prop_map(move |(seed, assumptions)| {
        let instance = uniform(&parameters, seed, |draw| draw).unwrap();
        let assumptions = assumptions
            .into_iter()
            .map(|(node, option, assign)| {
                let node = NodeId::new(node);
                let option = option % instance.domain_size(node);
                if assign {
                    Decision::Assign { node, option }
                } else {
                    Decision::Remove { node, option }
                }
            })
            .collect();
        (instance, assumptions)
    })
}

/// Builds an instance from its node costs and its edges, each as its two
/// nodes and a prefix of `costs`, skipping loops, with `assumptions`, each as
/// its node, an option that wraps around the domain, and whether it assigns.
fn build(
    domains: &[usize],
    node_costs: Vec<Vec<i64>>,
    edges: impl IntoIterator<Item = (usize, usize, Vec<i64>)>,
    assumptions: Vec<(usize, usize, bool)>,
) -> (Instance<i64>, Vec<Decision>) {
    let mut builder = Instance::builder();
    let nodes: Vec<NodeId> = node_costs
        .into_iter()
        .map(|costs| builder.add_node(costs).unwrap())
        .collect();
    for (first, second, costs) in edges {
        if first == second {
            continue;
        }
        let entries = domains[first] * domains[second];
        let matrix = builder
            .add_matrix(domains[first], domains[second], costs[..entries].to_vec())
            .unwrap();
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
}

/// Checks that the proof of each finished solve of `configs` proves the
/// optimum under `assumptions`, which the solve finds, and is the same from
/// run to run.
fn check_finished(instance: &Instance<i64>, assumptions: &[Decision], configs: &[Config]) -> Result<(), TestCaseError> {
    let optimum = optimum(instance, assumptions);
    let inputs = Inputs {
        assumptions: assumptions.to_vec(),
        ..Inputs::default()
    };
    for &config in configs {
        let (solved, opb, proof) = solve_logged(instance, config, &inputs);
        let (lower, upper) = proof_check::check(&opb, &proof)
            .map_err(|error| TestCaseError::fail(format!("{config:?}: {error}\n{opb}\n{proof}")))?;

        // A finished solve proves the optimum, or infeasibility as INF : INF.
        let cost = solved
            .report
            .outcome
            .solution()
            .map(|solution| i128::from(solution.cost()));
        prop_assert_eq!(cost, optimum.map(i128::from), "{:?}", config);
        prop_assert_eq!((lower, upper), (cost, cost), "{:?}", config);
        check_full_solutions_and_hinted_clauses(instance, assumptions, &opb, &proof)
            .map_err(|error| TestCaseError::fail(format!("{config:?}: {error}\n{proof}")))?;

        let (_, opb_again, proof_again) = solve_logged(instance, config, &inputs);
        prop_assert_eq!(&opb, &opb_again);
        prop_assert_eq!(&proof, &proof_again);
    }
    Ok(())
}

/// Checks the two properties that keep VeriPB's check of a proof fast on a
/// large model. Each `soli` assigns every variable that the model or an
/// earlier step names, so that VeriPB finds every constraint satisfied
/// without propagating the solution. Every clause that a `rup` derives names
/// the constraints that propagate it, except the empty clause of a failed
/// root and the units of the assumptions, which come once.
fn check_full_solutions_and_hinted_clauses(
    instance: &Instance<i64>,
    assumptions: &[Decision],
    opb: &str,
    proof: &str,
) -> Result<(), String> {
    let removed_by_assumption = |&assumption: &Decision| -> Vec<(NodeId, usize)> {
        match assumption {
            Decision::Assign { node, option } => (0..instance.domain_size(node))
                .filter(|&other| other != option)
                .map(|other| (node, other))
                .collect(),
            Decision::Remove { node, option } => vec![(node, option)],
        }
    };
    let assumption_units: Vec<String> = assumptions
        .iter()
        .flat_map(removed_by_assumption)
        .map(|(node, option)| format!("rup 1 ~x{}_{option} >= 1 ;", node.index()))
        .collect();
    let mut known: BTreeSet<&str> = opb.lines().flat_map(variables).collect();
    for line in proof.lines() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        match tokens.as_slice() {
            ["soli", literals @ .., ":", _, ";"] => {
                let assigned: BTreeSet<&str> = literals.iter().map(|literal| literal.trim_start_matches('~')).collect();
                if let Some(missing) = known.difference(&assigned).next() {
                    return Err(format!("a soli leaves {missing} unassigned"));
                }
            }
            ["rup", terms @ .., ">=", degree, ";"]
                if !terms.is_empty() && *degree != "0" && !assumption_units.iter().any(|unit| unit == line) =>
            {
                return Err(format!("{line}: a clause without hints"));
            }
            _ => {}
        }
        known.extend(variables(line));
    }
    Ok(())
}

/// Returns the variables that `line` names: the `x`, `y`, `z` and `t`
/// literals and the guard `lb`.
fn variables(line: &str) -> impl Iterator<Item = &str> {
    line.split_whitespace()
        .map(|token| token.trim_start_matches('~'))
        .filter(|name| {
            let mut chars = name.chars();
            let is_literal =
                matches!(chars.next(), Some('x' | 'y' | 'z' | 't')) && chars.next().is_some_and(|c| c.is_ascii_digit());
            is_literal || *name == "lb"
        })
}

/// Depth-first configurations of both branching modes, with RII and RM.
const DEPTH_FIRST: [Config; 4] = [
    Config::DFS_BAB,
    d_way(Config::DFS_BAB),
    Config::DFS_BAB_RII,
    with_rm(Config::DFS_BAB_RII),
];

/// Checks that the proof of each solve of `configs` under `inputs` proves
/// its result if it finished, and otherwise the root's bound, or the offset
/// before the root, which is at most the bound it reports.
fn check_proves_no_more<'c>(
    instance: &Instance<i64>,
    inputs: &Inputs,
    configs: impl IntoIterator<Item = &'c Config>,
) -> Result<(), TestCaseError> {
    for &config in configs {
        let (solved, opb, proof) = solve_logged(instance, config, inputs);
        let (lower, upper) = proof_check::check(&opb, &proof)
            .map_err(|error| TestCaseError::fail(format!("{config:?}: {error}\n{opb}\n{proof}")))?;

        let outcome = &solved.report.outcome;
        let cost = outcome.solution().map(|solution| i128::from(solution.cost()));
        prop_assert_eq!(upper, cost, "{:?}", config);
        match outcome {
            Outcome::Optimal { .. } | Outcome::Infeasible => prop_assert_eq!(lower, upper, "{:?}", config),
            Outcome::Feasible { .. } | Outcome::Unknown { .. } => {
                // The root's bound, or the offset before the root. RII
                // at the root leaves no certificate, but the proof
                // still proves the root's bound.
                let offset = i128::from(instance.offset());
                let lower = lower.expect("a stopped solve proves a finite lower bound");
                match solved.root_bound() {
                    Some(root) => prop_assert_eq!(lower, i128::from(root.value), "{:?}", config),
                    None if config.rii != Rii::Off || config.rm => {
                        prop_assert!(offset <= lower, "{:?}: {} below the offset", config, lower)
                    }
                    None => prop_assert_eq!(lower, offset, "{:?}", config),
                }
                if let Some(reported) = outcome.bound() {
                    prop_assert!(
                        lower <= i128::from(reported),
                        "{:?}: {} above {}",
                        config,
                        lower,
                        reported
                    );
                }
            }
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn every_proof_checks_and_bounds_the_optimum((instance, assumptions) in instances()) {
        check_finished(&instance, &assumptions, &CONFIGS)?;
    }

    #[test]
    fn every_rii_proof_checks_and_bounds_the_optimum((instance, assumptions) in rii_instances()) {
        // Without the seed, more of the solve happens below the root.
        let unseeded = RII_CONFIGS.map(|config| Config { seed: None, ..config });
        check_finished(&instance, &assumptions, &unseeded)?;
    }

    #[test]
    fn every_rm_proof_checks_and_bounds_the_optimum((instance, assumptions) in rii_instances()) {
        check_finished(&instance, &assumptions, &RM_CONFIGS)?;
    }

    #[test]
    fn every_dee_proof_checks_and_bounds_the_optimum(
        (instance, assumptions) in prop_oneof![dee_instances(), rii_instances()],
    ) {
        check_finished(&instance, &assumptions, &DEE_CONFIGS)?;
    }

    #[test]
    fn every_vac_proof_checks_and_bounds_the_optimum(
        (instance, assumptions) in prop_oneof![instances(), dee_instances()],
    ) {
        check_finished(&instance, &assumptions, &VAC_CONFIGS)?;
    }

    #[test]
    fn every_hbfs_proof_checks_and_bounds_the_optimum(
        (instance, assumptions) in prop_oneof![dee_instances(), rii_instances()],
    ) {
        check_finished(&instance, &assumptions, &HBFS_CONFIGS)?;
    }

    #[test]
    fn every_restarting_proof_checks_and_bounds_the_optimum(
        (instance, assumptions) in prop_oneof![dee_instances(), rii_instances()],
    ) {
        check_finished(&instance, &assumptions, &LUBY_CONFIGS)?;
    }

    #[test]
    fn a_stopped_hbfs_solve_proves_what_it_reports(
        (instance, assumptions) in prop_oneof![dee_instances(), rii_instances()],
        nodes in 0..12_u64,
    ) {
        let inputs = Inputs {
            assumptions,
            limits: Limits { nodes: Some(nodes), ..Limits::default() },
            ..Inputs::default()
        };
        for config in HBFS_CONFIGS {
            let (solved, opb, proof) = solve_logged(&instance, config, &inputs);
            let (lower, upper) = proof_check::check(&opb, &proof).map_err(|error| {
                TestCaseError::fail(format!("{config:?}: {error}\n{opb}\n{proof}"))
            })?;

            let outcome = &solved.report.outcome;
            let cost = outcome.solution().map(|solution| i128::from(solution.cost()));
            prop_assert_eq!(upper, cost, "{:?}", config);
            let expected = match outcome {
                Outcome::Optimal { .. } | Outcome::Infeasible => upper,
                // The offset before the root.
                Outcome::Feasible { .. } | Outcome::Unknown { .. } => {
                    Some(outcome.bound().map_or(i128::from(instance.offset()), i128::from))
                }
            };
            prop_assert_eq!(lower, expected, "{:?}", config);
        }
    }

    #[test]
    fn a_stopped_solve_proves_no_more_than_it_reports(
        (instance, assumptions) in prop_oneof![dee_instances(), rii_instances()],
        nodes in 0..4_u64,
    ) {
        let inputs = Inputs {
            assumptions,
            limits: Limits { nodes: Some(nodes), ..Limits::default() },
            ..Inputs::default()
        };
        check_proves_no_more(&instance, &inputs, DEPTH_FIRST.iter().chain(&LUBY_CONFIGS).chain(&VAC_CONFIGS))?;
    }

    #[test]
    fn a_solve_under_a_discrepancy_limit_proves_no_more_than_it_reports(
        (instance, assumptions) in prop_oneof![dee_instances(), rii_instances()],
        limit in 0..3_u64,
    ) {
        let inputs = Inputs {
            assumptions,
            discrepancy_limit: Some(limit),
            ..Inputs::default()
        };
        let unseeded = DEPTH_FIRST.map(unseeded);
        check_proves_no_more(&instance, &inputs, DEPTH_FIRST.iter().chain(&unseeded).chain(&LUBY_CONFIGS))?;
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
        for config in [
            Config::DFS_BAB,
            d_way(Config::DFS_BAB),
            Config::DFS_BAB_RII,
            with_rm(Config::DFS_BAB_RII),
        ] {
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
    for config in [Config::DFS_BAB, d_way(Config::DFS_BAB)]
        .into_iter()
        .flat_map(|config| [config, hbfs(config)])
    {
        let config = unseeded(config);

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
fn a_proof_refuses_a_discrepancy_limit_under_hbfs() {
    let inputs = Inputs {
        discrepancy_limit: Some(1),
        ..Inputs::default()
    };
    let refused = solve_exact(&two_nodes(), Config::HBFS_WDEG_EDAC, &inputs, Vec::new(), Vec::new());
    assert!(matches!(
        refused,
        Err(ProofError::Solve(SolveError::UnsupportedDiscrepancyLimit(
            exact::Strategy::Hbfs
        )))
    ));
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

/// The parameters of the instance, at seed 79, on which HBFS discards an
/// open node that the incumbent prunes.
const DISCARDING: Regalloc = Regalloc {
    nodes: 8,
    program_points: 10,
    max_live_range: 5,
    registers: 2,
    single_percent: 50,
    remat_percent: 30,
    coalesce_percent: 20,
    max_cost: 9,
};

/// The instance on which HBFS discards an open node that the incumbent
/// prunes.
fn discarding_instance() -> Instance<i64> {
    regalloc(&DISCARDING, 79, |draw| draw).unwrap()
}

#[test]
fn an_hbfs_proof_covers_its_discarded_open_nodes() {
    let instance = discarding_instance();

    check_finished(&instance, &[], &[Config::HBFS_WDEG_EDAC]).unwrap();
}

#[test]
fn the_checker_rejects_a_stopped_hbfs_bound_raised_by_one() {
    let inputs = Inputs {
        limits: Limits {
            nodes: Some(6),
            ..Limits::default()
        },
        ..Inputs::default()
    };
    let (solved, opb, proof) = solve_logged(&discarding_instance(), Config::HBFS_WDEG_EDAC, &inputs);
    let Outcome::Feasible {
        bound: Some(Bound { value: reported, .. }),
        ..
    } = solved.report.outcome
    else {
        panic!("{:?}", solved.report.outcome);
    };
    assert_eq!(proof_check::check(&opb, &proof).unwrap().0, Some(i128::from(reported)));

    let mutated = raise_lower_bound(&proof);

    let error = proof_check::check(&opb, &mutated).unwrap_err();
    assert!(error.contains("does not prove the lower bound"), "{error}");
}

/// Returns `proof` with the lower bound of its conclusion raised by one.
fn raise_lower_bound(proof: &str) -> String {
    let mut lines: Vec<String> = proof.lines().map(str::to_owned).collect();
    let conclusion = lines
        .iter_mut()
        .find(|line| line.starts_with("conclusion BOUNDS "))
        .expect("a proof concludes");
    let mut tokens: Vec<String> = conclusion.split_whitespace().map(str::to_owned).collect();
    let lower: i128 = tokens[2].parse().expect("the lower bound is finite");
    tokens[2] = (lower + 1).to_string();
    *conclusion = tokens.join(" ");
    lines.join("\n") + "\n"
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

/// An instance and an assumption on which [`Config::DFS_BAB_RII`] without the
/// seed eliminates nodes over edges that RII created, during search, where
/// an entry at ∞ between live options rests on the clause of an earlier
/// entry, in either neighbour's set, and an option loses its support on a
/// created edge.
fn chained_rii() -> (Instance<i64>, Vec<Decision>, Config) {
    let parameters = Uniform {
        nodes: 6,
        max_options: 3,
        edge_percent: 50,
        forbidden_percent: 15,
        max_magnitude: 9,
    };
    let instance = uniform(&parameters, 163, |draw| draw).unwrap();
    let assumption = Decision::Remove {
        node: NodeId::new(2),
        option: 2,
    };
    let config = Config {
        seed: None,
        ..Config::DFS_BAB_RII
    };
    (instance, vec![assumption], config)
}

#[test]
fn a_chained_rii_entry_death_checks() {
    let (instance, assumptions, config) = chained_rii();

    check_finished(&instance, &assumptions, &[config]).unwrap();
}

#[test]
fn a_merge_into_a_determining_neighbour_checks() {
    // Node 1 determines node 0, which RM merges into it at the root,
    // replacing the edges to nodes 2 and 3, one of them beside an edge of
    // node 1.
    let (instance, assumptions) = build(
        &[2, 2, 2, 2],
        vec![vec![1, 0], vec![0, 2], vec![0, 1], vec![2, 0]],
        [
            (0, 1, vec![0, FORBIDDEN, FORBIDDEN, 0]),
            (0, 2, vec![0, 2, 1, 0]),
            (0, 3, vec![1, 0, 0, 3]),
            (1, 2, vec![0, 1, 1, 0]),
            (2, 3, vec![0, 1, 2, 0]),
        ],
        Vec::new(),
    );

    check_finished(&instance, &assumptions, &[with_rm(Config::DFS_BAB)]).unwrap();
}

#[test]
fn the_checker_rejects_a_mutated_triple_definition() {
    let (instance, assumptions, config) = chained_rii();
    let inputs = Inputs {
        assumptions,
        ..Inputs::default()
    };
    let (_, opb, proof) = solve_logged(&instance, config, &inputs);
    proof_check::check(&opb, &proof).unwrap();

    // Mapping t to 1 in its first definition, ¬t ∨ y, leaves y unproved.
    let definition = proof.lines().find(|line| line.starts_with("red 1 ~t")).unwrap();
    let mutated = proof.replacen(definition, &definition.replace("-> 0 ;", "-> 1 ;"), 1);

    let error = proof_check::check(&opb, &mutated).unwrap_err();
    assert!(error.contains("does not follow under the witness"), "{error}");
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

/// Returns a proof of `steps` that concludes `conclusion`.
fn proof_of(steps: &str, conclusion: &str) -> String {
    format!(
        "pseudo-Boolean proof version 3.0\n{steps}output NONE ;\nconclusion BOUNDS {conclusion} ;\n\
         end pseudo-Boolean proof ;\n"
    )
}

#[test]
fn the_checker_checks_red_steps_under_their_witness() {
    let opb = "* #variable= 3 #constraint= 2\nmin: 2 x0_0 1 x0_1 ;\n1 x0_0 1 x0_1 >= 1 ;\n-1 x0_0 -1 x0_1 >= -1 ;\n";
    let defined = "red 1 ~y0 1 x0_0 >= 1 : y0 -> 0 ;\n";
    let check = |steps: &str| proof_check::check(opb, &proof_of(steps, "0 : 1 INF"));

    let accepted = check(defined);
    let unfounded = check("red 1 x0_0 >= 1 : y0 -> 0 ;\n").unwrap_err();
    // Mapping y0 to 1 breaks the definition, which then needs x0_0.
    let breaking = check(&format!("{defined}red 1 y0 >= 1 : y0 -> 1 ;\n")).unwrap_err();
    // Moving x0 from 1 to 0 raises the objective.
    let raising = check("red 1 ~x0_1 >= 1 : x0_1 -> 0 x0_0 -> 1 ;\n").unwrap_err();

    assert_eq!(accepted, Ok((Some(0), None)));
    assert!(unfounded.contains("does not follow under the witness"), "{unfounded}");
    assert!(breaking.contains("does not follow under the witness"), "{breaking}");
    assert!(raising.contains("Internal(2)"), "{raising}");
}

#[test]
fn the_checker_checks_a_dominance_step_and_its_subproof() {
    let opb = "* #variable= 2 #constraint= 2\nmin: 2 x0_0 1 x0_1 ;\n1 x0_0 1 x0_1 >= 1 ;\n-1 x0_0 -1 x0_1 >= -1 ;\n";
    let check = |steps: &str| proof_check::check(opb, &proof_of(steps, "0 : 1 INF"));
    let witness = "red 1 ~x0_0 >= 1 : x0_0 -> 0 x0_1 -> 1";
    // ¬C is 3 and the negated objective goal 4.
    let subproof = |contradiction: &str| {
        format!("strengthening_to_core on ;\n{witness} : subproof\nproofgoal #2\n{contradiction}qed : 5 ;\nqed ;\n")
    };

    let automatic = check(&format!("strengthening_to_core on ;\n{witness} ;\n"));
    let proven = check(&subproof("rup >= 1 : 3 4 ;\n"));
    let unproven = check(&subproof("rup 1 x0_1 >= 0 ;\n")).unwrap_err();

    assert_eq!(automatic, Ok((Some(0), None)));
    assert_eq!(proven, Ok((Some(0), None)));
    assert!(unproven.contains("without a contradiction"), "{unproven}");
}

#[test]
fn the_checker_propagates_a_solution_only_over_the_core() {
    let opb = "* #variable= 3 #constraint= 2\nmin: 2 x0_0 1 x0_1 ;\n1 x0_0 1 x0_1 >= 1 ;\n-1 x0_0 -1 x0_1 >= -1 ;\n";
    // Constraint 3 defines y0 as x0_1, and only fixes y0 in the core.
    let defined = "red 1 ~y0 1 x0_1 >= 1 : y0 -> 0 ;\nred 1 y0 1 ~x0_1 >= 1 : y0 -> 1 ;\n";
    let check = |steps: &str| proof_check::check(opb, &proof_of(steps, "0 : 5 1"));

    let derived = check(&format!("{defined}soli x0_1 : 1 ;\n")).unwrap_err();
    let core = check(&format!("{defined}core id 3 4 ;\nsoli x0_1 : 1 ;\n"));

    assert!(derived.contains("is not satisfied"), "{derived}");
    assert_eq!(core, Ok((Some(0), Some(1))));
}

#[test]
fn the_checker_divides_rounding_up() {
    let opb = "* #variable= 2 #constraint= 1\nmin: 1 x0_0 1 x0_1 ;\n3 x0_0 3 x0_1 >= 2 ;\n";

    // Dividing by 3 gives x0_0 + x0_1 >= 1, which proves the bound 1.
    let bounds = proof_check::check(opb, &proof_of("pol 1 3 d ;\n", "1 : 2 INF"));

    assert_eq!(bounds, Ok((Some(1), None)));
}

#[test]
fn the_checker_counts_the_objective_constant() {
    let opb = "* #variable= 2 #constraint= 2\nmin: 2 x0_0 1 x0_1 3 ;\n1 x0_0 1 x0_1 >= 1 ;\n-1 x0_0 -1 x0_1 >= -1 ;\n";
    let check = |steps: &str, conclusion: &str| proof_check::check(opb, &proof_of(steps, conclusion));

    // Constraint 1 proves that the terms reach 1, so the objective reaches 4.
    let solution = check("soli x0_1 : 4 ;\n", "4 : 1 4");
    let without_constant = check("soli x0_1 : 1 ;\n", "1 : 1 1").unwrap_err();
    let bound = check("", "4 : 1 INF");
    let above_bound = check("", "5 : 1 INF").unwrap_err();

    assert_eq!(solution, Ok((Some(4), Some(4))));
    assert!(
        without_constant.contains("not a solution of that value"),
        "{without_constant}"
    );
    assert_eq!(bound, Ok((Some(4), None)));
    assert!(above_bound.contains("does not prove the lower bound"), "{above_bound}");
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

/// The scale of the i128 instances, 2⁶⁴ + 1, which takes every non-zero
/// cost of an i64 instance beyond i64.
const BEYOND_I64: i128 = (1 << 64) + 1;

/// The instances of the RM tests and the chained-RII instance with its
/// assumption, with every cost scaled by [`BEYOND_I64`].
fn i128_instances() -> Vec<(String, Instance<i128>, Vec<Decision>)> {
    let parameters = Uniform {
        nodes: 6,
        max_options: 3,
        edge_percent: 50,
        forbidden_percent: 15,
        max_magnitude: 9,
    };
    let scaled = |seed| uniform(&parameters, seed, |draw| i128::from(draw) * BEYOND_I64).unwrap();
    let mut instances: Vec<_> = (0..8)
        .map(|seed| (format!("uniform-{seed}"), scaled(seed), Vec::new()))
        .collect();
    let (_, assumptions, _) = chained_rii();
    instances.push(("chained-rii".to_owned(), scaled(163), assumptions));
    instances
}

/// The configurations of the i128 proofs: plain, with RII and RM beside
/// each other, and HBFS.
const I128_CONFIGS: [Config; 4] = [
    Config::DFS_BAB,
    with_rm(Config::DFS_BAB_RII),
    with_rm(Config::DFS_BAB_WDEG_EDAC_RII),
    Config::HBFS_WDEG_EDAC,
];

/// Returns whether `text` holds a number outside i64.
fn has_number_beyond_i64(text: &str) -> bool {
    text.split_whitespace()
        .any(|token| token.parse::<i128>().is_ok_and(|number| i64::try_from(number).is_err()))
}

#[test]
fn the_proofs_of_i128_solves_check() {
    let finished = Limits::default();
    // Two nodes stop the chained-RII seed under both RII and RM
    // configurations after they define triple literals.
    let stopped = Limits {
        nodes: Some(2),
        ..Limits::default()
    };
    let discarding = regalloc(&DISCARDING, 79, |draw| i128::from(draw) * BEYOND_I64).unwrap();
    let runs = i128_instances()
        .into_iter()
        .flat_map(|(name, instance, assumptions)| {
            I128_CONFIGS.map(|config| (name.clone(), instance.clone(), assumptions.clone(), config))
        })
        .chain([("regalloc-79".to_owned(), discarding, Vec::new(), Config::HBFS_WDEG_EDAC)]);
    let (mut stops, mut beyond) = (0, false);
    let (mut triples, mut stopped_triples) = (BTreeSet::new(), BTreeSet::new());
    for (name, instance, assumptions, config) in runs {
        for limits in [finished, stopped] {
            let inputs = Inputs {
                assumptions: assumptions.clone(),
                limits,
                ..Inputs::default()
            };
            let (solved, opb, proof) = solve_logged(&instance, config, &inputs);
            let (lower, upper) = proof_check::check(&opb, &proof)
                .unwrap_or_else(|error| panic!("{name} {config:?}: {error}\n{opb}\n{proof}"));

            let outcome = &solved.report.outcome;
            let cost = outcome.solution().map(|solution| solution.cost());
            assert_eq!(upper, cost, "{name} {config:?}");
            match outcome {
                Outcome::Optimal { .. } | Outcome::Infeasible => {
                    assert_eq!(cost, optimum(&instance, &assumptions), "{name} {config:?}");
                    assert_eq!(lower, upper, "{name} {config:?}");
                }
                Outcome::Feasible { .. } | Outcome::Unknown { .. } => {
                    stops += 1;
                    let lower = lower.expect("a stopped solve proves a finite lower bound");
                    let reported = outcome.bound().unwrap_or(instance.offset());
                    if config.strategy == exact::Strategy::Hbfs {
                        assert_eq!(lower, reported, "{name} {config:?}");
                    } else {
                        assert!(instance.offset() <= lower && lower <= reported, "{name} {config:?}");
                    }
                }
            }
            beyond |= has_number_beyond_i64(&proof);
            if proof.lines().any(|line| line.starts_with("red 1 ~t")) {
                triples.insert(format!("{config:?}"));
                if !matches!(outcome, Outcome::Optimal { .. } | Outcome::Infeasible) {
                    stopped_triples.insert(format!("{config:?}"));
                }
            }
        }
    }
    assert!(stops > 0, "no solve stopped");
    assert!(beyond, "no proof step left i64");
    for config in [I128_CONFIGS[1], I128_CONFIGS[2]] {
        assert!(
            triples.contains(&format!("{config:?}")),
            "{config:?} defined no triple literal"
        );
        assert!(
            stopped_triples.contains(&format!("{config:?}")),
            "{config:?} defined no triple literal in a stopped solve"
        );
    }
}

#[test]
fn a_step_beyond_the_coefficient_range_is_a_typed_error() {
    // A uniform instance with non-negative costs, scaled as far as the
    // builder accepts: every encoding number fits i128, but the guard that
    // concludes a stopped HBFS solve sums every positive objective
    // coefficient, which leaves it.
    let parameters = Uniform {
        nodes: 6,
        max_options: 3,
        edge_percent: 50,
        forbidden_percent: 15,
        max_magnitude: 9,
    };
    let scaled = |scale: i128| uniform(&parameters, 21, |draw| i128::from(draw).abs() * scale);
    let (mut accepted, mut refused) = (1, i128::MAX / 9 + 1);
    while refused - accepted > 1 {
        let middle = accepted + (refused - accepted) / 2;
        if scaled(middle).is_ok() {
            accepted = middle;
        } else {
            refused = middle;
        }
    }
    let config = hbfs(unseeded(Config::DFS_BAB));
    let inputs = Inputs {
        limits: Limits {
            nodes: Some(2),
            ..Limits::default()
        },
        ..Inputs::default()
    };
    let (mut opb, mut proof) = (Vec::new(), Vec::new());

    let result = solve_exact(&scaled(accepted).unwrap(), config, &inputs, &mut opb, &mut proof);

    assert!(matches!(result, Err(ProofError::CoefficientRange)), "{result:?}");
    let proof = String::from_utf8(proof).unwrap();
    assert!(!proof.contains("conclusion"), "{proof}");
}

#[test]
fn the_proofs_of_i128_lns_and_fusion_check() {
    let mut beyond = false;
    for (name, instance, _) in i128_instances() {
        for nodes in [None, Some(3)] {
            let limits = Limits {
                nodes,
                ..Limits::default()
            };
            let (mut opb, mut proof) = (Vec::new(), Vec::new());
            let lns = solve_lns(&instance, lns::Config::default(), limits, &mut opb, &mut proof).unwrap();
            let (mut fusion_opb, mut fusion_proof) = (Vec::new(), Vec::new());
            let fusion = solve_fusion(
                &instance,
                fusion::Config::default(),
                limits,
                &mut fusion_opb,
                &mut fusion_proof,
            )
            .unwrap();
            for (solver, outcome, opb, proof) in [
                ("lns", lns.report.outcome, opb, proof),
                ("fusion", fusion.report.outcome, fusion_opb, fusion_proof),
            ] {
                let (opb, proof) = (String::from_utf8(opb).unwrap(), String::from_utf8(proof).unwrap());
                let bounds = proof_check::check(&opb, &proof)
                    .unwrap_or_else(|error| panic!("{name} {solver}: {error}\n{opb}\n{proof}"));
                let cost = outcome.solution().map(|solution| solution.cost());
                assert_eq!(bounds, (Some(instance.offset()), cost), "{name} {solver}");
                beyond |= has_number_beyond_i64(&proof);
            }
        }
    }
    assert!(beyond, "no proof step left i64");
}

#[test]
fn more_than_one_thread_is_refused_before_writing() {
    let threads = NonZeroUsize::new(2).unwrap();
    let inputs = Inputs {
        threads,
        ..Inputs::default()
    };
    let (mut opb, mut proof) = (Vec::new(), Vec::new());

    let result = solve_exact(&two_nodes(), Config::DFS_BAB, &inputs, &mut opb, &mut proof);

    assert!(
        matches!(result, Err(ProofError::Parallel { threads: refused }) if refused == threads),
        "{result:?}"
    );
    assert!(opb.is_empty() && proof.is_empty());
}

#[test]
fn parallel_search_is_refused_before_writing_even_on_one_thread() {
    for config in [Config::PHBFS_WDEG_EDAC, Config::DHBFS_WDEG_EDAC] {
        let (mut opb, mut proof) = (Vec::new(), Vec::new());

        let result = solve_exact(&two_nodes(), config, &Inputs::default(), &mut opb, &mut proof);

        assert!(matches!(result, Err(ProofError::ParallelSearch)), "{result:?}");
        assert!(opb.is_empty() && proof.is_empty());
    }
}

/// Four nodes where, below the root, node 0 is an RI leaf of node 2 and DEE
/// removes option 0 of node 2 for option 1, which moves the leaf to its best
/// response.
fn dominance_beside_a_leaf() -> Instance<i64> {
    let domains = [3, 3, 2, 2];
    let node_costs = vec![vec![-2, -1, 5], vec![-3, -6, 1], vec![0, -4], vec![-6, 2]];
    let edges = [
        (2, 0, vec![FORBIDDEN, 0, 2, FORBIDDEN, -1, -3]),
        (2, 3, vec![-2, 2, 3, -3]),
        (1, 2, vec![0, FORBIDDEN, 3, 3, FORBIDDEN, -3]),
        (3, 1, vec![FORBIDDEN, 1, FORBIDDEN, -3, 2, -1]),
    ];
    build(&domains, node_costs, edges, Vec::new()).0
}

#[test]
fn a_dominance_below_the_root_beside_a_leaf_logs_a_red_step_that_checks() {
    let instance = dominance_beside_a_leaf();
    let config = dee(unseeded(Config::DFS_BAB));

    let (solved, opb, proof) = solve_logged(&instance, config, &Inputs::default());

    let lines: Vec<&str> = proof.lines().collect();
    assert_eq!(lines[1], "strengthening_to_core on ;");
    let red = lines
        .iter()
        .position(|line| line.starts_with("red 1 x1_0 1 ~x2_0 >= 1 :"))
        .expect("DEE removes option 0 of node 2 below the root");
    assert!(lines[red].ends_with(": subproof"), "{}", lines[red]);
    assert!(lines[red].contains(" x0_1 -> 1 "), "the leaf moves: {}", lines[red]);
    assert_eq!(lines[red + 1], "proofgoal #2");
    let optimum = optimum(&instance, &[]).map(i128::from);
    assert_eq!(proof_check::check(&opb, &proof), Ok((optimum, optimum)));
    let plain = exact::solve(&instance, config, &Inputs::default()).unwrap();
    assert_eq!(solved.report.statistics.nodes, plain.report.statistics.nodes);
}

#[test]
fn dead_end_elimination_with_restarts_hbfs_rii_or_rm_is_refused_before_writing() {
    let refused = [
        luby(Config::DFS_BAB_WDEG_EDAC_DEE),
        hbfs(Config::DFS_BAB_WDEG_EDAC_DEE),
        dee(Config::DFS_BAB_WDEG_EDAC_RII),
        dee(with_rm(Config::DFS_BAB_WDEG_EDAC_RII)),
    ];
    for config in refused {
        let (mut opb, mut proof) = (Vec::new(), Vec::new());

        let result = solve_exact(&two_nodes(), config, &Inputs::default(), &mut opb, &mut proof);

        assert!(matches!(result, Err(ProofError::DeadEndElimination)), "{result:?}");
        assert!(opb.is_empty() && proof.is_empty());
    }
}

/// Three disjoint frustrated triangles: in each, the first node prefers its
/// second option, two pairs cost 1 when their options differ and the third
/// costs 1 when they agree. Each costs at least 1, so the optimum is 3,
/// while EDAC finds nothing to project and the local polytope bounds each
/// triangle by ½.
fn frustrated_triangles() -> Instance<i64> {
    let mut builder = Instance::builder();
    let differ = builder.add_matrix(2, 2, vec![0, 1, 1, 0]).unwrap();
    let agree = builder.add_matrix(2, 2, vec![1, 0, 0, 1]).unwrap();
    for _ in 0..3 {
        let a = builder.add_node(vec![1, 0]).unwrap();
        let b = builder.add_node(vec![0, 0]).unwrap();
        let c = builder.add_node(vec![0, 0]).unwrap();
        builder.add_edge(a, b, differ).unwrap();
        builder.add_edge(b, c, differ).unwrap();
        builder.add_edge(a, c, agree).unwrap();
    }
    builder.build().unwrap()
}

#[test]
fn a_root_bound_that_vac_raises_is_divided_by_the_scale() {
    let instance = frustrated_triangles();
    assert_eq!(optimum(&instance, &[]), Some(3));
    let inputs = Inputs {
        limits: Limits {
            nodes: Some(1),
            ..Limits::default()
        },
        ..Inputs::default()
    };
    let lower_bound = |config| {
        let (solved, opb, proof) = solve_logged(&instance, config, &inputs);
        let (lower, _) = proof_check::check(&opb, &proof).unwrap_or_else(|error| panic!("{error}\n{proof}"));
        (
            solved,
            proof,
            lower.expect("a stopped solve proves a finite lower bound"),
        )
    };

    let (solved, proof, vac) = lower_bound(Config::DFS_BAB_WDEG_VAC_ROOT);
    let (_, _, edac) = lower_bound(Config::DFS_BAB_WDEG_EDAC);

    assert!(
        matches!(solved.report.outcome, Outcome::Feasible { .. }),
        "{:?}",
        solved.report.outcome
    );
    assert!(proof.lines().any(|line| line.ends_with(" 1000 d ;")), "{proof}");
    let root = solved.root_bound().expect("a stable root has a certificate");
    assert_eq!(vac, i128::from(root.value));
    assert!(vac > edac, "VAC's {vac} is not above EDAC's {edac}");
}

#[test]
fn vac_with_rii_or_rm_is_refused_before_writing() {
    let refused = [
        Config {
            rii: Rii::Search,
            ..Config::DFS_BAB_WDEG_VAC
        },
        with_rm(Config::DFS_BAB_WDEG_VAC_ROOT),
    ];
    for config in refused {
        let (mut opb, mut proof) = (Vec::new(), Vec::new());

        let result = solve_exact(&two_nodes(), config, &Inputs::default(), &mut opb, &mut proof);

        assert!(matches!(result, Err(ProofError::VirtualArcConsistency)), "{result:?}");
        assert!(opb.is_empty() && proof.is_empty());
    }
}

#[test]
fn vac_whose_scaled_costs_overflow_is_refused_before_writing() {
    let mut builder = Instance::builder();
    builder.add_node(vec![0, i64::MAX / 2]).unwrap();
    let instance = builder.build().unwrap();
    let (mut opb, mut proof) = (Vec::new(), Vec::new());

    let result = solve_exact(
        &instance,
        Config::DFS_BAB_WDEG_VAC,
        &Inputs::default(),
        &mut opb,
        &mut proof,
    );

    assert!(
        matches!(result, Err(ProofError::Solve(SolveError::ScaledCostRange { .. }))),
        "{result:?}"
    );
    assert!(opb.is_empty() && proof.is_empty());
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

/// Two nodes with `unary` costs joined by one edge with `costs`, and, if
/// `parallel` is given, a second edge between them with those costs.
fn two_node_pair(unary: [Vec<i64>; 2], costs: Vec<i64>, parallel: Option<Vec<i64>>) -> Instance<i64> {
    let mut builder = Instance::builder();
    let [first, second] = unary.map(|costs| builder.add_node(costs).unwrap());
    for costs in iter::once(costs).chain(parallel) {
        let matrix = builder.add_matrix(2, 2, costs).unwrap();
        builder.add_edge(first, second, matrix).unwrap();
    }
    builder.build().unwrap()
}

/// Asserts that every configuration's proof of `instance` checks, proves the
/// optimum and introduces a clause pair by `red`.
fn assert_clause_pair_introduced(instance: &Instance<i64>, configs: &[Config]) {
    let optimum = optimum(instance, &[]).map(i128::from);
    for &config in configs {
        let (_, opb, proof) = solve_logged(instance, config, &Inputs::default());

        assert_eq!(
            proof_check::check(&opb, &proof),
            Ok((optimum, optimum)),
            "{config:?}\n{proof}"
        );
        assert!(
            proof.lines().any(|line| line.starts_with("red ")),
            "{config:?}\n{proof}"
        );
    }
}

#[test]
fn a_clause_pair_whose_cost_exceeds_its_shift_is_introduced() {
    let pure = two_node_pair([vec![0, 1], vec![2, 0]], vec![3, FORBIDDEN, FORBIDDEN, 3], None);
    // Each edge shifts by -1, and the sum, all zeros, exceeds that by 2.
    let opposite = two_node_pair([vec![0, 1], vec![2, 0]], vec![1, -1, -1, 1], Some(vec![-1, 1, 1, -1]));

    assert_clause_pair_introduced(&pure, &CONFIGS);
    assert_clause_pair_introduced(&opposite, &CONFIGS);
}

#[test]
fn a_clause_pair_is_introduced_by_its_first_cost_move() {
    // The nodes must agree, and each option costs 1 at one of them. Only a
    // cost move through the edge proves the root's bound of 1.
    let agreeing = two_node_pair([vec![0, 1], vec![1, 0]], vec![0, FORBIDDEN, FORBIDDEN, 0], None);

    assert_clause_pair_introduced(&agreeing, &[Config::DFS_BAB_FDAC, Config::DFS_BAB_EDAC]);
}

/// The configurations of the proofs of lexicographic solves: binary and
/// d-way, with RII and RM, restarting, every HBFS configuration of the
/// integer tests, and dead-end elimination, binary and d-way.
const LEX_CONFIGS: [Config; 13] = [
    Config::DFS_BAB,
    d_way(Config::DFS_BAB),
    with_rm(Config::DFS_BAB_RII),
    with_rm(Config::DFS_BAB_WDEG_EDAC_RII),
    luby(unseeded(Config::DFS_BAB_WDEG_EDAC)),
    HBFS_CONFIGS[0],
    HBFS_CONFIGS[1],
    HBFS_CONFIGS[2],
    HBFS_CONFIGS[3],
    HBFS_CONFIGS[4],
    Config::DFS_BAB_WDEG_EDAC_DEE,
    d_way(unseeded(Config::DFS_BAB_WDEG_EDAC_DEE)),
    dee(unseeded(Config::DFS_BAB)),
];

const LEX_PARAMETERS: Uniform = Uniform {
    nodes: 6,
    max_options: 3,
    edge_percent: 50,
    forbidden_percent: 15,
    max_magnitude: 9,
};

/// Uniform instances whose draw d costs [d div 4, d mod 4 − 2], with a
/// negative trailing component.
fn lex2_instances() -> impl Iterator<Item = Instance<Lex<2>>> {
    (0..10).map(|seed| {
        uniform(&LEX_PARAMETERS, seed, |d| {
            Lex::new([d.div_euclid(4), d.rem_euclid(4) - 2])
        })
        .unwrap()
    })
}

/// Uniform instances whose draw d costs [d div 6, −(d mod 3), d mod 6 − 3],
/// with a negative middle component.
fn lex3_instances() -> impl Iterator<Item = Instance<Lex<3>>> {
    (0..10).map(|seed| {
        uniform(&LEX_PARAMETERS, seed, |d| {
            Lex::new([d.div_euclid(6), -d.rem_euclid(3), d.rem_euclid(6) - 3])
        })
        .unwrap()
    })
}

fn lex_fixture() -> Instance<Lex<4>> {
    campion_pbqp::formats::pbqp::read(include_bytes!("fixtures/lex.pbqp")).unwrap()
}

/// What the replays of lexicographic proofs covered.
#[derive(Default)]
struct LexCoverage {
    stops: usize,
    dominance: usize,
}

/// Checks that the proof of each lexicographic solve of [`LEX_CONFIGS`],
/// with and without an assumption and a warm start, finished and stopped
/// after 0 or 2 nodes, and of a solve under a discrepancy limit, replays
/// and concludes the fold of what the solve found: the proof's fold of the
/// brute-force optimum for a finished solve, and of the incumbent with a
/// lower bound at most that for a stopped one.
fn check_lex_proofs<const K: usize>(name: &str, instance: &Instance<Lex<K>>, coverage: &mut LexCoverage) {
    let fold = Fold::covering(instance).unwrap();
    let folded = |cost: Lex<K>| fold.cost(cost).unwrap();
    let last = NodeId::new(instance.node_count() - 1);
    let removal = vec![Decision::Remove { node: last, option: 0 }];
    let warm_start = all_assignments(instance)
        .into_iter()
        .find(|assignment| instance.recompute_cost(assignment).is_ok());
    let inputs = [
        Inputs::default(),
        Inputs {
            assumptions: removal,
            ..Inputs::default()
        },
        Inputs {
            warm_start,
            ..Inputs::default()
        },
    ];
    let runs = LEX_CONFIGS
        .iter()
        .flat_map(|&config| inputs.iter().map(move |inputs| (config, inputs.clone())))
        .flat_map(|(config, inputs)| {
            [None, Some(0), Some(2)].map(|nodes| {
                let limits = Limits {
                    nodes,
                    ..Limits::default()
                };
                (
                    config,
                    Inputs {
                        limits,
                        ..inputs.clone()
                    },
                )
            })
        })
        .chain(iter::once((
            unseeded(Config::DFS_BAB),
            Inputs {
                discrepancy_limit: Some(1),
                ..Inputs::default()
            },
        )));
    for (config, inputs) in runs {
        let (solved, opb, proof) = solve_logged(instance, config, &inputs);
        let (lower, upper) = proof_check::check(&opb, &proof)
            .unwrap_or_else(|error| panic!("{name}, {config:?}, {inputs:?}: {error}\n{opb}\n{proof}"));
        let outcome = &solved.report.outcome;
        let incumbent = outcome.solution().map(|solution| solution.cost());
        assert_eq!(upper, incumbent.map(folded), "{name}, {config:?}, {inputs:?}");
        match outcome {
            Outcome::Optimal { .. } | Outcome::Infeasible => {
                assert_eq!(
                    incumbent,
                    optimum(instance, &inputs.assumptions),
                    "{name}, {config:?}, {inputs:?}"
                );
                assert_eq!(lower, upper, "{name}, {config:?}, {inputs:?}");
            }
            Outcome::Feasible { .. } | Outcome::Unknown { .. } => {
                coverage.stops += 1;
                let lower = lower.expect("a stopped solve proves a finite lower bound");
                assert!(
                    upper.is_none_or(|upper| lower <= upper),
                    "{name}, {config:?}, {inputs:?}"
                );
            }
        }
        if config.dee != exact::Dee::Off {
            coverage.dominance += proof.lines().filter(|line| line.starts_with("red ")).count();
        }
    }
}

#[test]
fn lexicographic_solves_replay_and_conclude_the_folded_optimum() {
    let mut coverage = LexCoverage::default();
    for (seed, instance) in lex2_instances().enumerate() {
        check_lex_proofs(&format!("lex2-{seed}"), &instance, &mut coverage);
    }
    for (seed, instance) in lex3_instances().enumerate() {
        check_lex_proofs(&format!("lex3-{seed}"), &instance, &mut coverage);
    }
    check_lex_proofs("fixture", &lex_fixture(), &mut coverage);
    assert!(coverage.stops > 0, "no solve stopped");
    assert!(coverage.dominance > 0, "dead-end elimination logged no dominance");
}

#[test]
fn the_lexicographic_model_is_the_folded_model() {
    fn assert_folded<const K: usize>(instance: &Instance<Lex<K>>) {
        let folded = Fold::covering(instance).unwrap().instance(instance).unwrap();
        let (mut lex_opb, mut folded_opb) = (Vec::new(), Vec::new());
        write_opb(instance, &mut lex_opb).unwrap();
        write_opb(&folded, &mut folded_opb).unwrap();
        assert_eq!(
            String::from_utf8(lex_opb).unwrap(),
            String::from_utf8(folded_opb).unwrap()
        );
    }
    lex2_instances().for_each(|instance| assert_folded(&instance));
    lex3_instances().for_each(|instance| assert_folded(&instance));
    assert_folded(&lex_fixture());
    assert_folded(&entries_above_zero_that_fold_below_it());
}

/// Two nodes whose every table is above 0 lexicographically, so that the
/// builder shifts none, but whose entries [1, −100] and [1, −30] fold below
/// 0 under [`Fold::of`]'s weights, which cover only each table's range.
fn entries_above_zero_that_fold_below_it() -> Instance<Lex<2>> {
    let mut builder = Instance::builder();
    let first = builder.add_node(vec![Lex::new([1, -100]), Lex::new([1, -90])]).unwrap();
    let second = builder.add_node(vec![Lex::ZERO, Lex::new([2, -50])]).unwrap();
    let costs = [[0, 0], [1, -30], [1, -20], [0, 5]].map(Lex::new).to_vec();
    let matrix = builder.add_matrix(2, 2, costs).unwrap();
    builder.add_edge(first, second, matrix).unwrap();
    builder.build().unwrap()
}

#[test]
fn proofs_of_entries_that_fold_below_zero_under_the_convert_weights_replay() {
    let instance = entries_above_zero_that_fold_below_it();
    let convert = Fold::of(&instance).unwrap();
    assert!(convert.cost(Lex::new([1, -100])).unwrap() < 0);
    let fold = Fold::covering(&instance).unwrap();
    let offset = fold.cost(instance.offset()).unwrap();
    let optimum = optimum(&instance, &[]).map(|cost| fold.cost(cost).unwrap());
    for nodes in [None, Some(0)] {
        let limits = Limits {
            nodes,
            ..Limits::default()
        };
        let (mut opb, mut proof) = (Vec::new(), Vec::new());
        let inputs = Inputs {
            limits,
            ..Inputs::default()
        };
        let solved = solve_exact(&instance, Config::DFS_BAB_WDEG_EDAC, &inputs, &mut opb, &mut proof).unwrap();
        let incumbent = solved
            .report
            .outcome
            .solution()
            .map(|solution| fold.cost(solution.cost()).unwrap());
        let (lower, upper) = replay(opb, proof);
        assert_eq!(upper, incumbent, "{nodes:?}");
        if nodes.is_none() {
            assert_eq!((lower, upper), (optimum, optimum));
        }

        let (mut opb, mut proof) = (Vec::new(), Vec::new());
        let solved = solve_lns(&instance, lns::Config { seed: 1 }, limits, &mut opb, &mut proof).unwrap();
        let incumbent = solved
            .report
            .outcome
            .solution()
            .map(|solution| fold.cost(solution.cost()).unwrap());
        assert_eq!(replay(opb, proof), (Some(offset), incumbent), "{nodes:?}");

        let (mut opb, mut proof) = (Vec::new(), Vec::new());
        let solved = solve_fusion(&instance, fusion::Config { seed: 1 }, limits, &mut opb, &mut proof).unwrap();
        let incumbent = solved
            .report
            .outcome
            .solution()
            .map(|solution| fold.cost(solution.cost()).unwrap());
        assert_eq!(replay(opb, proof), (Some(offset), incumbent), "{nodes:?}");
    }
}

/// Replays `proof` against the model `opb` and returns the bounds it proves.
fn replay(opb: Vec<u8>, proof: Vec<u8>) -> (Option<i128>, Option<i128>) {
    let (opb, proof) = (String::from_utf8(opb).unwrap(), String::from_utf8(proof).unwrap());
    proof_check::check(&opb, &proof).unwrap_or_else(|error| panic!("{error}\n{opb}\n{proof}"))
}

#[test]
fn lexicographic_proofs_refuse_vac_before_writing() {
    let (mut opb, mut proof) = (Vec::new(), Vec::new());
    let error = solve_exact(
        &lex_fixture(),
        Config::DFS_BAB_WDEG_VAC,
        &Inputs::default(),
        &mut opb,
        &mut proof,
    );
    assert!(
        matches!(error, Err(ProofError::Solve(SolveError::VacNeedsIntegerCosts))),
        "{error:?}"
    );
    assert!(opb.is_empty() && proof.is_empty());
}

/// The LAP clique slot under DFS, and unseeded under Luby restarts after
/// every failure.
const LAP_CONFIGS: [Config; 2] = [
    Config::DFS_BAB_WDEG_EDAC_LAP,
    luby(unseeded(Config::DFS_BAB_WDEG_EDAC_LAP)),
];

/// Checks that the proof of each solve of `configs` from `inputs` proves the
/// brute-force optimum, names its hints, and that the logged solve explores
/// as many nodes as the plain one, unless the plain one split its root, which
/// proof mode never does.
fn check_lap(instance: &Instance<i64>, inputs: &Inputs, configs: &[Config]) -> Result<(), TestCaseError> {
    let optimum = optimum(instance, &[]).map(i128::from);
    for &config in configs {
        let (solved, opb, proof) = solve_logged(instance, config, inputs);
        let bounds = proof_check::check(&opb, &proof)
            .map_err(|error| TestCaseError::fail(format!("{config:?}: {error}\n{opb}\n{proof}")))?;
        prop_assert_eq!(bounds, (optimum, optimum), "{:?}\n{}", config, proof);
        check_full_solutions_and_hinted_clauses(instance, &[], &opb, &proof)
            .map_err(|error| TestCaseError::fail(format!("{config:?}: {error}\n{proof}")))?;
        let plain = exact::solve(instance, config, inputs).unwrap();
        prop_assert_eq!(solved.components, None);
        if plain.components.is_none_or(|counts| counts.count < 2) {
            prop_assert_eq!(
                solved.report.statistics.nodes,
                plain.report.statistics.nodes,
                "{:?}",
                config
            );
        }
    }
    Ok(())
}

#[test]
fn lap_proofs_check_on_cliques_that_soft_consistency_cannot_bound() {
    let fixtures = [
        ("pigeonhole", clique_fixtures::pigeonhole(3)),
        ("overlapping K4", clique_fixtures::overlapping_k4()),
        ("private spill", clique_fixtures::private_spill()),
        ("tuple pair", clique_fixtures::tuple_pair()),
    ];
    for (name, instance) in fixtures {
        check_lap(&instance, &Inputs::default(), &LAP_CONFIGS).unwrap_or_else(|error| panic!("{name}: {error}"));
    }
}

#[test]
fn a_lap_proof_refutes_the_root_by_a_hall_set() {
    // The seed's solution prices every spill at the top, and the two
    // registers cannot serve the three nodes that remain.
    let instance = clique_fixtures::pigeonhole(2);
    let config = Config::DFS_BAB_WDEG_EDAC_LAP;

    let (solved, opb, proof) = solve_logged(&instance, config, &Inputs::default());

    assert_eq!(solved.report.statistics.nodes, 1);
    assert_eq!(proof_check::check(&opb, &proof), Ok((Some(3), Some(3))), "{proof}");
}

#[test]
fn a_lap_proof_closes_branches_that_the_slot_floor_pruned() {
    // Every node has an option of cost 0, so c₀ stays 0 and only the slot's
    // floor of 3 prunes.
    let instance = clique_fixtures::pigeonhole(3);
    let config = unseeded(Config::DFS_BAB_WDEG_EDAC_LAP);

    let (solved, opb, proof) = solve_logged(&instance, config, &Inputs::default());

    assert!(solved.report.statistics.nodes > 1);
    assert_eq!(proof_check::check(&opb, &proof), Ok((Some(3), Some(3))), "{proof}");
}

#[test]
fn a_lap_proof_removes_forced_pairs() {
    let (instance, warm_start) = clique_fixtures::forced_pair();
    let inputs = Inputs {
        warm_start: Some(warm_start),
        ..Inputs::default()
    };

    check_lap(&instance, &inputs, &LAP_CONFIGS).unwrap();
    for config in LAP_CONFIGS {
        let (_, _, proof) = solve_logged(&instance, config, &inputs);
        // The slot removes both registers of node 0 at the root: each is a
        // unit clause, with no earlier step on its literal, whose one hint is
        // the slot step on the line before it.
        let lines: Vec<&str> = proof.lines().collect();
        for option in [1, 2] {
            let (literal, clause) = (format!("~x0_{option} "), format!("rup 1 ~x0_{option} >= 1 : "));
            let index = lines
                .iter()
                .position(|line| line.starts_with("rup ") && line.contains(&literal))
                .unwrap_or_else(|| panic!("{config:?}: no step on x0_{option}\n{proof}"));
            let hints = lines[index]
                .strip_prefix(&clause)
                .map(|hints| hints.trim_end_matches(" ;"));
            assert!(
                lines[index - 1].starts_with("pol ") && hints.is_some_and(|hints| hints.parse::<u64>().is_ok()),
                "{config:?}: x0_{option} is not removed by the slot step\n{proof}"
            );
        }
    }
}

/// Small register-allocation instances, whose interference cliques the
/// slot bounds.
fn lap_instances() -> impl Strategy<Value = Instance<i64>> {
    let parameters = Regalloc {
        nodes: 6,
        program_points: 6,
        max_live_range: 4,
        registers: 1,
        single_percent: 50,
        remat_percent: 30,
        coalesce_percent: 20,
        max_cost: 9,
    };
    any::<u64>().prop_map(move |seed| regalloc(&parameters, seed, |draw| draw).unwrap())
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn every_lap_proof_checks_and_bounds_the_optimum(instance in lap_instances()) {
        check_lap(&instance, &Inputs::default(), &LAP_CONFIGS)?;
    }
}
