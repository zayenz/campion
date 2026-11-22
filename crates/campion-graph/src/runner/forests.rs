//! The adapters of spanning forests and arborescences.

use std::collections::BTreeMap;
use std::time::Instant;

use campion_core::{Direction, Limits, Report};
use campion_runner::{Adapter, FamilyError, SolverInfo};

use super::{infeasible_report, optimal_report, solver_info, timed_report};
use crate::arborescence::{self, ArborescenceOutcome};
use crate::formats::edge::{self, WeightedGraph};
use crate::formats::sp;
use crate::spanning;
use crate::{NodeId, brute_force};

/// Defines an adapter that reads `p edge` files and solves them with `$solve`.
macro_rules! forest_adapter {
    ($(#[$documentation:meta])* $name:ident, $id:literal, $solve:path) => {
        $(#[$documentation])*
        #[derive(Debug, Clone, Copy, Default)]
        pub struct $name;

        impl Adapter for $name {
            type Instance = WeightedGraph;
            type Cost = i64;
            type Assignment = Vec<usize>;
            type Witness = ();

            fn direction(&self) -> Direction {
                Direction::Minimise
            }

            fn solver(&self) -> SolverInfo {
                solver_info($id)
            }

            fn read(&self, _format: &str, bytes: &[u8]) -> Result<WeightedGraph, FamilyError> {
                Ok(edge::read(bytes)?)
            }

            fn digits(&self, _instance: &WeightedGraph) -> u32 {
                0
            }

            fn solve(&self, instance: &WeightedGraph, _limits: Limits) -> Result<Report<i64, Vec<usize>>, FamilyError> {
                timed_report(|| $solve(&instance.graph, &instance.weights))
            }
        }
    };
}

forest_adapter!(
    /// Runs [`spanning::minimum_spanning_forest`] on `p edge` files.
    Kruskal,
    "graph.kruskal",
    spanning::minimum_spanning_forest
);

forest_adapter!(
    /// Runs [`spanning::filter_kruskal`] on `p edge` files.
    FilterKruskal,
    "graph.filter_kruskal",
    spanning::filter_kruskal
);

forest_adapter!(
    /// Runs [`spanning::prim`] on `p edge` files.
    Prim,
    "graph.prim",
    spanning::prim
);

forest_adapter!(
    /// Runs [`brute_force::minimum_spanning_forest`] on `p edge` files.
    BruteForce,
    "graph.brute_force",
    brute_force::minimum_spanning_forest
);

/// Runs [`arborescence::minimum_arborescence`] on `p sp` files, from `root`. Validating
/// the weights counts towards the solve's time.
#[derive(Debug, Clone, Copy)]
pub struct MinimumArborescence {
    /// The root, counting nodes from zero. The default is the file's first node.
    pub root: NodeId,
}

impl Default for MinimumArborescence {
    fn default() -> Self {
        Self { root: NodeId::new(0) }
    }
}

impl Adapter for MinimumArborescence {
    type Instance = sp::WeightedDigraph;
    type Cost = i64;
    type Assignment = Vec<usize>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        let root = (self.root.index() + 1).to_string();
        SolverInfo {
            configuration: BTreeMap::from([("root".to_owned(), root)]),
            ..solver_info("graph.arborescence")
        }
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<sp::WeightedDigraph, FamilyError> {
        Ok(sp::read(bytes)?)
    }

    fn digits(&self, _instance: &sp::WeightedDigraph) -> u32 {
        0
    }

    fn solve(&self, file: &sp::WeightedDigraph, _limits: Limits) -> Result<Report<i64, Vec<usize>>, FamilyError> {
        let start = Instant::now();
        let instance = arborescence::Instance::new(&file.graph, &file.weights, self.root)?;
        let outcome = arborescence::minimum_arborescence(&instance);
        let elapsed = start.elapsed();
        Ok(match outcome {
            ArborescenceOutcome::Optimal(found) => {
                let ids = found.edges.iter().map(|edge| edge.index()).collect();
                optimal_report(ids, found.weight, elapsed)
            }
            ArborescenceOutcome::Infeasible { .. } => infeasible_report(elapsed),
        })
    }
}
