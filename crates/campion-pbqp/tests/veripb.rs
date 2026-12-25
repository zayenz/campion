//! Tier 2: VeriPB checks the OPB encoding of the fixtures and the proofs of
//! exact solves.
//!
//! For each fixture it must accept a proof that logs the brute-force optimum
//! at its cost, and reject one that logs an infeasible assignment. It must
//! accept every proof that `proof::solve_exact` writes for the fixtures, for
//! seeded generated instances, with and without assumptions, under both
//! branching modes and both strategies, with RII and under node limits, for
//! RII over the edges it created, with RM, with dead-end elimination,
//! beside an RI leaf among others, with VAC on scaled costs, finished and
//! stopped, for an instance that search proves
//! infeasible, for an HBFS solve that discards open nodes, finished and
//! stopped, for solves that restart, for solves under a discrepancy limit,
//! for the LAP clique slot's bound, Hall sets and forced pairs under DFS and
//! restarts, and for clause pairs that a proof introduces before its
//! normalisation step and at a cost move. It must accept every proof that
//! `proof::solve_lns` or `proof::solve_fusion` writes, finished or stopped,
//! and such a proof must
//! prove the offset as the lower bound and the reported cost, or none, as the
//! upper. A finished exact solve's proof must prove
//! its result, a stopped HBFS solve's proof the lower bound it reports, a
//! stopped VAC solve's proof its root certificate's bound, and a
//! proof with a mutated removal step must fail. At the ends of the i64 cost range,
//! VeriPB must accept proofs whose `pol` sums leave i64 and reject one whose
//! factor is one unit short. It must accept the proofs of i128 solves whose
//! costs all lie beyond i64, finished and stopped, with RII, RM and HBFS,
//! and of lexicographic solves, finished and stopped, with RII, RM, HBFS and
//! dead-end elimination, and of their LNS and fusion solves, each proving
//! the proof's fold of its result.
//!
//! The tests are ignored, so ordinary test runs do not need VeriPB.
//! `just veripb` installs the pinned VeriPB and runs them.

use std::fmt::Display;
use std::fs::{self, File};
use std::io::BufWriter;
use std::num::{NonZeroU32, NonZeroU64};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

mod clique_fixtures;
mod mutation;

use campion_core::{Cost, Lex, Limits, Outcome, SolutionChecker};
use campion_pbqp::exact::{Branching, Config, Decision, Dee, Inputs, Rii, Solved, Strategy, Vac};
use campion_pbqp::generators::{Regalloc, Uniform, regalloc, uniform};
use campion_pbqp::lex::Fold;
use campion_pbqp::proof::{ProofCost, Variable, solve_exact, solve_fusion, solve_lns, write_opb};
use campion_pbqp::runner::BruteForce;
use campion_pbqp::{Assignment, Instance, NodeId, brute_force, fusion, lns};
use campion_proof::{Conclusion, Literal, ProofWriter};

const FORBIDDEN: i64 = i64::MAX;

/// The largest finite cost the instance builder accepts.
const LARGEST_FINITE: i64 = FORBIDDEN - 1;

/// Two nodes joined by one edge, with a forbidden option and a forbidden pair.
fn forbidding_instance() -> Instance<i64> {
    let mut builder = Instance::builder();
    let first = builder.add_node(vec![-2, 3, FORBIDDEN]).unwrap();
    let second = builder.add_node(vec![1, 4]).unwrap();
    let matrix = builder.add_matrix(2, 3, vec![10, FORBIDDEN, 0, 20, 30, 0]).unwrap();
    builder.add_edge(second, first, matrix).unwrap();
    builder.build().unwrap()
}

/// Three nodes that forbidden pairs force to agree, where nodes 0 and 1 pay
/// `LARGEST_FINITE` for agreeing. The optimum is `LARGEST_FINITE`.
fn largest_cost_instance() -> Instance<i64> {
    let mut builder = Instance::builder();
    let nodes: Vec<NodeId> = (0..3).map(|_| builder.add_node(vec![0, 0]).unwrap()).collect();
    let agreement_cost = builder
        .add_matrix(2, 2, vec![LARGEST_FINITE, 0, 0, LARGEST_FINITE])
        .unwrap();
    let equal = builder.add_matrix(2, 2, vec![0, FORBIDDEN, FORBIDDEN, 0]).unwrap();
    builder.add_edge(nodes[0], nodes[1], agreement_cost).unwrap();
    builder.add_edge(nodes[1], nodes[2], equal).unwrap();
    builder.add_edge(nodes[0], nodes[2], equal).unwrap();
    builder.build().unwrap()
}

/// A path of three nodes that forbidden pairs force to agree, where node 0
/// costs `-LARGEST_FINITE` or 0. The optimum is `-LARGEST_FINITE`.
fn most_negative_cost_instance() -> Instance<i64> {
    let mut builder = Instance::builder();
    let first = builder.add_node(vec![-LARGEST_FINITE, 0]).unwrap();
    let second = builder.add_node(vec![0, 0]).unwrap();
    let third = builder.add_node(vec![0, 0]).unwrap();
    let equal = builder.add_matrix(2, 2, vec![0, FORBIDDEN, FORBIDDEN, 0]).unwrap();
    builder.add_edge(first, second, equal).unwrap();
    builder.add_edge(second, third, equal).unwrap();
    builder.build().unwrap()
}

fn instances() -> Vec<(String, Instance<i64>)> {
    let fixtures = [
        "tiny.wcsp",
        "tiny.cfn",
        "tiny.pbqp",
        "tiny-papa.json",
        "tiny.uai",
        "tiny.pbqpgraph",
    ];
    let mut instances: Vec<(String, Instance<i64>)> = fixtures
        .into_iter()
        .map(|name| {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name);
            let instance = campion_runner::read(&BruteForce::<i64>::default(), &path).unwrap();
            (name.to_owned(), instance)
        })
        .collect();
    instances.push(("forbidding".to_owned(), forbidding_instance()));
    instances
}

/// Returns every `x` literal of the assignment: the chosen options positive,
/// the others negated.
fn node_literals(instance: &Instance<i64>, assignment: &Assignment) -> Vec<Literal<Variable>> {
    let mut literals = Vec::new();
    for (index, &chosen) in assignment.iter().enumerate() {
        let node = NodeId::new(index);
        for option in 0..instance.domain_size(node) {
            let variable = Variable::Node { node, option };
            literals.push(if option == chosen {
                Literal::positive(variable)
            } else {
                Literal::negative(variable)
            });
        }
    }
    literals
}

