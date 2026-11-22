//! The adapters through `campion-runner`, on files with hand-computed diameters.
//!
//! `cycle-with-pendant.txt` is a six-cycle with a pendant node, of diameter 4 between
//! nodes 1 and 6. `multigraph-path.dimacs` is a path of four nodes with weights, a
//! parallel edge and a self-loop, of diameter 3 from node 3 to node 0, counting from
//! zero. `linked-pages.dimacs` is a `p sp` digraph of five pages with a self-loop, a
//! doubled link and a page without out-links. `star.txt` is a star with centre 0 and
//! three leaves.

use std::path::{Path, PathBuf};

use campion_core::{Limits, Status};
use campion_graph::{Digraph, Graph, NodeId};
use campion_network::eigenvector::{self, EigenvectorOptions};
use campion_network::hits::{self, HitsOptions};
use campion_network::katz::{self, KatzOptions};
use campion_network::pagerank::{self, Dangling, PageRankOptions};
use campion_network::runner::{
    BruteForce, HitsIteration, Ifub, KatzIteration, LinkFile, PowerIteration, ShiftedPowerIteration,
};
use campion_runner::{Adapter, CostValue, RunError, read, run};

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

#[test]
fn power_iteration_records_the_iterations_and_the_scores() {
    let adapter = PowerIteration {
        alpha: 0.5,
        dangling: Dangling::Uniform,
        personalised: Vec::new(),
    };
    let (cost, certificate) = solved(&adapter, "linked-pages.dimacs");

    let digraph = Digraph::from_edges(5, &[0, 1, 2, 2, 0, 0, 3, 1], &[1, 2, 0, 2, 3, 3, 1, 4]).unwrap();
    let options = PageRankOptions {
        alpha: 0.5,
        dangling: Dangling::Uniform,
        ..PageRankOptions::default()
    };
    let found = pagerank::solve((&digraph).into(), &options).unwrap();
    assert_eq!(cost, CostValue::Integer(found.iterations as i64));
    assert_eq!(certificate.scores, found.scores);
    assert_eq!((certificate.residual, certificate.converged), (found.residual, true));
    assert_eq!(adapter.solver().id, "network.pagerank");
}

#[test]
fn power_iteration_reads_a_p_sp_file_as_a_digraph_and_other_layouts_as_graphs() {
    let adapter = PowerIteration::default();

    assert!(matches!(
        read(&adapter, &fixture("linked-pages.dimacs")),
        Ok(LinkFile::Digraph(_))
    ));
    assert!(matches!(
        read(&adapter, &fixture("cycle-with-pendant.txt")),
        Ok(LinkFile::Graph(_))
    ));
}

#[test]
fn power_iteration_jumps_to_the_personalised_nodes() {
    let adapter = PowerIteration {
        personalised: vec![NodeId::new(4)],
        ..PowerIteration::default()
    };
    let (_, certificate) = solved(&adapter, "linked-pages.dimacs");
    // Page 4, counted from zero, links nowhere, so every jump and its own score return to it.
    let largest = (0..5).max_by(|&first, &second| certificate.scores[first].total_cmp(&certificate.scores[second]));
    assert_eq!(largest, Some(4));

    let outside = PowerIteration {
        personalised: vec![NodeId::new(5)],
        ..PowerIteration::default()
    };
    assert!(matches!(
        refusal(&outside, "linked-pages.dimacs"),
        RunError::Solve { .. }
    ));
}

#[test]
fn shifted_power_iteration_records_the_iterations_and_the_centrality() {
    let (cost, certificate) = solved(&ShiftedPowerIteration, "star.txt");

    let star = Graph::from_edges(4, &[0, 0, 0], &[1, 2, 3]).unwrap();
    let found = eigenvector::solve((&star).into(), &EigenvectorOptions::default()).unwrap();
    assert_eq!(cost, CostValue::Integer(found.iterations as i64));
    assert_eq!(certificate.scores, found.scores);
    assert_eq!(
        (certificate.eigenvalue, certificate.residual, certificate.converged),
        (found.eigenvalue, found.residual, true)
    );
    assert_eq!(ShiftedPowerIteration.solver().id, "network.eigenvector");
}

#[test]
fn a_graph_without_an_eigenvector_centrality_fails_the_solve() {
    for name in ["disconnected.txt", "empty.dimacs", "linked-pages.dimacs"] {
        assert!(
            matches!(refusal(&ShiftedPowerIteration, name), RunError::Solve { .. }),
            "{name}"
        );
    }
}

#[test]
fn katz_iteration_records_the_iterations_and_the_centrality() {
    let adapter = KatzIteration { alpha: 0.2, beta: 2.0 };
    let (cost, certificate) = solved(&adapter, "linked-pages.dimacs");

    let digraph = Digraph::from_edges(5, &[0, 1, 2, 2, 0, 0, 3, 1], &[1, 2, 0, 2, 3, 3, 1, 4]).unwrap();
    let options = KatzOptions {
        alpha: 0.2,
        beta: 2.0,
        ..KatzOptions::default()
    };
    let found = katz::solve((&digraph).into(), &options).unwrap();
    assert_eq!(cost, CostValue::Integer(found.iterations as i64));
    assert_eq!(certificate.scores, found.scores);
    assert_eq!(
        (certificate.residual, certificate.error_bound),
        (found.residual, found.error_bound)
    );
    let solver = adapter.solver();
    assert_eq!(solver.id, "network.katz");
    assert_eq!(
        (
            solver.configuration["alpha"].as_str(),
            solver.configuration["beta"].as_str()
        ),
        ("0.2", "2")
    );
}

#[test]
fn a_katz_iteration_that_does_not_converge_fails_the_solve() {
    // The star's largest eigenvalue is √3, so α = 0.6 is above its reciprocal.
    let adapter = KatzIteration {
        alpha: 0.6,
        ..KatzIteration::default()
    };
    assert!(matches!(refusal(&adapter, "star.txt"), RunError::Solve { .. }));
}

#[test]
fn hits_iteration_records_the_iterations_and_the_scores() {
    let (cost, certificate) = solved(&HitsIteration, "linked-pages.dimacs");

    let digraph = Digraph::from_edges(5, &[0, 1, 2, 2, 0, 0, 3, 1], &[1, 2, 0, 2, 3, 3, 1, 4]).unwrap();
    let found = hits::solve((&digraph).into(), &HitsOptions::default()).unwrap();
    assert_eq!(cost, CostValue::Integer(found.iterations as i64));
    assert_eq!(
        (certificate.hubs, certificate.authorities),
        (found.hubs, found.authorities)
    );
    assert_eq!(
        (
            certificate.eigenvalue,
            certificate.hub_residual,
            certificate.authority_residual
        ),
        (found.eigenvalue, found.hub_residual, found.authority_residual)
    );
    assert_eq!(HitsIteration.solver().id, "network.hits");
}

#[test]
fn a_graph_without_unique_hubs_and_authorities_fails_the_solve() {
    // The star is bipartite, so its centre and its leaves tie.
    assert!(matches!(refusal(&HitsIteration, "star.txt"), RunError::Solve { .. }));
}
