//! Runs the `campion` binary on instance files.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

const ERROR_EXIT: i32 = 1;
const INFEASIBLE_EXIT: i32 = 3;

fn fixture(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

fn tiny() -> PathBuf {
    fixture("../campion-pbqp/tests/fixtures/tiny.pbqp")
}

fn solve(instance: &Path, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["pbqp", "solve"])
        .arg(instance)
        .args(options)
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> &str {
    str::from_utf8(bytes).unwrap()
}

#[test]
fn reports_the_status_and_real_cost() {
    let output = solve(&tiny(), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 1.750000\nassignment: 1 1\n"
    );
}

#[test]
fn json_option_prints_the_run_record() {
    let output = solve(&tiny(), &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["schema_version"], 5);
    assert_eq!(record["solver"]["id"], "pbqp.dfs_bab_wdeg_edac_lap");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["costs"], json!({ "type": "i64", "digits": 6 }));
    assert_eq!(record["solution"], json!({ "cost": 1_750_000, "certificate": [1, 1] }));
}

#[test]
fn algorithm_option_runs_brute_force() {
    let output = solve(&tiny(), &["--algorithm", "brute-force", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "pbqp.brute_force");
    assert_eq!(record["solution"], json!({ "cost": 1_750_000, "certificate": [1, 1] }));
}

#[test]
fn algorithm_option_runs_a_heuristic_configuration() {
    let output = solve(&tiny(), &["--algorithm", "rn-early-ratio", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "pbqp.rn_early_ratio");
    // The reductions alone solve a tree, so the heuristic proves its optimum.
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["solution"], json!({ "cost": 1_750_000, "certificate": [1, 1] }));
}

#[test]
fn algorithm_option_runs_the_exact_solver() {
    let output = solve(&tiny(), &["--algorithm", "dfs-bab", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "pbqp.dfs_bab");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["solution"], json!({ "cost": 1_750_000, "certificate": [1, 1] }));
}

#[test]
fn algorithm_option_runs_fusion_with_a_seed() {
    let output = solve(&tiny(), &["--algorithm", "fusion", "--seed", "7", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "pbqp.fusion");
    assert_eq!(record["solver"]["seed"], 7);
    assert_eq!(record["status"], "feasible");
    assert_eq!(record["solution"], json!({ "cost": 1_750_000, "certificate": [1, 1] }));
    assert_eq!(record["stop"], json!({ "reason": "completed" }));
}

#[test]
fn algorithm_option_runs_parallel_hbfs_on_the_given_threads() {
    let output = solve(&tiny(), &["--algorithm", "phbfs-wdeg-edac", "--threads", "2", "--json"]);

    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "pbqp.phbfs_wdeg_edac");
    assert_eq!(record["solver"]["configuration"]["threads"], "2");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["solution"], json!({ "cost": 1_750_000, "certificate": [1, 1] }));
}

#[test]
fn parallel_hbfs_needs_threads() {
    let output = solve(&tiny(), &["--algorithm", "phbfs-wdeg-edac"]);

    assert_eq!(output.status.code(), Some(USAGE_EXIT));
    assert!(text(&output.stderr).contains("phbfs-wdeg-edac needs --threads"));
}

#[test]
fn threads_apply_only_to_parallel_hbfs() {
    let output = solve(&tiny(), &["--threads", "2"]);

    assert_eq!(output.status.code(), Some(USAGE_EXIT));
    assert!(text(&output.stderr).contains("--threads applies only to phbfs-wdeg-edac"));
}

#[test]
fn record_certificate_keeps_the_root_certificate_beside_the_root_bound() {
    // Four nodes whose root bound, -4, is below the optimum, 4.
    let instance = fixture("tests/fixtures/k4-negative-unary.pbqp");
    let plain = solve(&instance, &["--algorithm", "dfs-bab", "--json"]);
    let recording = solve(&instance, &["--algorithm", "dfs-bab", "--record-certificate", "--json"]);

    assert_eq!(plain.status.code(), Some(0));
    let plain: Value = serde_json::from_slice(&plain.stdout).unwrap();
    assert_eq!(plain["witness"], json!({ "root_bound": -4 }));
    assert_eq!(recording.status.code(), Some(0));
    let recording: Value = serde_json::from_slice(&recording.stdout).unwrap();
    assert_eq!(recording["solver"]["configuration"]["record_certificate"], "true");
    assert_eq!(recording["witness"]["root_bound"], -4);
    assert_eq!(recording["witness"]["certificate"]["scale"], 1);
}

