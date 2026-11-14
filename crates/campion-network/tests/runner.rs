//! The adapters through `campion-runner`, on files with hand-computed diameters.
//!
//! `cycle-with-pendant.txt` is a six-cycle with a pendant node, of diameter 4 between
//! nodes 1 and 6. `multigraph-path.dimacs` is a path of four nodes with weights, a
//! parallel edge and a self-loop, of diameter 3 from node 3 to node 0, counting from
//! zero.

use std::path::{Path, PathBuf};

use campion_core::{Limits, Status};
use campion_network::runner::{BruteForce, Ifub};
use campion_runner::{Adapter, CostValue, RunError, run};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/{name}"))
}

/// Returns the recorded cost and certificate of an optimal run of `adapter` on `name`.
fn solved<A: Adapter>(adapter: &A, name: &str) -> (CostValue, A::Assignment) {
    let record = run(adapter, &fixture(name), Limits::default()).unwrap();
    assert_eq!(record.status, Status::Optimal);
    let solution = record.solution.unwrap();
    (solution.cost, solution.certificate)
}

/// Returns the error that refused a run of `adapter` on `name`.
fn refusal<A: Adapter>(adapter: &A, name: &str) -> RunError {
    match run(adapter, &fixture(name), Limits::default()) {
        Ok(record) => panic!("{name} solved with status {:?}", record.status),
        Err(error) => error,
    }
}

#[test]
fn ifub_records_the_diameter_and_its_witness() {
    assert_eq!(
        solved(&Ifub, "cycle-with-pendant.txt"),
        (CostValue::Integer(4), vec![1, 6])
    );
    assert_eq!(
        solved(&Ifub, "multigraph-path.dimacs"),
        (CostValue::Integer(3), vec![3, 0])
    );
    assert_eq!(Ifub.solver().id, "network.diameter");
}

#[test]
fn the_oracle_agrees_and_records_every_distance() {
    for name in ["cycle-with-pendant.txt", "multigraph-path.dimacs"] {
        let (cost, _) = solved(&Ifub, name);
        assert_eq!(solved(&BruteForce, name).0, cost, "{name}");
    }
    let (_, matrix) = solved(&BruteForce, "multigraph-path.dimacs");
    assert_eq!(matrix, [0, 1, 2, 3, 1, 0, 1, 2, 2, 1, 0, 1, 3, 2, 1, 0]);
    assert_eq!(BruteForce.solver().id, "network.brute_force");
}

#[test]
fn a_graph_without_a_diameter_fails_the_solve() {
    for name in ["disconnected.txt", "empty.dimacs"] {
        assert!(matches!(refusal(&Ifub, name), RunError::Solve { .. }), "{name}");
        assert!(matches!(refusal(&BruteForce, name), RunError::Solve { .. }), "{name}");
    }
}
