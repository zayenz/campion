//! Instance manifests.
//!
//! A manifest is a TOML file with a solver, a time limit and a list of instances:
//!
//! ```toml
//! solver = "pbqp.brute_force"
//! time_limit_seconds = 60
//!
//! [[instance]]
//! name = "uniform-12-1.pbqp"
//! sha256 = "9712ae86923f9ae17ccc2e22d5028c1f4c594db8acedd0847eade6e0c873a310"
//! known = { optimum = "-267" }
//! options = { k = 15, seed = 1 }
//!
//! [instance.source.uniform]
//! seed = 1
//! nodes = 12
//! max_options = 4
//! edge_percent = 30
//! forbidden_percent = 2
//! max_magnitude = 100
//!
//! [[instance]]
//! name = "public.pbqp.gz"
//! sha256 = "..."
//! source = { url = "https://example.org/public.pbqp.gz" }
//! ```
//!
//! - `solver` is the id of the one solver that runs every entry, as a run record
//!   shows it. It is required, and `campion-bench` refuses an id it does not
//!   know.
//! - `time_limit_seconds` is the limit of every run, so that a set has the one
//!   fixed limit that PAR2 needs.
//! - `objective` is optional, and says which way the solver optimises the
//!   recorded cost: `minimise`, the default, or `maximise`. The check of a
//!   `known` value follows it, as [`Objective`] describes.
//! - `node_limit` is optional, and stops every run after that many search
//!   nodes as well, so that two solver versions can be compared on the same
//!   work. No committed manifest sets it.
//! - `name` is the file name in the cache, with its format and compression
//!   suffixes, because those tell the runner how to open the file. A generated
//!   PBQP entry uses `.pbqp`, a generated graph entry `.dimacs`, a generated
//!   stable matching entry `.stable`, a generated clustering entry `.points` and a
//!   generated machine-scheduling entry `.machine`.
//! - `sha256` covers the file as it was fetched or generated, before any
//!   decompression, so it is checked before anything reads the file and it
//!   matches what an upstream publishes. A record's `instance.sha256` covers the
//!   decompressed bytes instead, so the two differ for a compressed file.
//! - `source` is a `url` or a generator. `curl` fetches a URL, which may be a
//!   `file://` one.
//! - `known` is optional, and [`Known`] defines it, including the tolerance
//!   with which an `f64` cost matches it.
//! - `options` is optional, and configures the adapter that runs the entry. Its
//!   values are TOML integers, finite floats, booleans or strings. Each solver
//!   declares the keys it accepts, as [`Options`] describes, and
//!   `campion-bench` refuses an unknown key or a mistyped value before it
//!   fetches, generates or solves anything. The bench record stores the table as
//!   written, so a recorded run can be repeated.
//!
//! The `sha256` of a generated entry pins both the generator's stream and the
//! output of the family's writer, which is `.pbqp`, DIMACS `p edge`, DIMACS `p asn`,
//! DIMACS `p max`, DIMACS `p sp`, DIMACS `p min`, Campion's `p ratio`, Campion's native
//! project format, Campion's native machine-scheduling format, Campion's stable matching
//! format or the clustering points format. A
//! change to either must update the manifests and their known values in the same
//! commit, and makes earlier results incomparable.

use std::fs;
use std::path::Path;
use std::time::Duration;

use campion_clustering::Points;
use campion_clustering::formats::write_points;
use campion_clustering::generators::{GaussianMixture, LineClusters, gaussian_mixture, line_clusters};
use campion_core::Limits;
use campion_flow::Network;
use campion_flow::generators::Netgen;
use campion_graph::formats::edge::{self, WeightedGraph};
use campion_graph::formats::max::{self, FlowNetwork};
use campion_graph::formats::{asn, min, sp};
use campion_graph::generators::{
    GeneratorError, RandomBipartite, directed_gnm, fill_weights, gnm, grid_digraph, grid_network, k_tree,
    partial_k_tree, random_bipartite, random_chordal, random_dag, random_tree, ring_of_cliques, rooted_gnm,
    series_parallel,
};
use campion_graph::{Digraph, Graph, NodeId};
use campion_machine_scheduling::formats::machine;
use campion_machine_scheduling::generators::{
    self as machine_generators, Environment, Parameters as MachineParameters,
};
use campion_machine_scheduling::{Instance as MachineInstance, Objective as MachineObjective};
use campion_path_search::formats::{self as path_formats, TimedDigraph};
use campion_path_search::min_ratio_cycle;
use campion_pbqp::Instance;
use campion_pbqp::formats;
use campion_pbqp::generators::{Grid, Isel, Pairwise, Regalloc, Uniform, grid, isel, regalloc, uniform};
use campion_project_scheduling::Project;
use campion_project_scheduling::formats::project;
use campion_project_scheduling::generators::{self, MaximumLags, Network as ProjectNetwork};
use campion_stable_matching::formats::{write_roommates, write_two_sided};
use campion_stable_matching::generators::{UniformRoommates, UniformTwoSided};
use campion_stable_matching::{Roommates, TwoSided};
use serde::Deserialize;

use crate::BenchError;
use crate::known::{Known, Objective};
use crate::options::Options;

/// A set of instances and the limit to run them with.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// The id of the solver that runs every entry.
    pub solver: String,
    time_limit_seconds: u64,
    #[serde(default)]
    node_limit: Option<u64>,
    /// Which way the solver optimises the recorded cost.
    #[serde(default)]
    pub objective: Objective,
    #[serde(rename = "instance")]
    pub instances: Vec<Entry>,
}

impl Manifest {
    /// Reads and validates the manifest at `path`.
    pub fn load(path: &Path) -> Result<Self, BenchError> {
        let invalid = |reason: String| BenchError::Manifest {
            path: path.to_owned(),
            reason,
        };
        let text = fs::read_to_string(path).map_err(|error| invalid(error.to_string()))?;
        let manifest: Self = toml::from_str(&text).map_err(|error| invalid(error.to_string()))?;
        for entry in &manifest.instances {
            entry.validate().map_err(invalid)?;
        }
        Ok(manifest)
    }

    /// Returns the limits of every run.
    pub fn limits(&self) -> Limits {
        Limits {
            time: Some(Duration::from_secs(self.time_limit_seconds)),
            nodes: self.node_limit,
        }
    }
}

/// One instance of a manifest.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// The file's name, with its format and compression suffixes.
    pub name: String,
    /// The lower-case hex SHA-256 of the file before any decompression.
    pub sha256: String,
    /// Where the file comes from.
    pub source: Source,
    /// What is known about the instance's cost.
    pub known: Option<Known>,
    /// The settings of the adapter that runs the entry.
    #[serde(default)]
    pub options: Options,
}

