//! Tier 2: VeriPB checks the OPB encoding of the fixtures and the proofs of
//! exact solves.
//!
//! For each fixture it must accept a proof that logs the brute-force optimum
//! at its cost, and reject one that logs an infeasible assignment. It must
//! accept every proof that `proof::solve_exact` writes for the fixtures and
//! for seeded generated instances, with and without assumptions.
//!
//! The tests are ignored, so ordinary test runs do not need VeriPB.
//! `just veripb` installs the pinned VeriPB and runs them.

use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use campion_core::{Limits, SolutionChecker};
use campion_pbqp::exact::{Config, Decision, Inputs};
use campion_pbqp::generators::{Uniform, uniform};
use campion_pbqp::proof::{Variable, solve_exact, write_opb};
use campion_pbqp::runner::BruteForce;
use campion_pbqp::{Assignment, Instance, NodeId, brute_force};
use campion_proof::{Conclusion, Literal, ProofWriter};

const FORBIDDEN: i64 = i64::MAX;

/// Two nodes joined by one edge, with a forbidden option and a forbidden pair.
fn forbidding_instance() -> Instance<i64> {
    let mut builder = Instance::builder();
    let first = builder.add_node(vec![-2, 3, FORBIDDEN]).unwrap();
    let second = builder.add_node(vec![1, 4]).unwrap();
    let matrix = builder.add_matrix(2, 3, vec![10, FORBIDDEN, 0, 20, 30, 0]).unwrap();
    builder.add_edge(second, first, matrix).unwrap();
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

/// The exact configurations that proofs support, all but those with RII.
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

/// Solves `instance` with proof logging into `directory` and asserts that
/// VeriPB accepts the proof.
fn assert_proof_accepted(
    veripb: &Path,
    directory: &Path,
    name: &str,
    instance: &Instance<i64>,
    config: Config,
    inputs: &Inputs,
) {
    let model = directory.join(format!("{name}.opb"));
    let proof = model.with_extension("pbp");
    let opb = BufWriter::new(File::create(&model).unwrap());
    let log = BufWriter::new(File::create(&proof).unwrap());
    solve_exact(instance, config, inputs, opb, log).unwrap();
    let output = Command::new(veripb).arg(&model).arg(&proof).output().unwrap();
    assert!(output.status.success(), "{name}: {}", describe(&output));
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
        // Every third solve runs without the RN seed, so the root has no
        // upper bound to prune with, and every fifth under an assumption.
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
        let inputs = Inputs {
            assumptions,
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
