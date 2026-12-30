//! The adapter of the planarity test.

use std::time::Instant;

use campion_core::{Direction, Limits, Report};
use campion_runner::{Adapter, CostRole, Evidence, FamilyError, Solved, SolverInfo};
use serde_json::json;

use super::{infeasible_report, optimal_report, solver_info};
use crate::Graph;
use crate::formats::edge;
use crate::planarity::{self, KuratowskiGraph, KuratowskiSubdivision, PlanarityOutcome};

/// The kind of the evidence of a graph that is not planar, whose payload is a
/// [`KuratowskiSubdivision`] such as
/// `{ "graph": "K3,3", "edges": [0, 1, 2, 3, 4, 5, 6, 7, 8] }`: which graph it subdivides,
/// `K5` or `K3,3`, and its edge ids in ascending order.
pub const KURATOWSKI_SUBDIVISION: &str = "kuratowski_subdivision";

/// Runs [`planarity::solve`], the left-right planarity test, on `p edge` files. Extracting
/// the witness of a graph that is not planar counts towards the solve's time.
#[derive(Debug, Clone, Copy, Default)]
pub struct LeftRight;

impl Adapter for LeftRight {
    type Instance = Graph;
    type Cost = i64;
    type Assignment = Vec<u32>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn cost_role(&self) -> CostRole {
        CostRole::Summary
    }

    fn solver(&self) -> SolverInfo {
        solver_info("graph.planarity")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Graph, FamilyError> {
        Ok(edge::read(bytes)?.graph)
    }

    fn digits(&self, _instance: &Graph) -> u32 {
        0
    }

    fn solve(&self, graph: &Graph, limits: Limits) -> Result<Report<i64, Vec<u32>>, FamilyError> {
        Ok(self.solve_recorded(graph, limits)?.report)
    }

    fn solve_recorded(&self, graph: &Graph, _limits: Limits) -> Result<Solved<i64, Vec<u32>>, FamilyError> {
        let start = Instant::now();
        let outcome = planarity::solve(graph);
        let elapsed = start.elapsed();
        let (report, evidence) = match outcome {
            PlanarityOutcome::Planar(embedding) => {
                let arcs = embedding.rotation.iter().map(|arc| arc.index() as u32).collect();
                (optimal_report(arcs, i64::from(embedding.face_count), elapsed), None)
            }
            PlanarityOutcome::NonPlanar(witness) => (infeasible_report(elapsed), Some(evidence_of(&witness))),
        };
        Ok(Solved {
            report,
            trace: None,
            stop: None,
            evidence,
        })
    }
}

fn evidence_of(witness: &KuratowskiSubdivision) -> Evidence {
    let graph = match witness.graph {
        KuratowskiGraph::K5 => "K5",
        KuratowskiGraph::K33 => "K3,3",
    };
    let edges: Vec<usize> = witness.edges.iter().map(|edge| edge.index()).collect();
    Evidence {
        kind: KURATOWSKI_SUBDIVISION,
        payload: Some(json!({ "graph": graph, "edges": edges })),
    }
}