impl Entry {
    /// Checks the fields that form a path in the cache, and the options.
    fn validate(&self) -> Result<(), String> {
        if Path::new(&self.name).file_name() != Some(self.name.as_ref()) {
            return Err(format!("'{}' is not a plain file name", self.name));
        }
        let is_digest = self.sha256.len() == 64
            && self
                .sha256
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
        if !is_digest {
            return Err(format!("the sha256 of {} is not 64 lower-case hex digits", self.name));
        }
        self.options
            .validate()
            .map_err(|reason| format!("{} has an invalid option: {reason}", self.name))
    }
}

/// Where an instance file comes from.
///
/// To add a generator, add a variant with a struct of its seed and parameters.
/// Give the struct a `generate` method that returns the file's bytes, as
/// [`GeneratedUniform::generate`] does, and call it from a new arm in
/// [`Cache::instance`](crate::cache::Cache::instance).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// A URL for `curl` to fetch.
    Url(String),
    /// The output of [`uniform`].
    Uniform(GeneratedUniform),
    /// The output of [`regalloc`].
    Regalloc(GeneratedRegalloc),
    /// The output of [`grid`].
    Grid(GeneratedGrid),
    /// The output of [`isel`].
    Isel(GeneratedIsel),
    /// The output of [`gnm`] with weights from [`fill_weights`].
    Gnm(GeneratedGnm),
    /// The output of [`random_bipartite`], with no costs.
    RandomBipartite(GeneratedBipartite),
    /// The output of [`random_bipartite`] with costs from [`fill_weights`].
    RandomAssignment(GeneratedAssignment),
    /// The output of [`grid_network`], with capacities from [`fill_weights`] inside the
    /// grid and infinite ones on the terminals' edges.
    GridNetwork(GeneratedGridNetwork),
    /// The output of [`ring_of_cliques`], with weights from [`fill_weights`], one range
    /// for the cliques and one for the bridges.
    RingOfCliques(GeneratedRingOfCliques),
    /// The output of [`directed_gnm`], with every weight zero.
    DirectedGnm(GeneratedDirectedGnm),
    /// The output of [`rooted_gnm`] with weights from [`fill_weights`], which
    /// potentials can turn negative.
    RootedGnm(GeneratedRootedGnm),
    /// The output of [`rooted_gnm`] with weights and times from [`fill_weights`].
    TimedRootedGnm(GeneratedTimedRootedGnm),
    /// A [`random_tree`] and a [`random_dag`] on the same nodes, with weights from
    /// [`fill_weights`], relabelled and shuffled.
    RootedDag(GeneratedRootedDag),
    /// The output of [`grid_digraph`] with weights from [`fill_weights`].
    GridDigraph(GeneratedGridDigraph),
    /// The output of [`k_tree`], with no weights.
    KTree(GeneratedKTree),
    /// The output of [`partial_k_tree`], with no weights.
    PartialKTree(GeneratedPartialKTree),
    /// The output of [`random_chordal`], with no weights.
    RandomChordal(GeneratedRandomChordal),
    /// The output of [`series_parallel`], with no weights.
    SeriesParallel(GeneratedSeriesParallel),
    /// The output of [`Netgen::generate`].
    Netgen(GeneratedNetgen),
    /// The output of [`generators::precedence_only`], a project of lags without
    /// resources.
    PrecedenceOnly(GeneratedPrecedenceOnly),
    /// The output of [`generators::maximum_lags`], a feasible project of minimum and
    /// maximum lags without resources.
    MaximumLags(GeneratedMaximumLags),
    /// The output of [`machine_generators::generate`] on one
    /// machine, without release dates or precedences.
    SingleMachine(GeneratedSingleMachine),
    /// The output of [`UniformTwoSided::generate`].
    UniformTwoSided(GeneratedUniformTwoSided),
    /// The output of [`UniformRoommates::generate`].
    UniformRoommates(GeneratedUniformRoommates),
    /// The output of [`gaussian_mixture`], with `f64` coordinates.
    GaussianMixture(GeneratedGaussianMixture),
    /// The output of [`line_clusters`], with `f64` coordinates.
    LineClusters(GeneratedLineClusters),
}

/// The seed and parameters of a [`uniform`] instance.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedUniform {
    seed: u64,
    nodes: usize,
    max_options: usize,
    edge_percent: u32,
    forbidden_percent: u32,
    max_magnitude: u32,
}

impl GeneratedUniform {
    /// Generates the instance and returns its `.pbqp` file, or the reason the
    /// parameters give no instance. Its costs are the draws themselves, and
    /// another scale would change the file and so the entry's checksum.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let parameters = Uniform {
            nodes: self.nodes,
            max_options: self.max_options,
            edge_percent: self.edge_percent,
            forbidden_percent: self.forbidden_percent,
            max_magnitude: self.max_magnitude,
        };
        let instance = uniform(&parameters, self.seed, |draw| draw).map_err(|error| error.to_string())?;
        Ok(pbqp_file(&instance))
    }
}

/// The seed and parameters of a [`regalloc`] instance.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedRegalloc {
    seed: u64,
    nodes: usize,
    program_points: u32,
    max_live_range: u32,
    registers: usize,
    single_percent: u32,
    remat_percent: u32,
    coalesce_percent: u32,
    max_cost: u32,
}

impl GeneratedRegalloc {
    /// Generates the instance and returns its `.pbqp` file, as
    /// [`GeneratedUniform::generate`] does.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let parameters = Regalloc {
            nodes: self.nodes,
            program_points: self.program_points,
            max_live_range: self.max_live_range,
            registers: self.registers,
            single_percent: self.single_percent,
            remat_percent: self.remat_percent,
            coalesce_percent: self.coalesce_percent,
            max_cost: self.max_cost,
        };
        let instance = regalloc(&parameters, self.seed, |draw| draw).map_err(|error| error.to_string())?;
        Ok(pbqp_file(&instance))
    }
}

/// The seed and parameters of a [`grid`] instance. The pairwise term is
/// `pairwise = "potts"`, `pairwise = "random"` or
/// `pairwise = { truncated_linear = { truncation = 2 } }`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedGrid {
    seed: u64,
    width: usize,
    height: usize,
    labels: usize,
    max_cost: u32,
    pairwise: GridPairwise,
}

/// The manifest spelling of [`Pairwise`].
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum GridPairwise {
    Potts,
    TruncatedLinear { truncation: usize },
    Random,
}

