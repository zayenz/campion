//! Runs the `campion-bench` binary on manifests, without the network.

use std::fs;
use std::iter::zip;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use flate2::Compression;
use flate2::write::GzEncoder;
use serde_json::{Value, json};

const ERROR_EXIT: i32 = 1;
const DISAGREEMENT_EXIT: i32 = 3;

const SOLVER: &str = "pbqp.brute_force";

/// The digest of `tiny.pbqp.gz` as stored, and of its decompressed content.
const TINY_GZ_DIGEST: &str = "bf9ab5d802ad4b834ed9da78dad79c18c8bbf0bb6e597131e93e762207aa2f3f";
const TINY_DIGEST: &str = "d4db90423efc2f0a358cf84bcf7e2076229b01b319aa13448f811642ed6969b4";

const GENERATED_DIGEST: &str = "80dcf8c992cf5fe0ee28c37323db9004933a8049ce84e2f917c972ef96cc5a7c";
const GENERATED_GRAPH_DIGEST: &str = "3063fca5425aa2c63b1cc2faa7652f5b4b50dc1623fba17be3a94972b9dedd71";
const GENERATED_GRAPH_OPTIMUM: i64 = -3;
const WRONG_DIGEST: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// An empty directory for one test.
fn scratch(test: &str) -> PathBuf {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    if directory.exists() {
        fs::remove_dir_all(&directory).unwrap();
    }
    fs::create_dir_all(&directory).unwrap();
    directory
}

/// Copies a fixture of another crate into `directory` and returns the copy.
fn copy_fixture(fixture: &str, directory: &Path) -> PathBuf {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(fixture);
    let copy = directory.join(source.file_name().unwrap());
    fs::copy(source, &copy).unwrap();
    copy
}

fn url_entry(name: &str, sha256: &str, source: &Path, known: &str) -> String {
    format!(
        "[[instance]]\nname = \"{name}\"\nsha256 = \"{sha256}\"\n{known}\nsource = {{ url = \"file://{}\" }}\n",
        source.display()
    )
}

fn generated_entry(sha256: &str, known: &str) -> String {
    format!(
        "[[instance]]\nname = \"generated.pbqp\"\nsha256 = \"{sha256}\"\n{known}\n\
         [instance.source.uniform]\nseed = 7\nnodes = 4\nmax_options = 3\nedge_percent = 50\n\
         forbidden_percent = 0\nmax_magnitude = 9\n"
    )
}

/// Returns a command that runs `entries` in `directory`, with its cache there.
fn bench(directory: &Path, entries: &str) -> Command {
    bench_manifest(
        directory,
        &format!("solver = \"{SOLVER}\"\ntime_limit_seconds = 60\n{entries}"),
    )
}

/// Returns a command that runs the manifest `text` in `directory`.
fn bench_manifest(directory: &Path, text: &str) -> Command {
    let manifest = directory.join("manifest.toml");
    fs::write(&manifest, text).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_campion-bench"));
    command
        .arg(manifest)
        .arg("--cache")
        .arg(directory.join("cache"))
        .current_dir(directory);
    command
}

fn cached_files(directory: &Path) -> usize {
    fs::read_dir(directory.join("cache")).unwrap().count()
}

