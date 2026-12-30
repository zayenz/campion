//! Runs `campion pbqp convert` and reads what it writes.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use campion_core::{Lex, SolutionChecker};
use campion_pbqp::formats::{cfn, pbqp, wcsp};
use campion_pbqp::proof::write_opb;
use campion_pbqp::{Instance, NodeId};

const ERROR_EXIT: i32 = 1;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../campion-pbqp/tests/fixtures")
        .join(name)
}

fn output(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(name)
}

fn convert(instance: &Path, output: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["pbqp", "convert"])
        .arg(instance)
        .arg(output)
        .output()
        .unwrap()
}

fn convert_as(cost_type: &str, instance: &Path, output: &Path) -> Output {
    convert_with(&["--cost-type", cost_type], instance, output)
}

fn convert_with(options: &[&str], instance: &Path, output: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["pbqp", "convert"])
        .args(options)
        .arg(instance)
        .arg(output)
        .output()
        .unwrap()
}

fn read(path: &Path) -> Instance<i64> {
    let bytes = std::fs::read(path).unwrap();
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("cfn") => cfn::read(&bytes).unwrap(),
        Some("wcsp") => wcsp::read(&bytes).unwrap(),
        Some("pbqp") => pbqp::read(&bytes).unwrap(),
        other => panic!("no reader for {other:?}"),
    }
}

/// Returns every assignment of the instance.
fn assignments(instance: &Instance<i64>) -> Vec<Vec<usize>> {
    (0..instance.node_count()).fold(vec![vec![]], |partial, node| {
        let options = instance.domain_size(NodeId::new(node));
        partial
            .into_iter()
            .flat_map(|prefix| (0..options).map(move |option| [prefix.clone(), vec![option]].concat()))
            .collect()
    })
}

/// Asserts that every assignment has the same real cost in both instances, or
/// is infeasible in both.
fn assert_same_costs(original: &Instance<i64>, written: &Instance<i64>) {
    assert!(written.digits() >= original.digits());
    let scale = 10_i64.pow(written.digits() - original.digits());
    let all = assignments(original);
    assert!(all.len() > 1);
    for assignment in all {
        let expected = original.recompute_cost(&assignment).ok().map(|cost| cost * scale);
        assert_eq!(written.recompute_cost(&assignment).ok(), expected, "{assignment:?}");
    }
}

#[test]
fn writes_each_format_with_the_same_costs() {
    let cases = [
        ("tiny.wcsp", "tiny-wcsp.cfn"),
        ("tiny.wcsp", "tiny-wcsp.wcsp"),
        ("tiny.wcsp", "tiny-wcsp.pbqp"),
        ("tiny.cfn", "tiny-cfn.cfn"),
        ("tiny.pbqp.gz", "tiny-pbqp.cfn"),
        ("tiny-papa.json", "tiny-papa.cfn"),
        ("tiny.uai", "tiny-uai.cfn"),
        ("tiny.h5", "tiny-h5.cfn"),
        ("tiny.dat", "tiny-dat.cfn"),
    ];
    for (source, target) in cases {
        let (source, target) = (fixture(source), output(target));
        let result = convert(&source, &target);

        assert_eq!(
            result.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert!(result.stdout.is_empty());
        let original = campion_runner::read(&campion_pbqp::runner::BruteForce::<i64>::default(), &source).unwrap();
        assert_same_costs(&original, &read(&target));
    }
}

#[test]
fn writes_the_opb_encoding_of_every_format_it_reads() {
    let sources = [
        "tiny.wcsp",
        "tiny.cfn",
        "tiny.pbqp.gz",
        "tiny-papa.json",
        "tiny.uai",
        "tiny.h5",
        "tiny.pbqpgraph",
        "tiny.dat",
    ];
    for source in sources {
        let (source, target) = (fixture(source), output(&format!("{source}.opb")));
        let result = convert(&source, &target);

        assert_eq!(
            result.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert!(result.stdout.is_empty());
        let original = campion_runner::read(&campion_pbqp::runner::BruteForce::<i64>::default(), &source).unwrap();
        let mut expected = Vec::new();
        write_opb(&original, &mut expected).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), expected, "{}", source.display());
    }
}

#[test]
fn a_format_that_cannot_hold_the_instance_reports_the_writer_error() {
    let target = output("refused.wcsp");
    let _ = std::fs::remove_file(&target);

    // tiny.cfn has negative costs and a decimal scale, neither of which .wcsp holds.
    let result = convert(&fixture("tiny.cfn"), &target);

    assert_eq!(result.status.code(), Some(ERROR_EXIT));
    let error = String::from_utf8_lossy(&result.stderr);
    assert!(error.starts_with("error: cannot write"), "{error}");
    assert!(
        error.contains("a .wcsp file cannot record a scale of 6 digits"),
        "{error}"
    );
    assert!(!target.exists());
}

