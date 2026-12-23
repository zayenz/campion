//! The generator sources of the flow family and the tests of its manifests.

use campion_flow::Network;
use campion_flow::generators::{GeneratorError, Goto, Gridgen, Netgen};
use campion_graph::formats::min;
use serde::Deserialize;

#[cfg(test)]
use crate::manifest::Source;

#[cfg(test)]
mod timing;

/// The seed and parameters of a [`Netgen`] network.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedNetgen {
    seed: u64,
    nodes: u32,
    arcs: u32,
    sources: u32,
    sinks: u32,
    supply: i64,
    min_cost: i64,
    max_cost: i64,
    max_capacity: i64,
}

impl GeneratedNetgen {
    /// Generates the network and returns its `p min` file, or the reason the parameters
    /// give no network.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        min_file(self.network())
    }

    fn network(&self) -> Result<Network<i64>, GeneratorError> {
        let netgen = Netgen {
            nodes: self.nodes,
            arcs: self.arcs,
            sources: self.sources,
            sinks: self.sinks,
            supply: self.supply,
            min_cost: self.min_cost,
            max_cost: self.max_cost,
            max_capacity: self.max_capacity,
        };
        netgen.generate(self.seed)
    }
}

/// The seed and parameters of a [`Gridgen`] network.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedGridgen {
    seed: u64,
    rows: u32,
    columns: u32,
    arcs: u32,
    sources: u32,
    sinks: u32,
    supply: i64,
    min_cost: i64,
    max_cost: i64,
    max_capacity: i64,
}

impl GeneratedGridgen {
    /// Generates the network and returns its `p min` file, or the reason the parameters
    /// give no network.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        min_file(self.network())
    }

    fn network(&self) -> Result<Network<i64>, GeneratorError> {
        let gridgen = Gridgen {
            rows: self.rows,
            columns: self.columns,
            arcs: self.arcs,
            sources: self.sources,
            sinks: self.sinks,
            supply: self.supply,
            min_cost: self.min_cost,
            max_cost: self.max_cost,
            max_capacity: self.max_capacity,
        };
        gridgen.generate(self.seed)
    }
}

/// The seed and parameters of a [`Goto`] network.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedGoto {
    seed: u64,
    rows: u32,
    columns: u32,
    arcs: u32,
    max_cost: i64,
    max_capacity: i64,
}

impl GeneratedGoto {
    /// Generates the network and returns its `p min` file, or the reason the parameters
    /// give no network.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        min_file(self.network())
    }

    fn network(&self) -> Result<Network<i64>, GeneratorError> {
        let goto = Goto {
            rows: self.rows,
            columns: self.columns,
            arcs: self.arcs,
            max_cost: self.max_cost,
            max_capacity: self.max_capacity,
        };
        goto.generate(self.seed)
    }
}

/// Returns the `p min` file of a generated network, or the reason it was not generated.
fn min_file(network: Result<Network<i64>, GeneratorError>) -> Result<Vec<u8>, String> {
    let network = network.map_err(|error| error.to_string())?;
    let mut file = Vec::new();
    min::write(&network.to_dimacs(), &mut file).expect("a network has a column per edge and a vector cannot fail");
    Ok(file)
}