fn lines(output: &Output) -> Vec<Value> {
    text(&output.stdout)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn text(bytes: &[u8]) -> &str {
    str::from_utf8(bytes).unwrap()
}

#[test]
fn runs_url_and_generated_entries_offline() {
    let directory = scratch("offline");
    let source = copy_fixture("campion-pbqp/tests/fixtures/tiny.pbqp.gz", &directory);
    let entries = format!(
        "{}{}",
        url_entry(
            "tiny.pbqp.gz",
            TINY_GZ_DIGEST,
            &source,
            "known = { optimum = \"1.75\" }"
        ),
        generated_entry(GENERATED_DIGEST, "known = { best_bound = \"-13\" }")
    );

    let output = bench(&directory, &entries).output().unwrap();

    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    let records = lines(&output);
    assert_eq!(records.len(), 2);
    let (fetched, generated) = (&records[0], &records[1]);

    assert_eq!(fetched["schema_version"], 2);
    assert_eq!(fetched["name"], "tiny.pbqp.gz");
    assert_eq!(fetched["known"], json!({ "optimum": "1.75" }));
    assert_eq!(fetched["options"], json!({}));
    assert_eq!(fetched["contradiction"], Value::Null);
    assert_eq!(fetched["changed_regression"], Value::Null);
    assert_eq!(fetched["run"]["status"], "optimal");
    assert_eq!(fetched["run"]["limits"]["time_seconds"], 60.0);
    assert_eq!(fetched["run"]["solution"]["cost"], 1_750_000);
    // The manifest pins the stored bytes and the record the decompressed ones.
    assert_eq!(fetched["run"]["instance"]["sha256"], TINY_DIGEST);

    assert_eq!(generated["name"], "generated.pbqp");
    // An older manifest's `best_bound` is recorded as the best known feasible cost.
    assert_eq!(generated["known"], json!({ "best_known": "-13" }));
    assert_eq!(generated["contradiction"], Value::Null);
    assert_eq!(generated["run"]["status"], "optimal");
    assert_eq!(generated["run"]["solution"]["cost"], -13);
    assert_eq!(generated["run"]["instance"]["sha256"], GENERATED_DIGEST);

    for record in &records {
        assert_eq!(record["run"]["solver"]["id"], SOLVER);
        assert!(record["commit"]["id"].is_string(), "{record}");
        assert!(record["commit"]["dirty"].is_boolean(), "{record}");
        assert_eq!(record["hardware"]["os"], std::env::consts::OS);
        assert_eq!(record["hardware"]["arch"], std::env::consts::ARCH);
        for key in ["cpu", "logical_cores", "memory_bytes"] {
            assert!(record["hardware"].get(key).is_some(), "{record}");
        }
    }

    fs::remove_file(source).unwrap();
    let cached = bench(&directory, &entries).output().unwrap();
    assert_eq!(cached.status.code(), Some(0), "{}", text(&cached.stderr));
    assert_eq!(lines(&cached).len(), 2);
}

#[test]
fn runs_a_generated_graph_entry() {
    let directory = scratch("generated-graph");
    let manifest = format!(
        "solver = \"graph.kruskal\"\ntime_limit_seconds = 60\n\
         [[instance]]\nname = \"generated.dimacs\"\nsha256 = \"{GENERATED_GRAPH_DIGEST}\"\n\
         known = {{ optimum = \"{GENERATED_GRAPH_OPTIMUM}\" }}\n\
         [instance.source.gnm]\nseed = 7\nweight_seed = 8\nnodes = 6\nedges = 8\n\
         min_weight = -9\nmax_weight = 9\n"
    );

    let output = bench_manifest(&directory, &manifest).output().unwrap();

    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    let records = lines(&output);
    assert_eq!(records.len(), 1);
    let record = &records[0];
    assert_eq!(record["contradiction"], Value::Null);
    assert_eq!(record["run"]["solver"]["id"], "graph.kruskal");
    assert_eq!(record["run"]["status"], "optimal");
    assert_eq!(record["run"]["instance"]["format"], "dimacs");
    assert_eq!(record["run"]["instance"]["sha256"], GENERATED_GRAPH_DIGEST);
    assert_eq!(record["run"]["solution"]["cost"], GENERATED_GRAPH_OPTIMUM);
}

#[test]
fn an_exact_entry_can_record_its_root_certificate() {
    let directory = scratch("record-certificate");
    // An instance whose root the seeded upper bound does not close, so that
    // the root keeps its certificate.
    let entry = |options: &str| {
        format!(
            "[[instance]]\nname = \"generated.pbqp\"\n\
             sha256 = \"a20a2e3e3ff6f5629c432154b8b7438b8753fa4182a3b0a3365f861c688671cb\"\n{options}\n\
             [instance.source.uniform]\nseed = 7\nnodes = 12\nmax_options = 3\nedge_percent = 50\n\
             forbidden_percent = 0\nmax_magnitude = 9\n"
        )
    };
    let entries = format!("{}{}", entry("options = { record_certificate = true }"), entry(""));
    let manifest = format!("solver = \"pbqp.dfs_bab\"\ntime_limit_seconds = 60\n{entries}");

    let output = bench_manifest(&directory, &manifest).output().unwrap();

    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    let records = lines(&output);
    let (recording, plain) = (&records[0]["run"], &records[1]["run"]);
    assert_eq!(recording["solver"]["configuration"]["record_certificate"], "true");
    assert!(recording["witness"]["certificate"].is_object(), "{recording}");
    assert_eq!(recording["witness"]["root_bound"], -122);
    assert_eq!(plain["witness"], json!({ "root_bound": -122 }));
    assert_eq!(plain["solver"]["configuration"], json!({}));
}

#[test]
fn an_unknown_solver_stops_the_run_before_any_instance_is_generated() {
    for (cost_type, entries) in [
        ("i64", generated_entry(GENERATED_DIGEST, "")),
        ("lex", generated_entry(GENERATED_DIGEST, "")),
        ("lex", "instance = []\n".to_owned()),
    ] {
        let directory = scratch("unknown-solver");
        let manifest = format!("solver = \"pbqp.missing\"\ntime_limit_seconds = 60\n{entries}");

        let output = bench_manifest(&directory, &manifest)
            .args(["--cost-type", cost_type])
            .output()
            .unwrap();

        assert_eq!(output.status.code(), Some(ERROR_EXIT), "{cost_type}");
        assert_eq!(text(&output.stdout), "");
        let error = text(&output.stderr);
        assert!(
            error.contains("manifest.toml: the solver 'pbqp.missing' is unknown"),
            "{error}"
        );
        assert!(!directory.join("cache").exists());
    }
}

#[test]
fn a_solver_can_be_the_text_of_an_exact_configuration() {
    let directory = scratch("solver-text");
    let entries = generated_entry(GENERATED_DIGEST, "");
    // A longer text than the one that names the configuration by its nearest id.
    let solver = "pbqp.dfs_bab(order = wdeg, seed = none)";
    let manifest = format!("solver = \"{solver}\"\ntime_limit_seconds = 60\n{entries}");

    let output = bench_manifest(&directory, &manifest).output().unwrap();

    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    let run = &lines(&output)[0]["run"];
    assert_eq!(run["solver"]["id"], "pbqp.dfs_bab_wdeg(seed=none)");
    assert_eq!(run["solution"]["cost"], -13);
}

#[test]
fn a_solver_that_is_not_one_configuration_is_refused_before_any_instance_is_generated() {
    for (solver, reason) in [
        ("pbqp.dfs_bab, pbqp.dfs_bab_wdeg", "several workers"),
        ("pbqp.phbfs_wdeg_edac(threads=2)", "'threads' is not a setting"),
        ("pbqp.dfs_bab(rii=maybe)", "'maybe' is not a value of rii"),
    ] {
        let directory = scratch("solver-text-refused");
        let entries = generated_entry(GENERATED_DIGEST, "");
        let manifest = format!("solver = \"{solver}\"\ntime_limit_seconds = 60\n{entries}");

        let output = bench_manifest(&directory, &manifest).output().unwrap();

        assert_eq!(output.status.code(), Some(ERROR_EXIT), "{solver}");
        let error = text(&output.stderr);
        assert!(error.contains(reason), "{error}");
        assert!(!directory.join("cache").exists());
    }
}

/// A manifest with the generated entry for `pbqp.dfs_bab`, with the TOML lines `lines`.
fn dfs_bab_manifest(lines: &str) -> String {
    format!(
        "solver = \"pbqp.dfs_bab\"\ntime_limit_seconds = 60\n{}",
        generated_entry(GENERATED_DIGEST, lines)
    )
}

#[test]
fn the_solver_option_runs_another_solver_and_the_record_names_it() {
    let parallel = "known = { optimum = \"-13\" }\noptions = { threads = 2 }";
    for (solver, lines_of_entry, id, configuration) in [
        ("pbqp.rn_llvm", "", "pbqp.rn_llvm", json!({})),
        (
            "pbqp.dfs_bab(order = wdeg, seed = none)",
            "",
            "pbqp.dfs_bab_wdeg(seed=none)",
            json!({}),
        ),
        (
            "pbqp.phbfs_wdeg_edac(seed=none)",
            parallel,
            "pbqp.phbfs_wdeg_edac(seed=none)",
            json!({ "threads": "2" }),
        ),
    ] {
        let directory = scratch("solver-option");

        let output = bench_manifest(&directory, &dfs_bab_manifest(lines_of_entry))
            .args(["--solver", solver])
            .output()
            .unwrap();

        assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
        let records = lines(&output);
        assert_eq!(records[0]["run"]["solver"]["id"], id);
        assert_eq!(records[0]["run"]["solver"]["configuration"], configuration);
        assert_eq!(records[0]["contradiction"], Value::Null);
    }
}

#[test]
fn a_solver_option_that_does_not_fit_the_manifest_stops_the_run_before_any_instance_is_generated() {
    let threads = "options = { threads = 2 }";
    for (solver, lines_of_entry, reason) in [
        (
            "graph.kruskal",
            "",
            "not of the family of the manifest's solver 'pbqp.dfs_bab'",
        ),
        ("pbqp.missing", "", "the solver 'pbqp.missing' is unknown"),
        ("pbqp.dfs_bab, pbqp.dfs_bab_wdeg", "", "several workers"),
        ("pbqp.dfs_bab_wdeg", threads, "unknown field `threads`"),
        ("pbqp.phbfs_wdeg_edac", "", "missing field `threads`"),
    ] {
        let directory = scratch("solver-option-refused");

        let output = bench_manifest(&directory, &dfs_bab_manifest(lines_of_entry))
            .args(["--solver", solver])
            .output()
            .unwrap();

        assert_eq!(output.status.code(), Some(ERROR_EXIT), "{solver}");
        assert_eq!(text(&output.stdout), "");
        let error = text(&output.stderr);
        assert!(error.contains(reason), "{error}");
        assert!(!directory.join("cache").exists());
    }
}

#[test]
fn only_the_solver_that_a_regression_value_belongs_to_is_compared_with_it() {
    let manifest = dfs_bab_manifest("known = { regression = \"-12\" }");
    for (solver, status, known) in [
        // The manifest's own configuration, in a longer text.
        (
            "pbqp.dfs_bab(rii=off)",
            DISAGREEMENT_EXIT,
            json!({ "regression": "-12" }),
        ),
        ("pbqp.dfs_bab_wdeg", 0, Value::Null),
    ] {
        let directory = scratch("solver-option-regression");

        let output = bench_manifest(&directory, &manifest)
            .args(["--solver", solver])
            .output()
            .unwrap();

        assert_eq!(output.status.code(), Some(status), "{}", text(&output.stderr));
        let record = &lines(&output)[0];
        assert_eq!(record["known"], known);
        assert_eq!(record["changed_regression"].is_null(), known.is_null());
    }
}

#[test]
fn an_unknown_option_stops_the_run_before_any_instance_is_generated() {
    for cost_type in ["i64", "lex"] {
        let directory = scratch("unknown-option");
        let entries = generated_entry(GENERATED_DIGEST, "options = { k = 1 }");

        let output = bench(&directory, &entries)
            .args(["--cost-type", cost_type])
            .output()
            .unwrap();

        assert_eq!(output.status.code(), Some(ERROR_EXIT), "{cost_type}");
        assert_eq!(text(&output.stdout), "");
        let error = text(&output.stderr);
        assert!(error.contains("invalid options for generated.pbqp"), "{error}");
        assert!(error.contains("unknown field `k`"), "{error}");
        assert!(!directory.join("cache").exists());
    }
}

/// Runs the fixture whose costs exceed i64 as one exact entry with the cost
/// type `cost_type`.
fn bench_beyond_i64(directory: &Path, cost_type: &str) -> Output {
    let source = copy_fixture("campion-pbqp/tests/fixtures/beyond-i64.pbqp", directory);
    let digest = campion_runner::sha256_hex(&fs::read(&source).unwrap());
    let entry = url_entry(
        "beyond-i64.pbqp",
        &digest,
        &source,
        "known = { optimum = \"20000000000000000000\" }",
    );
    let manifest = format!("solver = \"pbqp.dfs_bab_wdeg_edac\"\ntime_limit_seconds = 60\n{entry}");
    bench_manifest(directory, &manifest)
        .args(["--cost-type", cost_type])
        .output()
        .unwrap()
}

#[test]
fn the_i128_cost_type_runs_costs_beyond_i64() {
    let directory = scratch("cost-type-i128");

    let output = bench_beyond_i64(&directory, "i128");

    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    let records = lines(&output);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["contradiction"], Value::Null);
    assert_eq!(records[0]["run"]["status"], "optimal");
    assert_eq!(records[0]["run"]["solution"]["certificate"], json!([0, 0]));
    // JSON holds the cost exactly, though `Value` cannot.
    assert!(
        text(&output.stdout).contains("\"cost\":20000000000000000000"),
        "{}",
        text(&output.stdout)
    );
}