fn all_assignments<C: campion_core::Cost + Copy>(instance: &Instance<C>) -> Vec<Assignment> {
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

/// Writes a proof that logs `assignment` as a solution of value `value`, and
/// runs VeriPB on it.
fn check_solution(
    veripb: &Path,
    model: &Path,
    instance: &Instance<i64>,
    assignment: &Assignment,
    value: i64,
) -> Output {
    let proof = model.with_extension("pbp");
    let out = BufWriter::new(File::create(&proof).unwrap());
    let mut writer = ProofWriter::new(out, model_constraints(model)).unwrap();
    writer
        .log_improving_solution(node_literals(instance, assignment), i128::from(value))
        .unwrap();
    writer.finish(Conclusion::None).unwrap();
    Command::new(veripb).arg(model).arg(&proof).output().unwrap()
}

/// Returns the constraint count that the model's header declares.
fn model_constraints(model: &Path) -> u64 {
    let text = fs::read_to_string(model).unwrap();
    let header = text.lines().next().unwrap();
    header.rsplit(' ').next().unwrap().parse().unwrap()
}

fn describe(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn veripb() -> PathBuf {
    PathBuf::from(std::env::var_os("VERIPB").expect("VERIPB must name the VeriPB binary; run `just veripb`"))
}

/// Returns a fresh directory for one test's files.
fn directory(test: &str) -> PathBuf {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    fs::create_dir_all(&directory).unwrap();
    directory
}

#[test]
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_accepts_the_optimum_and_rejects_an_infeasible_assignment() {
    let veripb = veripb();
    let directory = directory("veripb");

    let mut rejections = 0;
    for (name, instance) in instances() {
        let model = directory.join(format!("{name}.opb"));
        write_opb(&instance, BufWriter::new(File::create(&model).unwrap())).unwrap();

        let report = brute_force::solve(&instance, Limits::default()).unwrap();
        let optimum = report.outcome.solution().expect("every instance has a solution");
        let accepted = check_solution(&veripb, &model, &instance, optimum.assignment(), optimum.cost());
        assert!(accepted.status.success(), "{name}: {}", describe(&accepted));

        let infeasible = all_assignments(&instance)
            .into_iter()
            .find(|assignment| instance.recompute_cost(assignment).is_err());
        if let Some(assignment) = infeasible {
            let refused = check_solution(&veripb, &model, &instance, &assignment, 0);
            let explanation = describe(&refused);
            assert!(!refused.status.success(), "{name}: VeriPB accepted {assignment:?}");
            // A malformed proof fails too, so only a verification error counts.
            assert!(explanation.contains("Verification error"), "{name}: {explanation}");
            rejections += 1;
        }
    }
    assert!(rejections > 0, "no instance had an infeasible assignment");
}

/// Every exact configuration.
const CONFIGS: [Config; 15] = [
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
    Config::HBFS_WDEG_EDAC,
    hbfs(Config::DFS_BAB_WDEG_EDAC_RII),
    Config::DFS_BAB_WDEG_EDAC_DEE,
    Config::DFS_BAB_WDEG_EDAC_DEE_SNS,
];

/// The bounds that VeriPB verified, as it prints them, `INF` included.
#[derive(Debug, PartialEq, Eq)]
struct Verified {
    lower: String,
    upper: String,
}

/// Solves `instance` with proof logging into `directory`, asserts that
/// VeriPB accepts the proof and, if the solve finished, that the proof
/// proves its result, or, if an HBFS solve stopped, the lower bound it
/// reports, or, if a VAC solve stopped after its root, its root
/// certificate's bound, which the division by K gives. Returns the solve's
/// result.
fn assert_proof_accepted<C: ProofCost + Display>(
    veripb: &Path,
    directory: &Path,
    name: &str,
    instance: &Instance<C>,
    config: Config,
    inputs: &Inputs,
) -> Solved<C> {
    let (solved, verified) = assert_proof_accepted_as(veripb, directory, name, instance, config, inputs, |cost| {
        cost.to_string()
    });
    if matches!(
        solved.report.outcome,
        Outcome::Feasible { .. } | Outcome::Unknown { .. }
    ) {
        if config.strategy == Strategy::Hbfs {
            let reported = solved.report.outcome.bound().unwrap_or(instance.offset());
            assert_eq!(verified.lower, reported.to_string(), "{name}");
        } else if config.vac.is_some()
            && let Some(root) = solved.root_bound()
        {
            assert_eq!(verified.lower, root.value.to_string(), "{name}");
        }
    }
    solved
}

/// Solves `instance` with proof logging into `directory`, asserts that
/// VeriPB accepts the proof and, if the solve finished, that the proof
/// proves its result, each cost written as `scalar` writes it. Returns the
/// solve's result and the bounds that the proof proves.
fn assert_proof_accepted_as<C: ProofCost>(
    veripb: &Path,
    directory: &Path,
    name: &str,
    instance: &Instance<C>,
    config: Config,
    inputs: &Inputs,
    scalar: impl Fn(C) -> String,
) -> (Solved<C>, Verified) {
    let model = directory.join(format!("{name}.opb"));
    let proof = model.with_extension("pbp");
    let opb = BufWriter::new(File::create(&model).unwrap());
    let log = BufWriter::new(File::create(&proof).unwrap());
    let solved = solve_exact(instance, config, inputs, opb, log).unwrap();
    let output = Command::new(veripb).arg(&model).arg(&proof).output().unwrap();
    assert!(output.status.success(), "{name}: {}", describe(&output));
    let verified = verified_bounds(&output).unwrap_or_else(|| panic!("{name}: {}", describe(&output)));
    let proved = match &solved.report.outcome {
        Outcome::Optimal { solution, .. } => Some(scalar(solution.cost())),
        Outcome::Infeasible => Some("INF".to_owned()),
        Outcome::Feasible { .. } | Outcome::Unknown { .. } => None,
    };
    if let Some(result) = proved {
        let expected = Verified {
            lower: result.clone(),
            upper: result,
        };
        assert_eq!(verified, expected, "{name}");
    }
    (solved, verified)
}

/// Returns the bounds of VeriPB's `s VERIFIED BOUNDS L <= obj <= U` line.
fn verified_bounds(output: &Output) -> Option<Verified> {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let line = stdout
        .lines()
        .find_map(|line| line.strip_prefix("s VERIFIED BOUNDS "))?;
    let (lower, upper) = line.split_once(" <= obj <= ")?;
    Some(Verified {
        lower: lower.to_owned(),
        upper: upper.to_owned(),
    })
}

const fn d_way(config: Config) -> Config {
    Config {
        branching: Branching::DWay,
        ..config
    }
}

const fn hbfs(config: Config) -> Config {
    Config {
        strategy: Strategy::Hbfs,
        ..config
    }
}

#[test]
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_accepts_the_proofs_of_exact_solves_of_the_fixtures() {
    let veripb = veripb();
    let directory = directory("veripb-fixtures");
    for (name, instance) in instances() {
        let optimum = brute_force::solve(&instance, Limits::default()).unwrap();
        let chosen = optimum.outcome.solution().unwrap().assignment()[0];
        // Removing the optimum's option at node 0 changes the result.
        let assumption = Decision::Remove {
            node: NodeId::new(0),
            option: chosen,
        };
        for (config_name, config) in [
            ("dfs-bab", Config::DFS_BAB),
            ("dfs-bab-wdeg-edac", Config::DFS_BAB_WDEG_EDAC),
            ("dfs-bab-rii", Config::DFS_BAB_RII),
            ("dfs-bab-wdeg-edac-rii", Config::DFS_BAB_WDEG_EDAC_RII),
            ("hbfs-wdeg-edac", Config::HBFS_WDEG_EDAC),
            ("dfs-bab-wdeg-edac-luby", Config::DFS_BAB_WDEG_EDAC_LUBY),
            ("dfs-bab-wdeg-edac-alt", Config::DFS_BAB_WDEG_EDAC_ALT),
            ("dfs-bab-wdeg-edac-dee", Config::DFS_BAB_WDEG_EDAC_DEE),
            ("dfs-bab-wdeg-edac-dee-sns", Config::DFS_BAB_WDEG_EDAC_DEE_SNS),
            ("dfs-bab-wdeg-edac-ls", Config::DFS_BAB_WDEG_EDAC_LS),
        ] {
            let free = Inputs::default();
            assert_proof_accepted(
                &veripb,
                &directory,
                &format!("{name}-{config_name}"),
                &instance,
                config,
                &free,
            );
            let assumed = Inputs {
                assumptions: vec![assumption],
                ..Inputs::default()
            };
            let name = format!("{name}-{config_name}-assumed");
            assert_proof_accepted(&veripb, &directory, &name, &instance, config, &assumed);
        }
    }
}

#[test]
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_accepts_the_proofs_of_exact_solves_of_generated_instances() {
    let veripb = veripb();
    let directory = directory("veripb-generated");
    let parameters = Uniform {
        nodes: 10,
        max_options: 4,
        edge_percent: 50,
        forbidden_percent: 5,
        max_magnitude: 9,
    };
    for seed in 0..200_u64 {
        let instance = uniform(&parameters, seed, |draw| draw).unwrap();
        let config = CONFIGS[seed as usize % CONFIGS.len()];
        // Odd seeds branch d-way, unless the configuration runs RII, which
        // branches binarily. Every third solve runs without the RN seed, so
        // the root has no upper bound to prune with, every fifth under an
        // assumption, and every seventh stops after three nodes.
        let config = if seed % 2 == 1 && config.rii == Rii::Off {
            d_way(config)
        } else {
            config
        };
        let config = if seed % 3 == 0 {
            Config { seed: None, ..config }
        } else {
            config
        };
        let assumptions = if seed % 5 == 0 {
            vec![Decision::Assign {
                node: NodeId::new(1),
                option: 0,
            }]
        } else {
            vec![]
        };
        let limits = Limits {
            nodes: (seed % 7 == 0).then_some(3),
            ..Limits::default()
        };
        let inputs = Inputs {
            assumptions,
            limits,
            ..Inputs::default()
        };
        assert_proof_accepted(
            &veripb,
            &directory,
            &format!("uniform-{seed}"),
            &instance,
            config,
            &inputs,
        );
    }
}

#[test]
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_accepts_the_proofs_of_restarting_solves() {
    let veripb = veripb();
    let directory = directory("veripb-luby");
    let parameters = Uniform {
        nodes: 10,
        max_options: 4,
        edge_percent: 50,
        forbidden_percent: 5,
        max_magnitude: 9,
    };
    // A unit of one failure restarts often. Odd seeds branch d-way, and
    // every third solve stops after five nodes, in the middle of a run.
    let restarting = Config {
        strategy: Strategy::LubyDfs { unit: NonZeroU64::MIN },
        seed: None,
        ..Config::DFS_BAB_WDEG_EDAC
    };
    for seed in 0..40_u64 {
        let instance = uniform(&parameters, seed, |draw| draw).unwrap();
        let config = if seed % 2 == 1 { d_way(restarting) } else { restarting };
        let inputs = Inputs {
            limits: Limits {
                nodes: (seed % 3 == 0).then_some(5),
                ..Limits::default()
            },
            ..Inputs::default()
        };
        let name = format!("uniform-{seed}");
        assert_proof_accepted(&veripb, &directory, &name, &instance, config, &inputs);
    }
}

#[test]
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_accepts_the_proofs_of_solves_under_a_discrepancy_limit() {
    let veripb = veripb();
    let directory = directory("veripb-discrepancies");
    let parameters = Uniform {
        nodes: 10,
        max_options: 4,
        edge_percent: 50,
        forbidden_percent: 5,
        max_magnitude: 9,
    };
    let generated = (0..30_u64).map(|seed| {
        (
            format!("uniform-{seed}"),
            uniform(&parameters, seed, |draw| draw).unwrap(),
        )
    });
    let restarting = Config {
        strategy: Strategy::LubyDfs { unit: NonZeroU64::MIN },
        ..Config::DFS_BAB_WDEG_EDAC
    };
    let configs = [
        ("binary", Config::DFS_BAB),
        ("d-way", d_way(Config::DFS_BAB_WDEG_EDAC)),
        ("rii", Config::DFS_BAB_WDEG_EDAC_RII),
        ("luby", restarting),
        ("luby-d-way", d_way(restarting)),
    ];
    let mut cut = 0;
    for (name, instance) in instances().into_iter().chain(generated) {
        for (config_name, config) in configs {
            // Without the seed, the search has no incumbent to prune with
            // until it finds one, so it cuts more.
            for (seed_name, config) in [("seeded", config), ("unseeded", Config { seed: None, ..config })] {
                for limit in 0..3 {
                    let inputs = Inputs {
                        discrepancy_limit: Some(limit),
                        ..Inputs::default()
                    };
                    let name = format!("{name}-{config_name}-{seed_name}-{limit}");
                    let solved = assert_proof_accepted(&veripb, &directory, &name, &instance, config, &inputs);
                    if !matches!(solved.report.outcome, Outcome::Optimal { .. } | Outcome::Infeasible) {
                        cut += 1;
                    }
                }
            }
        }
    }
    assert!(cut > 0, "no solve was cut");
}

#[test]
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_accepts_a_proof_of_rii_over_created_edges() {
    // Under the assumption, RII eliminates nodes over edges that it created,
    // where an entry at ∞ between live options rests on the clause of an
    // earlier entry.
    let parameters = Uniform {
        nodes: 6,
        max_options: 3,
        edge_percent: 50,
        forbidden_percent: 15,
        max_magnitude: 9,
    };
    let instance = uniform(&parameters, 163, |draw| draw).unwrap();
    let inputs = Inputs {
        assumptions: vec![Decision::Remove {
            node: NodeId::new(2),
            option: 2,
        }],
        ..Inputs::default()
    };
    let config = Config {
        seed: None,
        ..Config::DFS_BAB_RII
    };
    let directory = directory("veripb-chained-rii");
    assert_proof_accepted(&veripb(), &directory, "chained", &instance, config, &inputs);
}

/// An instance of 6 nodes with 2 to 4 options and 8 edges drawn from
/// `seed`, whose unary costs spread wider than its edge costs, so that
/// dead-end elimination finds dominated options.
fn dominance_instance(seed: u64) -> Instance<i64> {
    let mut state = seed;
    let mut draw = |bound: u64| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) % bound
    };
    let mut builder = Instance::builder();
    let domains: Vec<usize> = (0..6).map(|_| 2 + draw(3) as usize).collect();
    let nodes: Vec<NodeId> = domains
        .iter()
        .map(|&options| {
            let costs = (0..options).map(|_| draw(41) as i64 - 20).collect();
            builder.add_node(costs).unwrap()
        })
        .collect();
    for _ in 0..8 {
        let (first, second) = (draw(6) as usize, draw(6) as usize);
        if first == second {
            continue;
        }
        let entries = domains[first] * domains[second];
        let costs = (0..entries)
            .map(|_| if draw(9) == 0 { FORBIDDEN } else { draw(3) as i64 - 1 })
            .collect();
        let matrix = builder.add_matrix(domains[first], domains[second], costs).unwrap();
        builder.add_edge(nodes[first], nodes[second], matrix).unwrap();
    }
    builder.build().unwrap()
}

