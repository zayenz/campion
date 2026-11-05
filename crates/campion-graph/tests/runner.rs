//! The spanning forest adapters through `campion-runner`, on a `p edge` file with
//! a hand-computed optimum: edges 1 and 3 join nodes 0, 1 and 3 for a weight of -2,
//! and node 2 has only a self-loop.

use std::path::{Path, PathBuf};

use campion_core::{Limits, Solution, SolutionChecker, Status};
use campion_graph::EdgeId;
use campion_graph::formats::edge;
use campion_graph::runner::{BruteForce, FilterKruskal, Kruskal, Prim};
use campion_graph::spanning::Instance;
use campion_runner::{Adapter, CostValue, RecordedSolution, RunRecord, run};

const COST: i64 = -2;
const BYTES: &[u8] = include_bytes!("fixtures/tiny-edge.dimacs");

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny-edge.dimacs")
}

fn assert_finds_the_known_optimum(record: &RunRecord<Vec<usize>>, solver: &str) {
    assert_eq!(record.solver.id, solver);
    assert_eq!(record.instance.format, "dimacs");
    assert_eq!(record.costs.digits, 0);
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(record.lower_bound, Some(CostValue::Integer(COST)));
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(COST),
            certificate: vec![1, 3],
        })
    );
}

#[test]
fn every_adapter_finds_the_known_optimum() {
    let kruskal = run(&Kruskal, &fixture(), Limits::default()).unwrap();
    assert_finds_the_known_optimum(&kruskal, "graph.kruskal");

    let filter_kruskal = run(&FilterKruskal, &fixture(), Limits::default()).unwrap();
    assert_finds_the_known_optimum(&filter_kruskal, "graph.filter_kruskal");

    let prim = run(&Prim, &fixture(), Limits::default()).unwrap();
    assert_finds_the_known_optimum(&prim, "graph.prim");

    let brute_force = run(&BruteForce, &fixture(), Limits::default()).unwrap();
    assert_finds_the_known_optimum(&brute_force, "graph.brute_force");
}

#[test]
fn the_checker_accepts_the_certificate() {
    let record = run(&Kruskal, &fixture(), Limits::default()).unwrap();
    let read = edge::read(BYTES).unwrap();
    let instance = Instance::new(&read.graph, &read.weights).unwrap();

    let ids = record.solution.unwrap().certificate;
    let edges = ids.into_iter().map(|id| EdgeId::new(id as u32)).collect();

    assert_eq!(instance.check(&Solution::new(edges, COST).unwrap()), Ok(()));
}

#[test]
fn reading_ignores_the_format() {
    let expected = edge::read(BYTES).unwrap();

    assert_eq!(Kruskal.read("anything", BYTES).unwrap(), expected);
    assert_eq!(FilterKruskal.read("anything", BYTES).unwrap(), expected);
    assert_eq!(Prim.read("anything", BYTES).unwrap(), expected);
    assert_eq!(BruteForce.read("anything", BYTES).unwrap(), expected);
}