#[test]
fn the_f64_cost_type_compares_with_a_known_value_by_tolerance() {
    let directory = scratch("cost-type-f64");

    let output = bench_beyond_i64(&directory, "f64");

    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    let records = lines(&output);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["contradiction"], Value::Null);
    assert_eq!(records[0]["run"]["status"], "optimal");
    assert_eq!(records[0]["run"]["costs"], json!({ "type": "f64", "digits": 0 }));
}

#[test]
fn an_i64_run_of_costs_beyond_i64_names_the_cost_type_option() {
    let directory = scratch("cost-type-i64");

    let output = bench_beyond_i64(&directory, "i64");

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.contains("cannot run beyond-i64.pbqp"), "{error}");
    assert!(error.contains("rerun with `--cost-type i128`"), "{error}");
}

/// Runs the lexicographic fixture as one exact entry with `--cost-type lex`
/// and the known value `known`.
fn bench_lex(directory: &Path, known: &str) -> Output {
    let source = copy_fixture("campion-pbqp/tests/fixtures/lex.pbqp", directory);
    let digest = campion_runner::sha256_hex(&fs::read(&source).unwrap());
    let entry = url_entry("lex.pbqp", &digest, &source, known);
    let manifest = format!("solver = \"pbqp.dfs_bab_wdeg_edac\"\ntime_limit_seconds = 60\n{entry}");
    bench_manifest(directory, &manifest)
        .args(["--cost-type", "lex"])
        .output()
        .unwrap()
}