/// Four nodes where, below the root, node 0 is an RI leaf of node 2 and DEE
/// removes option 0 of node 2 for option 1, which moves the leaf.
fn dominance_beside_a_leaf() -> Instance<i64> {
    let mut builder = Instance::builder();
    let costs = [vec![-2, -1, 5], vec![-3, -6, 1], vec![0, -4], vec![-6, 2]];
    let nodes: Vec<NodeId> = costs
        .into_iter()
        .map(|costs| builder.add_node(costs).unwrap())
        .collect();
    let edges = [
        (2, 0, 2, 3, vec![FORBIDDEN, 0, 2, FORBIDDEN, -1, -3]),
        (2, 3, 2, 2, vec![-2, 2, 3, -3]),
        (1, 2, 3, 2, vec![0, FORBIDDEN, 3, 3, FORBIDDEN, -3]),
        (3, 1, 2, 3, vec![FORBIDDEN, 1, FORBIDDEN, -3, 2, -1]),
    ];
    for (first, second, rows, cols, costs) in edges {
        let matrix = builder.add_matrix(rows, cols, costs).unwrap();
        builder.add_edge(nodes[first], nodes[second], matrix).unwrap();
    }
    builder.build().unwrap()
}

#[test]
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_accepts_the_proofs_of_dead_end_elimination() {
    // Without the seed, more of DEE fires below the root, over each soft
    // consistency, binary and d-way.
    let veripb = veripb();
    let directory = directory("veripb-dee");
    let dee = |config: Config| Config {
        dee: Dee::Restricted,
        seed: None,
        ..config
    };
    let configs = [
        Config::DFS_BAB_WDEG_EDAC_DEE,
        Config::DFS_BAB_WDEG_EDAC_DEE_SNS,
        dee(Config::DFS_BAB),
        dee(Config::DFS_BAB_WDEG_FDAC),
        d_way(dee(Config::DFS_BAB_WDEG_EDAC)),
    ];
    let leaf = dominance_beside_a_leaf();
    assert_proof_accepted(
        &veripb,
        &directory,
        "leaf",
        &leaf,
        dee(Config::DFS_BAB),
        &Inputs::default(),
    );
    let mut subproofs = 0;
    for seed in 0..100_u64 {
        let instance = dominance_instance(seed);
        let config = configs[seed as usize % configs.len()];
        let name = format!("dee-{seed}");
        assert_proof_accepted(&veripb, &directory, &name, &instance, config, &Inputs::default());
        let proof = fs::read_to_string(directory.join(name).with_extension("pbp")).unwrap();
        subproofs += proof.matches(": subproof").count();
    }
    assert!(subproofs > 0, "no dominance step moved the objective");
}

