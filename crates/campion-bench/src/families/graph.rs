//! The generator sources of the graph family and the tests of its manifests.

use campion_graph::euler;
use campion_graph::formats::edge::{self, WeightedGraph};
use campion_graph::formats::max::{self, FlowNetwork};
use campion_graph::formats::min::{self, CostNetwork};
use campion_graph::formats::{asn, cnf, sp};
use campion_graph::generators::{
    GeneratorError, PlantedCirculation, PlantedTwoSat, RandomBipartite, directed_gnm, directed_random_walk,
    fill_weights, gnm, grid_network, k_tree, partial_k_tree, planar_triangulation, planted_circulation,
    planted_two_sat, point_distances, product_costs, random_bipartite, random_chordal, random_walk, ring_of_cliques,
    series_parallel,
};
use campion_graph::{Digraph, Graph, NodeId};
use serde::Deserialize;

/// The seeds and parameters of a weighted [`gnm`] graph. The graph and its weights
/// have a seed each, because they would otherwise share one random stream.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedGnm {
    seed: u64,
    weight_seed: u64,
    nodes: u32,
    edges: u32,
    min_weight: i64,
    max_weight: i64,
}

impl GeneratedGnm {
    /// Generates the graph and returns its `p edge` file, or the reason the
    /// parameters give no graph.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let WeightedGraph { graph, weights } = self.weighted_graph()?;
        let mut file = Vec::new();
        edge::write(&graph, &weights, &mut file).expect("there is a weight per edge and a vector cannot fail");
        Ok(file)
    }

    pub(super) fn weighted_graph(&self) -> Result<WeightedGraph, String> {
        let graph = gnm(self.nodes, self.edges, self.seed).map_err(|error| error.to_string())?;
        let mut weights = vec![0; graph.edge_count() as usize];
        fill_weights(&mut weights, self.min_weight..=self.max_weight, self.weight_seed)
            .map_err(|error| error.to_string())?;
        Ok(WeightedGraph { graph, weights })
    }
}

/// The seed and parameters of a [`directed_gnm`] graph.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedDirectedGnm {
    seed: u64,
    nodes: u32,
    edges: u32,
}

impl GeneratedDirectedGnm {
    /// Generates the graph and returns its `p sp` file, or the reason the parameters
    /// give no graph.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let graph = self.digraph()?;
        let weights = vec![0; graph.edge_count() as usize];
        let mut file = Vec::new();
        sp::write(&graph, &weights, &mut file).expect("there is a weight per edge and a vector cannot fail");
        Ok(file)
    }

    pub(super) fn digraph(&self) -> Result<Digraph, String> {
        directed_gnm(self.nodes, self.edges, self.seed).map_err(|error| error.to_string())
    }
}

/// The seed and parameters of a [`random_walk`] graph, or a [`directed_random_walk`]
/// digraph if `directed`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedRandomWalk {
    seed: u64,
    nodes: u32,
    edges: u32,
    closed: bool,
    directed: bool,
}

impl GeneratedRandomWalk {
    /// Generates the walk and returns a `p sp` file of the digraph or a `p edge` file of the
    /// graph, with every weight zero, or the reason the parameters give no walk.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let mut file = Vec::new();
        let written = match self.instance()? {
            euler::Instance::Directed(graph) => sp::write(&graph, &vec![0; graph.edge_count() as usize], &mut file),
            euler::Instance::Undirected(graph) => edge::write(&graph, &vec![0; graph.edge_count() as usize], &mut file),
        };
        written.expect("there is a weight per edge and a vector cannot fail");
        Ok(file)
    }

    pub(super) fn instance(&self) -> Result<euler::Instance, String> {
        let Self {
            seed,
            nodes,
            edges,
            closed,
            directed,
        } = *self;
        let instance = if directed {
            directed_random_walk(nodes, edges, closed, seed).map(euler::Instance::Directed)
        } else {
            random_walk(nodes, edges, closed, seed).map(euler::Instance::Undirected)
        };
        instance.map_err(|error| error.to_string())
    }
}

/// The seed and parameters of a [`planted_two_sat`] formula.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedPlantedTwoSat {
    seed: u64,
    variables: u32,
    clauses: u32,
}

impl GeneratedPlantedTwoSat {
    /// Generates the formula and returns its `p cnf` file, or the reason the parameters
    /// give no formula.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let PlantedTwoSat { formula, .. } = self.planted()?;
        let mut file = Vec::new();
        cnf::write(&formula, &mut file).expect("writing to a vector cannot fail");
        Ok(file)
    }

    pub(super) fn planted(&self) -> Result<PlantedTwoSat, String> {
        planted_two_sat(self.variables, self.clauses, self.seed).map_err(|error| error.to_string())
    }
}

/// The seed and parameters of a [`planted_circulation`] instance.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedPlantedCirculation {
    seed: u64,
    nodes: u32,
    edges: u32,
}

impl GeneratedPlantedCirculation {
    /// Generates the instance and returns its `p min` file, with every cost zero, or the
    /// reason the parameters give no instance.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let PlantedCirculation { instance, .. } = self.planted()?;
        let network = CostNetwork {
            graph: instance.graph().clone(),
            supplies: instance.supplies().to_vec(),
            lower_bounds: instance.lower_bounds().to_vec(),
            capacities: instance.upper_bounds().to_vec(),
            costs: vec![0; instance.lower_bounds().len()],
        };
        let mut file = Vec::new();
        min::write(&network, &mut file).expect("a valid instance has a bound per edge and writes to a vector");
        Ok(file)
    }

    pub(super) fn planted(&self) -> Result<PlantedCirculation, String> {
        planted_circulation(self.nodes, self.edges, self.seed).map_err(|error| error.to_string())
    }
}

/// The seed and parameters of a [`random_bipartite`] graph.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedBipartite {
    seed: u64,
    left: u32,
    right: u32,
    edges: u32,
}

impl GeneratedBipartite {
    /// Generates the graph and returns its `p edge` file, or the reason the
    /// parameters give no graph.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let RandomBipartite { graph, .. } = self.random_bipartite()?;
        let mut file = Vec::new();
        edge::write_unweighted(&graph, &mut file).expect("writing to a vector cannot fail");
        Ok(file)
    }

    fn random_bipartite(&self) -> Result<RandomBipartite, String> {
        random_bipartite(self.left, self.right, self.edges, self.seed).map_err(|error| error.to_string())
    }
}

/// The seeds and parameters of a [`random_bipartite`] graph with costs. The graph
/// and its costs have a seed each, because they would otherwise share one random
/// stream.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedAssignment {
    seed: u64,
    cost_seed: u64,
    left: u32,
    right: u32,
    edges: u32,
    min_cost: i64,
    max_cost: i64,
}

impl GeneratedAssignment {
    /// Generates the instance and returns its `p asn` file, or the reason the
    /// parameters give no instance.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        write_assignment(self.assignment()?)
    }

    fn assignment(&self) -> Result<asn::Assignment, String> {
        let RandomBipartite { graph, sides } =
            random_bipartite(self.left, self.right, self.edges, self.seed).map_err(|error| error.to_string())?;
        let mut costs = vec![0; graph.edge_count() as usize];
        fill_weights(&mut costs, self.min_cost..=self.max_cost, self.cost_seed).map_err(|error| error.to_string())?;
        Ok(asn::Assignment { graph, sides, costs })
    }
}

/// The seeds and parameters of a [`random_bipartite`] graph with costs from
/// [`point_distances`]. The graph and its points have a seed each.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedGeometricAssignment {
    seed: u64,
    point_seed: u64,
    left: u32,
    right: u32,
    edges: u32,
    side: u32,
}

impl GeneratedGeometricAssignment {
    /// Generates the instance and returns its `p asn` file, or the reason the
    /// parameters give no instance.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        write_assignment(self.assignment()?)
    }

    fn assignment(&self) -> Result<asn::Assignment, String> {
        let RandomBipartite { graph, sides } =
            random_bipartite(self.left, self.right, self.edges, self.seed).map_err(|error| error.to_string())?;
        let costs = point_distances(&graph, self.side, self.point_seed);
        Ok(asn::Assignment { graph, sides, costs })
    }
}

/// The seed and parameters of a [`random_bipartite`] graph with costs from
/// [`product_costs`], which have no randomness of their own.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedProductAssignment {
    seed: u64,
    left: u32,
    right: u32,
    edges: u32,
    scale: i64,
}