impl GeneratedGrid {
    /// Generates the instance and returns its `.pbqp` file, as
    /// [`GeneratedUniform::generate`] does.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let pairwise = match self.pairwise {
            GridPairwise::Potts => Pairwise::Potts,
            GridPairwise::TruncatedLinear { truncation } => Pairwise::TruncatedLinear { truncation },
            GridPairwise::Random => Pairwise::Random,
        };
        let parameters = Grid {
            width: self.width,
            height: self.height,
            labels: self.labels,
            max_cost: self.max_cost,
            pairwise,
        };
        let instance = grid(&parameters, self.seed, |draw| draw).map_err(|error| error.to_string())?;
        Ok(pbqp_file(&instance))
    }
}

/// The seed and parameters of an [`isel`] instance.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedIsel {
    seed: u64,
    nodes: usize,
    kinds: usize,
    max_patterns: usize,
    max_operands: usize,
    convertible_percent: u32,
    max_cost: u32,
}

impl GeneratedIsel {
    /// Generates the instance and returns its `.pbqp` file, as
    /// [`GeneratedUniform::generate`] does.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let parameters = Isel {
            nodes: self.nodes,
            kinds: self.kinds,
            max_patterns: self.max_patterns,
            max_operands: self.max_operands,
            convertible_percent: self.convertible_percent,
            max_cost: self.max_cost,
        };
        let instance = isel(&parameters, self.seed, |draw| draw).map_err(|error| error.to_string())?;
        Ok(pbqp_file(&instance))
    }
}

fn pbqp_file(instance: &Instance<i64>) -> Vec<u8> {
    let mut file = Vec::new();
    formats::pbqp::write(instance, &mut file).expect("writing to a vector cannot fail");
    file
}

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

    fn weighted_graph(&self) -> Result<WeightedGraph, String> {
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

    fn digraph(&self) -> Result<Digraph, String> {
        directed_gnm(self.nodes, self.edges, self.seed).map_err(|error| error.to_string())
    }
}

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

    fn weighted_digraph(&self) -> Result<sp::WeightedDigraph, String> {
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
        let asn::Assignment { graph, sides, costs } = self.assignment()?;
        let mut file = Vec::new();
        asn::write(&graph, &sides, &costs, &mut file)
            .expect("edges run from left to right, each has a cost, and a vector cannot fail");
        Ok(file)
    }

    fn assignment(&self) -> Result<asn::Assignment, String> {
        let RandomBipartite { graph, sides } =
            random_bipartite(self.left, self.right, self.edges, self.seed).map_err(|error| error.to_string())?;
        let mut costs = vec![0; graph.edge_count() as usize];
        fill_weights(&mut costs, self.min_cost..=self.max_cost, self.cost_seed).map_err(|error| error.to_string())?;
        Ok(asn::Assignment { graph, sides, costs })
    }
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

/// The seeds and parameters of a [`ring_of_cliques`] with weights. The graph, the
/// cliques' weights and the bridges' weights have a seed each, because they would
/// otherwise share one random stream.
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

    fn weighted_graph(&self) -> Result<WeightedGraph, String> {
        let graph = ring_of_cliques(self.cliques, self.clique_size, self.bridges, self.seed)
            .map_err(|error| error.to_string())?;
        let size = self.clique_size as usize;
        let clique_edges = self.cliques as usize * (size * size.saturating_sub(1) / 2);
        let mut weights = vec![0; graph.edge_count() as usize];
        let (clique_weights, bridge_weights) = weights.split_at_mut(clique_edges);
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
        Ok(WeightedGraph { graph, weights })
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

    fn graph(&self) -> Result<Graph, GeneratorError> {
        series_parallel(self.nodes, self.seed)
    }
}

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
        let network = self.network()?;
        let mut file = Vec::new();
        min::write(&network.to_dimacs(), &mut file).expect("a network has a column per edge and a vector cannot fail");
        Ok(file)
    }

    fn network(&self) -> Result<Network<i64>, String> {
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
        netgen.generate(self.seed).map_err(|error| error.to_string())
    }
}

/// The seed and parameters of a [`generators::precedence_only`] project.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedPrecedenceOnly {
    seed: u64,
    activities: usize,
    max_duration: u32,
    arc_percent: u32,
    max_lag_offset: u32,
}

impl GeneratedPrecedenceOnly {
    /// Generates the project and returns its native file, or the reason the parameters
    /// give no project.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let project = self.project()?;
        let mut file = Vec::new();
        project::write(&project, &mut file).expect("a vector cannot fail");
        Ok(file)
    }

    fn project(&self) -> Result<Project, String> {
        let network = ProjectNetwork {
            activities: self.activities,
            max_duration: self.max_duration,
            arc_percent: self.arc_percent,
            max_lag_offset: self.max_lag_offset,
        };
        generators::precedence_only(&network, self.seed).map_err(|error| error.to_string())
    }
}

/// The seed and parameters of a [`generators::maximum_lags`] project.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedMaximumLags {
    seed: u64,
    activities: usize,
    max_duration: u32,
    arc_percent: u32,
    max_lag_offset: u32,
    maximum_lag_percent: u32,
    max_slack: u32,
}

impl GeneratedMaximumLags {
    /// Generates the project and returns its native file, or the reason the parameters
    /// give no project.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let project = self.project()?;
        let mut file = Vec::new();
        project::write(&project, &mut file).expect("a vector cannot fail");
        Ok(file)
    }

    fn project(&self) -> Result<Project, String> {
        let parameters = MaximumLags {
            network: ProjectNetwork {
                activities: self.activities,
                max_duration: self.max_duration,
                arc_percent: self.arc_percent,
                max_lag_offset: self.max_lag_offset,
            },
            maximum_lag_percent: self.maximum_lag_percent,
            max_slack: self.max_slack,
        };
        generators::maximum_lags(&parameters, self.seed).map_err(|error| error.to_string())
    }
}

/// The seed and parameters of a single-machine instance from
/// [`machine_generators::generate`].
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedSingleMachine {
    seed: u64,
    jobs: usize,
    objective: SingleMachineObjective,
    max_processing_time: u32,
    #[serde(default)]
    max_due_date: Option<u32>,
    #[serde(default)]
    max_weight: Option<u32>,
}

/// The objective of a [`GeneratedSingleMachine`] instance, named as in the native
/// machine-scheduling format.
#[derive(Debug, Clone, Copy, Deserialize)]
pub enum SingleMachineObjective {
    #[serde(rename = "lmax")]
    MaxLateness,
    #[serde(rename = "sum-wc")]
    WeightedCompletion,
    #[serde(rename = "sum-u")]
    LateJobs,
    #[serde(rename = "sum-wu")]
    WeightedLateJobs,
}