/// Generates the network of a manifest entry's flow generator `source`. The checksum ties
/// it to the cached file, and generating it saves reading a large file, which takes
/// seconds in a debug build.
#[cfg(test)]
fn generated_network(name: &str, source: &Source) -> Network<i64> {
    let network = match source {
        Source::Netgen(generator) => generator.network(),
        Source::Gridgen(generator) => generator.network(),
        Source::Goto(generator) => generator.network(),
        _ => panic!("{name} is not a generated flow network"),
    };
    network.unwrap()
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process;

    use campion_flow::brute_force::BruteForceError::TooManyArcSteps;
    use campion_flow::chinese_postman::{self, PostmanOutcome};
    use campion_flow::network_simplex;
    use campion_flow::runner::{ChinesePostman, NetworkSimplex, Ssp};
    use campion_graph::formats::edge::WeightedGraph;
    use campion_graph::formats::sp;
    use campion_runner::{Adapter, CostValue, run};

    use super::*;
    use crate::cache::Cache;
    use crate::manifest::Manifest;

    #[test]
    fn the_ssp_manifest_holds_checked_results() {
        assert_flow_manifest_holds("flow-ssp", &Ssp::default(), ssp_outcome, network_simplex::solve);
    }

    #[test]
    fn the_network_simplex_manifest_holds_checked_results() {
        assert_flow_manifest_holds(
            "flow-network-simplex",
            &NetworkSimplex::default(),
            network_simplex::solve,
            ssp_outcome,
        );
    }

    fn ssp_outcome(network: &Network<i64>) -> campion_flow::FlowOutcome<i64> {
        campion_flow::ssp::solve(network).unwrap()
    }

    /// Confirms that every result of the minimum-cost flow manifest `name` agrees with its
    /// known value, that `solve`, which `adapter` runs, proves it from its potentials,
    /// and that the other solver, `other`, and the oracle where it can, find the same
    /// optimum.
    fn assert_flow_manifest_holds<A>(
        name: &str,
        adapter: &A,
        solve: fn(&Network<i64>) -> campion_flow::FlowOutcome<i64>,
        other: fn(&Network<i64>) -> campion_flow::FlowOutcome<i64>,
    ) where
        A: Adapter<Cost = i64, Assignment = Vec<i64>>,
    {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, adapter.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
            let cost = i64::try_from(cost).expect("an i64 run records i64 costs");
            let network = generated_network(&entry.name, &entry.source);
            let campion_flow::FlowOutcome::Optimal(optimal) = solve(&network) else {
                panic!("{} is feasible and bounded", entry.name);
            };
            assert_eq!(optimal.flows, solution.certificate, "{}", entry.name);
            assert_eq!(network.check_optimal(&optimal), Ok(cost), "{}", entry.name);
            let campion_flow::FlowOutcome::Optimal(other_optimal) = other(&network) else {
                panic!("{}: the other solver finds no optimum", entry.name);
            };
            assert_eq!(network.check_optimal(&other_optimal), Ok(cost), "{}", entry.name);

            match campion_flow::brute_force::solve(&network) {
                Ok(campion_flow::FlowOutcome::Optimal(oracle)) => {
                    assert_eq!(network.check_optimal(&oracle), Ok(cost), "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(TooManyArcSteps) => {}
                Ok(outcome) => panic!("{}: the oracle gave {outcome:?}", entry.name),
            }
        }
        assert!(oracle_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_chinese_postman_manifest_holds_checked_results() {
        let name = "flow-chinese-postman";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, ChinesePostman.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let (mut graphs, mut digraphs) = (0, 0);

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&ChinesePostman, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
            let cost = i64::try_from(cost).expect("an i64 run records i64 costs");
            // The checksum ties this instance to the file.
            let instance = match &entry.source {
                Source::RingOfCliques(generator) => {
                    graphs += 1;
                    let WeightedGraph { graph, weights } = generator.weighted_graph().unwrap();
                    chinese_postman::Instance::undirected(graph, weights).unwrap()
                }
                Source::RootedGnm(generator) => {
                    digraphs += 1;
                    let sp::WeightedDigraph { graph, weights } = generator.weighted_digraph().unwrap();
                    chinese_postman::Instance::directed(graph, weights).unwrap()
                }
                _ => panic!("{} is not a generated graph or digraph", entry.name),
            };
            let PostmanOutcome::Optimal(tour) = chinese_postman::solve(&instance).unwrap() else {
                panic!("{} has its edges connected", entry.name);
            };
            let walk: Vec<u32> = tour.walk.iter().map(|arc| arc.index() as u32).collect();
            assert_eq!(walk, solution.certificate, "{}", entry.name);
            assert_eq!(instance.check_tour(&tour), Ok(cost), "{}", entry.name);
        }
        assert!(graphs > 0 && digraphs > 0);
        fs::remove_dir_all(directory).unwrap();
    }
}