/// Three disjoint frustrated triangles, each costing at least 1 while the
/// local polytope bounds it by ½, so VAC raises the root's bound above
/// EDAC's 0.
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
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_accepts_the_proofs_of_vac() {
    let veripb = veripb();
    let directory = directory("veripb-vac");
    let unseeded = |config: Config| Config { seed: None, ..config };
    let configs = [
        Config::DFS_BAB_WDEG_VAC_ROOT,
        Config::DFS_BAB_WDEG_VAC,
        Config {
            vac: Some(Vac {
                scale: NonZeroU32::new(3).unwrap(),
                depth: u32::MAX,
            }),
            ..unseeded(Config::DFS_BAB_WDEG_VAC)
        },
        Config {
            dee: Dee::Restricted,
            ..unseeded(Config::DFS_BAB_WDEG_VAC)
        },
        Config {
            strategy: Strategy::LubyDfs { unit: NonZeroU64::MIN },
            ..unseeded(Config::DFS_BAB_WDEG_VAC)
        },
    ];
    let stopped = |nodes| Inputs {
        limits: Limits {
            nodes: Some(nodes),
            ..Limits::default()
        },
        ..Inputs::default()
    };
    let triangles = frustrated_triangles();
    for (index, config) in configs.into_iter().enumerate() {
        let name = format!("triangles-{index}");
        assert_proof_accepted(&veripb, &directory, &name, &triangles, config, &Inputs::default());
        let name = format!("triangles-{index}-stopped");
        let solved = assert_proof_accepted(&veripb, &directory, &name, &triangles, config, &stopped(1));
        assert!(
            solved.root_bound().is_some_and(|root| root.value > 0),
            "{name}: VAC did not raise the root's bound"
        );
    }
    let parameters = Uniform {
        nodes: 10,
        max_options: 4,
        edge_percent: 50,
        forbidden_percent: 5,
        max_magnitude: 9,
    };
    for seed in 0..100_u64 {
        let instance = uniform(&parameters, seed, |draw| draw).unwrap();
        let config = configs[seed as usize % configs.len()];
        // Every third solve stops after three nodes.
        let inputs = if seed % 3 == 0 { stopped(3) } else { Inputs::default() };
        let name = format!("vac-{seed}");
        assert_proof_accepted(&veripb, &directory, &name, &instance, config, &inputs);
    }
}