impl GeneratedSingleMachine {
    /// Generates the instance and returns its native file, or the reason the parameters
    /// give no instance.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let instance = self.instance()?;
        let mut file = Vec::new();
        machine::write(&instance, &mut file).expect("a vector cannot fail");
        Ok(file)
    }

    fn instance(&self) -> Result<MachineInstance, String> {
        let objective = match self.objective {
            SingleMachineObjective::MaxLateness => MachineObjective::MaxLateness,
            SingleMachineObjective::WeightedCompletion => MachineObjective::WeightedCompletion,
            SingleMachineObjective::LateJobs => MachineObjective::LateJobs,
            SingleMachineObjective::WeightedLateJobs => MachineObjective::WeightedLateJobs,
        };
        let parameters = MachineParameters {
            jobs: self.jobs,
            environment: Environment::Single,
            objective,
            max_processing_time: self.max_processing_time,
            max_release_date: None,
            max_due_date: self.max_due_date,
            max_weight: self.max_weight,
            max_steps: None,
            precedence_percent: 0,
            preemptive: false,
        };
        machine_generators::generate(&parameters, self.seed).map_err(|error| error.to_string())
    }
}

/// The seed and parameters of a [`UniformTwoSided`] instance.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedUniformTwoSided {
    seed: u64,
    proposers: u32,
    receivers: u32,
    acceptance_percent: u32,
    max_capacity: u32,
}

impl GeneratedUniformTwoSided {
    /// Generates the instance and returns its file in Campion's stable matching format,
    /// or the reason the parameters give no instance.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let instance = self.instance()?;
        let mut file = Vec::new();
        write_two_sided(&instance, &mut file).expect("a vector cannot fail");
        Ok(file)
    }

    fn instance(&self) -> Result<TwoSided, String> {
        let parameters = UniformTwoSided {
            proposers: self.proposers,
            receivers: self.receivers,
            acceptance_percent: self.acceptance_percent,
            max_capacity: self.max_capacity,
        };
        parameters.generate(self.seed).map_err(|error| error.to_string())
    }
}

/// The seed and parameters of a [`UniformRoommates`] instance.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedUniformRoommates {
    seed: u64,
    agents: u32,
    acceptance_percent: u32,
}

impl GeneratedUniformRoommates {
    /// Generates the instance and returns its file in Campion's stable matching format,
    /// or the reason the parameters give no instance.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let instance = self.instance()?;
        let mut file = Vec::new();
        write_roommates(&instance, &mut file).expect("a vector cannot fail");
        Ok(file)
    }

    fn instance(&self) -> Result<Roommates, String> {
        let parameters = UniformRoommates {
            agents: self.agents,
            acceptance_percent: self.acceptance_percent,
        };
        parameters.generate(self.seed).map_err(|error| error.to_string())
    }
}

/// The seed and parameters of a [`gaussian_mixture`] point set.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedGaussianMixture {
    seed: u64,
    points: usize,
    dimension: usize,
    clusters: usize,
    centre_range: f64,
    deviation: f64,
}

impl GeneratedGaussianMixture {
    /// Generates the points and returns their points file, or the reason the parameters
    /// give no points.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let points = self.points()?;
        let mut file = Vec::new();
        write_points(points.view(), &mut file).expect("a vector cannot fail");
        Ok(file)
    }

    fn points(&self) -> Result<Points<f64>, String> {
        let mixture = GaussianMixture {
            points: self.points,
            dimension: self.dimension,
            clusters: self.clusters,
            centre_range: self.centre_range,
            deviation: self.deviation,
            seed: self.seed,
        };
        gaussian_mixture(&mixture).map_err(|error| error.to_string())
    }
}

/// The seed and parameters of a [`line_clusters`] point set.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedLineClusters {
    seed: u64,
    points: usize,
    clusters: usize,
    spacing: u32,
    spread: u32,
    offset: f64,
}