#[test]
fn the_i128_cost_type_converts_costs_beyond_i64() {
    let target = output("beyond-i64.pbqp");
    let result = convert_as("i128", &fixture("beyond-i64.pbqp"), &target);

    assert_eq!(
        result.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let original: Instance<i128> = pbqp::read(&std::fs::read(fixture("beyond-i64.pbqp")).unwrap()).unwrap();
    let written: Instance<i128> = pbqp::read(&std::fs::read(&target).unwrap()).unwrap();
    assert_eq!(
        original.recompute_cost(&vec![0, 0]),
        written.recompute_cost(&vec![0, 0])
    );
    assert_eq!(written.recompute_cost(&vec![1, 1]), Ok(20_000_000_000_000_000_006));
}

#[test]
fn the_i128_cost_type_writes_the_opb_encoding() {
    let target = output("beyond-i64.opb");
    let result = convert_as("i128", &fixture("beyond-i64.pbqp"), &target);

    assert_eq!(
        result.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let original: Instance<i128> = pbqp::read(&std::fs::read(fixture("beyond-i64.pbqp")).unwrap()).unwrap();
    let mut expected = Vec::new();
    write_opb(&original, &mut expected).unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), expected);
}

#[test]
fn an_unknown_output_format_is_an_error() {
    let result = convert(&fixture("tiny.pbqp"), &output("tiny.txt"));

    assert_eq!(result.status.code(), Some(ERROR_EXIT));
    let error = String::from_utf8_lossy(&result.stderr);
    assert!(
        error.contains("the output must end in .cfn, .wcsp, .pbqp or .opb"),
        "{error}"
    );
}

fn lex_instance() -> Instance<Lex<4>> {
    pbqp::read(&std::fs::read(fixture("lex.pbqp")).unwrap()).unwrap()
}

#[test]
fn lexicographic_costs_convert_to_pbqp_at_their_own_width() {
    let target = output("lex.pbqp");
    let result = convert_as("lex", &fixture("lex.pbqp"), &target);

    assert_eq!(
        result.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let written = std::fs::read_to_string(&target).unwrap();
    assert!(written.starts_with("pbqp 1\ncost lex 3\n"), "{written}");
    let written: Instance<Lex<4>> = pbqp::read(written.as_bytes()).unwrap();
    assert_eq!(written, lex_instance());
}

#[test]
fn more_than_eight_lexicographic_components_do_not_convert() {
    let target = output("nine-priorities.pbqp");
    let _ = std::fs::remove_file(&target);
    let instance = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/nine-priorities.pbqp");

    let result = convert_as("lex", &instance, &target);

    assert_eq!(result.status.code(), Some(ERROR_EXIT));
    let error = String::from_utf8_lossy(&result.stderr);
    assert!(error.contains("more than 8 components"), "{error}");
    assert!(!target.exists());
}

#[test]
fn lexicographic_costs_need_fold_for_another_format() {
    for name in ["lex.wcsp", "lex.cfn", "lex.opb"] {
        let target = output(name);
        let _ = std::fs::remove_file(&target);

        let result = convert_as("lex", &fixture("lex.pbqp"), &target);

        assert_eq!(result.status.code(), Some(ERROR_EXIT));
        let error = String::from_utf8_lossy(&result.stderr);
        let extension = name.trim_start_matches("lex");
        assert!(
            error.contains(&format!("lexicographic costs need --fold to be written as {extension}")),
            "{error}"
        );
        assert!(!target.exists());
    }
}

#[test]
fn fold_writes_the_folded_costs_in_any_format() {
    let folded = campion_pbqp::lex::fold(&lex_instance()).unwrap();
    for name in ["lex-folded.pbqp", "lex-folded.cfn"] {
        let target = output(name);
        let result = convert_with(&["--cost-type", "lex", "--fold"], &fixture("lex.pbqp"), &target);

        assert_eq!(
            result.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let mut expected = Vec::new();
        match name.ends_with(".cfn") {
            true => cfn::write(&folded, &mut expected).unwrap(),
            false => pbqp::write(&folded, &mut expected).unwrap(),
        }
        assert_eq!(std::fs::read(&target).unwrap(), expected, "{name}");
        // The weights are 72, 12 and 1, so the optimum 0,0,7 folds to 7.
        let written = read(&target);
        let scale = 10_i64.pow(written.digits());
        assert_eq!(written.recompute_cost(&vec![1, 0, 1]), Ok(7 * scale), "{name}");
    }
}

#[test]
fn fold_applies_only_to_lexicographic_costs() {
    let result = convert_with(&["--fold"], &fixture("tiny.pbqp"), &output("tiny-folded.pbqp"));

    assert_eq!(result.status.code(), Some(2));
    let error = String::from_utf8_lossy(&result.stderr);
    assert!(error.contains("--fold applies only to --cost-type lex"), "{error}");
}