#[test]
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_accepts_the_proofs_of_rm() {
    // Sparse instances with forbidden entries, on which RM merges nodes at
    // the root and during search, alone and beside RII.
    let veripb = veripb();
    let directory = directory("veripb-rm");
    let parameters = Uniform {
        nodes: 6,
        max_options: 3,
        edge_percent: 50,
        forbidden_percent: 15,
        max_magnitude: 9,
    };
    for seed in 0..50_u64 {
        let instance = uniform(&parameters, seed, |draw| draw).unwrap();
        let base = if seed % 2 == 0 {
            Config::DFS_BAB
        } else {
            Config::DFS_BAB_WDEG_EDAC_RII
        };
        let config = Config {
            rm: true,
            seed: None,
            ..base
        };
        let name = format!("rm-{seed}");
        assert_proof_accepted(&veripb, &directory, &name, &instance, config, &Inputs::default());
    }
}

#[test]
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_accepts_a_proof_that_search_refutes_an_instance() {
    let veripb = veripb();
    let directory = directory("veripb-infeasible");
    // Two colours cannot colour a triangle, which root propagation does not
    // refute.
    let mut builder = Instance::builder();
    let nodes: Vec<NodeId> = (0..3).map(|_| builder.add_node(vec![0, 0]).unwrap()).collect();
    let different = builder.add_matrix(2, 2, vec![FORBIDDEN, 0, 0, FORBIDDEN]).unwrap();
    for (first, second) in [(0, 1), (1, 2), (0, 2)] {
        builder.add_edge(nodes[first], nodes[second], different).unwrap();
    }
    let triangle = builder.build().unwrap();
    for (name, config) in [
        ("binary", Config::DFS_BAB),
        ("d-way", d_way(Config::DFS_BAB)),
        ("hbfs-binary", hbfs(Config::DFS_BAB)),
        ("hbfs-d-way", hbfs(d_way(Config::DFS_BAB))),
    ] {
        let config = Config { seed: None, ..config };
        let solved = assert_proof_accepted(&veripb, &directory, name, &triangle, config, &Inputs::default());
        assert_eq!(solved.report.outcome, Outcome::Infeasible, "{name}");
    }
}

#[test]
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_accepts_the_proofs_of_an_hbfs_solve_that_discards_open_nodes() {
    let veripb = veripb();
    let directory = directory("veripb-hbfs");
    // The instance of the tier-1 test an_hbfs_proof_covers_its_discarded_open_nodes.
    let parameters = Regalloc {
        nodes: 8,
        program_points: 10,
        max_live_range: 5,
        registers: 2,
        single_percent: 50,
        remat_percent: 30,
        coalesce_percent: 20,
        max_cost: 9,
    };
    let instance = regalloc(&parameters, 79, |draw| draw).unwrap();
    for nodes in [None, Some(2), Some(6), Some(12), Some(30)] {
        let inputs = Inputs {
            limits: Limits {
                nodes,
                ..Limits::default()
            },
            ..Inputs::default()
        };
        let name = format!(
            "regalloc-79-{}",
            nodes.map_or("all".to_owned(), |nodes| nodes.to_string())
        );
        assert_proof_accepted(&veripb, &directory, &name, &instance, Config::HBFS_WDEG_EDAC, &inputs);
    }
}

#[test]
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_accepts_the_proofs_of_lns() {
    fn solve<C: ProofCost>(
        instance: &Instance<C>,
        limits: Limits,
        opb: BufWriter<File>,
        log: BufWriter<File>,
    ) -> Outcome<C, Assignment> {
        let solved = solve_lns(instance, lns::Config::default(), limits, opb, log).unwrap();
        solved.report.outcome
    }
    assert_solution_proofs_accepted(
        "veripb-lns",
        integer_solution_instances(),
        |_, cost| cost.to_string(),
        solve,
    );
    assert_solution_proofs_accepted("veripb-lns-lex", lex_solution_instances(), lex_scalar, solve);
}

#[test]
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_accepts_the_proofs_of_fusion() {
    fn solve<C: ProofCost>(
        instance: &Instance<C>,
        limits: Limits,
        opb: BufWriter<File>,
        log: BufWriter<File>,
    ) -> Outcome<C, Assignment> {
        let solved = solve_fusion(instance, fusion::Config::default(), limits, opb, log).unwrap();
        solved.report.outcome
    }
    assert_solution_proofs_accepted(
        "veripb-fusion",
        integer_solution_instances(),
        |_, cost| cost.to_string(),
        solve,
    );
    assert_solution_proofs_accepted("veripb-fusion-lex", lex_solution_instances(), lex_scalar, solve);
}

/// The fixtures and seeded generated instances of the LNS and fusion tests.
fn integer_solution_instances() -> Vec<(String, Instance<i64>)> {
    let generated = (0..20_u64).map(|seed| {
        (
            format!("uniform-{seed}"),
            uniform(&SOLUTION_PARAMETERS, seed, |draw| draw).unwrap(),
        )
    });
    instances().into_iter().chain(generated).collect()
}

/// The seeded generated instances of the LNS and fusion tests, with
/// lexicographic costs whose trailing component is negative, and the
/// instance whose entries fold below 0 under the weights of `convert
/// --fold`.
fn lex_solution_instances() -> Vec<(String, Instance<Lex<2>>)> {
    let generated = (0..20_u64).map(|seed| {
        (
            format!("uniform-{seed}"),
            uniform(&SOLUTION_PARAMETERS, seed, lex_draw).unwrap(),
        )
    });
    generated
        .chain([("below-zero".to_owned(), entries_above_zero_that_fold_below_it())])
        .collect()
}

const SOLUTION_PARAMETERS: Uniform = Uniform {
    nodes: 10,
    max_options: 4,
    edge_percent: 50,
    forbidden_percent: 5,
    max_magnitude: 9,
};

/// Returns the proof's number for `cost` of `instance`: its fold.
fn lex_scalar<const K: usize>(instance: &Instance<Lex<K>>, cost: Lex<K>) -> String {
    Fold::covering(instance).unwrap().cost(cost).unwrap().to_string()
}

/// Maps a draw d to [d div 4, d mod 4 − 2], with a negative trailing
/// component.
fn lex_draw(draw: i64) -> Lex<2> {
    Lex::new([draw.div_euclid(4), draw.rem_euclid(4) - 2])
}

