//! The generator sources of the path-search family and the tests of its manifests.

use campion_graph::formats::sp;
use campion_graph::generators::{fill_weights, grid_digraph, random_dag, random_tree, rooted_gnm};
use campion_graph::{Digraph, NodeId};
use campion_path_search::formats::{self as path_formats, TimedDigraph};
use campion_path_search::min_ratio_cycle;
use serde::Deserialize;

/// The seeds and parameters of a weighted [`rooted_gnm`] graph. The graph and its weights
/// have a seed each, because they would otherwise share one random stream.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedRootedGnm {
    seed: u64,
    weight_seed: u64,
    nodes: u32,
    extra_edges: u32,
    min_weight: i64,
    max_weight: i64,
    /// Potentials that shift the weights, if given.
    #[serde(default)]
    potentials: Option<GeneratedPotentials>,
}

/// A potential p(v) per node from [`fill_weights`], from 0 to `max`, which turns each
/// weight w of an edge from u to v into w + p(u) − p(v). A shifted weight that overflows
/// or lands on `i64::MAX`, which is infinity, is a generation error. That leaves the weight of every
/// cycle unchanged, so weights that are not negative give an instance with negative
/// weights and no negative cycle, whose shortest paths are those of the original weights.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedPotentials {
    seed: u64,
    max: i64,
}

impl GeneratedRootedGnm {
    /// Generates the graph and returns its `p sp` file, or the reason the parameters
    /// give no graph.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let sp::WeightedDigraph { graph, weights } = self.weighted_digraph()?;
        let mut file = Vec::new();
        sp::write(&graph, &weights, &mut file).expect("there is a weight per edge and a vector cannot fail");
        Ok(file)
    }

    pub(super) fn weighted_digraph(&self) -> Result<sp::WeightedDigraph, String> {
        let graph = rooted_gnm(self.nodes, self.extra_edges, self.seed).map_err(|error| error.to_string())?;
        let mut weights = vec![0; graph.edge_count() as usize];
        fill_weights(&mut weights, self.min_weight..=self.max_weight, self.weight_seed)
            .map_err(|error| error.to_string())?;
        if let Some(GeneratedPotentials { seed, max }) = self.potentials {
            let mut potentials = vec![0; graph.node_count() as usize];
            fill_weights(&mut potentials, 0..=max, seed).map_err(|error| error.to_string())?;
            for (weight, [from, to]) in weights.iter_mut().zip(graph.edges()) {
                *weight = weight
                    .checked_add(potentials[from.index()])
                    .and_then(|shifted| shifted.checked_sub(potentials[to.index()]))
                    .filter(|&shifted| shifted != i64::MAX)
                    .ok_or("the potentials move a weight out of the finite range of i64")?;
            }
        }
        Ok(sp::WeightedDigraph { graph, weights })
    }
}

/// The seeds and parameters of a [`rooted_gnm`] graph with a weight and a transit time per
/// edge. The graph, its weights and its times have a seed each, because they would
/// otherwise share one random stream.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedTimedRootedGnm {
    seed: u64,
    weight_seed: u64,
    time_seed: u64,
    nodes: u32,
    extra_edges: u32,
    min_weight: i64,
    max_weight: i64,
    min_time: i64,
    max_time: i64,
}

impl GeneratedTimedRootedGnm {
    /// Generates the graph and returns its `p ratio` file, or the reason the parameters
    /// give no graph or one that [`min_ratio_cycle::Instance::new`] refuses.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let TimedDigraph { graph, weights, times } = self.timed_digraph()?;
        let instance = min_ratio_cycle::Instance::new(&graph, &weights, &times).map_err(|error| error.to_string())?;
        let mut file = Vec::new();
        path_formats::write(&instance, &mut file).expect("writing to a vector cannot fail");
        Ok(file)
    }

    fn timed_digraph(&self) -> Result<TimedDigraph, String> {
        let graph = rooted_gnm(self.nodes, self.extra_edges, self.seed).map_err(|error| error.to_string())?;
        let mut weights = vec![0; graph.edge_count() as usize];
        fill_weights(&mut weights, self.min_weight..=self.max_weight, self.weight_seed)
            .map_err(|error| error.to_string())?;
        let mut times = vec![0; graph.edge_count() as usize];
        fill_weights(&mut times, self.min_time..=self.max_time, self.time_seed).map_err(|error| error.to_string())?;
        Ok(TimedDigraph { graph, weights, times })
    }
}