#[test]
fn the_lex_cost_type_runs_lexicographic_costs() {
    let directory = scratch("cost-type-lex");

    let output = bench_lex(&directory, "known = { optimum = \"0,0,7\" }");

    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    let records = lines(&output);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["contradiction"], Value::Null);
    assert_eq!(records[0]["known"], json!({ "optimum": "0,0,7" }));
    assert_eq!(records[0]["run"]["costs"], json!({ "type": "lex", "digits": 0 }));
    assert_eq!(
        records[0]["run"]["solution"],
        json!({ "cost": [0, 0, 7, 0], "certificate": [1, 0, 1] })
    );
}

#[test]
fn each_lex_entry_runs_with_the_smallest_size_for_its_width() {
    let directory = scratch("cost-type-lex-widths");
    let wide = copy_fixture("campion-pbqp/tests/fixtures/lex.pbqp", &directory);
    let narrow = directory.join("narrow.pbqp");
    fs::write(
        &narrow,
        "pbqp 1\ncost lex 1\nnodes 1\nmatrices 0\nedges 0\nnode 0 2 1\n",
    )
    .unwrap();
    let entries: String = [("lex.pbqp", &wide), ("narrow.pbqp", &narrow), ("again.pbqp", &wide)]
        .iter()
        .map(|(name, source)| {
            let digest = campion_runner::sha256_hex(&fs::read(source).unwrap());
            url_entry(name, &digest, source, "")
        })
        .collect();
    let manifest = format!("solver = \"pbqp.dfs_bab_wdeg_edac\"\ntime_limit_seconds = 60\n{entries}");

    let output = bench_manifest(&directory, &manifest)
        .args(["--cost-type", "lex"])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    let costs: Vec<Value> = lines(&output)
        .iter()
        .map(|record| record["run"]["solution"]["cost"].clone())
        .collect();
    assert_eq!(costs, [json!([0, 0, 7, 0]), json!([1, 0]), json!([0, 0, 7, 0])]);
}