/// Two nodes whose every table is above 0 lexicographically, so that the
/// builder shifts none, but whose entries [1, −100] and [1, −30] fold below
/// 0 under the weights of `convert --fold`, which cover only each table's
/// range.
fn entries_above_zero_that_fold_below_it() -> Instance<Lex<2>> {
    let mut builder = Instance::builder();
    let first = builder.add_node(vec![Lex::new([1, -100]), Lex::new([1, -90])]).unwrap();
    let second = builder.add_node(vec![Lex::ZERO, Lex::new([2, -50])]).unwrap();
    let costs = [[0, 0], [1, -30], [1, -20], [0, 5]].map(Lex::new).to_vec();
    let matrix = builder.add_matrix(2, 2, costs).unwrap();
    builder.add_edge(first, second, matrix).unwrap();
    builder.build().unwrap()
}

/// Checks that VeriPB accepts the proofs that `solve` writes on `instances`,
/// finished and under node limits, and that each proves the offset as the
/// lower bound and the reported cost, or none, as the upper, each written
/// as `scalar` writes a cost of its instance.
fn assert_solution_proofs_accepted<C: ProofCost>(
    name: &str,
    instances: Vec<(String, Instance<C>)>,
    scalar: impl Fn(&Instance<C>, C) -> String,
    solve: impl Fn(&Instance<C>, Limits, BufWriter<File>, BufWriter<File>) -> Outcome<C, Assignment>,
) {
    let veripb = veripb();
    let directory = directory(name);
    let mut open = 0;
    for (name, instance) in instances {
        for nodes in [None, Some(0), Some(20)] {
            let name = format!("{name}-{}", nodes.map_or("all".to_owned(), |nodes| nodes.to_string()));
            let model = directory.join(format!("{name}.opb"));
            let proof = model.with_extension("pbp");
            let opb = BufWriter::new(File::create(&model).unwrap());
            let log = BufWriter::new(File::create(&proof).unwrap());
            let limits = Limits {
                nodes,
                ..Limits::default()
            };
            let outcome = solve(&instance, limits, opb, log);
            let output = Command::new(&veripb).arg(&model).arg(&proof).output().unwrap();
            assert!(output.status.success(), "{name}: {}", describe(&output));
            let verified = verified_bounds(&output).unwrap_or_else(|| panic!("{name}: {}", describe(&output)));
            let upper = outcome
                .solution()
                .map_or("INF".to_owned(), |solution| scalar(&instance, solution.cost()));
            let expected = Verified {
                lower: scalar(&instance, instance.offset()),
                upper,
            };
            assert_eq!(verified, expected, "{name}");
            if verified.lower != verified.upper {
                open += 1;
            }
        }
    }
    assert!(open > 0, "every proof closed the gap");
}

/// Two nodes with `unary` costs joined by one edge with `costs`.
fn two_node_instance(unary: [Vec<i64>; 2], costs: Vec<i64>) -> Instance<i64> {
    let mut builder = Instance::builder();
    let [first, second] = unary.map(|costs| builder.add_node(costs).unwrap());
    let matrix = builder.add_matrix(2, 2, costs).unwrap();
    builder.add_edge(first, second, matrix).unwrap();
    builder.build().unwrap()
}

#[test]
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_accepts_proofs_that_introduce_clause_pairs() {
    let veripb = veripb();
    let directory = directory("veripb-clause-pairs");
    // Every finite entry costs 3, above the shift of 0, so the proof
    // introduces the pair before its normalisation step.
    let costly = two_node_instance([vec![0, 1], vec![2, 0]], vec![3, FORBIDDEN, FORBIDDEN, 3]);
    // The nodes must agree, and only EDAC's cost move through the edge
    // proves the root's bound, so the proof introduces the pair at that move.
    let agreeing = two_node_instance([vec![0, 1], vec![1, 0]], vec![0, FORBIDDEN, FORBIDDEN, 0]);
    let solves = [
        ("costly-dfs-bab", &costly, Config::DFS_BAB),
        ("costly-dfs-bab-edac", &costly, Config::DFS_BAB_EDAC),
        ("agreeing-dfs-bab-edac", &agreeing, Config::DFS_BAB_EDAC),
    ];
    for (name, instance, config) in solves {
        assert_proof_accepted(&veripb, &directory, name, instance, config, &Inputs::default());
        let log = fs::read_to_string(directory.join(format!("{name}.pbp"))).unwrap();
        assert!(log.lines().any(|line| line.starts_with("red ")), "{name}: no red step");
    }
}

#[test]
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_rejects_a_proof_with_a_mutated_removal() {
    let veripb = veripb();
    let directory = directory("veripb-mutated");
    // The instance of the tier-1 test the_checker_rejects_a_mutated_removal.
    let parameters = Uniform {
        nodes: 8,
        max_options: 3,
        edge_percent: 50,
        forbidden_percent: 5,
        max_magnitude: 9,
    };
    let instance = uniform(&parameters, 0, |draw| draw).unwrap();
    let config = Config {
        seed: None,
        ..Config::DFS_BAB
    };
    let model = directory.join("mutated.opb");
    let proof = model.with_extension("pbp");
    let mut log = Vec::new();
    solve_exact(
        &instance,
        config,
        &Inputs::default(),
        BufWriter::new(File::create(&model).unwrap()),
        &mut log,
    )
    .unwrap();
    let log = String::from_utf8(log).unwrap();
    let mutated = mutation::flip_first_search_removal(&log).expect("the search removes an option by the bound");
    fs::write(&proof, mutated).unwrap();

    let output = Command::new(veripb).arg(&model).arg(&proof).output().unwrap();

    let explanation = describe(&output);
    assert!(!output.status.success(), "VeriPB accepted the mutated proof");
    assert!(explanation.contains("Verification error"), "{explanation}");
}

