//! The adapter through `campion-runner`, on `p min` files with known outcomes.

use std::fs;
use std::path::{Path, PathBuf};

use campion_core::{Limits, Status};
use campion_flow::OptimalFlow;
use campion_flow::runner::{BruteForce, ChinesePostman, NetworkSimplex, Ssp, Unbounded};
use campion_runner::{Adapter, CostValue, RecordedSolution, RunError, run};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

#[test]
fn brute_force_finds_the_optimal_flow() {
    let record = run(&BruteForce, &fixture("tiny.dimacs"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "flow.brute_force");
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(8),
            certificate: vec![3, 3, 1],
        })
    );
}

#[test]
fn brute_force_reports_an_infeasible_network() {
    let record = run(&BruteForce, &fixture("infeasible.dimacs"), Limits::default()).unwrap();

    assert_eq!(record.status, Status::Infeasible);
    assert_eq!(record.solution, None);
}

#[test]
fn brute_force_reports_an_unbounded_network_as_an_error() {
    let error = run(&BruteForce, &fixture("unbounded.dimacs"), Limits::default()).unwrap_err();

    let RunError::Solve { source, .. } = error else {
        panic!("an unbounded network is a failed solve, not {error}")
    };
    assert!(source.downcast_ref::<Unbounded>().is_some());
    assert!(source.to_string().starts_with("unbounded"));
}

#[test]
fn ssp_finds_the_optimal_flow() {
    let record = run(&Ssp::default(), &fixture("tiny.dimacs"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "flow.ssp");
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(8),
            certificate: vec![3, 3, 1],
        })
    );
}

#[test]
fn ssp_reports_an_infeasible_network() {
    let record = run(&Ssp::default(), &fixture("infeasible.dimacs"), Limits::default()).unwrap();

    assert_eq!(record.status, Status::Infeasible);
    assert_eq!(record.solution, None);
}

#[test]
fn ssp_reports_an_unbounded_network_as_an_error() {
    let error = run(&Ssp::default(), &fixture("unbounded.dimacs"), Limits::default()).unwrap_err();

    let RunError::Solve { source, .. } = error else {
        panic!("an unbounded network is a failed solve, not {error}")
    };
    assert!(source.downcast_ref::<Unbounded>().is_some());
}

#[test]
fn network_simplex_finds_the_optimal_flow() {
    let record = run(&NetworkSimplex::default(), &fixture("tiny.dimacs"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "flow.network_simplex");
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(8),
            certificate: vec![3, 3, 1],
        })
    );
}

#[test]
fn network_simplex_reports_an_infeasible_network() {
    let record = run(
        &NetworkSimplex::default(),
        &fixture("infeasible.dimacs"),
        Limits::default(),
    )
    .unwrap();

    assert_eq!(record.status, Status::Infeasible);
    assert_eq!(record.solution, None);
}

#[test]
fn network_simplex_reports_an_unbounded_network_as_an_error() {
    let error = run(
        &NetworkSimplex::default(),
        &fixture("unbounded.dimacs"),
        Limits::default(),
    )
    .unwrap_err();

    let RunError::Solve { source, .. } = error else {
        panic!("an unbounded network is a failed solve, not {error}")
    };
    assert!(source.downcast_ref::<Unbounded>().is_some());
}

#[test]
fn ssp_and_network_simplex_record_a_cost_whose_products_cancel() {
    let expected = Some(RecordedSolution {
        cost: CostValue::Integer(0),
        certificate: vec![10_000_000_000, 10_000_000_000],
    });

    let record = run(&Ssp::default(), &fixture("cancelling.dimacs"), Limits::default()).unwrap();
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(record.solution, expected);

    let record = run(
        &NetworkSimplex::default(),
        &fixture("cancelling.dimacs"),
        Limits::default(),
    )
    .unwrap();
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(record.solution, expected);
}

#[test]
fn chinese_postman_walks_graphs_and_digraphs() {
    for (name, weight) in [("postman-graph.dimacs", 14), ("postman-digraph.dimacs", 11)] {
        let record = run(&ChinesePostman, &fixture(name), Limits::default()).unwrap();

        assert_eq!(record.solver.id, "flow.chinese_postman");
        assert_eq!(record.status, Status::Optimal, "{name}");
        let solution = record.solution.unwrap();
        assert_eq!(solution.cost, CostValue::Integer(weight), "{name}");
        assert_eq!(solution.certificate.len(), 5, "{name}");
    }
}

#[test]
fn chinese_postman_reports_edges_apart_as_infeasible() {
    let record = run(&ChinesePostman, &fixture("postman-apart.dimacs"), Limits::default()).unwrap();

    assert_eq!(record.status, Status::Infeasible);
    assert_eq!(record.solution, None);
}

#[test]
fn chinese_postman_refuses_other_files() {
    let error = run(&ChinesePostman, &fixture("tiny.dimacs"), Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Read { .. }), "{error}");
}

#[test]
fn ssp_and_network_simplex_record_potentials_that_prove_the_optimum_on_request() {
    let path = fixture("tiny.dimacs");
    let network = Ssp::default().read("dimacs", &fs::read(&path).unwrap()).unwrap();
    let records = [
        run(&Ssp::default().record_potentials(true), &path, Limits::default()).unwrap(),
        run(
            &NetworkSimplex::default().record_potentials(true),
            &path,
            Limits::default(),
        )
        .unwrap(),
    ];

    for record in records {
        let id = &record.solver.id;
        assert_eq!(record.solver.configuration["record_potentials"], "true", "{id}");
        let optimal = OptimalFlow {
            flows: record.solution.unwrap().certificate,
            potentials: record.witness.flatten().unwrap(),
        };
        assert_eq!(network.check_optimal(&optimal), Ok(8), "{id}");
    }
}

#[test]
fn ssp_and_network_simplex_records_leave_out_the_potentials_by_default() {
    let path = fixture("tiny.dimacs");
    let records = [
        run(&Ssp::default(), &path, Limits::default()).unwrap(),
        run(&NetworkSimplex::default(), &path, Limits::default()).unwrap(),
    ];

    for record in records {
        let id = &record.solver.id;
        assert!(record.solver.configuration.is_empty(), "{id}");
        assert_eq!(record.witness.flatten(), None, "{id}");
    }
}
