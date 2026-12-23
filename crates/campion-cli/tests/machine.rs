//! Runs `campion machine solve` on native machine-scheduling files and
//! `campion machine intervals` on native fixed-interval files.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

const ERROR_EXIT: i32 = 1;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../campion-machine-scheduling/tests/fixtures/{name}"))
}

fn solve(instance: &Path, algorithm: &str, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["machine", "solve"])
        .arg(instance)
        .args(["--algorithm", algorithm])
        .args(options)
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

#[test]
fn smith_prints_the_weighted_completion_and_the_placements() {
    let output = solve(&fixture("weighted-completion.machine"), "smith", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 59\nassignment: 1@0 5@0 0@0 7@0\n"
    );
}

#[test]
fn edd_prints_the_run_record_as_json() {
    let output = solve(&fixture("lateness.machine"), "edd", &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "machine.edd");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["solution"]["cost"], 1);
    assert_eq!(
        record["solution"]["certificate"],
        json!([
            { "machine": 0, "start": 2 },
            { "machine": 0, "start": 0 },
            { "machine": 0, "start": 5 },
        ])
    );
}

#[test]
fn brute_force_agrees_with_edd() {
    let output = solve(&fixture("lateness.machine"), "brute-force", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 1\nassignment: 2@0 0@0 5@0\n"
    );
}

#[test]
fn an_instance_outside_the_class_is_an_error_that_names_the_reason() {
    let output = solve(&fixture("tardiness.machine"), "edd", &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot solve"), "{error}");
    assert!(error.contains("the rule minimises MaxLateness"), "{error}");
}

#[test]
fn moore_hodgson_prints_the_late_jobs_and_the_placements() {
    let output = solve(&fixture("late-jobs.machine"), "moore-hodgson", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 1\nassignment: 0@0 7@0 2@0 3@0\n"
    );
}

#[test]
fn lawler_moore_prints_the_late_weight_and_the_placements() {
    let output = solve(&fixture("weighted-late-jobs.machine"), "lawler-moore", &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "machine.lawler_moore");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["solution"]["cost"], 1);
    let starts: Vec<&Value> = record["solution"]["certificate"]
        .as_array()
        .unwrap()
        .iter()
        .map(|placement| &placement["start"])
        .collect();
    assert_eq!(starts, [&json!(8), &json!(0), &json!(3), &json!(4)]);
}

#[test]
fn lawler_prints_the_largest_cost_and_the_placements() {
    let output = solve(&fixture("max-cost.machine"), "lawler", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 3\nassignment: 4@0 0@0 3@0\n"
    );
}

#[test]
fn mcnaughton_prints_the_makespan_and_the_pieces() {
    let output = solve(&fixture("identical-preemptive.machine"), "mcnaughton", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 4\nassignment: 0:0-3@0 1:0-1@1 1:3-4@0 2:1-4@1\n"
    );
}

#[test]
fn jps_prints_the_largest_lateness_and_the_pieces_in_time_order() {
    let output = solve(&fixture("preemptive-lateness.machine"), "jps", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 1\nassignment: 0:0-1@0 1:1-3@0 0:3-6@0 2:6-8@0 0:8-9@0\n"
    );
}

#[test]
fn jps_records_its_witness_as_job_ids() {
    let output = solve(&fixture("preemptive-lateness.machine"), "jps", &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["witness"], json!([2]));
}

#[test]
fn carlier_prints_the_largest_lateness_and_the_placements() {
    let output = solve(&fixture("release-lateness.machine"), "carlier", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 2\nassignment: 5@0 1@0 3@0\n"
    );
}

/// Runs Carlier on the hard head/tail fixture and returns its run record.
fn carlier_on_the_hard_fixture(options: &[&str]) -> Value {
    let output = solve(
        &fixture("hard-release-lateness.machine"),
        "carlier",
        &[&["--json"], options].concat(),
    );
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn a_node_limit_stops_carlier_with_a_lower_bound_below_its_schedule() {
    let record = carlier_on_the_hard_fixture(&["--node-limit", "5"]);

    assert_eq!(record["status"], "feasible");
    assert_eq!(record["solution"]["cost"], 108);
    assert_eq!(record["bound"], 106);
    assert_eq!(record["statistics"]["nodes"], 5);
}

#[test]
fn carlier_without_a_limit_proves_an_optimum_between_the_stopped_bound_and_schedule() {
    let capped = carlier_on_the_hard_fixture(&["--node-limit", "5"]);
    let record = carlier_on_the_hard_fixture(&[]);

    assert_eq!(record["status"], "optimal");
    let optimum = record["solution"]["cost"].as_i64().unwrap();
    assert_eq!(optimum, 107);
    assert!(optimum >= capped["bound"].as_i64().unwrap());
    assert!(optimum <= capped["solution"]["cost"].as_i64().unwrap());
    assert_eq!(record["statistics"]["nodes"], 244);
}

#[test]
fn a_node_limit_stops_brute_force_without_proving_its_schedule_optimal() {
    let output = solve(
        &fixture("lateness.machine"),
        "brute-force",
        &["--node-limit", "2", "--json"],
    );

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["status"], "feasible");
    assert_eq!(record["statistics"]["nodes"], 2);
}

