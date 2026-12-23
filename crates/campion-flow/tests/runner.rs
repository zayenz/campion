//! The adapter through `campion-runner`, on `p min` files with known outcomes.

use std::fs;
use std::path::{Path, PathBuf};

use campion_core::{Limits, Status};
use campion_flow::runner::{BruteForce, ChinesePostman, INFEASIBLE_CUT, NetworkSimplex, Ssp, UNBOUNDED_CYCLE};
use campion_flow::{InfeasibleCut, Network, OptimalFlow, UnboundedCycle, Violation};
use campion_graph::EdgeId;
use campion_runner::{Adapter, CostValue, Evidence, RecordedSolution, RunError, RunRecord, run};
use serde_json::Value;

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
    assert_eq!(record.evidence, Some(kind_only(INFEASIBLE_CUT)));
}

#[test]
fn brute_force_reports_an_unbounded_network() {
    let record = run(&BruteForce, &fixture("unbounded.dimacs"), Limits::default()).unwrap();

    assert_eq!(record.status, Status::Unknown);
    assert_eq!(record.solution, None);
    assert_eq!(record.evidence, Some(kind_only(UNBOUNDED_CYCLE)));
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
    let network = network(&path);

    for record in records_with_evidence(&path) {
        let id = &record.solver.id;
        assert_eq!(record.solver.configuration["record_evidence"], "true", "{id}");
        assert_eq!(record.evidence, None, "{id}");
        let optimal = OptimalFlow {
            flows: record.solution.unwrap().certificate,
            potentials: record.witness.flatten().unwrap(),
        };
        assert_eq!(network.check_optimal(&optimal), Ok(8), "{id}");
    }
}

#[test]
fn ssp_and_network_simplex_records_leave_out_the_proofs_by_default() {
    let cases = [
        ("tiny.dimacs", Status::Optimal, None),
        ("infeasible.dimacs", Status::Infeasible, Some(kind_only(INFEASIBLE_CUT))),
        ("unbounded.dimacs", Status::Unknown, Some(kind_only(UNBOUNDED_CYCLE))),
    ];
    for (name, status, evidence) in cases {
        let path = fixture(name);
        let records = [
            run(&Ssp::default(), &path, Limits::default()).unwrap(),
            run(&NetworkSimplex::default(), &path, Limits::default()).unwrap(),
        ];

        for record in records {
            let id = &record.solver.id;
            assert!(record.solver.configuration.is_empty(), "{id} {name}");
            assert_eq!(record.status, status, "{id} {name}");
            assert_eq!(record.witness.flatten(), None, "{id} {name}");
            assert_eq!(record.evidence, evidence, "{id} {name}");
        }
    }
}

#[test]
fn ssp_and_network_simplex_record_the_cut_that_proves_infeasibility_on_request() {
    let path = fixture("infeasible.dimacs");
    let network = network(&path);

    for record in records_with_evidence(&path) {
        let id = record.solver.id.clone();
        let record = serde_json::to_value(record).unwrap();
        assert_eq!(record["status"], "infeasible", "{id}");
        assert_eq!(record["evidence"]["kind"], INFEASIBLE_CUT, "{id}");
        let mut cut = cut_of(&record["evidence"]["payload"]);
        assert_eq!(network.check_infeasible(&cut), Ok(()), "{id}");

        // Every node together demands nothing, so the whole network proves nothing.
        cut.inside.fill(true);
        assert_eq!(network.check_infeasible(&cut), Err(Violation::DemandCovered), "{id}");
    }
}

#[test]
fn ssp_and_network_simplex_record_the_flow_and_cycle_that_prove_unboundedness_on_request() {
    let path = fixture("unbounded.dimacs");
    let network = network(&path);

    for record in records_with_evidence(&path) {
        let id = record.solver.id.clone();
        let record = serde_json::to_value(record).unwrap();
        assert_eq!(record["status"], "unknown", "{id}");
        assert_eq!(record["solution"], Value::Null, "{id}");
        assert_eq!(record["evidence"]["kind"], UNBOUNDED_CYCLE, "{id}");
        let unbounded = unbounded_of(&record["evidence"]["payload"]);
        assert_eq!(network.check_unbounded(&unbounded), Ok(()), "{id}");

        let mut overloaded = unbounded.clone();
        overloaded.flows[0] = 2;
        assert!(network.check_unbounded(&overloaded).is_err(), "{id}");
        let open = UnboundedCycle {
            cycle: unbounded.cycle[..1].to_vec(),
            ..unbounded
        };
        assert_eq!(network.check_unbounded(&open), Err(Violation::OpenCycle), "{id}");
    }
}

/// Returns the evidence of `kind` without its payload, as a default record keeps it.
fn kind_only(kind: &'static str) -> Evidence {
    Evidence { kind, payload: None }
}

fn network(path: &Path) -> Network<i64> {
    Ssp::default().read("dimacs", &fs::read(path).unwrap()).unwrap()
}

/// Returns the records of SSP and network simplex on `path`, made to keep their proofs.
fn records_with_evidence(path: &Path) -> [RunRecord<Vec<i64>, Option<Vec<i64>>>; 2] {
    [
        run(&Ssp::default().record_evidence(true), path, Limits::default()).unwrap(),
        run(
            &NetworkSimplex::default().record_evidence(true),
            path,
            Limits::default(),
        )
        .unwrap(),
    ]
}

/// Rebuilds an infeasible cut from the JSON payload of its evidence.
fn cut_of(payload: &Value) -> InfeasibleCut {
    let inside = payload["inside"].as_array().unwrap();
    InfeasibleCut {
        inside: inside.iter().map(|node| node.as_bool().unwrap()).collect(),
    }
}

/// Rebuilds a flow and an unbounded cycle from the JSON payload of their evidence.
fn unbounded_of(payload: &Value) -> UnboundedCycle {
    let values = |key: &str| payload[key].as_array().unwrap().clone();
    UnboundedCycle {
        flows: values("flows").iter().map(|flow| flow.as_i64().unwrap()).collect(),
        cycle: values("cycle")
            .iter()
            .map(|edge| EdgeId::new(edge.as_u64().unwrap().try_into().unwrap()))
            .collect(),
    }
}
