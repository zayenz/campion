//! The adapters through `campion-runner`, on a `p sp` file with hand-computed distances.
//!
//! In `tiny-sp.dimacs` the first node reaches node 2 directly, and node 3 more cheaply
//! through node 2 and the lighter of two parallel arcs, so its distances are 0, 2, 3 and
//! infinity, which sum to 5. From node 3, the zero arc back to the first node gives 0, 2,
//! 0 and infinity, which sum to 2.

use std::path::{Path, PathBuf};

use campion_core::{Limits, Status};
use campion_graph::NodeId;
use campion_graph::formats::sp;
use campion_path_search::runner::{BruteForce, Dijkstra};
use campion_runner::{Adapter, CostValue, RecordedSolution, run};

const BYTES: &[u8] = include_bytes!("fixtures/tiny-sp.dimacs");

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny-sp.dimacs")
}

fn solution(distances: [Option<i64>; 4], cost: i64) -> Option<RecordedSolution<Vec<CostValue>>> {
    let certificate = distances
        .into_iter()
        .map(|distance| distance.map_or(CostValue::Infinite, CostValue::Integer))
        .collect();
    Some(RecordedSolution {
        cost: CostValue::Integer(cost),
        certificate,
    })
}

#[test]
fn both_adapters_find_the_known_distances() {
    let dijkstra = run(&Dijkstra::default(), &fixture(), Limits::default()).unwrap();
    let brute_force = run(&BruteForce::default(), &fixture(), Limits::default()).unwrap();

    for (record, id) in [
        (&dijkstra, "path-search.dijkstra"),
        (&brute_force, "path-search.brute_force"),
    ] {
        assert_eq!(record.solver.id, id);
        assert_eq!(record.solver.configuration["source"], "1");
        assert_eq!(record.costs.digits, 0);
        assert_eq!(record.status, Status::Optimal);
        assert_eq!(record.lower_bound, Some(CostValue::Integer(5)));
        assert_eq!(record.statistics.nodes, 0);
        assert_eq!(record.solution, solution([Some(0), Some(2), Some(3), None], 5));
    }
}

#[test]
fn the_source_counts_from_one_in_the_configuration() {
    let source = NodeId::new(2);
    let dijkstra = run(&Dijkstra { source }, &fixture(), Limits::default()).unwrap();
    let brute_force = run(&BruteForce { source }, &fixture(), Limits::default()).unwrap();

    for record in [dijkstra, brute_force] {
        assert_eq!(record.solver.configuration["source"], "3");
        assert_eq!(record.solution, solution([Some(0), Some(2), Some(0), None], 2));
    }
}

#[test]
fn reading_ignores_the_format() {
    let expected = sp::read(BYTES).unwrap();
    for format in ["dimacs", "sp", "txt"] {
        assert_eq!(Dijkstra::default().read(format, BYTES).unwrap(), expected);
        assert_eq!(BruteForce::default().read(format, BYTES).unwrap(), expected);
    }
}