#[test]
fn a_lex_run_reports_a_contradicted_lexicographic_optimum() {
    let directory = scratch("cost-type-lex-contradiction");

    let output = bench_lex(&directory, "known = { optimum = \"0,0,6\" }");

    assert_eq!(output.status.code(), Some(DISAGREEMENT_EXIT));
    let records = lines(&output);
    let contradiction = records[0]["contradiction"].as_str().unwrap();
    assert!(
        contradiction.contains("proved 0,0,7,0 optimal, above the optimum 0,0,6"),
        "{contradiction}"
    );
}

#[test]
fn the_i128_cost_type_is_refused_for_a_solver_outside_pbqp() {
    let directory = scratch("cost-type-graph");
    let manifest = format!(
        "solver = \"graph.kruskal\"\ntime_limit_seconds = 60\n\
         [[instance]]\nname = \"generated.dimacs\"\nsha256 = \"{GENERATED_GRAPH_DIGEST}\"\n\
         [instance.source.gnm]\nseed = 7\nweight_seed = 8\nnodes = 6\nedges = 8\n\
         min_weight = -9\nmax_weight = 9\n"
    );

    for cost_type in ["i128", "lex"] {
        let output = bench_manifest(&directory, &manifest)
            .args(["--cost-type", cost_type])
            .output()
            .unwrap();

        assert_eq!(output.status.code(), Some(ERROR_EXIT));
        let error = text(&output.stderr);
        assert!(
            error.contains("`--cost-type` applies only to pbqp solvers, not 'graph.kruskal'"),
            "{error}"
        );
        assert!(!directory.join("cache").exists());
    }
}

#[test]
fn a_manifest_without_a_solver_is_refused() {
    let directory = scratch("missing-solver");
    let entries = generated_entry(GENERATED_DIGEST, "");
    let manifest = format!("time_limit_seconds = 60\n{entries}");

    let output = bench_manifest(&directory, &manifest).output().unwrap();

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.contains("missing field `solver`"), "{error}");
}