impl GeneratedProductAssignment {
    /// Generates the instance and returns its `p asn` file, or the reason the
    /// parameters give no instance.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        write_assignment(self.assignment()?)
    }

    fn assignment(&self) -> Result<asn::Assignment, String> {
        let RandomBipartite { graph, sides } =
            random_bipartite(self.left, self.right, self.edges, self.seed).map_err(|error| error.to_string())?;
        let costs = product_costs(&graph, &sides, self.scale).map_err(|error| error.to_string())?;
        Ok(asn::Assignment { graph, sides, costs })
    }
}

/// Returns the `p asn` file of a generated assignment instance.
fn write_assignment(asn::Assignment { graph, sides, costs }: asn::Assignment) -> Result<Vec<u8>, String> {
    let mut file = Vec::new();
    asn::write(&graph, &sides, &costs, &mut file)
        .expect("edges run from left to right, each has a cost, and a vector cannot fail");
    Ok(file)
}

/// The seed and parameters of a [`grid_network`] with capacities. Its shape has no
/// randomness, so the seed is the capacities' alone.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedGridNetwork {
    seed: u64,
    rows: u32,
    columns: u32,
    min_capacity: i64,
    max_capacity: i64,
}

impl GeneratedGridNetwork {
    /// Generates the network and returns its `p max` file, or the reason the parameters
    /// give no network.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let FlowNetwork {
            graph,
            capacities,
            source,
            sink,
        } = self.network()?;
        let mut file = Vec::new();
        max::write(&graph, &capacities, source, sink, &mut file).map_err(|error| error.to_string())?;
        Ok(file)
    }

    fn network(&self) -> Result<FlowNetwork, String> {
        let graph = grid_network(self.rows, self.columns).map_err(|error| error.to_string())?;
        let mut capacities = vec![i64::MAX; graph.edge_count() as usize];
        let grid_edges = capacities.len().saturating_sub(2 * self.rows as usize);
        fill_weights(
            &mut capacities[..grid_edges],
            self.min_capacity..=self.max_capacity,
            self.seed,
        )
        .map_err(|error| error.to_string())?;
        let source = graph.node_count() - 2;
        Ok(FlowNetwork {
            graph,
            capacities,
            source: NodeId::new(source),
            sink: NodeId::new(source + 1),
        })
    }
}

/// The seeds and parameters of a [`ring_of_cliques`] with weights, as a graph or as a
/// digraph. The graph, the cliques' weights and the bridges' weights have a seed each,
/// because they would otherwise share one random stream.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedRingOfCliques {
    seed: u64,
    clique_weight_seed: u64,
    bridge_weight_seed: u64,
    cliques: u32,
    clique_size: u32,
    bridges: u32,
    min_clique_weight: i64,
    max_clique_weight: i64,
    min_bridge_weight: i64,
    max_bridge_weight: i64,
}

impl GeneratedRingOfCliques {
    /// Generates the graph and returns its `p edge` file, or the reason the parameters
    /// give no graph.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let WeightedGraph { graph, weights } = self.weighted_graph()?;
        let mut file = Vec::new();
        edge::write(&graph, &weights, &mut file).expect("there is a weight per edge and a vector cannot fail");
        Ok(file)
    }

    pub(super) fn weighted_graph(&self) -> Result<WeightedGraph, String> {
        let graph = self.ring()?;
        let weights = self.weights(graph.edge_count() as usize, self.clique_edges())?;
        Ok(WeightedGraph { graph, weights })
    }

    /// Generates the ring as a digraph, as [`weighted_digraph`](Self::weighted_digraph)
    /// describes, and returns its `p sp` file, or the reason the parameters give no graph.
    pub fn generate_directed(&self) -> Result<Vec<u8>, String> {
        let sp::WeightedDigraph { graph, weights } = self.weighted_digraph()?;
        let mut file = Vec::new();
        sp::write(&graph, &weights, &mut file).expect("there is a weight per edge and a vector cannot fail");
        Ok(file)
    }

    /// Returns the ring with each edge `e` as two opposite arcs: arc `2e` from its first
    /// end to its second and arc `2e + 1` back. Each arc draws its own weight, from the
    /// cliques' range or the bridges' range, so a cut into a set differs from the cut out
    /// of it.
    pub(super) fn weighted_digraph(&self) -> Result<sp::WeightedDigraph, String> {
        let ring = self.ring()?;
        let (tails, heads): (Vec<u32>, Vec<u32>) = ring
            .edges()
            .iter()
            .flat_map(|&[first, second]| [(first, second), (second, first)])
            .map(|(tail, head)| (tail.index() as u32, head.index() as u32))
            .unzip();
        let graph = Digraph::from_edges(ring.node_count(), &tails, &heads).expect("the ring's ends are its nodes");
        let weights = self.weights(graph.edge_count() as usize, 2 * self.clique_edges())?;
        Ok(sp::WeightedDigraph { graph, weights })
    }

    fn ring(&self) -> Result<Graph, String> {
        ring_of_cliques(self.cliques, self.clique_size, self.bridges, self.seed).map_err(|error| error.to_string())
    }

    /// Returns the number of edges inside the cliques, which come before the bridges.
    fn clique_edges(&self) -> usize {
        let size = self.clique_size as usize;
        self.cliques as usize * (size * size.saturating_sub(1) / 2)
    }

    /// Returns `count` weights, the first `clique_count` from the cliques' range and the
    /// rest from the bridges' range.
    fn weights(&self, count: usize, clique_count: usize) -> Result<Vec<i64>, String> {
        let mut weights = vec![0; count];
        let (clique_weights, bridge_weights) = weights.split_at_mut(clique_count);
        fill_weights(
            clique_weights,
            self.min_clique_weight..=self.max_clique_weight,
            self.clique_weight_seed,
        )
        .map_err(|error| error.to_string())?;
        fill_weights(
            bridge_weights,
            self.min_bridge_weight..=self.max_bridge_weight,
            self.bridge_weight_seed,
        )
        .map_err(|error| error.to_string())?;
        Ok(weights)
    }
}

/// The seed and parameters of a [`k_tree`].
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedKTree {
    seed: u64,
    nodes: u32,
    width: u32,
}

impl GeneratedKTree {
    /// Generates the graph and returns its `p edge` file, with no weights, or the
    /// reason the parameters give no graph.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        unweighted_edge_file(self.graph())
    }

    fn graph(&self) -> Result<Graph, GeneratorError> {
        k_tree(self.nodes, self.width, self.seed)
    }
}

/// The seed and parameters of a [`partial_k_tree`].
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedPartialKTree {
    seed: u64,
    nodes: u32,
    width: u32,
    edges: u32,
}

impl GeneratedPartialKTree {
    /// Generates the graph and returns its file, as [`GeneratedKTree::generate`] does.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        unweighted_edge_file(partial_k_tree(self.nodes, self.width, self.edges, self.seed))
    }
}

/// The seed and parameters of a [`random_chordal`] graph.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedRandomChordal {
    seed: u64,
    nodes: u32,
    width: u32,
}

impl GeneratedRandomChordal {
    /// Generates the graph and returns its file, as [`GeneratedKTree::generate`] does.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        unweighted_edge_file(self.graph())
    }

    fn graph(&self) -> Result<Graph, GeneratorError> {
        random_chordal(self.nodes, self.width, self.seed)
    }
}

/// The seed and parameters of a [`series_parallel`] graph.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedSeriesParallel {
    seed: u64,
    nodes: u32,
}

impl GeneratedSeriesParallel {
    /// Generates the graph and returns its file, as [`GeneratedKTree::generate`] does.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        unweighted_edge_file(self.graph())
    }

    pub(super) fn graph(&self) -> Result<Graph, GeneratorError> {
        series_parallel(self.nodes, self.seed)
    }
}

/// The seed and parameters of a [`planar_triangulation`] graph.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedPlanarTriangulation {
    seed: u64,
    nodes: u32,
}

impl GeneratedPlanarTriangulation {
    /// Generates the graph and returns its file, as [`GeneratedKTree::generate`] does.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        unweighted_edge_file(self.graph())
    }

    pub(super) fn graph(&self) -> Result<Graph, GeneratorError> {
        planar_triangulation(self.nodes, self.seed)
    }
}