#[test]
fn record_certificate_applies_only_to_branch_and_bound() {
    let output = solve(&tiny(), &["--algorithm", "rn-llvm", "--record-certificate"]);

    assert_eq!(output.status.code(), Some(USAGE_EXIT));
    assert!(text(&output.stderr).contains("--record-certificate applies only to the branch-and-bound algorithms"));
}

fn beyond_i64() -> PathBuf {
    fixture("../campion-pbqp/tests/fixtures/beyond-i64.pbqp")
}

#[test]
fn cost_type_i128_solves_costs_beyond_i64() {
    let output = solve(&beyond_i64(), &["--cost-type", "i128", "--json"]);

    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    let text = text(&output.stdout);
    assert!(text.contains(r#""id":"pbqp.dfs_bab_wdeg_edac_lap""#), "{text}");
    assert!(text.contains(r#""costs":{"type":"i128","digits":0}"#), "{text}");
    assert!(
        text.contains(r#""solution":{"cost":20000000000000000000,"certificate":[0,0]}"#),
        "{text}"
    );
}

#[test]
fn an_i64_run_of_costs_beyond_i64_names_the_cost_type_option() {
    let output = solve(&beyond_i64(), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    let error = text(&output.stderr);
    assert!(
        error.contains("the costs do not fit i64; rerun with `--cost-type i128`"),
        "{error}"
    );
}

#[test]
fn an_i128_run_writes_a_proof_of_costs_beyond_i64() {
    let (opb, proof) = (output("beyond-i64.opb"), output("beyond-i64.pbp"));
    let paths = [opb.to_str().unwrap(), proof.to_str().unwrap()];

    let output = solve(
        &beyond_i64(),
        &["--cost-type", "i128", "--opb", paths[0], "--proof", paths[1], "--json"],
    );

    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert!(
        text(&output.stdout).contains(r#""solution":{"cost":20000000000000000000,"#),
        "{}",
        text(&output.stdout)
    );
    let model = std::fs::read_to_string(&opb).unwrap();
    assert!(model.contains(" 20000000000000000001 x0_1 "), "{model}");
    let proof = std::fs::read_to_string(&proof).unwrap();
    assert!(
        proof.contains("\nconclusion BOUNDS 20000000000000000000 : ")
            && proof.ends_with(" 20000000000000000000 ;\nend pseudo-Boolean proof ;\n"),
        "{proof}"
    );
}

#[test]
fn help_documents_the_cost_type_option() {
    let output = solve(Path::new("--help"), &[]);

    assert!(
        text(&output.stdout).contains("--cost-type <COST_TYPE>"),
        "{}",
        text(&output.stdout)
    );
    assert!(text(&output.stdout).contains("`i64` (default); `i128`"));
    assert!(text(&output.stdout).contains("or `lex`, which compares"));
}

fn lex() -> PathBuf {
    fixture("../campion-pbqp/tests/fixtures/lex.pbqp")
}

#[test]
fn cost_type_lex_solves_lexicographic_costs_at_the_next_shipped_width() {
    let output = solve(&lex(), &["--cost-type", "lex", "--json"]);

    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "pbqp.dfs_bab_wdeg_edac");
    assert_eq!(record["costs"], json!({ "type": "lex", "digits": 0 }));
    assert_eq!(record["status"], "optimal");
    // A width of 3 is solved as `Lex<4>`, so the record has four components.
    assert_eq!(
        record["solution"],
        json!({ "cost": [0, 0, 7, 0], "certificate": [1, 0, 1] })
    );
    assert_eq!(record["bound"], json!([0, 0, 7, 0]));

    let output = solve(&lex(), &["--cost-type", "lex"]);
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 0,0,7,0\nassignment: 1 0 1\n"
    );
}

/// An instance whose nine priorities no shipped `Lex<K>` holds.
fn nine_priorities() -> PathBuf {
    fixture("tests/fixtures/nine-priorities.pbqp")
}

#[test]
fn cost_type_lex_solves_more_priorities_than_the_widest_shipped_size() {
    let output = solve(&nine_priorities(), &["--cost-type", "lex", "--json"]);

    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    let record = record_of(&output);
    assert_eq!(record["solver"]["id"], "pbqp.dfs_bab_wdeg_edac");
    assert_eq!(record["costs"], json!({ "type": "lex", "digits": 0 }));
    assert_eq!(record["status"], "optimal");
    let optimum = json!([0, 0, 0, 0, 0, 0, 0, 0, 6]);
    assert_eq!(record["solution"], json!({ "cost": optimum, "certificate": [0, 1] }));
    assert_eq!(record["bound"], optimum);
}

/// Eight priorities still solve with a fixed-size cost, which has proofs.
#[test]
fn only_lexicographic_costs_of_at_most_eight_priorities_write_proofs() {
    let eight = output("eight-priorities.pbqp");
    let file = "pbqp 1\ncost lex 8\nnodes 1\nmatrices 0\nedges 0\nnode 0 0,0,0,0,0,0,0,1 0,0,0,0,0,0,0,2\n";
    std::fs::write(&eight, file).unwrap();
    let (opb, proof) = (output("priorities.opb"), output("priorities.pbp"));
    let solve_proved = |instance: &Path| {
        let _ = std::fs::remove_file(&opb);
        let _ = std::fs::remove_file(&proof);
        let paths = [opb.to_str().unwrap(), proof.to_str().unwrap()];
        solve(
            instance,
            &["--cost-type", "lex", "--opb", paths[0], "--proof", paths[1], "--json"],
        )
    };

    let proved = solve_proved(&eight);
    assert_eq!(proved.status.code(), Some(0), "{}", text(&proved.stderr));
    assert!(opb.exists() && proof.exists());

    let refused = solve_proved(&nine_priorities());
    assert_eq!(refused.status.code(), Some(ERROR_EXIT));
    let record = record_of(&refused);
    assert_eq!(record["solver"]["id"], "pbqp.dfs_bab_wdeg_edac");
    assert_eq!(record["status"], Value::Null);
    assert_eq!(record["stop"]["kind"], "unsupported_option");
    assert!(
        text(&refused.stderr).contains("proofs take lexicographic costs of at most 8 components"),
        "{}",
        text(&refused.stderr)
    );
    assert!(!opb.exists() && !proof.exists());
}

#[test]
fn a_scalar_run_of_lexicographic_costs_names_the_cost_type_option() {
    let output = solve(&lex(), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    let error = text(&output.stderr);
    assert!(
        error.contains("lexicographic costs of width 3, not scalar ones; rerun with `--cost-type lex`"),
        "{error}"
    );

    let output = solve(&tiny(), &["--cost-type", "lex"]);
    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert!(
        text(&output.stderr).contains("not scalar costs"),
        "{}",
        text(&output.stderr)
    );
}

#[test]
fn a_lexicographic_proof_run_writes_the_folded_model_and_its_proof() {
    let (opb, proof) = (output("lex.opb"), output("lex.pbp"));
    let paths = [opb.to_str().unwrap(), proof.to_str().unwrap()];

    let output = solve(&lex(), &["--cost-type", "lex", "--opb", paths[0], "--proof", paths[1]]);

    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert!(
        text(&output.stdout).contains("cost: 0,0,7,0\n"),
        "{}",
        text(&output.stdout)
    );
    // The proof's weights are 72, 12, 1 and 1, so [0, 0, 7, 0] folds to 7.
    let model = std::fs::read_to_string(&opb).unwrap();
    assert!(model.contains("\nmin: 12 x0_0 5 x0_1 24 x1_1 "), "{model}");
    let proof = std::fs::read_to_string(&proof).unwrap();
    assert!(
        proof.contains("\nconclusion BOUNDS 7 : ") && proof.ends_with(" 7 ;\nend pseudo-Boolean proof ;\n"),
        "{proof}"
    );
}

#[test]
fn a_lexicographic_proof_run_whose_fold_leaves_i128_is_refused_before_it_creates_a_file() {
    // Three components that each spread by 2⁴⁷ over the two nodes take the
    // proof's first weight times its spread near 2¹⁴¹.
    let instance = output("wide-lex.pbqp");
    let wide = "70368744177664,70368744177664,70368744177664";
    let file = format!("pbqp 1\ncost lex 3\nnodes 2\nmatrices 0\nedges 0\nnode 0 0,0,0 {wide}\nnode 1 0,0,0 {wide}\n");
    std::fs::write(&instance, file).unwrap();
    let (opb, proof) = (output("wide-lex.opb"), output("wide-lex.pbp"));
    let _ = std::fs::remove_file(&opb);
    let _ = std::fs::remove_file(&proof);

    let output = solve(
        &instance,
        &[
            "--cost-type",
            "lex",
            "--opb",
            opb.to_str().unwrap(),
            "--proof",
            proof.to_str().unwrap(),
        ],
    );

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    let error = text(&output.stderr);
    assert!(
        error.contains("the proof's fold of the lexicographic costs into one integer leaves i128"),
        "{error}"
    );
    assert!(!opb.exists() && !proof.exists());
}

#[test]
fn vac_refuses_lexicographic_costs() {
    let output = solve(&lex(), &["--cost-type", "lex", "--algorithm", "dfs-bab-wdeg-vac"]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    let error = text(&output.stderr);
    assert!(error.contains("VAC needs i64 or i128 costs"), "{error}");
}

#[test]
fn infeasible_instance_has_its_own_exit_code() {
    let path = fixture("tests/fixtures/infeasible.pbqp");

    let output = solve(&path, &[]);
    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    assert_eq!(text(&output.stdout), "status: Infeasible\n");

    let output = solve(&path, &["--json"]);
    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["status"], "infeasible");
    assert_eq!(record["solution"], Value::Null);
}

#[test]
fn missing_file_is_an_error() {
    let path = fixture("tests/fixtures/missing.pbqp");

    let output = solve(&path, &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot open"), "{error}");
    assert!(error.contains("missing.pbqp"), "{error}");
}

#[test]
fn malformed_file_is_an_error() {
    let output = solve(&fixture("tests/fixtures/malformed.pbqp"), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot read"), "{error}");
}

const USAGE_EXIT: i32 = 2;

fn output(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(name)
}

#[test]
fn proof_options_write_the_model_and_a_proof_of_the_bounds() {
    let (opb, proof) = (output("solve-tiny.opb"), output("solve-tiny.pbp"));
    let paths = [opb.to_str().unwrap(), proof.to_str().unwrap()];

    let output = solve(
        &tiny(),
        &["--opb", paths[0], "--proof", paths[1], "--time-limit", "60", "--json"],
    );

    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "pbqp.dfs_bab_wdeg_edac_lap");
    assert_eq!(record["solution"]["cost"], 1_750_000);
    assert!(std::fs::read_to_string(&opb).unwrap().starts_with("* #variable="));
    let proof = std::fs::read_to_string(&proof).unwrap();
    assert!(proof.starts_with("pseudo-Boolean proof version 3.0\n"), "{proof}");
    assert!(
        proof.contains("\nconclusion BOUNDS ") && proof.contains(" 1750000 ;\nend pseudo-Boolean proof ;\n"),
        "{proof}"
    );
}

#[test]
fn an_rii_algorithm_writes_a_proof() {
    let (opb, proof) = (output("solve-tiny-rii.opb"), output("solve-tiny-rii.pbp"));
    let paths = [opb.to_str().unwrap(), proof.to_str().unwrap()];

    let output = solve(
        &tiny(),
        &["--algorithm", "dfs-bab-rii", "--opb", paths[0], "--proof", paths[1]],
    );

    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    let proof = std::fs::read_to_string(&proof).unwrap();
    assert!(proof.contains(" 1750000 ;\nend pseudo-Boolean proof ;\n"), "{proof}");
}

#[test]
fn hbfs_writes_a_proof() {
    let (opb, proof) = (output("solve-tiny-hbfs.opb"), output("solve-tiny-hbfs.pbp"));
    let paths = [opb.to_str().unwrap(), proof.to_str().unwrap()];

    let output = solve(
        &tiny(),
        &["--algorithm", "hbfs-wdeg-edac", "--opb", paths[0], "--proof", paths[1]],
    );

    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    let proof = std::fs::read_to_string(&proof).unwrap();
    assert!(proof.contains(" 1750000 ;\nend pseudo-Boolean proof ;\n"), "{proof}");
}

#[test]
fn proof_needs_a_model_file() {
    let output = solve(&tiny(), &["--proof", output("alone.pbp").to_str().unwrap()]);

    assert_eq!(output.status.code(), Some(USAGE_EXIT));
}

#[test]
fn only_branch_and_bound_writes_proofs() {
    let (opb, proof) = (output("rn.opb"), output("rn.pbp"));
    let paths = [opb.to_str().unwrap(), proof.to_str().unwrap()];

    let output = solve(
        &tiny(),
        &["--algorithm", "rn-llvm", "--opb", paths[0], "--proof", paths[1]],
    );

    assert_eq!(output.status.code(), Some(USAGE_EXIT));
    assert!(text(&output.stderr).contains("only the sequential branch-and-bound algorithms write proofs"));
    assert!(!opb.exists() && !proof.exists());
}

#[test]
fn parallel_search_writes_no_proofs() {
    let (opb, proof) = (output("phbfs.opb"), output("phbfs.pbp"));
    let paths = [opb.to_str().unwrap(), proof.to_str().unwrap()];

    let output = solve(
        &tiny(),
        &[
            "--algorithm",
            "phbfs-wdeg-edac",
            "--threads",
            "2",
            "--opb",
            paths[0],
            "--proof",
            paths[1],
        ],
    );

    assert_eq!(output.status.code(), Some(USAGE_EXIT));
    assert!(text(&output.stderr).contains("only the sequential branch-and-bound algorithms write proofs"));
    assert!(!opb.exists() && !proof.exists());
}

#[test]
fn a_failed_proof_run_leaves_no_files() {
    let opb = output("failed.opb");
    let proof = output("missing-directory/failed.pbp");

    let output = solve(
        &tiny(),
        &["--opb", opb.to_str().unwrap(), "--proof", proof.to_str().unwrap()],
    );

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert!(
        text(&output.stderr).contains("cannot create"),
        "{}",
        text(&output.stderr)
    );
    assert!(!opb.exists());
}

#[test]
fn a_refused_proof_keeps_existing_output_files() {
    let (opb, proof) = (output("kept.opb"), output("kept.pbp"));
    std::fs::write(&opb, "model").unwrap();
    std::fs::write(&proof, "proof").unwrap();

    for (input, algorithm) in [
        (fixture("missing.pbqp"), "dfs-bab"),
        (tiny(), "dfs-bab-wdeg-edac-subst"),
    ] {
        let output = solve(
            &input,
            &[
                "--algorithm",
                algorithm,
                "--opb",
                opb.to_str().unwrap(),
                "--proof",
                proof.to_str().unwrap(),
            ],
        );
        assert_eq!(output.status.code(), Some(ERROR_EXIT));
    }
    assert_eq!(std::fs::read_to_string(&opb).unwrap(), "model");
    assert_eq!(std::fs::read_to_string(&proof).unwrap(), "proof");
}

#[test]
fn the_model_and_the_proof_need_different_files() {
    let path = output("same.out");
    let _ = std::fs::remove_file(&path);

    let alias = path
        .parent()
        .unwrap()
        .join("../")
        .join(path.parent().unwrap().file_name().unwrap())
        .join("same.out");
    let output = solve(
        &tiny(),
        &["--opb", path.to_str().unwrap(), "--proof", alias.to_str().unwrap()],
    );

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert!(
        text(&output.stderr).contains("need different files"),
        "{}",
        text(&output.stderr)
    );
    assert!(!path.exists());
}

#[test]
fn time_limit_must_be_positive() {
    let output = solve(&tiny(), &["--time-limit", "0"]);

    assert_eq!(output.status.code(), Some(USAGE_EXIT));
}

/// The fixture whose first two assignments are forbidden, so that brute force
/// stops without a solution after one or two nodes, with its optimum after
/// three, and finishes on its fourth and last.
fn forbidden_first() -> PathBuf {
    fixture("tests/fixtures/forbidden-first.pbqp")
}

fn record_of(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|error| panic!("{error}: {}", text(&output.stderr)))
}

const UNKNOWN_EXIT: i32 = 4;

#[test]
fn node_limit_stop_without_an_incumbent_records_its_reason() {
    let output = solve(
        &forbidden_first(),
        &["--algorithm", "brute-force", "--node-limit", "2", "--json"],
    );

    assert_eq!(output.status.code(), Some(UNKNOWN_EXIT));
    let record = record_of(&output);
    assert_eq!(record["limits"]["nodes"], 2);
    assert_eq!(record["status"], "unknown");
    assert_eq!(record["solution"], Value::Null);
    assert_eq!(record["statistics"]["nodes"], 2);
    assert_eq!(record["stop"], json!({ "reason": "node_limit" }));
}

#[test]
fn node_limit_stop_with_an_incumbent_keeps_a_solution_that_checks() {
    let output = solve(
        &forbidden_first(),
        &["--algorithm", "brute-force", "--node-limit", "3", "--json"],
    );

    assert_eq!(output.status.code(), Some(0));
    let record = record_of(&output);
    assert_eq!(record["status"], "feasible");
    assert_eq!(record["solution"], json!({ "cost": 1, "certificate": [1, 0] }));
    assert_eq!(record["stop"], json!({ "reason": "node_limit" }));
    let recorded = output_file("node-limit-incumbent.json", &output.stdout);
    let checked = check(&forbidden_first(), recorded.to_str().unwrap());
    assert_eq!(text(&checked.stdout), "status: valid\ncost: 1\n");
}

#[test]
fn search_that_finishes_on_its_last_allowed_node_completes() {
    let output = solve(
        &forbidden_first(),
        &["--algorithm", "brute-force", "--node-limit", "4", "--json"],
    );

    assert_eq!(output.status.code(), Some(0));
    let record = record_of(&output);
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["statistics"]["nodes"], 4);
    assert_eq!(record["stop"], json!({ "reason": "completed" }));
}

#[test]
fn branch_and_bound_proof_at_the_node_budget_completes_and_one_node_less_stops() {
    let k4 = fixture("tests/fixtures/k4-negative-unary.pbqp");
    let unlimited = record_of(&solve(&k4, &["--algorithm", "dfs-bab", "--json"]));
    assert_eq!(unlimited["status"], "optimal");
    let nodes = unlimited["statistics"]["nodes"].as_u64().unwrap();
    assert!(nodes > 1, "the search needs more than its root");

    let at_budget = record_of(&solve(
        &k4,
        &["--algorithm", "dfs-bab", "--node-limit", &nodes.to_string(), "--json"],
    ));
    assert_eq!(at_budget["status"], "optimal");
    assert_eq!(at_budget["statistics"]["nodes"], nodes);
    assert_eq!(at_budget["stop"], json!({ "reason": "completed" }));

    let short = record_of(&solve(
        &k4,
        &[
            "--algorithm",
            "dfs-bab",
            "--node-limit",
            &(nodes - 1).to_string(),
            "--json",
        ],
    ));
    assert_eq!(short["status"], "feasible");
    assert_eq!(short["stop"], json!({ "reason": "node_limit" }));
}

#[test]
fn time_limit_stop_records_its_reason() {
    // 2^28 assignments, far more than brute force tries in a tenth of a second.
    let nodes = 28;
    let lines: Vec<String> = (0..nodes).map(|node| format!("node {node} 0 1")).collect();
    let instance = output_file(
        "time-limit.pbqp",
        format!(
            "pbqp 1\ncost int\nnodes {nodes}\nmatrices 0\nedges 0\n{}\n",
            lines.join("\n")
        )
        .as_bytes(),
    );

    let output = solve(
        &instance,
        &["--algorithm", "brute-force", "--time-limit", "0.1", "--json"],
    );

    assert_eq!(output.status.code(), Some(0));
    let record = record_of(&output);
    assert_eq!(record["status"], "feasible");
    assert_eq!(record["stop"], json!({ "reason": "time_limit" }));
}

#[test]
fn rn_refuses_a_node_limit_with_a_refusal_record() {
    let output = solve(&tiny(), &["--algorithm", "rn-llvm", "--node-limit", "5", "--json"]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    let record = record_of(&output);
    assert_eq!(record["schema_version"], 5);
    assert_eq!(record["solver"]["id"], "pbqp.rn_llvm");
    assert_eq!(record["limits"]["nodes"], 5);
    assert_eq!(record["status"], Value::Null);
    assert_eq!(record["stop"]["reason"], "refused");
    assert_eq!(record["stop"]["kind"], "unsupported_option");
    let message = record["stop"]["message"].as_str().unwrap();
    assert!(message.contains("takes no node limit"), "{message}");
    assert!(text(&output.stderr).starts_with("error: cannot solve"));
}

#[test]
fn refusal_record_is_followed_by_a_usable_record_of_a_solvable_run() {
    let refused = solve(&fixture("tests/fixtures/malformed.pbqp"), &["--json"]);
    let solved = solve(&tiny(), &["--json"]);

    assert_eq!(refused.status.code(), Some(ERROR_EXIT));
    let refusal = record_of(&refused);
    assert_eq!(refusal["stop"]["reason"], "refused");
    assert_eq!(refusal["stop"]["kind"], "read");
    // The instance was never parsed, so its checksum and cost scale are unknown.
    assert_eq!(refusal["instance"]["format"], "pbqp");
    assert_eq!(refusal["instance"]["sha256"], Value::Null);
    assert_eq!(refusal["costs"], Value::Null);

    assert_eq!(solved.status.code(), Some(0));
    let record = record_of(&solved);
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["solution"], json!({ "cost": 1_750_000, "certificate": [1, 1] }));
    assert_eq!(record["stop"], json!({ "reason": "completed" }));
}

#[test]
fn ls_descent_records_its_seed() {
    let k4 = fixture("tests/fixtures/k4-negative-unary.pbqp");
    for (options, seed) in [(&["--seed", "7"][..], 7), (&[][..], 0)] {
        let mut arguments = vec!["--algorithm", "ls-descent", "--json"];
        arguments.extend_from_slice(options);

        let output = solve(&k4, &arguments);

        assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
        let record = record_of(&output);
        assert_eq!(record["solver"]["id"], "pbqp.ls_descent");
        assert_eq!(record["solver"]["seed"], seed);
        assert_eq!(record["status"], "feasible");
        assert_eq!(record["solution"]["cost"], 4);
    }
}

#[test]
fn ls_descent_takes_the_node_limit_as_its_move_limit() {
    let k4 = fixture("tests/fixtures/k4-negative-unary.pbqp");

    let record = record_of(&solve(
        &k4,
        &["--algorithm", "ls-descent", "--node-limit", "2", "--json"],
    ));

    assert_eq!(record["statistics"]["nodes"], 2);
    assert_eq!(record["stop"], json!({ "reason": "node_limit" }));
}

#[test]
fn deterministic_algorithms_refuse_a_seed() {
    for algorithm in ["dfs-bab", "brute-force", "rn-llvm"] {
        let output = solve(&tiny(), &["--algorithm", algorithm, "--seed", "7", "--json"]);

        assert_eq!(output.status.code(), Some(USAGE_EXIT), "{algorithm}");
        assert!(output.stdout.is_empty(), "an invalid command line has no record");
        let error = text(&output.stderr);
        assert!(
            error.contains("--seed applies only to fusion and ls-descent"),
            "{error}"
        );
    }
}

/// Writes `bytes` to a file of the test target's temporary directory.
fn output_file(name: &str, bytes: &[u8]) -> PathBuf {
    let path = output(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn check(instance: &Path, assignment: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["pbqp", "check"])
        .arg(instance)
        .arg(assignment)
        .output()
        .unwrap()
}