#[test]
fn a_rule_that_runs_to_completion_refuses_a_node_limit() {
    let output = solve(&fixture("lateness.machine"), "edd", &["--node-limit", "5"]);

    assert_ne!(output.status.code(), Some(0));
    assert!(text(&output.stderr).contains("takes no node limit"));
}

#[test]
fn a_time_limit_must_be_a_positive_number_of_seconds() {
    let output = solve(&fixture("lateness.machine"), "carlier", &["--time-limit", "0"]);

    assert_eq!(output.status.code(), Some(2));
    assert!(text(&output.stderr).contains("not a positive number of seconds"));
}

#[test]
fn subset_dp_prints_the_weighted_tardiness_and_the_placements() {
    let output = solve(&fixture("tardiness.machine"), "subset-dp", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 4\nassignment: 4@0 1@0 0@0\n"
    );
}

#[test]
fn list_and_lpt_print_a_feasible_makespan_with_the_lower_bound() {
    for algorithm in ["list", "lpt"] {
        let output = solve(&fixture("identical-makespan.machine"), algorithm, &["--json"]);

        assert_eq!(output.status.code(), Some(0));
        let record: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(record["solver"]["id"], format!("machine.{algorithm}"));
        assert_eq!(record["status"], "feasible");
        assert_eq!(record["solution"]["cost"], 7);
        assert_eq!(record["bound"], 6);
    }
}

#[test]
fn list_summary_ends_with_the_lower_bound() {
    let output = solve(&fixture("identical-makespan.machine"), "list", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\ncost: 7\nassignment: 0@0 0@1 2@0 2@1 5@0\nlower bound: 6\n"
    );
}

#[test]
fn spt_prints_the_total_completion_and_the_placements() {
    let output = solve(&fixture("identical-completion.machine"), "spt", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 7\nassignment: 1@0 0@0 0@1\n"
    );
}

#[test]
fn assignment_prints_the_total_completion_and_records_the_potentials() {
    let fixture = fixture("unrelated-completion.machine");
    let output = solve(&fixture, "assignment", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 6\nassignment: 0@0 0@1 1@1\n"
    );

    let output = solve(&fixture, "assignment", &["--json"]);
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "machine.assignment");
    assert_eq!(record["witness"]["jobs"].as_array().unwrap().len(), 3);
    assert_eq!(record["witness"]["slots"].as_array().unwrap().len(), 6);
}

fn select(instance: &Path, algorithm: &str, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["machine", "intervals"])
        .arg(instance)
        .args(["--algorithm", algorithm])
        .args(options)
        .output()
        .unwrap()
}

#[test]
fn activity_selection_records_the_stabbing_points_as_the_witness() {
    let output = select(&fixture("activities.intervals"), "activity-selection", &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "machine.activity_selection");
    assert_eq!(record["direction"], "maximise");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["solution"]["cost"], 3);
    assert_eq!(record["solution"]["certificate"], json!([0, 3, 7]));
    assert_eq!(record["witness"], json!([3, 6, 10]));
}

#[test]
fn weighted_intervals_prints_the_total_weight_and_the_selection() {
    let output = select(&fixture("weighted.intervals"), "weighted-intervals", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stdout), "status: Optimal\ncost: 14\nassignment: 1 3 7\n");
}

#[test]
fn weighted_intervals_records_the_weighted_points_as_the_witness() {
    let output = select(&fixture("weighted.intervals"), "weighted-intervals", &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "machine.weighted_intervals");
    assert_eq!(record["solution"]["cost"], 14);
    assert_eq!(record["solution"]["certificate"], json!([1, 3, 7]));
    let points = json!([
        {"time": 3, "weight": 2},
        {"time": 4, "weight": 2},
        {"time": 6, "weight": 7},
        {"time": 10, "weight": 3},
    ]);
    assert_eq!(record["witness"], points);
}

#[test]
fn activity_selection_refuses_a_weighted_instance() {
    let output = select(&fixture("weighted.intervals"), "activity-selection", &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    let error = text(&output.stderr);
    assert!(error.contains("interval 0 has the weight 2"), "{error}");
}

#[test]
fn interval_partitioning_records_the_point_of_maximum_depth_as_the_witness() {
    let output = select(&fixture("activities.intervals"), "interval-partitioning", &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "machine.interval_partitioning");
    assert_eq!(record["direction"], "minimise");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["solution"]["cost"], 4);
    assert_eq!(record["solution"]["certificate"], json!([1, 2, 0, 1, 3, 2, 0, 1]));
    assert_eq!(record["witness"], 3);
}
