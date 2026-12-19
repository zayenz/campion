//! Tier 2: VeriPB checks the proofs of
//! `campion_machine_scheduling::weighted_intervals::proof::solve`.
//!
//! It must accept the proofs of hand-made instances, including equal ends,
//! touching intervals and weights of 0, and of generated instances at several
//! sizes. It must reject a proof whose solution claims more weight than the
//! optimum.
//!
//! The tests are ignored, so ordinary test runs do not need VeriPB.
//! `just veripb` installs the pinned VeriPB and runs them.

use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use campion_machine_scheduling::generators::{IntervalParameters, generate_intervals};
use campion_machine_scheduling::intervals::{Interval, IntervalInstance};
use campion_machine_scheduling::weighted_intervals::{WeightedSelection, proof};

fn veripb() -> PathBuf {
    PathBuf::from(std::env::var_os("VERIPB").expect("VERIPB must name the VeriPB binary; run `just veripb`"))
}

/// Returns a fresh directory for one test's files.
fn directory(test: &str) -> PathBuf {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    fs::create_dir_all(&directory).unwrap();
    directory
}

fn describe(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

/// Writes the model and the proof of solving `instance` to `directory`, as
/// `{name}.opb` and `{name}.pbp`, and returns their paths and the selection.
fn write_proof(directory: &Path, name: &str, instance: &IntervalInstance) -> (PathBuf, PathBuf, WeightedSelection) {
    let model = directory.join(format!("{name}.opb"));
    let proof = model.with_extension("pbp");
    let opb = BufWriter::new(File::create(&model).unwrap());
    let log = BufWriter::new(File::create(&proof).unwrap());
    let selection = proof::solve(instance, opb, log).unwrap();
    (model, proof, selection)
}

fn run_veripb(model: &Path, proof: &Path) -> Output {
    Command::new(veripb()).arg(model).arg(proof).output().unwrap()
}

fn instance(intervals: &[(i64, i64, i64)]) -> IntervalInstance {
    let intervals = intervals
        .iter()
        .map(|&(start, end, weight)| Interval { start, end, weight })
        .collect();
    IntervalInstance::new(intervals).unwrap()
}

fn generated(intervals: usize, max_start: u32, max_length: u32, seed: u64) -> IntervalInstance {
    let parameters = IntervalParameters {
        intervals,
        max_start,
        max_length,
        max_weight: Some(20),
    };
    generate_intervals(&parameters, seed).unwrap()
}

#[test]
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_accepts_the_proofs_of_optimal_selections() {
    let directory = directory("veripb-accepted");
    let mut instances = vec![
        ("empty".to_owned(), instance(&[])),
        ("one".to_owned(), instance(&[(2, 5, 3)])),
        ("weightless".to_owned(), instance(&[(0, 4, 0), (1, 3, 0), (4, 6, 0)])),
        (
            "touching".to_owned(),
            instance(&[(0, 3, 2), (3, 5, 2), (5, 9, 1), (1, 9, 4)]),
        ),
        (
            "equal-ends".to_owned(),
            instance(&[(0, 5, 3), (2, 5, 3), (4, 5, 1), (5, 7, 2), (3, 7, 6)]),
        ),
        (
            "nested".to_owned(),
            instance(&[(0, 10, 5), (1, 2, 2), (3, 4, 2), (5, 6, 0), (7, 9, 2)]),
        ),
    ];
    // Starts up to a quarter of the count with short lengths give many equal
    // ends and touching intervals; wider starts give longer chains.
    for intervals in [5, 20, 60, 150] {
        let crowded = (intervals as u32 / 4).max(1);
        for seed in 0..3 {
            instances.push((
                format!("crowded-{intervals}-{seed}"),
                generated(intervals, crowded, 3, seed),
            ));
            instances.push((
                format!("spread-{intervals}-{seed}"),
                generated(intervals, intervals as u32 * 2, 12, seed + 100),
            ));
        }
    }
    for (name, instance) in instances {
        let (model, proof, selection) = write_proof(&directory, &name, &instance);
        let output = run_veripb(&model, &proof);
        let explanation = describe(&output);
        assert!(output.status.success(), "{name}: {explanation}");
        let verified = format!("VERIFIED BOUNDS {0} <= obj <= {0}", -selection.value);
        assert!(explanation.contains(&verified), "{name}: {explanation}");
    }
}

#[test]
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_rejects_a_selection_above_the_optimum() {
    let directory = directory("veripb-above-optimum");
    let instance = generated(30, 7, 3, 4);
    let (model, proof, selection) = write_proof(&directory, "crowded-30-4", &instance);
    let accepted = run_veripb(&model, &proof);
    assert!(accepted.status.success(), "{}", describe(&accepted));

    // Claim the optimum plus an interval left out of it, which overlaps one of
    // the selection, as every left-out interval of positive weight does.
    let extra = (0..instance.interval_count())
        .find(|&index| {
            instance.intervals()[index].weight > 0 && !selection.intervals.iter().any(|id| id.index() == index)
        })
        .expect("the instance has an interval of positive weight outside the optimum");
    let claimed = selection.value + instance.intervals()[extra].weight;
    let literals: Vec<String> = (0..instance.interval_count())
        .map(|index| {
            let is_claimed = index == extra || selection.intervals.iter().any(|id| id.index() == index);
            if is_claimed {
                format!("x{index}")
            } else {
                format!("~x{index}")
            }
        })
        .collect();
    let text = fs::read_to_string(&proof).unwrap();
    let tampered: String = text
        .lines()
        .map(|line| {
            if line.starts_with("soli ") {
                format!("soli {} : -{claimed} ;\n", literals.join(" "))
            } else if let Some(bounds) = line.strip_prefix("conclusion BOUNDS ") {
                // `-v : hint -v ;` becomes `-claimed : hint -claimed ;`.
                let hint = bounds.split(' ').nth(2).unwrap();
                format!("conclusion BOUNDS -{claimed} : {hint} -{claimed} ;\n")
            } else {
                format!("{line}\n")
            }
        })
        .collect();
    fs::write(&proof, tampered).unwrap();

    let refused = run_veripb(&model, &proof);
    let explanation = describe(&refused);
    assert!(
        !refused.status.success(),
        "VeriPB accepted a selection above the optimum"
    );
    // A malformed proof fails too, so only a verification error counts.
    assert!(explanation.contains("Verification error"), "{explanation}");
}