impl GeneratedLineClusters {
    /// Generates the points and returns their points file, as
    /// [`GeneratedGaussianMixture::generate`] does.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let points = self.points()?;
        let mut file = Vec::new();
        write_points(points.view(), &mut file).expect("a vector cannot fail");
        Ok(file)
    }

    fn points(&self) -> Result<Points<f64>, String> {
        let line = LineClusters {
            points: self.points,
            clusters: self.clusters,
            spacing: self.spacing,
            spread: self.spread,
            offset: self.offset,
            seed: self.seed,
        };
        line_clusters(&line).map_err(|error| error.to_string())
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
    use std::collections::{HashSet, VecDeque};
    use std::env;
    use std::fmt::Debug;
    use std::path::PathBuf;
    use std::process;

    use campion_clustering::brute_force::MAX_POINTS;
    use campion_clustering::kmeans::{Clustering, Instance as ClusteringInstance};
    use campion_clustering::runner::KMeansCertificate;
    use campion_core::{Solution, SolutionChecker, Status};
    use campion_flow::brute_force::BruteForceError::TooManyArcSteps;
    use campion_flow::chinese_postman::{self, PostmanOutcome};
    use campion_flow::network_simplex;
    use campion_flow::runner::{ChinesePostman, NetworkSimplex, Ssp};
    use campion_graph::arborescence::{self, ArborescenceOutcome};
    use campion_graph::assignment::{self, AssignmentOutcome};
    use campion_graph::brute_force::{self, BruteForceError};
    use campion_graph::cut::{self, CutOutcome};
    use campion_graph::cut_tree::{self, TreeEdge};
    use campion_graph::flow::{self, FlowOutcome, FlowStatus, FlowWorkspace};
    use campion_graph::formats::edge::WeightedGraph;
    use campion_graph::matching::{self, GeneralMatchingWorkspace, MatchingWorkspace, WeightedMatchingWorkspace};
    use campion_graph::runner::{
        BatageljZaversnik, Dinic, EdgeIterator, Edmonds, FilterKruskal, GreedyColouring, GreedyElimination, Gusfield,
        HopcroftKarp, Kruskal, MaximumCardinalitySearch, MinimumArborescence, Prim, ShortestAugmentingPath,
        StoerWagner, Tarjan, WangCheng, WeightedBlossom,
    };
    use campion_graph::spanning::Instance;
    use campion_graph::{
        ArcId, EdgeId, Graph, NodeId, SimpleGraph, UnionFind, chordal, colouring, degeneracy, directed_bfs, scc,
        tree_decomposition, triangles, truss,
    };
    use campion_machine_scheduling::runner::{Edd, LawlerMoore, MooreHodgson, Placement, Smith};
    use campion_machine_scheduling::{Sequence, edd, lawler_moore, moore_hodgson, smith};
    use campion_network::brute_force::{self as network_oracles, DistanceMatrix};
    use campion_network::diameter;
    use campion_network::pagerank::{self, PageRank, PageRankOptions};
    use campion_network::runner::{Ifub, LinkFile, PowerIteration};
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
    use campion_pbqp::runner::BruteForce;
    use campion_project_scheduling::cpm;
    use campion_project_scheduling::runner::{Cpm, Stn};
    use campion_project_scheduling::stn::{self, Consistency, Options as StnOptions};
    use campion_runner::{Adapter, CostValue, RecordedCost, run};
    use campion_stable_matching::brute_force::{
        BruteForceError::TooManyCandidates, roommates_stable_matchings, two_sided_stable_matchings,
    };
    use campion_stable_matching::check::Pair;
    use campion_stable_matching::optimal::{self, Objective};
    use campion_stable_matching::roommates::RoommatesOutcome;
    use campion_stable_matching::runner::{GaleShapley, Irving, Optimal};
    use campion_stable_matching::{AgentId, gale_shapley, roommates};

    use super::*;
    use crate::cache::Cache;

    const DIGEST: &str = "bf9ab5d802ad4b834ed9da78dad79c18c8bbf0bb6e597131e93e762207aa2f3f";

    fn entry(name: &str, sha256: &str) -> Entry {
        Entry {
            name: name.to_owned(),
            sha256: sha256.to_owned(),
            source: Source::Url("file:///unused".to_owned()),
            known: None,
            options: Options::default(),
        }
    }

    #[test]
    fn names_must_be_plain_file_names() {
        assert!(entry("tiny.pbqp.gz", DIGEST).validate().is_ok());
        for name in ["", ".", "..", "../tiny.pbqp", "sets/tiny.pbqp", "/tiny.pbqp", "tiny/"] {
            assert!(entry(name, DIGEST).validate().is_err(), "{name}");
        }
    }

    #[test]
    fn checksums_must_be_lower_case_hex() {
        assert!(entry("tiny.pbqp", &DIGEST[1..]).validate().is_err());
        assert!(entry("tiny.pbqp", &DIGEST.to_uppercase()).validate().is_err());
        assert!(entry("tiny.pbqp", &DIGEST.replace('a', "g")).validate().is_err());
    }

    #[test]
    fn a_source_is_a_url_or_a_generator_and_never_both() {
        let manifest = |source: &str| {
            format!(
                "solver = \"s\"\ntime_limit_seconds = 1\n[[instance]]\nname = \"a.pbqp\"\nsha256 = \"{DIGEST}\"\nsource = {source}\n"
            )
        };
        let uniform = "uniform = { seed = 1, nodes = 2, max_options = 2, edge_percent = 50, \
                       forbidden_percent = 0, max_magnitude = 9 }";

        assert!(toml::from_str::<Manifest>(&manifest("{ url = \"file:///a\" }")).is_ok());
        assert!(toml::from_str::<Manifest>(&manifest(&format!("{{ {uniform} }}"))).is_ok());
        assert!(toml::from_str::<Manifest>(&manifest(&format!("{{ url = \"file:///a\", {uniform} }}"))).is_err());
    }

    #[test]
    fn options_hold_finite_scalars_only() {
        let manifest = |options: &str| {
            format!(
                "solver = \"s\"\ntime_limit_seconds = 1\n[[instance]]\nname = \"a.pbqp\"\nsha256 = \"{DIGEST}\"\n\
                 source = {{ url = \"file:///a\" }}\noptions = {options}\n"
            )
        };

        let scalars = manifest("{ k = 15, eps = 0.5, fast = true, seeding = \"plus\" }");
        let parsed = toml::from_str::<Manifest>(&scalars).unwrap();
        assert!(parsed.instances[0].validate().is_ok());
        for options in ["{ eps = nan }", "{ eps = -inf }"] {
            let parsed = toml::from_str::<Manifest>(&manifest(options)).unwrap();
            let message = parsed.instances[0].validate().unwrap_err();
            assert!(message.contains("'eps' is not a finite number"), "{message}");
        }
        for options in ["{ k = [1, 2] }", "{ k = { a = 1 } }", "{ k = 1979-05-27 }"] {
            assert!(toml::from_str::<Manifest>(&manifest(options)).is_err(), "{options}");
        }
    }

    #[test]
    fn every_committed_manifest_loads() {
        // This file pins the inputs of the corpus build and is no manifest.
        let corpus_inputs = "pbqp-llvm-corpus.toml";
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../benchmarks");
        let paths: Vec<PathBuf> = fs::read_dir(directory)
            .unwrap()
            .map(|file| file.unwrap().path())
            .filter(|path| path.extension() == Some("toml".as_ref()) && !path.ends_with(corpus_inputs))
            .collect();

        assert!(!paths.is_empty());
        for path in paths {
            assert!(Manifest::load(&path).is_ok(), "{}", path.display());
        }
    }

    #[test]
    fn treewidth_generators_are_sources() {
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
    fn a_node_limit_is_optional() {
        let manifest = |limit: &str| format!("solver = \"s\"\ntime_limit_seconds = 1\n{limit}instance = []\n");

        let limited: Manifest = toml::from_str(&manifest("node_limit = 5\n")).unwrap();
        let unlimited: Manifest = toml::from_str(&manifest("")).unwrap();

        assert_eq!(limited.limits().nodes, Some(5));
        assert_eq!(unlimited.limits().nodes, None);
    }

    /// Node limit zero stops every solve before its first assignment, but after
    /// the refusal of an oversized instance, so this proves the checksums and
    /// the size of the first manifest without solving it.
    #[test]
    fn the_first_manifest_materialises_within_the_size_limit() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../benchmarks/pbqp-generated.toml");
        let manifest = Manifest::load(&path).unwrap();
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let limits = Limits {
            nodes: Some(0),
            ..Limits::default()
        };

        for entry in &manifest.instances {
            let instance = cache.instance(entry).unwrap();
            let record = run(&BruteForce::<i64>::default(), &instance, limits).unwrap();
            assert_eq!(record.status, Status::Unknown);
            assert_eq!(record.instance.sha256, entry.sha256);
            assert!(entry.known.is_some(), "{}", entry.name);
        }
        fs::remove_dir_all(directory).unwrap();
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
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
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
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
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
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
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
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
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
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
            // The checksum ties this graph to the file, and it saves reading a large
            // file a second time, which takes seconds in a debug build.
            let Source::RandomAssignment(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let asn::Assignment { graph, sides, costs } = generator.assignment().unwrap();
            let edges = solution.certificate.iter().map(|&id| EdgeId::new(id as u32)).collect();
            let instance = assignment::Instance::new(&graph, &sides, &costs).unwrap();
            assert_eq!(instance.check(&Solution::new(edges, cost).unwrap()), Ok(()));

            let AssignmentOutcome::Optimal(found) = assignment::minimum_assignment(&graph, &sides, &costs).unwrap()
            else {
                panic!("{} is infeasible", entry.name);
            };
            assert_eq!(instance.check_potentials(&found.edges, &found.potentials), Ok(()));
            assert_eq!(found.cost, cost, "{}", entry.name);

            match brute_force::assignment_cost(&graph, &sides, &costs) {
                Ok(optimum) => {
                    assert_eq!(optimum, Some(cost), "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(BruteForceError::TooManyNodes { .. }) => {
                    let right = (0..graph.node_count())
                        .filter(|&node| sides.is_right(NodeId::new(node)))
                        .count() as u64;
                    let rows = right.min(u64::from(graph.node_count()) - right);
                    assert!(found.scans > 5 * rows, "{} took the easy path", entry.name);
                }
                Err(error) => panic!("{}: {error}", entry.name),
            }
        }
        assert!(oracle_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_dinic_manifest_holds_checked_results() {
        let name = "graph-dinic";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, Dinic.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;
        let mut search_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&Dinic, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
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

            let mut workspace = FlowWorkspace::new();
            assert_eq!(workspace.maximum_flow(&instance), FlowStatus::Optimal);
            assert_eq!(
                instance.check_cut(workspace.flows(), workspace.closest_to_source()),
                Ok(())
            );
            assert_eq!(
                instance.check_cut(workspace.flows(), workspace.closest_to_sink()),
                Ok(())
            );
            assert_eq!(workspace.value(), cost, "{}", entry.name);

            match brute_force::minimum_cut(&instance) {
                Ok(summary) => {
                    assert_eq!(summary.map(|summary| summary.value), Some(cost), "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(BruteForceError::TooManyCutNodes { .. }) => {
                    assert!(workspace.phases() > 10, "{} took the easy path", entry.name);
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
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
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
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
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
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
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
    fn the_ssp_manifest_holds_checked_results() {
        assert_flow_manifest_holds("flow-ssp", &Ssp, ssp_outcome, network_simplex::solve);
    }

    #[test]
    fn the_network_simplex_manifest_holds_checked_results() {
        assert_flow_manifest_holds(
            "flow-network-simplex",
            &NetworkSimplex,
            network_simplex::solve,
            ssp_outcome,
        );
    }

    fn ssp_outcome(network: &Network<i64>) -> campion_flow::FlowOutcome<i64> {
        campion_flow::ssp::solve(network).unwrap()
    }

    /// Confirms that every result of the minimum-cost flow manifest `name` agrees with its
    /// known optimum, that `solve`, which `adapter` runs, proves it from its potentials,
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
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
            // The checksum ties this network to the file, and it saves reading a large
            // file a second time, which takes seconds in a debug build.
            let Source::Netgen(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let network = generator.network().unwrap();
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
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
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

    #[test]
    fn the_cpm_manifest_holds_checked_results() {
        let name = "project-cpm";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, Cpm.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&Cpm, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let Source::PrecedenceOnly(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let project = generator.project().unwrap();
            let analysis = cpm::solve(&project).unwrap();
            assert_eq!(cpm::check(&project, &analysis), Ok(()), "{}", entry.name);
            assert_eq!(solution.cost, CostValue::Integer(analysis.duration), "{}", entry.name);
            assert_eq!(solution.certificate, analysis.earliest_starts, "{}", entry.name);
        }
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_stn_manifest_holds_checked_results() {
        let name = "project-stn";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, Stn::default().solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&Stn::default(), &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let Source::MaximumLags(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let project = generator.project().unwrap();
            let consistency = stn::solve(&project, StnOptions::default()).unwrap();
            assert_eq!(stn::check(&project, &consistency), Ok(()), "{}", entry.name);
            let Consistency::Consistent(analysis) = consistency else {
                panic!("{} is inconsistent", entry.name);
            };
            assert_eq!(solution.cost, CostValue::Integer(analysis.start_sum), "{}", entry.name);
            assert_eq!(
                solution.certificate.earliest_starts, analysis.earliest_starts,
                "{}",
                entry.name
            );
        }
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_smith_manifest_holds_checked_results() {
        assert_machine_manifest_checks("machine-smith", Smith, smith::solve);
    }

    #[test]
    fn the_edd_manifest_holds_checked_results() {
        assert_machine_manifest_checks("machine-edd", Edd, edd::solve);
    }

    #[test]
    fn the_moore_hodgson_manifest_holds_checked_results() {
        assert_machine_manifest_checks("machine-moore-hodgson", MooreHodgson, moore_hodgson::solve);
    }

    #[test]
    fn the_lawler_moore_manifest_holds_checked_results() {
        assert_machine_manifest_checks("machine-lawler-moore", LawlerMoore, lawler_moore::solve);
    }

    /// Runs `adapter` on each entry of the machine-scheduling manifest `name`, solves
    /// each instance again with `rule`, checks the schedule and compares it with the run
    /// record.
    fn assert_machine_manifest_checks<A, E: Debug>(
        name: &str,
        adapter: A,
        rule: fn(&MachineInstance) -> Result<Sequence, E>,
    ) where
        A: Adapter<Assignment = Vec<Placement>>,
    {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, adapter.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let Source::SingleMachine(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let instance = generator.instance().unwrap();
            let sequence = rule(&instance).unwrap();
            let checked = Solution::new(sequence.schedule.clone(), sequence.value).unwrap();
            assert_eq!(instance.check(&checked), Ok(()), "{}", entry.name);
            assert_eq!(solution.cost, CostValue::Integer(sequence.value), "{}", entry.name);
            let starts: Vec<i64> = solution.certificate.iter().map(|placement| placement.start).collect();
            let expected: Vec<i64> = sequence.schedule.iter().map(|piece| piece.start).collect();
            assert_eq!(starts, expected, "{}", entry.name);
        }
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_gale_shapley_manifest_holds_checked_results() {
        let name = "stable-matching-gale-shapley";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, GaleShapley.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&GaleShapley, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            let CostValue::Integer(cost) = record.solution.unwrap().cost else {
                panic!("{} has no integer cost", entry.name);
            };
            // The checksum ties this instance to the file.
            let Source::UniformTwoSided(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let instance = generator.instance().unwrap();
            let matching = gale_shapley::stable_matching(&instance);
            assert_eq!(instance.recompute_cost(&matching), Ok(cost), "{}", entry.name);

            match two_sided_stable_matchings(&instance) {
                Ok(oracle) => {
                    assert_eq!(oracle[0], matching, "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(TooManyCandidates) => {}
            }
        }
        assert!(oracle_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_roommates_manifest_holds_checked_results() {
        let name = "stable-matching-roommates";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, Irving.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&Irving, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            let CostValue::Integer(cost) = record.solution.unwrap().cost else {
                panic!("{} has no integer cost", entry.name);
            };
            // The checksum ties this instance to the file.
            let Source::UniformRoommates(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let instance = generator.instance().unwrap();
            let RoommatesOutcome::Stable(matching) = roommates::stable_matching(&instance) else {
                panic!("{} has no stable matching", entry.name);
            };
            assert_eq!(instance.recompute_cost(&matching), Ok(cost), "{}", entry.name);

            match roommates_stable_matchings(&instance) {
                Ok(oracle) => {
                    assert!(oracle.contains(&matching), "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(TooManyCandidates) => {}
            }
        }
        assert!(oracle_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_optimal_manifest_holds_checked_results() {
        let name = "stable-matching-optimal";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        let adapter = Optimal::default();
        assert_eq!(manifest.solver, adapter.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            let CostValue::Integer(cost) = record.solution.unwrap().cost else {
                panic!("{} has no integer cost", entry.name);
            };
            // The checksum ties this instance to the file.
            let Source::UniformTwoSided(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let instance = generator.instance().unwrap();
            let result = optimal::stable_matching(&instance, Objective::Egalitarian).unwrap();
            assert_eq!(
                instance.check_optimal(Objective::Egalitarian, &result),
                Ok(()),
                "{}",
                entry.name
            );
            assert_eq!(result.cost, cost, "{}", entry.name);

            match two_sided_stable_matchings(&instance) {
                Ok(oracle) => {
                    let cheapest = oracle.iter().map(|matching| rank_sum(&instance, matching)).min();
                    assert_eq!(cheapest, Some(cost), "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(TooManyCandidates) => {}
            }
        }
        assert!(oracle_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    /// Returns the sum of every matched agent's rank of its partner, counting from
    /// one, read from the lists.
    fn rank_sum(instance: &TwoSided, matching: &[Pair]) -> i64 {
        let rank = |list: &[AgentId], agent: AgentId| list.iter().position(|&listed| listed == agent).unwrap() + 1;
        let ranks = matching.iter().map(|pair| {
            rank(instance.proposer_list(pair.proposer), pair.receiver)
                + rank(instance.receiver_list(pair.receiver), pair.proposer)
        });
        ranks.sum::<usize>() as i64
    }

    #[test]
    fn the_lloyd_manifest_holds_checked_results() {
        assert_clustering_manifest_holds("clustering-lloyd", crate::lloyd_adapter, |_, _, _| {});
    }

    #[test]
    fn the_hamerly_manifest_holds_checked_results() {
        let lloyd_agrees = |entry: &Entry, points: &Points<f64>, cost: f64| {
            let lloyd = crate::lloyd_adapter(&entry.options).unwrap();
            let report = lloyd.solve(points, Limits::default()).unwrap();
            assert_eq!(report.outcome.solution().unwrap().cost(), cost, "{}", entry.name);
        };
        assert_clustering_manifest_holds("clustering-hamerly", crate::hamerly_adapter, lloyd_agrees);
    }

    #[test]
    fn the_minibatch_manifest_holds_checked_results() {
        assert_clustering_manifest_holds("clustering-minibatch", crate::minibatch_adapter, |_, _, _| {});
    }

    #[test]
    #[cfg(feature = "clustering-experimental")]
    fn the_e_means_manifest_holds_checked_results() {
        assert_clustering_manifest_holds("clustering-e-means", crate::e_means_adapter, |_, _, _| {});
    }

    #[test]
    fn the_kmeans_brute_force_manifest_holds_checked_results() {
        let lloyd_is_never_below = |entry: &Entry, points: &Points<f64>, optimum: f64| {
            let lloyd = crate::lloyd_adapter(&entry.options).unwrap();
            let report = lloyd.solve(points, Limits::default()).unwrap();
            let cost = report.outcome.solution().unwrap().cost();
            // Both costs come from the same SSE computation, so they compare exactly.
            assert!(cost >= optimum, "{}: Lloyd's {cost} is below {optimum}", entry.name);
        };
        assert_clustering_manifest_holds(
            "clustering-brute-force",
            crate::kmeans_brute_force_adapter,
            lloyd_is_never_below,
        );
    }

    #[test]
    fn the_kmeans_1d_manifest_holds_checked_results() {
        let oracle_checks = std::cell::Cell::new(0);
        let oracle_agrees = |entry: &Entry, points: &Points<f64>, optimum: f64| {
            if points.view().point_count() > MAX_POINTS {
                let lloyd = crate::lloyd_adapter(&entry.options).unwrap();
                let report = lloyd.solve(points, Limits::default()).unwrap();
                let cost = report.outcome.solution().unwrap().cost();
                // The checker's rounding may rank two optimal partitions apart.
                let slack = 1e-9 * optimum;
                assert!(
                    cost >= optimum - slack,
                    "{}: Lloyd's {cost} is below {optimum}",
                    entry.name
                );
                return;
            }
            let oracle = crate::kmeans_brute_force_adapter(&entry.options).unwrap();
            let report = oracle.solve(points, Limits::default()).unwrap();
            assert_eq!(report.outcome.status(), Status::Optimal, "{}", entry.name);
            // Both costs come from the same SSE computation, and the oracle tries the
            // DP's partition among all others.
            assert_eq!(report.outcome.solution().unwrap().cost(), optimum, "{}", entry.name);
            oracle_checks.set(oracle_checks.get() + 1);
        };
        assert_clustering_manifest_holds("clustering-kmeans-1d", crate::kmeans_1d_adapter, oracle_agrees);
        assert!(oracle_checks.get() > 0);
    }

    /// Runs every entry of the clustering manifest `name` with the adapter that `build`
    /// makes from its options. Asserts that no result contradicts its known value and
    /// that the checker gives each certificate's labels the recorded cost. For a
    /// Gaussian mixture, it also asserts that the known value is the partition SSE of
    /// the generating components. Then passes the entry, its points and the recorded
    /// cost to `check_entry`.
    fn assert_clustering_manifest_holds<A>(
        name: &str,
        build: impl Fn(&Options) -> Result<A, String>,
        check_entry: impl Fn(&Entry, &Points<f64>, f64),
    ) where
        A: Adapter,
        A::Assignment: Into<KMeansCertificate>,
    {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());

        for entry in &manifest.instances {
            let adapter = build(&entry.options).unwrap();
            assert_eq!(manifest.solver, adapter.solver().id);
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            // The checksum ties these points to the file.
            let (points, clusters) = match &entry.source {
                Source::GaussianMixture(generator) => (generator.points().unwrap(), generator.clusters),
                Source::LineClusters(generator) => (generator.points().unwrap(), generator.clusters),
                _ => panic!("{} is not generated points", entry.name),
            };
            assert_eq!(
                record.solver.configuration["clusters"],
                clusters.to_string(),
                "{}",
                entry.name
            );
            let instance = ClusteringInstance::new(points.view(), clusters).unwrap();
            let solution = record.solution.unwrap();
            let CostValue::Float(cost) = solution.cost else {
                panic!("{} has no finite cost", entry.name);
            };
            let certificate: KMeansCertificate = solution.certificate.into();
            let found = Clustering {
                labels: certificate.labels,
                centroids: certificate.centroids.concat(),
            };
            assert_eq!(instance.recompute_cost(&found), Ok(cost), "{}", entry.name);

            if let Source::GaussianMixture(generator) = &entry.source {
                let components = Clustering {
                    labels: (0..generator.points).map(|point| point % clusters).collect(),
                    centroids: vec![0.0; clusters * generator.dimension],
                };
                let component_sse = instance.recompute_cost(&components).unwrap();
                let difference = (known_value(known) - component_sse).abs();
                assert!(
                    difference <= 1e-9 * component_sse,
                    "{}: {known} is not {component_sse}",
                    entry.name
                );
            }

            check_entry(entry, &points, cost);
        }
        fs::remove_dir_all(directory).unwrap();
    }

    /// Returns the value of `known` as the nearest `f64`, from its text in a manifest.
    fn known_value(known: &Known) -> f64 {
        let manifest_form = serde_json::to_value(known).unwrap();
        let (_, text) = manifest_form.as_object().unwrap().iter().next().unwrap();
        text.as_str().unwrap().parse().unwrap()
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
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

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
            assert_eq!(solution.cost, CostValue::Integer(lengths), "{}", entry.name);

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
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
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
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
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
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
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
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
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
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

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
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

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
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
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
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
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
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);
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
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);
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
            assert_eq!(solution.cost, CostValue::Integer(i64::from(width)), "{}", entry.name);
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
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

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
            let colour_count = u32::try_from(cost).unwrap();
            let (colours, clique) = solution.certificate.split_at(graph.node_count() as usize);
            let clique: Vec<NodeId> = clique.iter().map(|&node| NodeId::new(node)).collect();
            let instance = colouring::Instance::new(&graph);
            assert_eq!(instance.check_colouring(colours, colour_count), Ok(()));
            assert_eq!(instance.check_clique(&clique), Ok(()));
            assert_eq!(record.lower_bound, Some(CostValue::Integer(clique.len() as i64)));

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
    fn the_diameter_manifest_holds_checked_results() {
        let name = "network-diameter";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        let adapter = Ifub;
        assert_eq!(manifest.solver, adapter.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            // The checksum ties this graph to the file, and it saves reading a large
            // file a second time, which takes seconds in a debug build.
            let graph = match &entry.source {
                Source::Gnm(generator) => generator.weighted_graph().unwrap().graph,
                Source::RingOfCliques(generator) => generator.weighted_graph().unwrap().graph,
                Source::SeriesParallel(generator) => generator.graph().unwrap(),
                _ => panic!("{} is not generated", entry.name),
            };
            let simple = SimpleGraph::new(&graph);
            let found = diameter::solve(&simple).unwrap();
            assert_eq!(diameter::check(&simple, &found), Ok(()), "{}", entry.name);
            let witness: Vec<usize> = found.witness.iter().map(|node| node.index()).collect();
            assert_eq!(solution.certificate, witness, "{}", entry.name);
            let length = i64::try_from(found.length).unwrap();
            assert_eq!(solution.cost, CostValue::Integer(length), "{}", entry.name);

            if graph.node_count() <= 16 {
                let oracle = DistanceMatrix::of(&graph).diameter();
                assert_eq!(oracle, Ok(found.length), "{}", entry.name);
                oracle_checks += 1;
            }
        }
        assert!(oracle_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_pagerank_manifest_holds_checked_results() {
        let name = "network-pagerank";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        let adapter = PowerIteration::default();
        assert_eq!(manifest.solver, adapter.solver().id);
        let options = PageRankOptions::default();
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(iterations) = solution.cost else {
                panic!("{} has a non-integer cost", entry.name);
            };
            // The checksum ties this graph to the file, and it saves reading a large
            // file a second time, which takes seconds in a debug build.
            let graph = match &entry.source {
                Source::Gnm(generator) => LinkFile::Graph(generator.weighted_graph().unwrap().graph),
                Source::RingOfCliques(generator) => LinkFile::Graph(generator.weighted_graph().unwrap().graph),
                Source::DirectedGnm(generator) => {
                    let digraph = generator.digraph().unwrap();
                    let dangling =
                        (0..digraph.node_count()).filter(|&node| digraph.out_arcs(NodeId::new(node)).is_empty());
                    assert!(dangling.count() > 0, "{} has no dangling node", entry.name);
                    LinkFile::Digraph(digraph)
                }
                _ => panic!("{} is not generated", entry.name),
            };
            let certificate = solution.certificate;
            assert!(certificate.converged, "{}", entry.name);
            let found = PageRank {
                scores: certificate.scores,
                iterations: u64::try_from(iterations).unwrap(),
                residual: certificate.residual,
                error_bound: certificate.error_bound,
                converged: certificate.converged,
            };
            assert_eq!(
                pagerank::check(graph.links(), &options, &found),
                Ok(()),
                "{}",
                entry.name
            );

            if graph.links().node_count() <= 40 {
                let oracle = network_oracles::pagerank(graph.links(), &options).unwrap();
                let error: f64 = found
                    .scores
                    .iter()
                    .zip(&oracle)
                    .map(|(score, exact)| (score - exact).abs())
                    .sum();
                assert!(error <= found.error_bound + 1e-12, "{}: {error}", entry.name);
                oracle_checks += 1;
            }
        }
        assert_eq!(oracle_checks, 2);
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
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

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
                CostValue::Integer(i64::try_from(counts.total).unwrap()),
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
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(max_truss) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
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
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has no integer cost", entry.name);
            };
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