#[test]
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_checks_costs_at_the_ends_of_the_i64_range() {
    let veripb = veripb();
    let directory = directory("veripb-cost-range");
    let factor = format!(" {LARGEST_FINITE} * ");
    for (name, instance) in [
        ("largest", largest_cost_instance()),
        ("most-negative", most_negative_cost_instance()),
    ] {
        for (config_name, config) in [
            ("dfs-bab", Config::DFS_BAB),
            ("dfs-bab-wdeg-edac", Config::DFS_BAB_WDEG_EDAC),
        ] {
            let name = format!("{name}-{config_name}");
            assert_proof_accepted(&veripb, &directory, &name, &instance, config, &Inputs::default());
            // Two such factors on constraints of degree at least 1 push the
            // running sum past i64::MAX, so the check reaches the i128 range.
            let log = fs::read_to_string(directory.join(format!("{name}.pbp"))).unwrap();
            let reaches_i128 = log
                .lines()
                .any(|line| line.starts_with("pol ") && line.matches(&factor).count() >= 2);
            assert!(reaches_i128, "{name}: no pol sums two factors of {LARGEST_FINITE}");
        }
    }

    let model = directory.join("mutated.opb");
    let proof = model.with_extension("pbp");
    let mut log = Vec::new();
    solve_exact(
        &largest_cost_instance(),
        Config::DFS_BAB,
        &Inputs::default(),
        BufWriter::new(File::create(&model).unwrap()),
        &mut log,
    )
    .unwrap();
    let log = String::from_utf8(log).unwrap();
    let short = format!(" {} * ", LARGEST_FINITE - 1);
    assert!(log.contains(&factor), "the proof has no factor of {LARGEST_FINITE}");
    fs::write(&proof, log.replacen(&factor, &short, 1)).unwrap();

    let output = Command::new(veripb).arg(&model).arg(&proof).output().unwrap();

    let explanation = describe(&output);
    assert!(!output.status.success(), "VeriPB accepted a factor one unit short");
    assert!(explanation.contains("Verification error"), "{explanation}");
}

#[test]
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_accepts_the_proofs_of_i128_solves() {
    // The RM test's instances and the chained-RII one, and the instance on
    // which HBFS discards an open node, with every cost scaled by 2⁶⁴ + 1,
    // which takes each non-zero cost beyond i64.
    const BEYOND_I64: i128 = (1 << 64) + 1;
    let veripb = veripb();
    let directory = directory("veripb-i128");
    let parameters = Uniform {
        nodes: 6,
        max_options: 3,
        edge_percent: 50,
        forbidden_percent: 15,
        max_magnitude: 9,
    };
    let scaled = |seed| uniform(&parameters, seed, |draw| i128::from(draw) * BEYOND_I64).unwrap();
    let chained = vec![Decision::Remove {
        node: NodeId::new(2),
        option: 2,
    }];
    let unseeded_rm = |config: Config| Config {
        rm: true,
        seed: None,
        ..config
    };
    let configs = [
        ("dfs-bab", Config::DFS_BAB),
        ("dfs-bab-rii-rm", unseeded_rm(Config::DFS_BAB_RII)),
        ("dfs-bab-wdeg-edac-rii-rm", unseeded_rm(Config::DFS_BAB_WDEG_EDAC_RII)),
        ("hbfs-wdeg-edac", Config::HBFS_WDEG_EDAC),
    ];
    let mut runs = Vec::new();
    for (seed, assumptions) in (0..10_u64).map(|seed| (seed, Vec::new())).chain([(163, chained)]) {
        for (config_name, config) in configs {
            runs.push((
                format!("uniform-{seed}-{config_name}"),
                scaled(seed),
                assumptions.clone(),
                config,
            ));
        }
    }
    let regalloc_parameters = Regalloc {
        nodes: 8,
        program_points: 10,
        max_live_range: 5,
        registers: 2,
        single_percent: 50,
        remat_percent: 30,
        coalesce_percent: 20,
        max_cost: 9,
    };
    let discarding = regalloc(&regalloc_parameters, 79, |draw| i128::from(draw) * BEYOND_I64).unwrap();
    runs.push((
        "regalloc-79-hbfs-wdeg-edac".to_owned(),
        discarding,
        Vec::new(),
        Config::HBFS_WDEG_EDAC,
    ));

    let (mut stops, mut beyond) = (0, false);
    let (mut triples, mut stopped_triples) = (Vec::new(), Vec::new());
    for (name, instance, assumptions, config) in runs {
        // Two nodes stop the chained-RII seed under both RII and RM
        // configurations after they define triple literals.
        for nodes in [None, Some(2)] {
            let inputs = Inputs {
                assumptions: assumptions.clone(),
                limits: Limits {
                    nodes,
                    ..Limits::default()
                },
                ..Inputs::default()
            };
            let name = format!("{name}-{}", nodes.map_or("all".to_owned(), |nodes| nodes.to_string()));
            let solved = assert_proof_accepted(&veripb, &directory, &name, &instance, config, &inputs);
            match &solved.report.outcome {
                Outcome::Optimal { solution, .. } => {
                    let optimum = all_assignments(&instance)
                        .into_iter()
                        .filter(|assignment| {
                            assumptions.iter().all(|&assumption| match assumption {
                                Decision::Assign { node, option } => assignment[node.index()] == option,
                                Decision::Remove { node, option } => assignment[node.index()] != option,
                            })
                        })
                        .filter_map(|assignment| instance.recompute_cost(&assignment).ok())
                        .min();
                    assert_eq!(Some(solution.cost()), optimum, "{name}");
                }
                Outcome::Infeasible => {}
                Outcome::Feasible { .. } | Outcome::Unknown { .. } => stops += 1,
            }
            let stopped = matches!(
                solved.report.outcome,
                Outcome::Feasible { .. } | Outcome::Unknown { .. }
            );
            let proof = fs::read_to_string(directory.join(format!("{name}.pbp"))).unwrap();
            beyond |= proof
                .split_whitespace()
                .any(|token| token.parse::<i128>().is_ok_and(|number| i64::try_from(number).is_err()));
            if proof.lines().any(|line| line.starts_with("red 1 ~t")) {
                triples.push(config);
                if stopped {
                    stopped_triples.push(config);
                }
            }
        }
    }
    assert!(stops > 0, "no solve stopped");
    assert!(beyond, "no proof step left i64");
    for (config_name, config) in &configs[1..3] {
        assert!(triples.contains(config), "{config_name} defined no triple literal");
        assert!(
            stopped_triples.contains(config),
            "{config_name} defined no triple literal in a stopped solve"
        );
    }
}