/// The seeds and parameters of a weighted DAG in which node 0 reaches every node.
///
/// The edges of a [`random_tree`] from `seed`, each from parent to child, come first, then
/// those of a [`random_dag`] of `extra_edges` edges from `seed` plus one. Every edge then
/// runs from a lower id to a higher one, so the generator relabels the nodes and shuffles
/// the edges with keys from [`fill_weights`] and `shuffle_seed`: node 0 keeps its id, which
/// keeps it the default source, and the others take the ids 1 up in order of their keys
/// from `shuffle_seed`. The edges take the order of their keys from `shuffle_seed` plus
/// one, each keeping its weight, which the weights' seed draws in the edges' first order.
/// Equal keys keep their first order. Id order is then rarely a topological order, so a
/// solve that took the nodes in id order would give wrong distances.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedRootedDag {
    seed: u64,
    weight_seed: u64,
    shuffle_seed: u64,
    nodes: u32,
    extra_edges: u32,
    min_weight: i64,
    max_weight: i64,
}

impl GeneratedRootedDag {
    /// Generates the graph and returns its `p sp` file, or the reason the parameters
    /// give no graph.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let sp::WeightedDigraph { graph, weights } = self.weighted_digraph()?;
        let mut file = Vec::new();
        sp::write(&graph, &weights, &mut file).expect("there is a weight per edge and a vector cannot fail");
        Ok(file)
    }

    fn weighted_digraph(&self) -> Result<sp::WeightedDigraph, String> {
        let tree = random_tree(self.nodes, self.seed).map_err(|error| error.to_string())?;
        let extra =
            random_dag(self.nodes, self.extra_edges, self.seed.wrapping_add(1)).map_err(|error| error.to_string())?;
        let ends: Vec<[NodeId; 2]> = tree.edges().iter().chain(extra.edges()).copied().collect();
        let mut weights = vec![0; ends.len()];
        fill_weights(&mut weights, self.min_weight..=self.max_weight, self.weight_seed)
            .map_err(|error| error.to_string())?;

        let mut labels = vec![0; self.nodes as usize];
        let others = shuffled_positions(self.nodes.saturating_sub(1) as usize, self.shuffle_seed)?;
        for (label, other) in others.into_iter().enumerate() {
            labels[other + 1] = label as u32 + 1;
        }
        let order = shuffled_positions(ends.len(), self.shuffle_seed.wrapping_add(1))?;
        let label = |node: NodeId| labels[node.index()];
        let sources: Vec<u32> = order.iter().map(|&position| label(ends[position][0])).collect();
        let targets: Vec<u32> = order.iter().map(|&position| label(ends[position][1])).collect();
        let graph = Digraph::from_edges(self.nodes, &sources, &targets).map_err(|error| error.to_string())?;
        let weights = order.iter().map(|&position| weights[position]).collect();
        Ok(sp::WeightedDigraph { graph, weights })
    }
}

/// Returns the positions from 0 to `len` in order of a key per position from
/// [`fill_weights`] and `seed`, equal keys in position order.
fn shuffled_positions(len: usize, seed: u64) -> Result<Vec<usize>, String> {
    let mut keys = vec![0; len];
    fill_weights(&mut keys, 0..=i64::MAX, seed).map_err(|error| error.to_string())?;
    let mut positions: Vec<usize> = (0..len).collect();
    positions.sort_by_key(|&position| (keys[position], position));
    Ok(positions)
}

/// The seed and parameters of a [`grid_digraph`] with weights. Its shape has no
/// randomness, so the seed is the weights' alone.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedGridDigraph {
    seed: u64,
    rows: u32,
    columns: u32,
    min_weight: i64,
    max_weight: i64,
}