#[test]
fn a_checksum_mismatch_stops_the_run_before_any_solve() {
    let directory = scratch("mismatch");
    let source = copy_fixture("campion-pbqp/tests/fixtures/tiny.pbqp.gz", &directory);
    let entries = format!(
        "{}{}",
        generated_entry(GENERATED_DIGEST, ""),
        url_entry("tiny.pbqp.gz", WRONG_DIGEST, &source, "")
    );

    let output = bench(&directory, &entries).output().unwrap();

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.contains("checksum mismatch for tiny.pbqp.gz"), "{error}");
    assert!(error.contains(WRONG_DIGEST), "{error}");
    assert!(error.contains(TINY_GZ_DIGEST), "{error}");
    // Only the generated entry, which came first and is correct, is in the cache.
    assert_eq!(cached_files(&directory), 1);
}

#[test]
fn a_changed_cache_file_is_an_error_and_stays() {
    let directory = scratch("changed-cache");
    let entries = generated_entry(GENERATED_DIGEST, "");
    assert!(bench(&directory, &entries).output().unwrap().status.success());
    let cached = directory
        .join("cache")
        .join(format!("{GENERATED_DIGEST}-generated.pbqp"));
    fs::write(&cached, "changed").unwrap();

    let output = bench(&directory, &entries).output().unwrap();

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    let error = text(&output.stderr);
    assert!(error.contains(cached.to_str().unwrap()), "{error}");
    assert!(error.contains("delete it"), "{error}");
    assert_eq!(fs::read_to_string(cached).unwrap(), "changed");
}

#[test]
fn a_failed_fetch_names_the_entry() {
    let directory = scratch("failed-fetch");
    let entries = url_entry("tiny.pbqp", WRONG_DIGEST, &directory.join("missing.pbqp"), "");

    let output = bench(&directory, &entries).output().unwrap();

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot fetch tiny.pbqp: curl:"), "{error}");
}

/// Writes `set.tar.gz` to `directory`, holding the tiny fixture as stored, as
/// `set/tiny.pbqp.gz`, and decompressed, as `set/tiny.pbqp`, and returns it
/// with its digest.
fn tiny_archive(directory: &Path) -> (PathBuf, String) {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../campion-pbqp/tests/fixtures");
    let path = directory.join("set.tar.gz");
    let mut builder = tar::Builder::new(GzEncoder::new(fs::File::create(&path).unwrap(), Compression::default()));
    for name in ["tiny.pbqp.gz", "tiny.pbqp"] {
        builder
            .append_path_with_name(fixtures.join(name), format!("set/{name}"))
            .unwrap();
    }
    builder.into_inner().unwrap().finish().unwrap();
    let digest = campion_runner::sha256_hex(&fs::read(&path).unwrap());
    (path, digest)
}

fn archive_entry(name: &str, sha256: &str, archive: &Path, archive_sha256: &str, member: &str) -> String {
    format!(
        "[[instance]]\nname = \"{name}\"\nsha256 = \"{sha256}\"\nknown = {{ optimum = \"1.75\" }}\n\
         source = {{ archive = {{ url = \"file://{}\", sha256 = \"{archive_sha256}\", member = \"{member}\" }} }}\n",
        archive.display()
    )
}

#[test]
fn runs_archive_members_under_their_entry_names_and_fetches_the_archive_once() {
    let directory = scratch("archive");
    let (archive, archive_digest) = tiny_archive(&directory);
    let compressed = archive_entry(
        "tiny.pbqp.gz",
        TINY_GZ_DIGEST,
        &archive,
        &archive_digest,
        "set/tiny.pbqp.gz",
    );
    let plain = archive_entry("plain.pbqp", TINY_DIGEST, &archive, &archive_digest, "set/tiny.pbqp");

    let first = bench(&directory, &compressed).output().unwrap();
    assert_eq!(first.status.code(), Some(0), "{}", text(&first.stderr));
    fs::remove_file(archive).unwrap();
    let both = bench(&directory, &format!("{compressed}{plain}")).output().unwrap();

    // The second entry is extracted from the cached archive, as the fetched one is gone.
    assert_eq!(both.status.code(), Some(0), "{}", text(&both.stderr));
    let records = lines(&both);
    assert_eq!(records.len(), 2);
    for (record, name) in zip(&records, ["tiny.pbqp.gz", "plain.pbqp"]) {
        assert_eq!(record["name"], name);
        assert_eq!(record["contradiction"], Value::Null);
        assert_eq!(record["run"]["status"], "optimal");
        assert_eq!(record["run"]["instance"]["sha256"], TINY_DIGEST);
    }
    let cache = directory.join("cache");
    assert!(cache.join(format!("{archive_digest}.tar.gz")).exists());
    assert!(cache.join(format!("{TINY_GZ_DIGEST}-tiny.pbqp.gz")).exists());
    assert!(cache.join(format!("{TINY_DIGEST}-plain.pbqp")).exists());
    assert_eq!(cached_files(&directory), 3);
}

