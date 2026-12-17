//! Tier 2: VeriPB checks the proofs of `campion_clique::proof::solve`.
//!
//! It must accept the proofs of the two-triangles fixture, of graphs that the initial
//! colouring settles, of generated graphs at several sizes and densities, and of solves
//! that a node limit stops, which prove the initial colouring's bound. It must reject a
//! proof whose colour-bound step leaves out a colour class.
//!
//! The tests are ignored, so ordinary test runs do not need VeriPB. `just veripb`
//! installs the pinned VeriPB and runs them.

use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use campion_clique::generators::gnp;
use campion_clique::runner::MaxClique;
use campion_clique::{Instance, Problem, max_clique, proof};
use campion_core::{Limits, Outcome};
use campion_graph::Graph;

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

/// Writes the model and the proof of solving `graph` under `limits` to `directory`, as
/// `{name}.opb` and `{name}.pbp`, and returns their paths.
fn write_proof(directory: &Path, name: &str, graph: &Graph, limits: Limits) -> (PathBuf, PathBuf) {
    let model = directory.join(format!("{name}.opb"));
    let proof = model.with_extension("pbp");
    let opb = BufWriter::new(File::create(&model).unwrap());
    let log = BufWriter::new(File::create(&proof).unwrap());
    proof::solve(&Instance::new(graph, Problem::MaxClique), limits, opb, log).unwrap();
    (model, proof)
}

fn run_veripb(model: &Path, proof: &Path) -> Output {
    Command::new(veripb()).arg(model).arg(proof).output().unwrap()
}

/// Asserts that VeriPB accepts the proof of solving `graph` under `limits`.
fn assert_accepted(directory: &Path, name: &str, graph: &Graph, limits: Limits) {
    let (model, proof) = write_proof(directory, name, graph, limits);
    let output = run_veripb(&model, &proof);
    assert!(output.status.success(), "{name}: {}", describe(&output));
}

fn two_triangles() -> Graph {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/two-triangles.dimacs");
    campion_runner::read(&MaxClique, &path).unwrap()
}

#[test]
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_accepts_the_proofs_of_finished_solves() {
    let directory = directory("veripb-finished");
    let mut graphs = vec![
        ("two-triangles".to_owned(), two_triangles()),
        ("no-nodes".to_owned(), gnp(0, 0, 1).unwrap()),
        ("edgeless".to_owned(), gnp(5, 0, 1).unwrap()),
        ("complete".to_owned(), gnp(6, 100, 1).unwrap()),
    ];
    for nodes in [8, 16, 30, 50] {
        for edge_percent in [10, 30, 50, 70, 90] {
            for seed in 0..2 {
                let graph = gnp(nodes, edge_percent, u64::from(nodes * 1000 + edge_percent) + seed).unwrap();
                graphs.push((format!("gnp-{nodes}-{edge_percent}-{seed}"), graph));
            }
        }
    }
    for (name, graph) in graphs {
        assert_accepted(&directory, &name, &graph, Limits::default());
    }
}

#[test]
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_accepts_the_proofs_of_stopped_solves() {
    let directory = directory("veripb-stopped");
    let graph = gnp(80, 80, 5).unwrap();
    for nodes in [1, 10, 100, 1000] {
        let limits = Limits {
            nodes: Some(nodes),
            ..Limits::default()
        };
        let report = max_clique::solve(&graph, limits);
        let Outcome::Feasible {
            solution: clique,
            bound: Some(bound),
        } = &report.outcome
        else {
            panic!("the node limit stops the solve: {:?}", report.outcome);
        };
        assert!(clique.cost() < bound.value && bound.value < i64::from(graph.node_count()));

        let (model, proof) = write_proof(&directory, &format!("gnp-80-80-5-limit-{nodes}"), &graph, limits);
        let output = run_veripb(&model, &proof);

        let explanation = describe(&output);
        assert!(output.status.success(), "limit {nodes}: {explanation}");
        let verified = format!("VERIFIED BOUNDS -{} <= obj <= -{}", bound.value, clique.cost());
        assert!(explanation.contains(&verified), "limit {nodes}: {explanation}");
    }
}

/// Returns the `pol` line without its last term, the at-most-one of the last colour
/// class, if that class has at least three nodes, whose derivation divides.
fn without_large_last_class(line: &str) -> Option<String> {
    let tokens: Vec<&str> = line.strip_prefix("pol ")?.strip_suffix(" ;")?.split(' ').collect();
    let (&last, rest) = tokens.split_last()?;
    if last != "+" {
        return None;
    }
    // Walk back over the reverse Polish notation until the last term is complete.
    let mut missing = 1;
    let mut start = rest.len();
    while missing > 0 {
        start -= 1;
        match rest[start] {
            "+" | "*" | "d" => missing += 1,
            "s" => {}
            _ => missing -= 1,
        }
    }
    rest[start..]
        .contains(&"d")
        .then(|| format!("pol {} ;", rest[..start].join(" ")))
}

#[test]
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_rejects_a_colour_bound_without_a_class() {
    let directory = directory("veripb-tampered");
    let graph = gnp(30, 70, 3).unwrap();
    let (model, proof) = write_proof(&directory, "gnp-30-70-3", &graph, Limits::default());
    let accepted = run_veripb(&model, &proof);
    assert!(accepted.status.success(), "{}", describe(&accepted));

    let text = fs::read_to_string(&proof).unwrap();
    let mut is_tampered = false;
    let tampered: Vec<String> = text
        .lines()
        .map(|line| match without_large_last_class(line) {
            Some(weaker) if !is_tampered => {
                is_tampered = true;
                weaker
            }
            _ => line.to_owned(),
        })
        .collect();
    assert!(is_tampered, "the proof has no prune with a class of three nodes");
    fs::write(&proof, tampered.join("\n") + "\n").unwrap();

    let refused = run_veripb(&model, &proof);
    let explanation = describe(&refused);
    assert!(!refused.status.success(), "VeriPB accepted the tampered proof");
    // A malformed proof fails too, so only a verification error counts.
    assert!(explanation.contains("Verification error"), "{explanation}");
}