#[test]
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_accepts_the_proofs_of_lex_solves() {
    // The i128 test's instances, with each draw d costing
    // [d div 4, d mod 4 − 2], a negative trailing component, solved by its
    // configurations, by every HBFS one of the tier-1 tests and with
    // dead-end elimination; each proof proves the fold of its result.
    let veripb = veripb();
    let directory = directory("veripb-lex");
    let parameters = Uniform {
        nodes: 6,
        max_options: 3,
        edge_percent: 50,
        forbidden_percent: 15,
        max_magnitude: 9,
    };
    let chained = vec![Decision::Remove {
        node: NodeId::new(2),
        option: 2,
    }];
    let unseeded = |config: Config| Config { seed: None, ..config };
    let unseeded_rm = |config: Config| Config {
        rm: true,
        ..unseeded(config)
    };
    let dee = |config: Config| Config {
        dee: Dee::Restricted,
        ..unseeded(config)
    };
    let configs = [
        ("dfs-bab", Config::DFS_BAB),
        ("dfs-bab-rii-rm", unseeded_rm(Config::DFS_BAB_RII)),
        ("dfs-bab-wdeg-edac-rii-rm", unseeded_rm(Config::DFS_BAB_WDEG_EDAC_RII)),
        ("hbfs-wdeg-edac", Config::HBFS_WDEG_EDAC),
        ("hbfs", hbfs(unseeded(Config::DFS_BAB))),
        ("hbfs-wdeg-edac-d-way", hbfs(unseeded(d_way(Config::DFS_BAB_WDEG_EDAC)))),
        ("hbfs-wdeg-edac-rii", hbfs(unseeded(Config::DFS_BAB_WDEG_EDAC_RII))),
        (
            "hbfs-wdeg-edac-rii-rm",
            hbfs(unseeded_rm(Config::DFS_BAB_WDEG_EDAC_RII)),
        ),
        ("dfs-bab-wdeg-edac-dee", Config::DFS_BAB_WDEG_EDAC_DEE),
        ("dfs-bab-dee", dee(Config::DFS_BAB)),
        ("dfs-bab-wdeg-edac-dee-d-way", d_way(dee(Config::DFS_BAB_WDEG_EDAC))),
    ];
    let mut runs = Vec::new();
    for (seed, assumptions) in (0..10_u64).map(|seed| (seed, Vec::new())).chain([(163, chained)]) {
        for (config_name, config) in configs {
            runs.push((
                format!("uniform-{seed}-{config_name}"),
                uniform(&parameters, seed, lex_draw).unwrap(),
                assumptions.clone(),
                config,
            ));
        }
    }
    let regalloc_parameters = Regalloc {
        nodes: 8,
        program_points: 10,
        max_live_range: 5,
        registers: 2,
        single_percent: 50,
        remat_percent: 30,
        coalesce_percent: 20,
        max_cost: 9,
    };
    runs.push((
        "regalloc-79-hbfs-wdeg-edac".to_owned(),
        regalloc(&regalloc_parameters, 79, lex_draw).unwrap(),
        Vec::new(),
        Config::HBFS_WDEG_EDAC,
    ));

    let (mut stops, mut hbfs_stops, mut dominance) = (0, 0, 0);
    let (mut triples, mut stopped_triples) = (Vec::new(), Vec::new());
    for (name, instance, assumptions, config) in runs {
        for nodes in [None, Some(2)] {
            let inputs = Inputs {
                assumptions: assumptions.clone(),
                limits: Limits {
                    nodes,
                    ..Limits::default()
                },
                ..Inputs::default()
            };
            let name = format!("{name}-{}", nodes.map_or("all".to_owned(), |nodes| nodes.to_string()));
            let scalar = |cost| lex_scalar(&instance, cost);
            let (solved, verified) =
                assert_proof_accepted_as(&veripb, &directory, &name, &instance, config, &inputs, scalar);
            let stopped = matches!(
                solved.report.outcome,
                Outcome::Feasible { .. } | Outcome::Unknown { .. }
            );
            match &solved.report.outcome {
                Outcome::Optimal { solution, .. } => {
                    let optimum = all_assignments(&instance)
                        .into_iter()
                        .filter(|assignment| {
                            assumptions.iter().all(|&assumption| match assumption {
                                Decision::Assign { node, option } => assignment[node.index()] == option,
                                Decision::Remove { node, option } => assignment[node.index()] != option,
                            })
                        })
                        .filter_map(|assignment| instance.recompute_cost(&assignment).ok())
                        .min();
                    assert_eq!(Some(solution.cost()), optimum, "{name}");
                }
                Outcome::Infeasible => {}
                Outcome::Feasible { solution, .. } => {
                    // A stopped proof proves the fold of the root's bound,
                    // at most the incumbent's.
                    let lower: i128 = verified.lower.parse().unwrap();
                    assert!(
                        lower <= Fold::covering(&instance).unwrap().cost(solution.cost()).unwrap(),
                        "{name}"
                    );
                }
                Outcome::Unknown { .. } => {}
            }
            if stopped {
                stops += 1;
                hbfs_stops += usize::from(config.strategy == Strategy::Hbfs);
            }
            let proof = fs::read_to_string(directory.join(format!("{name}.pbp"))).unwrap();
            if proof.lines().any(|line| line.starts_with("red 1 ~t")) {
                triples.push(config);
                if stopped {
                    stopped_triples.push(config);
                }
            }
            if config.dee != Dee::Off && config.rii == Rii::Off {
                dominance += proof.lines().filter(|line| line.starts_with("red ")).count();
            }
        }
    }
    assert!(stops > 0, "no solve stopped");
    assert!(hbfs_stops > 0, "no HBFS solve stopped");
    assert!(dominance > 0, "dead-end elimination logged no dominance");
    for (config_name, config) in &configs[1..3] {
        assert!(triples.contains(config), "{config_name} defined no triple literal");
        assert!(
            stopped_triples.contains(config),
            "{config_name} defined no triple literal in a stopped solve"
        );
    }
}

#[test]
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_accepts_the_proofs_of_the_lap_clique_slot() {
    let veripb = veripb();
    let directory = directory("veripb-lap");
    let (forced, warm_start) = clique_fixtures::forced_pair();
    let fixtures = [
        ("pigeonhole-2", clique_fixtures::pigeonhole(2), Inputs::default()),
        ("pigeonhole-3", clique_fixtures::pigeonhole(3), Inputs::default()),
        ("overlapping-k4", clique_fixtures::overlapping_k4(), Inputs::default()),
        ("private-spill", clique_fixtures::private_spill(), Inputs::default()),
        ("tuple-pair", clique_fixtures::tuple_pair(), Inputs::default()),
        (
            "forced-pair",
            forced,
            Inputs {
                warm_start: Some(warm_start),
                ..Inputs::default()
            },
        ),
    ];
    let unseeded = Config {
        seed: None,
        ..Config::DFS_BAB_WDEG_EDAC_LAP
    };
    let configs = [
        ("dfs", Config::DFS_BAB_WDEG_EDAC_LAP),
        ("unseeded", unseeded),
        (
            "luby",
            Config {
                strategy: Strategy::LubyDfs { unit: NonZeroU64::MIN },
                ..unseeded
            },
        ),
    ];
    for (name, instance, inputs) in &fixtures {
        for (label, config) in configs {
            let name = format!("{name}-{label}");
            assert_proof_accepted(&veripb, &directory, &name, instance, config, inputs);
        }
    }
}