#[test]
fn a_wrong_archive_checksum_a_missing_member_or_a_wrong_member_checksum_stops_the_run() {
    let directory = scratch("archive-refusals");
    let (archive, digest) = tiny_archive(&directory);
    let cases = [
        (
            archive_entry(
                "tiny.pbqp.gz",
                TINY_GZ_DIGEST,
                &archive,
                WRONG_DIGEST,
                "set/tiny.pbqp.gz",
            ),
            "checksum mismatch for the archive of tiny.pbqp.gz",
        ),
        (
            archive_entry("tiny.pbqp.gz", TINY_GZ_DIGEST, &archive, &digest, "set/missing.pbqp.gz"),
            "cannot extract tiny.pbqp.gz: the archive has no member 'set/missing.pbqp.gz'",
        ),
        (
            archive_entry("tiny.pbqp.gz", WRONG_DIGEST, &archive, &digest, "set/tiny.pbqp.gz"),
            "checksum mismatch for tiny.pbqp.gz: expected 0000",
        ),
    ];

    for (entries, message) in cases {
        let output = bench(&directory, &entries).output().unwrap();

        assert_eq!(output.status.code(), Some(ERROR_EXIT), "{message}");
        assert_eq!(text(&output.stdout), "", "{message}");
        let error = text(&output.stderr);
        assert!(error.contains(message), "{error}");
        let member_cached = fs::read_dir(directory.join("cache"))
            .unwrap()
            .any(|file| file.unwrap().file_name().to_str().unwrap().ends_with("tiny.pbqp.gz"));
        assert!(!member_cached, "{message}");
    }
}

fn component_entry(name: &str, expected: &str, graph: &Path, file: &str, diameter: u32) -> String {
    let digest = campion_runner::sha256_hex(expected.as_bytes());
    let graph_digest = campion_runner::sha256_hex(&fs::read(graph).unwrap());
    format!(
        "[[instance]]\nname = \"{name}\"\nsha256 = \"{digest}\"\nknown = {{ optimum = \"{diameter}\" }}\n\
         source = {{ largest_component = {{ url = \"file://{}\", sha256 = \"{graph_digest}\", file = \"{file}\" }} }}\n",
        graph.display()
    )
}

#[test]
fn a_largest_component_entry_runs_the_component_of_a_disconnected_graph() {
    let directory = scratch("largest-component");
    // A triangle with a pendant node, and apart from it one edge, with sparse ids.
    let graph = directory.join("sparse.txt");
    fs::write(&graph, "10 20\n20 30\n30 10\n30 40\n7 8\n").unwrap();
    // A path and a triangle of three nodes each. The tie goes to the path, which has the
    // lowest node.
    let tied = directory.join("tied.txt");
    fs::write(&tied, "1 2\n2 3\n4 5\n5 6\n6 4\n").unwrap();
    let entries = [
        component_entry(
            "sparse.dimacs",
            "p edge 4 4\ne 1 2\ne 2 3\ne 3 1\ne 3 4\n",
            &graph,
            "sparse.txt",
            2,
        ),
        component_entry("tied.dimacs", "p edge 3 2\ne 1 2\ne 2 3\n", &tied, "tied.txt", 2),
    ];
    let manifest = format!(
        "solver = \"network.diameter\"\ntime_limit_seconds = 60\n{}",
        entries.concat()
    );

    let output = bench_manifest(&directory, &manifest).output().unwrap();

    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    let records = lines(&output);
    assert_eq!(records.len(), 2);
    for (record, name) in zip(&records, ["sparse.dimacs", "tied.dimacs"]) {
        assert_eq!(record["name"], name);
        assert_eq!(record["contradiction"], Value::Null);
        assert_eq!(record["run"]["status"], "optimal");
    }
    // Each original graph is cached under its digest and file name, beside its component.
    assert_eq!(cached_files(&directory), 4);
}

#[test]
fn a_failed_run_stops_with_the_entry_name_and_keeps_earlier_lines() {
    let directory = scratch("failed-run");
    let source = copy_fixture("campion-cli/tests/fixtures/malformed.pbqp", &directory);
    let digest = campion_runner::sha256_hex(&fs::read(&source).unwrap());
    let entries = format!(
        "{}{}",
        generated_entry(GENERATED_DIGEST, ""),
        url_entry("malformed.pbqp", &digest, &source, "")
    );

    let output = bench(&directory, &entries).output().unwrap();

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(lines(&output).len(), 1);
    let error = text(&output.stderr);
    assert!(error.contains("error: cannot run malformed.pbqp:"), "{error}");
}