fn unweighted_edge_file(graph: Result<Graph, GeneratorError>) -> Result<Vec<u8>, String> {
    let graph = graph.map_err(|error| error.to_string())?;
    let mut file = Vec::new();
    edge::write_unweighted(&graph, &mut file).expect("writing to a vector cannot fail");
    Ok(file)
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::env;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process;

    use campion_core::{Solution, SolutionChecker, Status};
    use campion_graph::arborescence::{self, ArborescenceOutcome};
    use campion_graph::assignment::{self, AssignmentOutcome, AssignmentStatus};
    use campion_graph::brute_force::{self, BruteForceError};
    use campion_graph::cut::{self, CutOutcome};
    use campion_graph::cut_tree::{self, TreeEdge};
    use campion_graph::flow::{self, FlowOutcome, Selection};
    use campion_graph::formats::edge::WeightedGraph;
    use campion_graph::matching::{self, GeneralMatchingWorkspace, MatchingWorkspace, WeightedMatchingWorkspace};
    use campion_graph::planarity::Embedding;
    use campion_graph::runner::{
        AspvallPlassTarjan, BatageljZaversnik, BottleneckThreshold, BronKerbosch, Circulation, Dinic, EdgeIterator,
        Edmonds, FilterKruskal, GreedyColouring, GreedyElimination, Gusfield, HaoOrlin, Hierholzer, HopcroftKarp,
        Kruskal, LeftRight, LengauerTarjan, MaximumCardinalitySearch, MinimumArborescence, MisraGries, Murty, Prim,
        PushRelabel, ShortestAugmentingPath, StoerWagner, Tarjan, WangCheng, WeightedBlossom,
    };
    use campion_graph::spanning::Instance;
    use campion_graph::{
        ArcId, EdgeId, Graph, NodeId, SimpleGraph, UnionFind, chordal, colouring, degeneracy, dominators,
        edge_colouring, planarity, scc, tree_decomposition, triangles, truss, two_colour,
    };
    use campion_runner::{Adapter, CostValue, run};

    use super::*;
    use crate::cache::Cache;
    use crate::manifest::tests::DIGEST;
    use crate::manifest::{Manifest, Source};

    #[test]
    fn treewidth_and_planar_generators_are_sources() {
        let manifest = r#"
            solver = "s"
            time_limit_seconds = 1
            [[instance]]
            name = "k.dimacs"
            sha256 = "DIGEST"
            source.k_tree = { seed = 1, nodes = 8, width = 2 }
            [[instance]]
            name = "partial.dimacs"
            sha256 = "DIGEST"
            source.partial_k_tree = { seed = 1, nodes = 8, width = 2, edges = 5 }
            [[instance]]
            name = "chordal.dimacs"
            sha256 = "DIGEST"
            source.random_chordal = { seed = 1, nodes = 8, width = 3 }
            [[instance]]
            name = "series-parallel.dimacs"
            sha256 = "DIGEST"
            source.series_parallel = { seed = 1, nodes = 8 }
            [[instance]]
            name = "triangulation.dimacs"
            sha256 = "DIGEST"
            source.planar_triangulation = { seed = 1, nodes = 8 }
        "#
        .replace("DIGEST", DIGEST);
        let file_of = |graph: Graph| {
            let mut file = Vec::new();
            edge::write_unweighted(&graph, &mut file).unwrap();
            file
        };
        let expected = [
            file_of(k_tree(8, 2, 1).unwrap()),
            file_of(partial_k_tree(8, 2, 5, 1).unwrap()),
            file_of(random_chordal(8, 3, 1).unwrap()),
            file_of(series_parallel(8, 1).unwrap()),
            file_of(planar_triangulation(8, 1).unwrap()),
        ];

        let manifest: Manifest = toml::from_str(&manifest).unwrap();
        let files: Vec<Vec<u8>> = manifest
            .instances
            .iter()
            .map(|entry| match &entry.source {
                Source::KTree(generator) => generator.generate(),
                Source::PartialKTree(generator) => generator.generate(),
                Source::RandomChordal(generator) => generator.generate(),
                Source::SeriesParallel(generator) => generator.generate(),
                Source::PlanarTriangulation(generator) => generator.generate(),
                other => panic!("unexpected source {other:?}"),
            })
            .collect::<Result<_, _>>()
            .unwrap();

        assert_eq!(files, expected);
        assert!(
            GeneratedKTree {
                seed: 1,
                nodes: 2,
                width: 2
            }
            .generate()
            .is_err()
        );
    }

    #[test]
    fn the_kruskal_manifest_holds_checked_results() {
        assert_spanning_manifest_holds("graph-kruskal", &Kruskal);
    }

    #[test]
    fn the_filter_kruskal_manifest_holds_checked_results() {
        assert_spanning_manifest_holds("graph-filter-kruskal", &FilterKruskal);
    }

    #[test]
    fn the_prim_manifest_holds_checked_results() {
        assert_spanning_manifest_holds("graph-prim", &Prim);
    }

    fn assert_spanning_manifest_holds<A>(name: &str, adapter: &A)
    where
        A: Adapter<Cost = i64, Assignment = Vec<usize>>,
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
            // The checksum ties this graph to the file, and it saves reading a large
            // file a second time, which takes seconds in a debug build.
            let Source::Gnm(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let WeightedGraph { graph, weights } = generator.weighted_graph().unwrap();
            let edges = solution.certificate.iter().map(|&id| EdgeId::new(id as u32)).collect();
            let instance = Instance::new(&graph, &weights).unwrap();
            assert_eq!(instance.check(&Solution::new(edges, cost).unwrap()), Ok(()));

            match brute_force::minimum_spanning_forest(&graph, &weights) {
                Ok(forest) => {
                    assert_eq!(forest.weight, cost, "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(BruteForceError::TooManyEdges { .. }) => {}
                Err(error) => panic!("{}: {error}", entry.name),
            }
        }
        assert!(oracle_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_hopcroft_karp_manifest_holds_checked_results() {
        let name = "graph-hopcroft-karp";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, HopcroftKarp.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;
        let mut search_phases = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&HopcroftKarp, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
            let cost = i64::try_from(cost).expect("an i64 run records i64 costs");
            // The checksum ties this graph to the file, and it saves reading a large
            // file a second time, which takes seconds in a debug build.
            let Source::RandomBipartite(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let RandomBipartite { graph, sides } = generator.random_bipartite().unwrap();
            let edges = solution.certificate.iter().map(|&id| EdgeId::new(id as u32)).collect();
            let instance = matching::Instance::new(&graph);
            assert_eq!(instance.check(&Solution::new(edges, cost).unwrap()), Ok(()));

            let mut workspace = MatchingWorkspace::new();
            workspace.maximum_bipartite(&graph, &sides).unwrap();
            assert_eq!(instance.check_cover(workspace.edges(), workspace.cover()), Ok(()));
            assert_eq!(workspace.edges().len() as i64, cost, "{}", entry.name);
            search_phases += workspace.phases();

            match brute_force::maximum_matching_size(&graph) {
                Ok(size) => {
                    assert_eq!(i64::from(size), cost, "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(BruteForceError::TooManyEdges { .. }) => {}
                Err(error) => panic!("{}: {error}", entry.name),
            }
        }
        assert!(oracle_checks > 0);
        assert!(search_phases > 0, "the minimum-degree start solved every entry");
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_edmonds_manifest_holds_checked_results() {
        let name = "graph-edmonds";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, Edmonds.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;
        let mut searches = 0;
        let mut blossoms = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&Edmonds, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
            let cost = i64::try_from(cost).expect("an i64 run records i64 costs");
            // The checksum ties this graph to the file, and it saves reading a large
            // file a second time, which takes seconds in a debug build.
            let Source::Gnm(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let graph = generator.weighted_graph().unwrap().graph;
            let edges = solution.certificate.iter().map(|&id| EdgeId::new(id as u32)).collect();
            let instance = matching::Instance::new(&graph);
            assert_eq!(instance.check(&Solution::new(edges, cost).unwrap()), Ok(()));

            let mut workspace = GeneralMatchingWorkspace::new();
            workspace.maximum(&graph);
            assert_eq!(instance.check_barrier(workspace.edges(), workspace.barrier()), Ok(()));
            assert_eq!(workspace.edges().len() as i64, cost, "{}", entry.name);
            searches += workspace.searches();
            blossoms += workspace.blossoms();

            match brute_force::maximum_matching_size(&graph) {
                Ok(size) => {
                    assert_eq!(i64::from(size), cost, "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(BruteForceError::TooManyEdges { .. }) => {}
                Err(error) => panic!("{}: {error}", entry.name),
            }
        }
        assert!(oracle_checks > 0);
        assert!(searches > 0, "the minimum-degree start solved every entry");
        assert!(blossoms > 0, "the search closed no blossom");
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_weighted_blossom_manifest_holds_checked_results() {
        let name = "graph-weighted-blossom";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        let adapter = WeightedBlossom::default();
        assert_eq!(manifest.solver, adapter.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
            let cost = i64::try_from(cost).expect("an i64 run records i64 costs");
            // The checksum ties this graph to the file, and it saves reading a large
            // file a second time, which takes seconds in a debug build.
            let Source::RingOfCliques(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let WeightedGraph { graph, weights } = generator.weighted_graph().unwrap();
            let edges: Vec<EdgeId> = solution.certificate.iter().map(|&id| EdgeId::new(id as u32)).collect();
            let instance = matching::WeightedInstance::new(&graph, &weights).unwrap();
            assert_eq!(instance.check(&Solution::new(edges.clone(), cost).unwrap()), Ok(()));

            // The run record lists the edges alone, so a second solve supplies the duals.
            let mut workspace = WeightedMatchingWorkspace::new();
            workspace.maximum_weight(&graph, &weights).unwrap();
            assert_eq!(instance.check_maximum_weight(&edges, &workspace.duals()), Ok(()));
            assert!(workspace.blossoms() > 0, "{} closed no blossom", entry.name);

            match brute_force::maximum_weight_matching(&graph, &weights) {
                Ok(heaviest) => {
                    assert_eq!(heaviest.weight, cost, "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(BruteForceError::TooManyEdges { .. }) => {}
                Err(error) => panic!("{}: {error}", entry.name),
            }
        }
        assert!(oracle_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_assignment_manifest_holds_checked_results() {
        let name = "graph-assignment";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, ShortestAugmentingPath.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&ShortestAugmentingPath, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
            let cost = i64::try_from(cost).expect("an i64 run records i64 costs");
            // The checksum ties this graph to the file, and it saves reading a large
            // file a second time, which takes seconds in a debug build.
            let generated = match &entry.source {
                Source::RandomAssignment(generator) => generator.assignment(),
                Source::GeometricAssignment(generator) => generator.assignment(),
                Source::ProductAssignment(generator) => generator.assignment(),
                _ => panic!("{} is not generated", entry.name),
            };
            let asn::Assignment { graph, sides, costs } = generated.unwrap();
            let edges = solution.certificate.iter().map(|&id| EdgeId::new(id as u32)).collect();
            let instance = assignment::Instance::new(&graph, &sides, &costs).unwrap();
            assert_eq!(instance.check(&Solution::new(edges, cost).unwrap()), Ok(()));

            let mut workspace = assignment::AssignmentWorkspace::new();
            let status = workspace.solve(&instance);
            assert_eq!(status, AssignmentStatus::Optimal, "{}", entry.name);
            assert_eq!(
                instance.check_potentials(workspace.edges(), workspace.potentials()),
                Ok(())
            );
            assert_eq!(workspace.cost(), cost, "{}", entry.name);

            match brute_force::assignment_cost(&graph, &sides, &costs) {
                Ok(optimum) => {
                    assert_eq!(optimum, Some(cost), "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(BruteForceError::TooManyNodes { .. }) => {
                    let (scans, searches) = (workspace.scans(), workspace.searches());
                    assert!(
                        searches > 0 && scans > 5 * searches,
                        "{} took the easy path",
                        entry.name
                    );
                }
                Err(error) => panic!("{}: {error}", entry.name),
            }
        }
        assert!(oracle_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_bottleneck_assignment_manifest_holds_checked_results() {
        let name = "graph-bottleneck-assignment";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, BottleneckThreshold.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let (mut oracle_checks, mut checker_checks) = (0, 0);

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&BottleneckThreshold, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
            let cost = i64::try_from(cost).expect("an i64 run records i64 costs");
            // The checksum ties this graph to the file, and it saves reading a large
            // file a second time, which takes seconds in a debug build.
            let generated = match &entry.source {
                Source::RandomAssignment(generator) => generator.assignment(),
                Source::GeometricAssignment(generator) => generator.assignment(),
                _ => panic!("{} is not generated", entry.name),
            };
            let asn::Assignment { graph, sides, costs } = generated.unwrap();
            let edges: Vec<EdgeId> = solution.certificate.iter().map(|&id| EdgeId::new(id as u32)).collect();
            let instance = assignment::Instance::new(&graph, &sides, &costs).unwrap();
            let AssignmentOutcome::Optimal(found) = assignment::bottleneck_assignment(&graph, &sides, &costs).unwrap()
            else {
                panic!("{} is infeasible", entry.name);
            };
            assert_eq!(
                instance.check_bottleneck(&edges, &found.violator),
                Ok(cost),
                "{}",
                entry.name
            );

            match brute_force::bottleneck_assignment_cost(&graph, &sides, &costs) {
                Ok(optimum) => {
                    assert_eq!(optimum, Some(cost), "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(BruteForceError::TooManyNodes { .. }) => checker_checks += 1,
                Err(error) => panic!("{}: {error}", entry.name),
            }
        }
        assert!(oracle_checks > 0 && checker_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_k_best_assignment_manifest_holds_checked_results() {
        let name = "graph-k-best-assignment";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        let adapter = Murty::default();
        assert_eq!(manifest.solver, adapter.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let (mut oracle_checks, mut checker_checks) = (0, 0);

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(sum) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
            // The checksum ties this graph to the file, as in the bottleneck test.
            let generated = match &entry.source {
                Source::RandomAssignment(generator) => generator.assignment(),
                Source::GeometricAssignment(generator) => generator.assignment(),
                _ => panic!("{} is not generated", entry.name),
            };
            let asn::Assignment { graph, sides, costs } = generated.unwrap();
            let instance = assignment::Instance::new(&graph, &sides, &costs).unwrap();
            let found = instance
                .check_k_best(&listed_assignments(&solution.certificate))
                .unwrap();
            assert_eq!(found.len(), adapter.k, "{}", entry.name);
            assert_eq!(i128::from(found.iter().sum::<i64>()), sum, "{}", entry.name);
            let AssignmentOutcome::Optimal(least) = assignment::minimum_assignment(&graph, &sides, &costs).unwrap()
            else {
                panic!("{} is infeasible", entry.name);
            };
            assert_eq!(found[0], least.cost, "{}", entry.name);

            match brute_force::k_best_assignment_costs(&graph, &sides, &costs, adapter.k) {
                Ok(oracle) => {
                    assert_eq!(oracle, found, "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(BruteForceError::TooManyNodes { .. }) => checker_checks += 1,
                Err(error) => panic!("{}: {error}", entry.name),
            }
        }
        assert!(oracle_checks > 0 && checker_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    /// Splits a k-best certificate, each assignment's edge count and then its edge ids,
    /// into the assignments.
    fn listed_assignments(certificate: &[usize]) -> Vec<Vec<EdgeId>> {
        let mut assignments = Vec::new();
        let mut rest = certificate;
        while let Some((&count, tail)) = rest.split_first() {
            let (ids, after) = tail.split_at(count);
            assignments.push(ids.iter().map(|&id| EdgeId::new(id as u32)).collect());
            rest = after;
        }
        assignments
    }

    #[test]
    fn the_dinic_manifest_holds_checked_results() {
        assert_flow_manifest_holds("graph-dinic", &Dinic, flow::maximum_flow, 10);
    }

    /// Its optima are Dinic's, so a run that meets them agrees with Dinic.
    #[test]
    fn the_push_relabel_manifest_holds_checked_results() {
        let highest_label = |instance: &flow::Instance<'_, i64>| flow::push_relabel(instance, Selection::HighestLabel);
        assert_flow_manifest_holds("graph-push-relabel", &PushRelabel::HighestLabel, highest_label, 1);
    }

    /// Runs every entry of the grid network manifest `name` through `adapter`, which must
    /// meet its known value with a certificate the checker accepts. `solve` solves each
    /// entry again, and both closest cuts it finds must prove that value optimal. The
    /// oracle confirms the entries small enough for it. Each other entry must take more
    /// than `fewest_phases` phases, and a search that never undoes a push must fall short
    /// of its optimum, so that it measures no easy path.
    fn assert_flow_manifest_holds<A>(
        name: &str,
        adapter: &A,
        solve: impl Fn(&flow::Instance<'_, i64>) -> FlowOutcome<i64>,
        fewest_phases: u32,
    ) where
        A: Adapter<Cost = i64, Assignment = Vec<i64>>,
    {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, adapter.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;
        let mut search_checks = 0;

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
            // The checksum ties this network to the file, and it saves reading a large
            // file a second time, which takes seconds in a debug build.
            let Source::GridNetwork(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let network = generator.network().unwrap();
            let instance =
                flow::Instance::directed(&network.graph, &network.capacities, network.source, network.sink).unwrap();
            let claimed = Solution::new(solution.certificate, cost).unwrap();
            assert_eq!(instance.check(&claimed), Ok(()));

            let FlowOutcome::Optimal(found) = solve(&instance) else {
                panic!("{} is infeasible", entry.name);
            };
            assert_eq!(instance.check_cut(&found.flows, &found.closest_to_source), Ok(()));
            assert_eq!(instance.check_cut(&found.flows, &found.closest_to_sink), Ok(()));
            assert_eq!(found.value, cost, "{}", entry.name);

            match brute_force::minimum_cut(&instance) {
                Ok(summary) => {
                    assert_eq!(summary.map(|summary| summary.value), Some(cost), "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(BruteForceError::TooManyCutNodes { .. }) => {
                    assert!(found.phases > fewest_phases, "{} took the easy path", entry.name);
                    assert!(forward_only_value(&network) < cost, "{} needs no undoing", entry.name);
                    search_checks += 1;
                }
                Err(error) => panic!("{}: {error}", entry.name),
            }
        }
        assert!(oracle_checks > 0);
        assert!(search_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_stoer_wagner_manifest_holds_checked_results() {
        let name = "graph-stoer-wagner";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, StoerWagner.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;
        let mut search_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&StoerWagner, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
            let cost = i64::try_from(cost).expect("an i64 run records i64 costs");
            let Source::RingOfCliques(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let WeightedGraph { graph, weights } = generator.weighted_graph().unwrap();
            let instance = cut::Instance::new(&graph, &weights).unwrap();
            let side = solution.certificate;
            let claimed = Solution::new(side.clone(), cost).unwrap();
            assert_eq!(instance.check(&claimed), Ok(()));

            // The first phase can only cut off one node, so a search that never
            // contracts falls short of this optimum.
            assert!(
                cost < lightest_node_cut(&graph, &weights),
                "{} needs no contraction",
                entry.name
            );
            assert_eq!(smallest_cut_from_first_node(&graph, &weights), cost, "{}", entry.name);

            match brute_force::global_minimum_cut(&instance) {
                Ok(lowest) => {
                    assert_eq!(lowest, Some(cost), "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(BruteForceError::TooManyCutNodes { .. }) => search_checks += 1,
                Err(error) => panic!("{}: {error}", entry.name),
            }
        }
        assert!(oracle_checks > 0);
        assert!(search_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_hao_orlin_manifest_holds_checked_results() {
        let name = "graph-hao-orlin";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, HaoOrlin.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;
        let mut search_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&HaoOrlin, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
            let cost = i64::try_from(cost).expect("an i64 run records i64 costs");
            // The checksum ties this digraph to the file, and it saves reading a large
            // file a second time, which takes seconds in a debug build.
            let Source::DirectedRingOfCliques(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let sp::WeightedDigraph { graph, weights } = generator.weighted_digraph().unwrap();
            let network = cut::Network::directed(&graph, &weights).unwrap();
            let claimed = Solution::new(solution.certificate, cost).unwrap();
            assert_eq!(network.check(&claimed), Ok(()));

            assert!(
                cost < lightest_directed_node_cut(&graph, &weights),
                "{} is cut at one node",
                entry.name
            );
            assert_eq!(
                least_cut_from_first_node_and_back(&graph, &weights),
                cost,
                "{}",
                entry.name
            );

            match brute_force::directed_global_minimum_cut(&network) {
                Ok(lowest) => {
                    assert_eq!(lowest, Some(cost), "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(BruteForceError::TooManyCutNodes { .. }) => search_checks += 1,
                Err(error) => panic!("{}: {error}", entry.name),
            }
        }
        assert!(oracle_checks > 0);
        assert!(search_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_arborescence_manifest_holds_checked_results() {
        let name = "graph-arborescence";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        let adapter = MinimumArborescence::default();
        assert_eq!(manifest.solver, adapter.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;
        let mut search_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
            let cost = i64::try_from(cost).expect("an i64 run records i64 costs");
            // The checksum ties this graph to the file, and it saves reading a large
            // file a second time, which takes seconds in a debug build.
            let Source::RootedGnm(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let sp::WeightedDigraph { graph, weights } = generator.weighted_digraph().unwrap();
            let instance = arborescence::Instance::new(&graph, &weights, NodeId::new(0)).unwrap();
            let edges: Vec<EdgeId> = solution
                .certificate
                .iter()
                .map(|&edge| EdgeId::new(edge as u32))
                .collect();
            let claimed = Solution::new(edges, cost).unwrap();
            assert_eq!(instance.check(&claimed), Ok(()));

            let ArborescenceOutcome::Optimal(found) = arborescence::minimum_arborescence(&instance) else {
                panic!("{} is feasible by construction", entry.name);
            };
            assert_eq!(found.weight, cost, "{}", entry.name);
            assert_eq!(instance.check_optimal(&found.edges, &found.duals), Ok(()));

            // A contracted set with a parent is a cycle inside a cycle, the case in which
            // the arcs of the result are not simply the selected arcs of each level.
            let contracted = &found.duals.sets[graph.node_count() as usize..];
            assert!(contracted.iter().any(|set| set.parent.is_some()), "{}", entry.name);

            match brute_force::minimum_arborescence_weight(&instance) {
                Ok(weight) => {
                    assert_eq!(weight, Some(cost), "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(BruteForceError::TooManyArborescenceChoices { .. }) => search_checks += 1,
                Err(error) => panic!("{}: {error}", entry.name),
            }
        }
        assert!(oracle_checks > 0);
        assert!(search_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_scc_manifest_holds_checked_results() {
        let name = "graph-scc";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, Tarjan.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;
        let mut search_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&Tarjan, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
            let cost = i64::try_from(cost).expect("an i64 run records i64 costs");
            // The checksum ties this graph to the file, and it saves reading a large
            // file a second time, which takes seconds in a debug build.
            let Source::DirectedGnm(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let graph = generator.digraph().unwrap();
            let sizes = component_sizes(&solution.certificate);
            let claimed = Solution::new(solution.certificate, cost).unwrap();
            assert_eq!(scc::Instance::new(&graph).check(&claimed), Ok(()));

            // A graph with no cycle, or with one component per weakly connected part,
            // would be right for a search that follows no back or cross arcs.
            assert!(sizes.iter().filter(|&&size| size > 1).count() > 0, "{}", entry.name);
            assert!(cost > weak_component_count(&graph), "{}", entry.name);

            match brute_force::strong_components(&graph) {
                Ok(labels) => {
                    let count = labels.iter().max().map_or(0, |&last| i64::from(last) + 1);
                    assert_eq!(count, cost, "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(BruteForceError::TooManyReachabilityNodes { .. }) => {
                    // Most of the graph is one component, entered and left by many nodes
                    // outside it, so the search has a long path to unwind.
                    let largest = sizes.iter().copied().max().unwrap();
                    assert!(2 * largest > graph.node_count(), "{} has no giant", entry.name);
                    assert!(graph.node_count() / 10 < cost as u32, "{} is too connected", entry.name);
                    search_checks += 1;
                }
                Err(error) => panic!("{}: {error}", entry.name),
            }
        }
        assert!(oracle_checks > 0);
        assert!(search_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_dominators_manifest_holds_checked_results() {
        let name = "graph-dominators";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        let adapter = LengauerTarjan::default();
        assert_eq!(manifest.solver, adapter.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;
        let mut search_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
            let cost = i64::try_from(cost).expect("an i64 run records i64 costs");
            // The checksum ties this graph to the file, and it saves reading a large
            // file a second time, which takes seconds in a debug build.
            let Source::DirectedGnm(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let graph = generator.digraph().unwrap();
            let (claimed, order) = solution.certificate.split_at(graph.node_count() as usize);
            let claimed: Vec<Option<NodeId>> = claimed
                .iter()
                .map(|&dominator| u32::try_from(dominator).ok().map(NodeId::new))
                .collect();
            let order: Vec<NodeId> = order.iter().map(|&node| NodeId::new(node as u32)).collect();
            let instance = dominators::Instance::new(&graph, adapter.root).unwrap();
            assert_eq!(instance.check_low_high(&claimed, &order), Ok(()), "{}", entry.name);

            let depths = dominator_depths(&claimed, &order);
            assert_eq!(depths.iter().map(|&depth| i64::from(depth)).sum::<i64>(), cost);

            // A tree that reached everything, gave every node the root or went no deeper
            // than the root's children would be right for a search that ignored arcs.
            assert!(
                order.len() < graph.node_count() as usize,
                "{} reaches every node",
                entry.name
            );
            let is_below_child = |dominator: &Option<NodeId>| dominator.is_some_and(|node| node != adapter.root);
            assert!(claimed.iter().any(is_below_child), "{}", entry.name);
            assert!(depths.iter().any(|&depth| depth > 1), "{}", entry.name);

            match brute_force::immediate_dominators(&graph, adapter.root) {
                Ok(oracle) => {
                    assert_eq!(claimed, oracle, "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(BruteForceError::TooManyReachabilityNodes { .. }) => search_checks += 1,
                Err(error) => panic!("{}: {error}", entry.name),
            }
        }
        assert!(oracle_checks > 0);
        assert!(search_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    /// Returns the depth of each node of `order`, a preorder of the tree that `dominators`
    /// gives, in which every node comes after its dominator.
    fn dominator_depths(dominators: &[Option<NodeId>], order: &[NodeId]) -> Vec<u32> {
        let mut depths = vec![0; dominators.len()];
        for node in order {
            if let Some(dominator) = dominators[node.index()] {
                depths[node.index()] = depths[dominator.index()] + 1;
            }
        }
        depths
    }

    #[test]
    fn the_two_sat_manifest_holds_checked_results() {
        let name = "graph-two-sat";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, AspvallPlassTarjan.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&AspvallPlassTarjan, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            assert_eq!(solution.cost, CostValue::Integer(0), "{}", entry.name);
            // The checksum ties this formula to the file, and it saves reading a large
            // file a second time.
            let Source::PlantedTwoSat(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let formula = generator.planted().unwrap().formula;
            assert_eq!(
                formula.check_assignment(&solution.certificate),
                Ok(()),
                "{}",
                entry.name
            );

            match brute_force::is_satisfiable(&formula) {
                Ok(satisfiable) => {
                    assert!(satisfiable, "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(BruteForceError::TooManyVariables { .. }) => {}
                Err(error) => panic!("{}: {error}", entry.name),
            }
        }
        assert!(oracle_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_euler_manifest_holds_checked_results() {
        let name = "graph-euler";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, Hierholzer.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&Hierholzer, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            // The checksum ties this graph to the file, and it saves reading a large
            // file a second time.
            let Source::RandomWalk(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let instance = generator.instance().unwrap();
            let solution = record.solution.unwrap();
            let trail: Vec<ArcId> = solution.certificate.iter().copied().map(ArcId::new).collect();
            assert_eq!(instance.check_trail(&trail), Ok(()), "{}", entry.name);
            assert_eq!(solution.cost, CostValue::Integer(trail.len() as i128), "{}", entry.name);

            match brute_force::has_euler_trail(&instance) {
                Ok(exists) => {
                    assert!(exists, "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(BruteForceError::TooManyEulerEdges { .. }) => {}
                Err(error) => panic!("{}: {error}", entry.name),
            }
        }
        assert!(oracle_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_planarity_manifest_holds_checked_results() {
        let name = "graph-planarity";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, LeftRight.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&LeftRight, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            // The checksum ties this graph to the file, and it saves reading a large
            // file a second time.
            let graph = match &entry.source {
                Source::PlanarTriangulation(generator) => generator.graph().unwrap(),
                Source::SeriesParallel(generator) => generator.graph().unwrap(),
                _ => panic!("{} is not generated", entry.name),
            };
            let solution = record.solution.unwrap();
            // Euler's formula for a connected planar graph.
            let face_count = graph.edge_count() + 2 - graph.node_count();
            assert_eq!(
                solution.cost,
                CostValue::Integer(i128::from(face_count)),
                "{}",
                entry.name
            );
            let embedding = Embedding {
                rotation: solution.certificate.iter().copied().map(ArcId::new).collect(),
                face_count,
            };
            assert_eq!(
                planarity::Instance::new(&graph).check_embedding(&embedding),
                Ok(()),
                "{}",
                entry.name
            );

            match brute_force::is_planar(&graph) {
                Ok(is_planar) => {
                    assert!(is_planar, "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(BruteForceError::TooManyMinorNodes { .. }) => {}
                Err(error) => panic!("{}: {error}", entry.name),
            }
        }
        assert!(oracle_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_circulation_manifest_holds_checked_results() {
        let name = "graph-circulation";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, Circulation.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&Circulation, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            assert_eq!(solution.cost, CostValue::Integer(0), "{}", entry.name);
            // The checksum ties this instance to the file, and it saves reading a large
            // file a second time.
            let Source::PlantedCirculation(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let instance = generator.planted().unwrap().instance;
            assert_eq!(instance.check_flow(&solution.certificate), Ok(()), "{}", entry.name);

            match brute_force::has_feasible_flow(&instance) {
                Ok(feasible) => {
                    assert!(feasible, "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(BruteForceError::TooManyFlows { .. }) => {}
                Err(error) => panic!("{}: {error}", entry.name),
            }
        }
        assert!(oracle_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_degeneracy_manifest_holds_checked_results() {
        let name = "graph-degeneracy";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, BatageljZaversnik.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&BatageljZaversnik, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
            let cost = i64::try_from(cost).expect("an i64 run records i64 costs");
            // The checksum ties this graph to the file, and it saves reading a large
            // file a second time, which takes seconds in a debug build.
            let Source::Gnm(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let graph = generator.weighted_graph().unwrap().graph;
            let (core_numbers, order) = solution.certificate.split_at(graph.node_count() as usize);
            let order: Vec<NodeId> = order.iter().map(|&node| NodeId::new(node)).collect();
            let degeneracy = u32::try_from(cost).unwrap();
            let instance = degeneracy::Instance::new(&graph);
            assert_eq!(instance.check_decomposition(core_numbers, &order, degeneracy), Ok(()));

            let mut distinct = core_numbers.to_vec();
            distinct.sort_unstable();
            distinct.dedup();
            assert!(distinct.len() >= 3, "{} has too few shells", entry.name);

            match brute_force::core_numbers(&graph) {
                Ok(expected) => {
                    assert_eq!(core_numbers, expected, "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(BruteForceError::TooManyCoreNodes { .. }) => {}
                Err(error) => panic!("{}: {error}", entry.name),
            }
        }
        assert!(oracle_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    /// Each certificate must hold a perfect elimination order and a clique as large as the
    /// largest that the order gives, which proves it maximum, and the small entry must
    /// meet the oracle.
    #[test]
    fn the_chordal_manifest_holds_proven_optima() {
        let name = "graph-chordal";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        let adapter = MaximumCardinalitySearch;
        assert_eq!(manifest.solver, adapter.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);
            assert_eq!(record.status, Status::Optimal, "{}", entry.name);

            // The checksum ties this graph to the file, and it saves reading a large file a
            // second time, which takes seconds in a debug build.
            let graph = match &entry.source {
                Source::KTree(generator) => generator.graph().unwrap(),
                Source::RandomChordal(generator) => generator.graph().unwrap(),
                _ => panic!("{} has no generator here", entry.name),
            };
            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
            let cost = i64::try_from(cost).expect("an i64 run records i64 costs");
            let to_nodes = |ids: &[u32]| -> Vec<NodeId> { ids.iter().map(|&node| NodeId::new(node)).collect() };
            let (order, clique) = solution.certificate.split_at(graph.node_count() as usize);
            let (order, clique) = (to_nodes(order), to_nodes(clique));
            assert_eq!(chordal::Instance::new(&graph).check_elimination_order(&order), Ok(()));
            assert_eq!(colouring::Instance::new(&graph).check_clique(&clique), Ok(()));
            assert_eq!(cost, clique.len() as i64);
            // Every clique has a first node in the order, whose later neighbours hold the
            // rest, so no clique is larger than the largest of these sets.
            assert_eq!(clique.len(), largest_later_clique(&graph, &order), "{}", entry.name);

            match brute_force::clique_number(&graph) {
                Ok(clique_number) => {
                    assert_eq!(known.to_string(), format!("optimum {clique_number}"), "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(BruteForceError::TooManyInducedNodes { .. }) => {}
                Err(error) => panic!("{}: {error}", entry.name),
            }
        }
        assert!(oracle_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    /// Returns the most nodes that a node of a perfect elimination order and its
    /// neighbours after it hold.
    fn largest_later_clique(graph: &Graph, order: &[NodeId]) -> usize {
        let mut positions = vec![0; order.len()];
        for (position, node) in order.iter().enumerate() {
            positions[node.index()] = position;
        }
        let simple = SimpleGraph::new(graph);
        let later_count = |node: &NodeId| {
            let neighbours = simple.neighbours(*node).iter();
            neighbours
                .filter(|other| positions[other.index()] > positions[node.index()])
                .count()
        };
        order.iter().map(|node| later_count(node) + 1).max().unwrap_or(0)
    }

    #[test]
    fn the_min_fill_manifest_holds_proven_optima() {
        check_tree_decomposition_manifest("graph-min-fill", GreedyElimination::MinFill);
    }

    #[test]
    fn the_min_degree_manifest_holds_proven_optima() {
        check_tree_decomposition_manifest("graph-min-degree", GreedyElimination::MinDegree);
    }

    /// Each run must prove its optimum, with a width that meets the degeneracy. Its
    /// certificate must be the order whose decomposition the checker accepts, with a width
    /// one less than the largest clique of the chordal graph, which proves it the
    /// treewidth, and the small entry must meet the oracle.
    fn check_tree_decomposition_manifest(name: &str, adapter: GreedyElimination) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, adapter.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);
            assert_eq!(record.status, Status::Optimal, "{}", entry.name);

            // The checksum ties this graph to the file, and it saves reading a large file a
            // second time, which takes seconds in a debug build.
            let graph = match &entry.source {
                Source::KTree(generator) => generator.graph().unwrap(),
                Source::RandomChordal(generator) => generator.graph().unwrap(),
                _ => panic!("{} has no generator here", entry.name),
            };
            let elimination = match adapter {
                GreedyElimination::MinFill => tree_decomposition::min_fill(&graph),
                GreedyElimination::MinDegree => tree_decomposition::min_degree(&graph),
            };
            let solution = record.solution.unwrap();
            let order: Vec<u32> = elimination.order.iter().map(|node| node.index() as u32).collect();
            assert_eq!(solution.certificate, order, "{}", entry.name);
            let decomposition = &elimination.decomposition;
            let instance = tree_decomposition::Instance::new(&graph);
            assert_eq!(instance.check_tree_decomposition(decomposition), Ok(()));
            let width = decomposition.width();
            assert_eq!(solution.cost, CostValue::Integer(i128::from(width)), "{}", entry.name);
            let clique = chordal::recognise(&graph).unwrap().maximum_clique();
            assert_eq!(width as usize + 1, clique.len(), "{}", entry.name);

            match brute_force::treewidth(&graph) {
                Ok(treewidth) => {
                    assert_eq!(known.to_string(), format!("optimum {treewidth}"), "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(BruteForceError::TooManyTreewidthNodes { .. }) => {}
                Err(error) => panic!("{}: {error}", entry.name),
            }
        }
        assert!(oracle_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    /// Every optimum in the manifest must be proven, so a run that matches it must prove it
    /// too, with a clique as large as the colouring, or meet the oracle.
    #[test]
    fn the_dsatur_manifest_holds_proven_optima() {
        let name = "graph-dsatur";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        let adapter = GreedyColouring::Dsatur;
        assert_eq!(manifest.solver, adapter.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            // The checksum ties this graph to the file, and it saves reading a large file a
            // second time, which takes seconds in a debug build.
            let graph = match &entry.source {
                Source::Gnm(generator) => generator.weighted_graph().unwrap().graph,
                Source::KTree(generator) => generator.graph().unwrap(),
                _ => panic!("{} has no generator here", entry.name),
            };
            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
            let cost = i64::try_from(cost).expect("an i64 run records i64 costs");
            let colour_count = u32::try_from(cost).unwrap();
            let (colours, clique) = solution.certificate.split_at(graph.node_count() as usize);
            let clique: Vec<NodeId> = clique.iter().map(|&node| NodeId::new(node)).collect();
            let instance = colouring::Instance::new(&graph);
            assert_eq!(instance.check_colouring(colours, colour_count), Ok(()));
            assert_eq!(instance.check_clique(&clique), Ok(()));
            assert_eq!(record.bound, Some(CostValue::Integer(clique.len() as i128)));

            match brute_force::chromatic_number(&graph) {
                Ok(chromatic_number) => {
                    assert_eq!(
                        known.to_string(),
                        format!("optimum {chromatic_number}"),
                        "{}",
                        entry.name
                    );
                    oracle_checks += 1;
                }
                Err(BruteForceError::TooManyChromaticNodes { .. }) => {
                    assert_eq!(record.status, Status::Optimal, "{} has no proof", entry.name);
                }
                Err(error) => panic!("{}: {error}", entry.name),
            }
        }
        assert!(oracle_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_triangles_manifest_holds_checked_results() {
        let name = "graph-triangles";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, EdgeIterator.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&EdgeIterator, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            // The checksum ties this graph to the file, and it saves reading a large
            // file a second time, which takes seconds in a debug build.
            let graph = match &entry.source {
                Source::Gnm(generator) => generator.weighted_graph().unwrap().graph,
                Source::RingOfCliques(generator) => generator.weighted_graph().unwrap().graph,
                _ => panic!("{} is not generated", entry.name),
            };
            let counts = triangles::count_by_node_iterator(&SimpleGraph::new(&graph));
            assert_eq!(solution.certificate, counts.per_node, "{}", entry.name);
            assert_eq!(
                solution.cost,
                CostValue::Integer(i128::from(counts.total)),
                "{}",
                entry.name
            );

            if graph.node_count() <= 16 {
                assert_eq!(counts, brute_force::triangle_counts(&graph), "{}", entry.name);
                oracle_checks += 1;
            }
        }
        assert!(oracle_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_k_truss_manifest_holds_checked_results() {
        let name = "graph-k-truss";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, WangCheng.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&WangCheng, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(max_truss) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
            let max_truss = i64::try_from(max_truss).expect("an i64 run records i64 costs");
            // The checksum ties this graph to the file, and it saves reading a large
            // file a second time, which takes seconds in a debug build.
            let graph = match &entry.source {
                Source::Gnm(generator) => generator.weighted_graph().unwrap().graph,
                Source::RingOfCliques(generator) => generator.weighted_graph().unwrap().graph,
                _ => panic!("{} is not generated", entry.name),
            };
            let (truss_numbers, order) = solution.certificate.split_at(graph.edge_count() as usize);
            let truss_numbers: Vec<Option<u32>> = truss_numbers
                .iter()
                .map(|&number| (number > 0).then_some(number))
                .collect();
            let order: Vec<[NodeId; 2]> = order
                .chunks(2)
                .map(|pair| [NodeId::new(pair[0]), NodeId::new(pair[1])])
                .collect();
            let simple = SimpleGraph::new(&graph);
            let max_truss = u32::try_from(max_truss).unwrap();
            assert_eq!(
                truss::Instance::new(&simple).check_decomposition(&truss_numbers, &order, max_truss),
                Ok(()),
                "{}",
                entry.name
            );

            if graph.node_count() <= 16 {
                assert_eq!(truss_numbers, brute_force::truss_numbers(&graph), "{}", entry.name);
                oracle_checks += 1;
            }
        }
        assert!(oracle_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    /// Each optimum in the manifest must be the maximum degree of a bipartite graph or come
    /// from the oracle. Every certificate must be a proper colouring, with the maximum degree
    /// as the bound.
    #[test]
    fn the_edge_colouring_manifest_holds_checked_results() {
        let name = "graph-edge-colouring";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, MisraGries.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&MisraGries, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            // The checksum ties this graph to the file, and it saves reading a large file a
            // second time, which takes seconds in a debug build.
            let graph = match &entry.source {
                Source::Gnm(generator) => generator.weighted_graph().unwrap().graph,
                Source::RandomBipartite(generator) => generator.random_bipartite().unwrap().graph,
                _ => panic!("{} has no generator here", entry.name),
            };
            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
            // These generators give no self-loops, so every edge has a colour.
            let colours: Vec<Option<u32>> = solution
                .certificate
                .iter()
                .map(|&colour| Some(u32::try_from(colour).unwrap()))
                .collect();
            let instance = edge_colouring::Instance::new(&graph);
            assert_eq!(instance.check_colouring(&colours, u32::try_from(cost).unwrap()), Ok(()));
            let nodes = (0..graph.node_count()).map(NodeId::new);
            let maximum_degree = nodes.map(|node| graph.neighbours(node).len()).max().unwrap();
            assert_eq!(record.bound, Some(CostValue::Integer(maximum_degree as i128)));

            if two_colour(&graph).is_ok() {
                assert_eq!(known.to_string(), format!("optimum {maximum_degree}"), "{}", entry.name);
                continue;
            }
            match brute_force::chromatic_index(&graph) {
                Ok(chromatic_index) => {
                    assert_eq!(
                        known.to_string(),
                        format!("optimum {chromatic_index}"),
                        "{}",
                        entry.name
                    );
                    oracle_checks += 1;
                }
                Err(BruteForceError::TooManyChromaticIndexEdges { .. }) => {
                    assert_eq!(known.to_string(), format!("regression value {cost}"), "{}", entry.name);
                }
                Err(error) => panic!("{}: {error}", entry.name),
            }
        }
        assert!(oracle_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    /// The solver's counts must meet each known count, and on graphs small enough for the
    /// oracle, its count of maximal cliques of each size must be the oracle's.
    #[test]
    fn the_maximal_cliques_manifest_holds_checked_results() {
        let name = "graph-maximal-cliques";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, BronKerbosch.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&BronKerbosch, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            let Source::Gnm(generator) = &entry.source else {
                continue;
            };
            let graph = generator.weighted_graph().unwrap().graph;
            if graph.node_count() <= brute_force::MAX_INDUCED_NODES {
                let mut counts_by_size = Vec::new();
                for clique in brute_force::maximal_cliques(&graph).unwrap() {
                    counts_by_size.resize(counts_by_size.len().max(clique.len() + 1), 0);
                    counts_by_size[clique.len()] += 1;
                }
                assert_eq!(record.solution.unwrap().certificate, counts_by_size, "{}", entry.name);
                oracle_checks += 1;
            }
        }
        assert!(oracle_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    /// Returns how many nodes each label of `labels` has.
    fn component_sizes(labels: &[u32]) -> Vec<u32> {
        let mut sizes = vec![0; labels.len()];
        for &label in labels {
            sizes[label as usize] += 1;
        }
        sizes
    }

    /// Returns the number of parts of `graph` when its edges lose their direction.
    fn weak_component_count(graph: &Digraph) -> i64 {
        let mut sets = UnionFind::new(graph.node_count());
        let joins = graph
            .edges()
            .iter()
            .filter(|&&[source, target]| sets.union(source, target))
            .count();
        i64::from(graph.node_count()) - joins as i64
    }

    #[test]
    fn the_cut_tree_manifest_holds_checked_results() {
        let name = "graph-cut-tree";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, Gusfield.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;
        let mut search_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&Gusfield, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
            let cost = i64::try_from(cost).expect("an i64 run records i64 costs");
            let Source::RingOfCliques(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let WeightedGraph { graph, weights } = generator.weighted_graph().unwrap();
            let instance = cut_tree::Instance::new(&graph, &weights).unwrap();
            let edges = tree_edges(&solution.certificate);
            assert_eq!(instance.check_minimum(&edges), Ok(()), "{}", entry.name);
            let claimed = Solution::new(edges.clone(), cost).unwrap();
            assert_eq!(instance.check(&claimed), Ok(()), "{}", entry.name);

            // Without its moves between parents, the search returns a star around the
            // first node, whose total is this. Nodes of a clique have cuts of their own
            // that are far heavier than the links to the first node's clique.
            assert!(
                cost > star_total(&graph, &weights),
                "{} needs no moves in the tree",
                entry.name
            );

            let lightest = edges.iter().map(|edge| edge.value).min();
            let cut_instance = cut::Instance::new(&graph, &weights).unwrap();
            let CutOutcome::Optimal(global) = cut::global_minimum_cut(&cut_instance) else {
                panic!("{} has only finite weights", entry.name);
            };
            assert_eq!(lightest, Some(global.value), "{}", entry.name);

            if graph.node_count() <= brute_force::MAX_CUT_NODES {
                assert_every_pair_matches_the_oracle(&graph, &weights, &edges);
                oracle_checks += 1;
            } else {
                search_checks += 1;
            }
        }
        assert!(oracle_checks > 0);
        assert!(search_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    /// Reads a certificate of [`Gusfield`], which holds a parent and a value per node
    /// after the first.
    fn tree_edges(certificate: &[i64]) -> Vec<TreeEdge<i64>> {
        let pairs = certificate.chunks(2).zip(1..);
        pairs
            .map(|(pair, child)| TreeEdge {
                child: NodeId::new(child),
                parent: NodeId::new(pair[0] as u32),
                value: pair[1],
            })
            .collect()
    }

    /// Returns the sum of the values from the first node to each other node.
    fn star_total(graph: &Graph, weights: &[i64]) -> i64 {
        (1..graph.node_count())
            .map(|sink| {
                let instance = flow::Instance::undirected(graph, weights, NodeId::new(0), NodeId::new(sink)).unwrap();
                match flow::maximum_flow(&instance) {
                    FlowOutcome::Optimal(found) => found.value,
                    FlowOutcome::Infeasible { .. } => panic!("every weight is finite"),
                }
            })
            .sum()
    }

    fn assert_every_pair_matches_the_oracle(graph: &Graph, weights: &[i64], edges: &[TreeEdge<i64>]) {
        let total = edges.iter().map(|edge| edge.value).sum();
        let tree = cut_tree::CutTree {
            edges: edges.to_vec(),
            total,
        };
        for first in (0..graph.node_count()).map(NodeId::new) {
            for second in (0..first.index() as u32).map(NodeId::new) {
                let instance = flow::Instance::undirected(graph, weights, first, second).unwrap();
                let lowest = brute_force::minimum_cut(&instance).unwrap().unwrap();
                assert_eq!(tree.minimum_cut(first, second), Some(lowest.value));
            }
        }
    }

    /// Returns the lightest cut that splits off one node, which is all that a search
    /// without contraction can reach.
    fn lightest_node_cut(graph: &Graph, weights: &[i64]) -> i64 {
        let mut totals = vec![0; graph.node_count() as usize];
        for (&[first, second], &weight) in graph.edges().iter().zip(weights) {
            totals[first.index()] += weight;
            totals[second.index()] += weight;
        }
        totals.into_iter().min().unwrap()
    }

    /// Returns the lightest cut into or out of one node of a digraph.
    fn lightest_directed_node_cut(graph: &Digraph, weights: &[i64]) -> i64 {
        let mut inflows = vec![0; graph.node_count() as usize];
        let mut outflows = inflows.clone();
        for (&[tail, head], &weight) in graph.edges().iter().zip(weights) {
            if tail != head {
                outflows[tail.index()] += weight;
                inflows[head.index()] += weight;
            }
        }
        inflows.into_iter().chain(outflows).min().unwrap()
    }

    /// Returns the least s-t cut from node 0 to every other node and back, by Dinic.
    /// Every cut of a digraph separates node 0 from some node one way or the other, so
    /// this is the global minimum, reached without Hao and Orlin's algorithm.
    fn least_cut_from_first_node_and_back(graph: &Digraph, weights: &[i64]) -> i64 {
        let first = NodeId::new(0);
        (1..graph.node_count())
            .map(NodeId::new)
            .flat_map(|other| [(first, other), (other, first)])
            .map(|(source, sink)| {
                let instance = flow::Instance::directed(graph, weights, source, sink).unwrap();
                match flow::maximum_flow(&instance) {
                    FlowOutcome::Optimal(found) => found.value,
                    FlowOutcome::Infeasible { .. } => panic!("the weights are finite"),
                }
            })
            .min()
            .unwrap()
    }

    /// Returns the smallest s-t cut from node 0 to any other node, by Dinic. Every cut
    /// separates node 0 from some node, so this is the global minimum, reached without
    /// Stoer and Wagner's algorithm.
    fn smallest_cut_from_first_node(graph: &Graph, weights: &[i64]) -> i64 {
        (1..graph.node_count())
            .map(|sink| {
                let instance = flow::Instance::undirected(graph, weights, NodeId::new(0), NodeId::new(sink)).unwrap();
                match flow::maximum_flow(&instance) {
                    FlowOutcome::Optimal(found) => found.value,
                    FlowOutcome::Infeasible { .. } => panic!("the weights are finite"),
                }
            })
            .min()
            .unwrap()
    }

    /// Returns what repeated shortest pushes along forward arcs send, never undoing
    /// anything. That is the search with its reverse arcs crippled.
    fn forward_only_value(network: &FlowNetwork) -> i64 {
        let FlowNetwork {
            graph, source, sink, ..
        } = network;
        let mut remaining = network.capacities.clone();
        let mut value = 0;
        loop {
            let mut parents: Vec<Option<ArcId>> = vec![None; graph.node_count() as usize];
            let mut queue = VecDeque::from([*source]);
            while let Some(node) = queue.pop_front() {
                for &arc in graph.out_arcs(node) {
                    let head = graph.head(arc);
                    if head != *source && parents[head.index()].is_none() && remaining[arc.edge().index()] > 0 {
                        parents[head.index()] = Some(arc);
                        queue.push_back(head);
                    }
                }
            }
            if parents[sink.index()].is_none() {
                return value;
            }
            let mut path = Vec::new();
            let mut node = *sink;
            while let Some(arc) = parents[node.index()] {
                path.push(arc);
                node = graph.head(arc.rev());
            }
            let amount = path.iter().map(|arc| remaining[arc.edge().index()]).min().unwrap();
            for arc in path {
                remaining[arc.edge().index()] -= amount;
            }
            value += amount;
        }
    }
}