impl GeneratedGridDigraph {
    /// Generates the graph and returns its `p sp` file, or the reason the parameters give
    /// no graph.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let sp::WeightedDigraph { graph, weights } = self.weighted_digraph()?;
        let mut file = Vec::new();
        sp::write(&graph, &weights, &mut file).expect("there is a weight per edge and a vector cannot fail");
        Ok(file)
    }

    fn weighted_digraph(&self) -> Result<sp::WeightedDigraph, String> {
        let graph = grid_digraph(self.rows, self.columns).map_err(|error| error.to_string())?;
        let mut weights = vec![0; graph.edge_count() as usize];
        fill_weights(&mut weights, self.min_weight..=self.max_weight, self.seed).map_err(|error| error.to_string())?;
        Ok(sp::WeightedDigraph { graph, weights })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::env;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process;

    use campion_core::{Solution, SolutionChecker};
    use campion_graph::{EdgeId, NodeId, directed_bfs, scc};
    use campion_path_search::all_pairs::{self, AllPairsError};
    use campion_path_search::bellman_ford::{self, ShortestPathsOutcome};
    use campion_path_search::brute_force::BruteForceError::TooManyPathSteps;
    use campion_path_search::contraction_hierarchy::{self, ContractionHierarchy as Hierarchy};
    use campion_path_search::min_mean_cycle::{self, MinMeanCycleOutcome};
    use campion_path_search::min_ratio_cycle::MinRatioCycleOutcome;
    use campion_path_search::runner::{
        AStar, BellmanFord, Bidirectional, ContractionHierarchy, DagPaths, Dijkstra, FloydWarshall, Johnson,
        MinMeanCycle, MinRatioCycle, Yen,
    };
    use campion_path_search::single_source::{self, ShortestPaths};
    use campion_path_search::yen::SimplePath;
    use campion_path_search::{dag_paths, dijkstra, floyd_warshall, johnson};
    use campion_runner::{Adapter, CostValue, RecordedCost, run};

    use super::*;
    use crate::cache::Cache;
    use crate::manifest::{Entry, Manifest, Source};

    #[test]
    fn the_dijkstra_manifest_holds_checked_results() {
        let name = "path-search-dijkstra";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        let adapter = Dijkstra::default();
        assert_eq!(manifest.solver, adapter.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;
        let mut search_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record), None, "{}", entry.name);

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
            let instance = single_source::Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
            let paths = dijkstra::shortest_paths(&instance).unwrap();
            let distances: Vec<CostValue> = paths.distances.iter().map(|&distance| distance.to_value()).collect();
            assert_eq!(solution.certificate, distances, "{}", entry.name);
            assert_eq!(instance.check(&Solution::new(paths.clone(), cost).unwrap()), Ok(()));

            // The generator's tree holds the first n - 1 edges, so a search along the tree
            // alone would miss the extra arc that a parent here takes.
            let tree_edges = graph.node_count() as usize - 1;
            let takes_extra_arc = paths.parents.iter().flatten().any(|edge| edge.index() >= tree_edges);
            assert!(takes_extra_arc, "{} needs no extra arc", entry.name);
            // A search that counts arcs rather than adding weights would miss a path of
            // more arcs than the fewest.
            let levels = directed_bfs(&graph, NodeId::new(0)).levels;
            let takes_more_arcs = (0..graph.node_count())
                .map(NodeId::new)
                .any(|node| arcs_to(&graph, &paths, node) > levels[node.index()].unwrap());
            assert!(takes_more_arcs, "{} needs no path of more arcs", entry.name);

            match campion_path_search::brute_force::shortest_distances(&instance) {
                Ok(oracle) => {
                    assert_eq!(oracle, paths.distances, "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(TooManyPathSteps) => search_checks += 1,
                Err(error) => panic!("{}: {error}", entry.name),
            }
        }
        assert!(oracle_checks > 0);
        assert!(search_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_contraction_hierarchy_manifest_holds_checked_results() {
        let mut shortcut_checks = 0;
        assert_point_to_point_manifest_holds_checked_results(
            "path-search-contraction-hierarchy",
            &ContractionHierarchy::default(),
            |entry, graph, weights| {
                // A query on a hierarchy without shortcuts would be a plain search. Building
                // the largest hierarchy a second time would double the test's time in a debug
                // build.
                if graph.node_count() <= 1000 {
                    let hierarchy = Hierarchy::build(graph, weights).unwrap();
                    assert!(hierarchy.shortcut_count() > 0, "{} has no shortcuts", entry.name);
                    shortcut_checks += 1;
                }
            },
        );
        assert!(shortcut_checks > 1);
    }

    #[test]
    fn the_astar_manifest_holds_checked_results() {
        let adapter = AStar::default();
        assert_eq!(adapter.solver().configuration["heuristic"], "zero");
        assert_point_to_point_manifest_holds_checked_results("path-search-astar", &adapter, |_, _, _| {});
    }

    #[test]
    fn the_bidirectional_manifest_holds_checked_results() {
        assert_point_to_point_manifest_holds_checked_results(
            "path-search-bidirectional",
            &Bidirectional::default(),
            |_, _, _| {},
        );
    }

    /// Runs Yen's algorithm on every grid of its manifest, from the first node to the last,
    /// and checks from the input that the recorded paths are ten simple paths between them,
    /// none repeated, in order, with lengths that sum to the cost. The first must be as short
    /// as a checked Dijkstra solve gives, and all must equal the oracle's where it fits.
    #[test]
    fn the_yen_manifest_holds_checked_results() {
        let name = "path-search-yen";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        let adapter = Yen::default();
        assert_eq!(manifest.solver, adapter.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;
        let mut search_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let Source::GridDigraph(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let sp::WeightedDigraph { graph, weights } = generator.weighted_digraph().unwrap();
            let [source, target] = [NodeId::new(0), NodeId::new(graph.node_count() - 1)];
            let paths = recorded_simple_paths(&graph, &weights, [source, target], &solution.certificate);
            assert_eq!(paths.len(), Yen::DEFAULT_K, "{}", entry.name);
            assert!(paths.is_sorted(), "{}", entry.name);
            let lengths: i64 = paths.iter().map(|path| path.length).sum();
            assert_eq!(solution.cost, CostValue::Integer(lengths.into()), "{}", entry.name);

            let instance = single_source::Instance::directed(&graph, &weights, source).unwrap();
            let shortest = dijkstra::shortest_paths(&instance).unwrap();
            assert_eq!(
                instance.check_shortest_paths(&shortest.distances, &shortest.parents),
                Ok(())
            );
            assert_eq!(paths[0].length, shortest.distances[target.index()], "{}", entry.name);

            match campion_path_search::brute_force::shortest_simple_paths(&instance, target, Yen::DEFAULT_K) {
                Ok(oracle) => {
                    assert_eq!(paths, oracle, "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(TooManyPathSteps) => search_checks += 1,
                Err(error) => panic!("{}: {error}", entry.name),
            }
        }
        assert!(oracle_checks > 0);
        assert!(search_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    /// Reads the paths of a Yen certificate, each an edge count and then its edge ids, and
    /// confirms from the input that each runs along arcs of `graph` from `source` to
    /// `target` without visiting a node twice, and that no path repeats.
    fn recorded_simple_paths(
        graph: &Digraph,
        weights: &[i64],
        [source, target]: [NodeId; 2],
        certificate: &[usize],
    ) -> Vec<SimplePath> {
        let mut paths = Vec::new();
        let mut rest = certificate;
        while let Some((&count, after)) = rest.split_first() {
            let (edges, after) = after.split_at(count);
            rest = after;
            let mut visited = HashSet::from([source]);
            let mut node = source;
            for &edge in edges {
                let [from, to] = graph.edges()[edge];
                assert_eq!(from, node, "edge {edge} does not leave node {node:?}");
                assert!(visited.insert(to), "node {to:?} is visited twice");
                node = to;
            }
            assert_eq!(node, target);
            let edges: Vec<EdgeId> = edges.iter().map(|&edge| EdgeId::new(edge as u32)).collect();
            let length = edges.iter().map(|edge| weights[edge.index()]).sum();
            paths.push(SimplePath { length, edges });
        }
        let distinct: HashSet<&[EdgeId]> = paths.iter().map(|path| path.edges.as_slice()).collect();
        assert_eq!(distinct.len(), paths.len(), "a path repeats");
        paths
    }

    /// Runs `adapter` on every instance of the manifest `name`, a generated grid digraph
    /// queried from its first node to its last, and checks each path with `check_query`. It
    /// compares the distance with the oracle where the oracle fits, and elsewhere asserts
    /// that the path has more arcs than the fewest. It passes each entry's graph and weights
    /// to `check_entry` for checks of its own.
    fn assert_point_to_point_manifest_holds_checked_results<A>(
        name: &str,
        adapter: &A,
        mut check_entry: impl FnMut(&Entry, &Digraph, &[i64]),
    ) where
        A: Adapter<Instance = sp::WeightedDigraph, Cost = i64, Assignment = Vec<usize>>,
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
            assert_eq!(known.contradiction(&record), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
            let cost = i64::try_from(cost).expect("an i64 run records i64 costs");
            let Source::GridDigraph(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let sp::WeightedDigraph { graph, weights } = generator.weighted_digraph().unwrap();
            let source = NodeId::new(0);
            let target = NodeId::new(graph.node_count() - 1);
            let instance = single_source::Instance::directed(&graph, &weights, source).unwrap();
            let edges: Vec<EdgeId> = solution
                .certificate
                .iter()
                .map(|&edge| EdgeId::new(edge as u32))
                .collect();
            assert_eq!(
                contraction_hierarchy::check_query(&instance, target, Some(cost), &edges),
                Ok(()),
                "{}",
                entry.name
            );
            check_entry(entry, &graph, &weights);

            match campion_path_search::brute_force::shortest_distances(&instance) {
                Ok(oracle) => {
                    assert_eq!(oracle[target.index()], cost, "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(TooManyPathSteps) => {
                    // A search that counts arcs rather than adding weights would miss a path
                    // of more arcs than the fewest.
                    let level = directed_bfs(&graph, source).levels[target.index()].unwrap();
                    assert!(
                        edges.len() > level as usize,
                        "{} needs no path of more arcs",
                        entry.name
                    );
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
    fn the_bellman_ford_manifest_holds_checked_results() {
        let name = "path-search-bellman-ford";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        let adapter = BellmanFord::default();
        assert_eq!(manifest.solver, adapter.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;
        let mut search_checks = 0;
        let mut most_passes = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
            let cost = i64::try_from(cost).expect("an i64 run records i64 costs");
            // The checksum ties this graph to the file, as in the Dijkstra manifest test.
            let Source::RootedGnm(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let sp::WeightedDigraph { graph, weights } = generator.weighted_digraph().unwrap();
            let instance = single_source::Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
            assert!(
                instance.first_negative_edge().is_some(),
                "{} has no negative weight",
                entry.name
            );
            let ShortestPathsOutcome::Optimal(paths) = bellman_ford::shortest_paths(&instance).unwrap() else {
                panic!("{} has a negative cycle", entry.name);
            };
            let distances: Vec<CostValue> = paths.distances.iter().map(|&distance| distance.to_value()).collect();
            assert_eq!(solution.certificate, distances, "{}", entry.name);
            assert!(paths.distances.iter().any(|&distance| distance < 0), "{}", entry.name);
            assert_eq!(instance.check(&Solution::new(paths.clone(), cost).unwrap()), Ok(()));
            most_passes = most_passes.max(passes_in_edge_order(&graph, &weights));

            match campion_path_search::brute_force::shortest_distances(&instance) {
                Ok(oracle) => {
                    assert_eq!(oracle, paths.distances, "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(TooManyPathSteps) => search_checks += 1,
                Err(error) => panic!("{}: {error}", entry.name),
            }
        }
        assert!(oracle_checks > 0);
        assert!(search_checks > 0);
        // The edge order does not follow the paths, so a solve needs several passes, and
        // one that stopped early would fail the check above.
        assert!(most_passes >= 8, "the instances need only {most_passes} passes");
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_floyd_warshall_manifest_holds_checked_results() {
        assert_all_pairs_manifest(
            "path-search-floyd-warshall",
            &FloydWarshall,
            floyd_warshall::shortest_paths,
            johnson::shortest_paths,
        );
    }

    #[test]
    fn the_johnson_manifest_holds_checked_results() {
        assert_all_pairs_manifest(
            "path-search-johnson",
            &Johnson,
            johnson::shortest_paths,
            floyd_warshall::shortest_paths,
        );
    }

    type AllPairsSolver =
        fn(&all_pairs::Instance<'_, i64>) -> Result<all_pairs::ShortestPathsOutcome<i64>, AllPairsError>;

    /// Runs the manifest `name` with `adapter`, checks every result, compares it with
    /// `other` on graphs of up to 300 nodes, where Floyd-Warshall takes well under a second
    /// in a debug build, and with the oracle from every node where it is small enough.
    fn assert_all_pairs_manifest<A>(name: &str, adapter: &A, solve: AllPairsSolver, other: AllPairsSolver)
    where
        A: Adapter<Instance = sp::WeightedDigraph, Cost = i64, Assignment = Vec<CostValue>>,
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
            assert_eq!(known.contradiction(&record), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
            let cost = i64::try_from(cost).expect("an i64 run records i64 costs");
            // The checksum ties this graph to the file, as in the Dijkstra manifest test.
            let Source::RootedGnm(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let sp::WeightedDigraph { graph, weights } = generator.weighted_digraph().unwrap();
            assert!(
                weights.iter().any(|&weight| weight < 0),
                "{} has no negative weight",
                entry.name
            );
            let instance = all_pairs::Instance::directed(&graph, &weights).unwrap();
            let all_pairs::ShortestPathsOutcome::Optimal(paths) = solve(&instance).unwrap() else {
                panic!("{} has a negative cycle", entry.name);
            };
            let distances: Vec<CostValue> = paths.distances.iter().map(|&distance| distance.to_value()).collect();
            assert_eq!(solution.certificate, distances, "{}", entry.name);
            assert!(paths.distances.iter().any(|&distance| distance < 0), "{}", entry.name);
            assert_eq!(instance.check(&Solution::new(paths.clone(), cost).unwrap()), Ok(()));

            if graph.node_count() <= 300 {
                let all_pairs::ShortestPathsOutcome::Optimal(others) = other(&instance).unwrap() else {
                    panic!("{} has a negative cycle", entry.name);
                };
                assert_eq!(others.distances, paths.distances, "{}", entry.name);
            }
            match oracle_distances(&graph, &weights) {
                Ok(oracle) => {
                    assert_eq!(oracle, paths.distances, "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(TooManyPathSteps) => search_checks += 1,
                Err(error) => panic!("{}: {error}", entry.name),
            }
        }
        assert!(oracle_checks > 0);
        assert!(search_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    /// Returns the oracle's distances from every node, row by row.
    fn oracle_distances(
        graph: &Digraph,
        weights: &[i64],
    ) -> Result<Vec<i64>, campion_path_search::brute_force::BruteForceError> {
        let mut distances = Vec::new();
        for source in (0..graph.node_count()).map(NodeId::new) {
            let instance = single_source::Instance::directed(graph, weights, source).unwrap();
            distances.extend(campion_path_search::brute_force::shortest_distances(&instance)?);
        }
        Ok(distances)
    }

    #[test]
    fn the_dag_paths_manifest_holds_checked_results() {
        let name = "path-search-dag-paths";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        let adapter = DagPaths::default();
        assert_eq!(manifest.solver, adapter.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;
        let mut search_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
            let cost = i64::try_from(cost).expect("an i64 run records i64 costs");
            // The checksum ties this graph to the file, as in the Dijkstra manifest test.
            let Source::RootedDag(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let sp::WeightedDigraph { graph, weights } = generator.weighted_digraph().unwrap();
            let instance = single_source::Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
            let paths = dag_paths::shortest_paths(&instance).unwrap();
            let distances: Vec<CostValue> = paths.distances.iter().map(|&distance| distance.to_value()).collect();
            assert_eq!(solution.certificate, distances, "{}", entry.name);
            assert_eq!(instance.check(&Solution::new(paths.clone(), cost).unwrap()), Ok(()));
            let ShortestPathsOutcome::Optimal(bellman_ford) = bellman_ford::shortest_paths(&instance).unwrap() else {
                panic!("{} has a negative cycle", entry.name);
            };
            assert_eq!(bellman_ford.distances, paths.distances, "{}", entry.name);
            assert_ne!(
                distances_in_id_order(&graph, &weights),
                paths.distances,
                "{} needs no topological order",
                entry.name
            );
            let longest = dag_paths::longest_paths(&instance).unwrap();
            assert_eq!(instance.check_longest_paths(&longest.lengths, &longest.parents), Ok(()));
            assert!(longest.lengths.iter().all(Option::is_some), "{}", entry.name);

            match campion_path_search::brute_force::shortest_distances(&instance) {
                Ok(oracle) => {
                    assert_eq!(oracle, paths.distances, "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(TooManyPathSteps) => search_checks += 1,
                Err(error) => panic!("{}: {error}", entry.name),
            }
        }
        assert!(oracle_checks > 0);
        assert!(search_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_min_mean_cycle_manifest_holds_checked_results() {
        let name = "path-search-min-mean-cycle";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        let adapter = MinMeanCycle;
        assert_eq!(manifest.solver, adapter.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record), None, "{}", entry.name);

            // The checksum ties this graph to the file, as in the Dijkstra manifest test.
            let Source::RootedGnm(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let sp::WeightedDigraph { graph, weights } = generator.weighted_digraph().unwrap();
            assert!(
                weights.iter().any(|&weight| weight < 0),
                "{} has no negative weight",
                entry.name
            );
            let components = scc::strongly_connected_components(&graph).count;
            assert!(components > 1, "{} has one component", entry.name);
            let instance = min_mean_cycle::Instance::new(&graph, &weights).unwrap();
            let MinMeanCycleOutcome::Optimal(found) = min_mean_cycle::solve(&instance) else {
                panic!("{} has no cycle", entry.name);
            };
            let edges: Vec<usize> = found.cycle.edges.iter().map(|edge| edge.index()).collect();
            assert_eq!(record.solution.unwrap().certificate, edges, "{}", entry.name);
            assert_eq!(instance.check_mean_cycle(&found), Ok(()), "{}", entry.name);

            // Karp takes O(nm) time, which on the largest graph is too slow for a debug build.
            if graph.node_count() <= 2000 {
                let oracle = campion_path_search::brute_force::minimum_cycle_mean(&instance);
                assert_eq!(oracle, Some(found.mean), "{}", entry.name);
                oracle_checks += 1;
            }
        }
        assert!(oracle_checks > 1);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_min_ratio_cycle_manifest_holds_checked_results() {
        let name = "path-search-min-ratio-cycle";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        let adapter = MinRatioCycle;
        assert_eq!(manifest.solver, adapter.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record), None, "{}", entry.name);

            // The checksum ties this graph to the file, as in the Dijkstra manifest test.
            let Source::TimedRootedGnm(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let TimedDigraph { graph, weights, times } = generator.timed_digraph().unwrap();
            let components = scc::strongly_connected_components(&graph).count;
            assert!(components > 1, "{} has one component", entry.name);
            let instance = min_ratio_cycle::Instance::new(&graph, &weights, &times).unwrap();
            let MinRatioCycleOutcome::Optimal(found) = min_ratio_cycle::solve(&instance) else {
                panic!("{} has no cycle", entry.name);
            };
            let edges: Vec<usize> = found.cycle.edges.iter().map(|edge| edge.index()).collect();
            assert_eq!(record.solution.unwrap().certificate, edges, "{}", entry.name);
            assert_eq!(instance.check_ratio_cycle(&found), Ok(()), "{}", entry.name);

            // The oracle enumerates simple cycles, which only the smallest graph allows.
            if graph.node_count() <= 10 {
                let oracle = campion_path_search::brute_force::minimum_cycle_ratio(&instance);
                assert_eq!(oracle, Some(found.ratio), "{}", entry.name);
                oracle_checks += 1;
            }
        }
        assert_eq!(oracle_checks, 1);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn a_rooted_dag_reaches_every_node_and_takes_no_id_order() {
        let generator = GeneratedRootedDag {
            seed: 2,
            weight_seed: 4,
            shuffle_seed: 5,
            nodes: 30,
            extra_edges: 40,
            min_weight: 1,
            max_weight: 1,
        };
        let sp::WeightedDigraph { graph, .. } = generator.weighted_digraph().unwrap();

        assert_eq!(graph.edge_count(), 29 + 40);
        assert!(scc::topological_order(&graph).is_ok());
        assert!(graph.edges().iter().any(|&[from, to]| from > to));
        assert!(directed_bfs(&graph, NodeId::new(0)).levels.iter().all(Option::is_some));
        let too_many = GeneratedRootedDag {
            extra_edges: 30 * 29 / 2 + 1,
            ..generator
        };
        assert!(too_many.generate().is_err());
    }

    /// Returns the distances from node 0 that relaxing the arcs out of each node once, in
    /// id order rather than a topological order, gives.
    fn distances_in_id_order(graph: &Digraph, weights: &[i64]) -> Vec<i64> {
        let mut distances = vec![i64::MAX; graph.node_count() as usize];
        distances[0] = 0;
        for node in (0..graph.node_count()).map(NodeId::new) {
            let from = distances[node.index()];
            if from == i64::MAX {
                continue;
            }
            for &arc in graph.out_arcs(node) {
                let head = graph.head(arc);
                distances[head.index()] = distances[head.index()].min(from + weights[arc.edge().index()]);
            }
        }
        distances
    }

    #[test]
    fn potentials_that_overflow_a_weight_are_a_generation_error() {
        let generator = |weight: i64| GeneratedRootedGnm {
            seed: 2,
            weight_seed: 4,
            nodes: 10,
            extra_edges: 20,
            min_weight: weight,
            max_weight: weight,
            potentials: Some(GeneratedPotentials { seed: 5, max: 2000 }),
        };

        assert!(generator(i64::MAX - 1).generate().is_err());
        assert!(generator(i64::MIN + 1).generate().is_err());
        assert!(generator(1000).generate().is_ok());
    }

    /// Returns how many passes over the edges in id order, each lowering distances from
    /// node 0 in place, it takes until a pass lowers nothing, that pass included. The
    /// graph must have no negative cycle.
    fn passes_in_edge_order(graph: &Digraph, weights: &[i64]) -> u32 {
        let mut distances = vec![i64::MAX; graph.node_count() as usize];
        distances[0] = 0;
        let mut passes = 0;
        loop {
            passes += 1;
            let mut is_lowered = false;
            for (&[from, to], &weight) in graph.edges().iter().zip(weights) {
                let from = distances[from.index()];
                if from != i64::MAX && from + weight < distances[to.index()] {
                    distances[to.index()] = from + weight;
                    is_lowered = true;
                }
            }
            if !is_lowered {
                return passes;
            }
        }
    }

    /// Returns how many arcs the parents of `node` follow back to the source.
    fn arcs_to(graph: &Digraph, paths: &ShortestPaths<i64>, mut node: NodeId) -> u32 {
        let mut arcs = 0;
        while let Some(edge) = paths.parents[node.index()] {
            node = graph.ends(edge)[0];
            arcs += 1;
        }
        arcs
    }
}