#[test]
fn a_contradicted_optimum_is_reported_and_the_run_continues() {
    let directory = scratch("contradiction");
    let source = copy_fixture("campion-pbqp/tests/fixtures/tiny.pbqp.gz", &directory);
    let entries = format!(
        "{}{}",
        url_entry(
            "tiny.pbqp.gz",
            TINY_GZ_DIGEST,
            &source,
            "known = { optimum = \"1.7500001\" }"
        ),
        generated_entry(GENERATED_DIGEST, "")
    );

    let output = bench(&directory, &entries).output().unwrap();

    assert_eq!(output.status.code(), Some(DISAGREEMENT_EXIT));
    let records = lines(&output);
    assert_eq!(records.len(), 2);
    let contradiction = records[0]["contradiction"].as_str().unwrap();
    assert!(contradiction.contains("1.750000"), "{contradiction}");
    assert!(contradiction.contains("1.7500001"), "{contradiction}");
    assert_eq!(records[1]["contradiction"], Value::Null);
    let error = text(&output.stderr);
    assert!(error.contains(&format!("tiny.pbqp.gz: {contradiction}")), "{error}");
}

#[test]
fn a_changed_regression_value_is_reported_apart_from_contradictions() {
    let directory = scratch("changed-regression");
    let source = copy_fixture("campion-pbqp/tests/fixtures/tiny.pbqp.gz", &directory);
    let entries = format!(
        "{}{}",
        url_entry(
            "tiny.pbqp.gz",
            TINY_GZ_DIGEST,
            &source,
            "known = { regression = \"1.7500001\" }"
        ),
        generated_entry(GENERATED_DIGEST, "known = { regression = \"-13\" }")
    );

    let output = bench(&directory, &entries).output().unwrap();

    assert_eq!(output.status.code(), Some(DISAGREEMENT_EXIT));
    let records = lines(&output);
    assert_eq!(records[0]["known"], json!({ "regression": "1.7500001" }));
    assert_eq!(records[0]["contradiction"], Value::Null);
    let change = records[0]["changed_regression"].as_str().unwrap();
    assert_eq!(
        change,
        "the run found the cost 1.750000, not the regression value 1.7500001"
    );
    assert_eq!(records[1]["changed_regression"], Value::Null);
    let error = text(&output.stderr);
    assert!(
        error.contains(&format!("changed regression value: tiny.pbqp.gz: {change}")),
        "{error}"
    );
    assert!(!error.contains("contradiction"), "{error}");
}

#[test]
fn a_run_outside_a_checkout_records_no_commit() {
    let directory = scratch("no-checkout");
    let mut command = bench(&directory, &generated_entry(GENERATED_DIGEST, ""));

    let output = command.env("GIT_DIR", directory.join("missing")).output().unwrap();

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(lines(&output)[0]["commit"], Value::Null);
    let error = text(&output.stderr);
    assert!(error.contains("warning: no git commit"), "{error}");
}

fn git(directory: &Path, arguments: &[&str]) -> String {
    let output = Command::new("git")
        .args(["-c", "user.name=Campion", "-c", "user.email=campion@example.org"])
        .args(["-c", "commit.gpgsign=false"])
        .args(arguments)
        .current_dir(directory)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", text(&output.stderr));
    text(&output.stdout).trim().to_owned()
}

#[test]
fn a_run_records_its_commit_and_changes_to_tracked_files() {
    let directory = scratch("commit");
    git(&directory, &["init", "--quiet"]);
    fs::write(directory.join("tracked"), "first").unwrap();
    git(&directory, &["add", "tracked"]);
    git(&directory, &["commit", "--quiet", "--message", "First"]);
    let id = git(&directory, &["rev-parse", "HEAD"]);
    let entries = generated_entry(GENERATED_DIGEST, "");

    // The manifest and the cache are untracked, so the checkout stays clean.
    let output = bench(&directory, &entries).output().unwrap();
    assert_eq!(lines(&output)[0]["commit"], json!({ "id": id, "dirty": false }));
    assert_eq!(text(&output.stderr), "");

    fs::write(directory.join("tracked"), "second").unwrap();
    let output = bench(&directory, &entries).output().unwrap();
    assert_eq!(lines(&output)[0]["commit"], json!({ "id": id, "dirty": true }));
    assert!(text(&output.stderr).contains("warning: tracked files"));
}
