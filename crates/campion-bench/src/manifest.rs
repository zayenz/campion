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
//!
//! [[instance]]
//! name = "j301_1.sm"
//! sha256 = "..."
//! source = { archive = { url = "https://example.org/j30.tar.gz", sha256 = "...", member = "j30/j301_1.sm" } }
//! ```
//!
//! - `solver` is the id of the solver that runs every entry, or the
//!   [text form](campion_pbqp::exact#configuration-text) of an exact PBQP
//!   configuration, such as `pbqp.dfs_bab_wdeg_edac(seed=none)`. A run record's
//!   solver id shows the configuration's canonical text. It is required, and
//!   `campion-bench` refuses a solver it does not know. It is a default: the
//!   option `--solver` runs another solver of the same family instead, as
//!   [`Manifest::override_solver`] describes, so solvers compare on one
//!   manifest and a set of instances needs no copy per solver.
//! - `time_limit_seconds` is the limit of every run, so that a set has the one
//!   fixed limit that PAR2 needs.
//! - `node_limit` is optional, and stops every run after that many work units
//!   as well, in the unit the solver's adapter names, so that two solver
//!   versions can be compared on the same work. A solver that runs to
//!   completion refuses it, as `campion_runner::Adapter::check_limits` does
//!   by default.
//! - `name` is the file name in the cache, with its format and compression
//!   suffixes, because those tell the runner how to open the file. A generated
//!   PBQP entry uses `.pbqp`, a generated graph entry `.dimacs`, a generated
//!   stable matching entry `.stable`, a generated clustering entry `.points`, a
//!   generated machine-scheduling entry `.machine`, a generated fixed-interval entry
//!   `.intervals` and a generated shop-scheduling entry `.shop`.
//! - `sha256` covers the file as it was fetched or generated, before any
//!   decompression, so it is checked before anything reads the file and it
//!   matches what an upstream publishes. A record's `instance.sha256` covers the
//!   decompressed bytes instead, so the two differ for a compressed file.
//! - `source` is a `url`, an `archive` or a generator. `curl` fetches a URL,
//!   which may be a `file://` one.
//! - An `archive` source takes the file from one member of a `.tar.gz` archive.
//!   Its `url` is the archive's, its `sha256` covers the archive as fetched, and
//!   its `member` is the member's path as the archive lists it. The cache keeps
//!   the archive once, under its checksum, so the entries that share it fetch it
//!   once, and checks it before reading it. The member is extracted under the
//!   entry's `name`, and the entry's own `sha256` covers the extracted bytes, so
//!   the name's suffixes tell the runner the format and any compression as for
//!   any other entry.
//! - A `largest_component` source takes the largest connected component of a
//!   fetched graph, for the distance measures, which need a connected graph:
//!   `source = { largest_component = { url = "https://snap.stanford.edu/data/ca-GrQc.txt.gz", sha256 = "...", file = "ca-GrQc.txt.gz" } }`.
//!   Its `sha256` covers the whole graph's file as fetched, and its `file` is
//!   that file's plain name, whose suffixes tell the reader its layout and
//!   compression. The cache keeps the whole file under its checksum and name, as
//!   a `url` entry of the same name does, so the two share one download. The
//!   component is written as a DIMACS `p edge` file under the entry's `name`,
//!   and the entry's own `sha256` covers that file.
//!   [`LargestComponent::extract`](network::LargestComponent::extract) says
//!   which component it takes and how it numbers it.
//! - `known` is optional, and gives one value under the kind of what it
//!   establishes: `optimum`, a proven optimum; `best_known`, the best known
//!   feasible cost, which older manifests write as `best_bound`; or
//!   `regression`, a cost that the manifest's own solver produced earlier,
//!   which a run with another solver ignores.
//!   Where no independent optimum exists, a regression value or no value
//!   replaces an optimum. [`Known`] defines the kinds, how a run is checked
//!   against each, and the tolerance with which an `f64` cost matches a value.
//!   The check follows the direction of the run record, so a manifest does not
//!   say which way the solver optimises, and one that still sets `objective` is
//!   refused.
//! - `options` is optional, and configures the adapter that runs the entry. Its
//!   values are TOML integers, finite floats, booleans or strings. Each solver
//!   declares the keys it accepts, as [`Options`] describes, and
//!   `campion-bench` refuses an unknown key or a mistyped value before it
//!   fetches, generates or solves anything. The bench record stores the table as
//!   written, so a recorded run can be repeated.
//! - `ground_truth` is optional, and names a file of the instance's true clusters, which
//!   [`GroundTruth`] defines, such as
//!   `ground_truth = { centroids = { url = "https://cs.uef.fi/sipu/datasets/b1-gt.txt", sha256 = "..." } }`.
//!   `campion-bench` fetches and checks it as it does the instance, and the bench
//!   record of each k-means run of the entry holds the run's agreement with it. A
//!   solver without k-means labels refuses an entry with ground truth.
//!
//! The `sha256` of a generated entry pins both the generator's stream and the
//! output of the family's writer, which is `.pbqp`, DIMACS `p edge`, DIMACS `p asn`,
//! DIMACS `p max`, DIMACS `p sp`, DIMACS `p min`, Campion's `p ratio`, Campion's native
//! project format, Campion's native machine-scheduling format, Campion's native
//! fixed-interval format, Campion's native shop format, Campion's stable matching format or the
//! clustering points format. A
//! change to either must update the manifests and their known values in the same
//! commit, and makes earlier results incomparable.

use std::fs;
use std::path::Path;
use std::time::Duration;

use campion_core::Limits;
use serde::Deserialize;

use crate::BenchError;
use crate::families::clustering::{self, GroundTruth};
use crate::families::{flow, graph, machine, network, path_search, pbqp, project, shop, stable_matching};
use crate::known::Known;
use crate::options::Options;

/// A set of instances and the limit to run them with.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// The solver that runs every entry, as its run records name it.
    pub solver: String,
    time_limit_seconds: u64,
    #[serde(default)]
    node_limit: Option<u64>,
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
        let mut manifest: Self = toml::from_str(&text).map_err(|error| invalid(error.to_string()))?;
        manifest.solver = pbqp::canonical_solver(&manifest.solver).map_err(invalid)?;
        for entry in &manifest.instances {
            entry.validate().map_err(invalid)?;
        }
        Ok(manifest)
    }

    /// Makes `solver`, an id or the text of an exact PBQP configuration, run
    /// every entry instead of the manifest's own solver.
    ///
    /// Fails if `solver` is not of the same family, the part of an id before
    /// its first `.`. A family can hold solvers of several problems, and this
    /// does not tell them apart: a solver of another problem that reads the
    /// same format runs, and its costs are compared with known values of the
    /// manifest's problem. The caller must choose a solver of the same
    /// problem.
    ///
    /// Regression values are results of the manifest's own solver, so the
    /// entries lose them if `solver` is another one. A longer text of the
    /// same configuration keeps them.
    pub fn override_solver(&mut self, solver: &str) -> Result<(), String> {
        let solver = pbqp::canonical_solver(solver)?;
        if family(&solver) != family(&self.solver) {
            return Err(format!(
                "`--solver` gives '{solver}', which is not of the family of the manifest's solver '{}'",
                self.solver
            ));
        }
        if solver != self.solver {
            for entry in &mut self.instances {
                entry.known.take_if(|known| matches!(known, Known::Regression(_)));
            }
            self.solver = solver;
        }
        Ok(())
    }

    /// Returns the limits of every run.
    pub fn limits(&self) -> Limits {
        Limits {
            time: Some(Duration::from_secs(self.time_limit_seconds)),
            nodes: self.node_limit,
        }
    }

    /// Splits the manifest, in entry order, into runs of consecutive entries
    /// with equal `keys`, one key per entry, each a manifest with the same
    /// solver and limits.
    pub fn into_runs<K: PartialEq>(self, keys: Vec<K>) -> Vec<(K, Self)> {
        let mut runs: Vec<(K, Self)> = Vec::new();
        for (key, entry) in keys.into_iter().zip(self.instances) {
            match runs.last_mut() {
                Some((last, run)) if *last == key => run.instances.push(entry),
                _ => runs.push((
                    key,
                    Self {
                        solver: self.solver.clone(),
                        time_limit_seconds: self.time_limit_seconds,
                        node_limit: self.node_limit,
                        instances: vec![entry],
                    },
                )),
            }
        }
        runs
    }
}

/// Returns the family of `solver`, the part of its id before the first `.`.
fn family(solver: &str) -> &str {
    solver.split_once('.').map_or(solver, |(family, _)| family)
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
    /// The instance's true clusters, which k-means runs are compared with.
    pub ground_truth: Option<GroundTruth>,
}

impl Entry {
    /// Checks the fields that form a path in the cache, and the options.
    fn validate(&self) -> Result<(), String> {
        if !is_plain_file_name(&self.name) {
            return Err(format!("'{}' is not a plain file name", self.name));
        }
        if !is_digest(&self.sha256) {
            return Err(format!("the sha256 of {} is not 64 lower-case hex digits", self.name));
        }
        if let Source::Archive(archive) = &self.source
            && !is_digest(&archive.sha256)
        {
            return Err(format!(
                "the sha256 of the archive of {} is not 64 lower-case hex digits",
                self.name
            ));
        }
        if let Source::LargestComponent(component) = &self.source {
            if !is_digest(&component.sha256) {
                return Err(format!(
                    "the sha256 of the original graph of {} is not 64 lower-case hex digits",
                    self.name
                ));
            }
            if !is_plain_file_name(&component.file) {
                return Err(format!(
                    "the original graph's file '{}' of {} is not a plain file name",
                    component.file, self.name
                ));
            }
        }
        if let Some(truth) = &self.ground_truth
            && !is_digest(&truth.file().sha256)
        {
            return Err(format!(
                "the sha256 of the ground truth of {} is not 64 lower-case hex digits",
                self.name
            ));
        }
        self.options
            .validate()
            .map_err(|reason| format!("{} has an invalid option: {reason}", self.name))
    }
}

/// Returns whether `name` names a file without any directory part.
fn is_plain_file_name(name: &str) -> bool {
    Path::new(name).file_name() == Some(name.as_ref())
}

/// Returns whether `text` is a SHA-256 digest in lower-case hex.
fn is_digest(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// Where an instance file comes from.
///
/// To add a generator, add a variant with a struct of its seed and parameters, in its
/// family's module of [`families`](crate::families). Give the struct a `generate` method
/// that returns the file's bytes, as [`pbqp::GeneratedUniform::generate`] does, and call
/// it from a new arm in
/// [`Cache::instance`](crate::cache::Cache::instance).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// A URL for `curl` to fetch.
    Url(String),
    /// One member of a `.tar.gz` archive that `curl` fetches.
    Archive(ArchiveMember),
    /// The largest connected component of a graph file that `curl` fetches.
    LargestComponent(network::LargestComponent),
    /// The output of [`uniform`](campion_pbqp::generators::uniform).
    Uniform(pbqp::GeneratedUniform),
    /// The output of [`regalloc`](campion_pbqp::generators::regalloc).
    Regalloc(pbqp::GeneratedRegalloc),
    /// The output of [`grid`](campion_pbqp::generators::grid).
    Grid(pbqp::GeneratedGrid),
    /// The output of [`isel`](campion_pbqp::generators::isel).
    Isel(pbqp::GeneratedIsel),
    /// The output of [`layout`](campion_pbqp::generators::layout), generated
    /// with `i128` costs.
    Layout(pbqp::GeneratedLayout),
    /// The output of [`gnm`](campion_graph::generators::gnm) with weights from
    /// [`fill_weights`](campion_graph::generators::fill_weights).
    Gnm(graph::GeneratedGnm),
    /// The output of [`random_walk`](campion_graph::generators::random_walk), or of
    /// [`directed_random_walk`](campion_graph::generators::directed_random_walk), with every weight zero.
    RandomWalk(graph::GeneratedRandomWalk),
    /// The formula of [`planted_two_sat`](campion_graph::generators::planted_two_sat), as a `p cnf` file.
    PlantedTwoSat(graph::GeneratedPlantedTwoSat),
    /// The instance of [`planted_circulation`](campion_graph::generators::planted_circulation), as a
    /// `p min` file with every cost zero.
    PlantedCirculation(graph::GeneratedPlantedCirculation),
    /// The output of [`random_bipartite`](campion_graph::generators::random_bipartite), with no costs.
    RandomBipartite(graph::GeneratedBipartite),
    /// The output of [`random_bipartite`](campion_graph::generators::random_bipartite) with costs from
    /// [`fill_weights`](campion_graph::generators::fill_weights).
    RandomAssignment(graph::GeneratedAssignment),
    /// The output of [`random_bipartite`](campion_graph::generators::random_bipartite) with costs from
    /// [`point_distances`](campion_graph::generators::point_distances).
    GeometricAssignment(graph::GeneratedGeometricAssignment),
    /// The output of [`random_bipartite`](campion_graph::generators::random_bipartite) with costs from
    /// [`product_costs`](campion_graph::generators::product_costs).
    ProductAssignment(graph::GeneratedProductAssignment),
    /// The output of [`grid_network`](campion_graph::generators::grid_network), with capacities from
    /// [`fill_weights`](campion_graph::generators::fill_weights) inside the grid and infinite ones on the
    /// terminals' edges.
    GridNetwork(graph::GeneratedGridNetwork),
    /// The output of [`ring_of_cliques`](campion_graph::generators::ring_of_cliques), with weights from
    /// [`fill_weights`](campion_graph::generators::fill_weights), one range for the cliques and one for the
    /// bridges.
    RingOfCliques(graph::GeneratedRingOfCliques),
    /// The output of [`ring_of_cliques`](campion_graph::generators::ring_of_cliques) as a `p sp` digraph,
    /// each edge as two opposite arcs, with a weight per arc from
    /// [`fill_weights`](campion_graph::generators::fill_weights), one range for the cliques and one for the
    /// bridges.
    DirectedRingOfCliques(graph::GeneratedRingOfCliques),
    /// The output of [`directed_gnm`](campion_graph::generators::directed_gnm), with every weight zero.
    DirectedGnm(graph::GeneratedDirectedGnm),
    /// The graph of [`planted_partition`](campion_network::generators::planted_partition), with no weights.
    PlantedPartition(network::GeneratedPlantedPartition),
    /// The output of [`rooted_gnm`](campion_graph::generators::rooted_gnm) with weights from
    /// [`fill_weights`](campion_graph::generators::fill_weights), which potentials can turn negative.
    RootedGnm(path_search::GeneratedRootedGnm),
    /// The output of [`rooted_gnm`](campion_graph::generators::rooted_gnm) with weights and times from
    /// [`fill_weights`](campion_graph::generators::fill_weights).
    TimedRootedGnm(path_search::GeneratedTimedRootedGnm),
    /// A [`random_tree`](campion_graph::generators::random_tree) and a
    /// [`random_dag`](campion_graph::generators::random_dag) on the same nodes, with weights from
    /// [`fill_weights`](campion_graph::generators::fill_weights), relabelled and shuffled.
    RootedDag(path_search::GeneratedRootedDag),
    /// The output of [`grid_digraph`](campion_graph::generators::grid_digraph) with weights from
    /// [`fill_weights`](campion_graph::generators::fill_weights).
    GridDigraph(path_search::GeneratedGridDigraph),
    /// The output of [`k_tree`](campion_graph::generators::k_tree), with no weights.
    KTree(graph::GeneratedKTree),
    /// The output of [`partial_k_tree`](campion_graph::generators::partial_k_tree), with no weights.
    PartialKTree(graph::GeneratedPartialKTree),
    /// The output of [`random_chordal`](campion_graph::generators::random_chordal), with no weights.
    RandomChordal(graph::GeneratedRandomChordal),
    /// The output of [`series_parallel`](campion_graph::generators::series_parallel), with no weights.
    SeriesParallel(graph::GeneratedSeriesParallel),
    /// The output of [`planar_triangulation`](campion_graph::generators::planar_triangulation), with no weights.
    PlanarTriangulation(graph::GeneratedPlanarTriangulation),
    /// The output of [`Netgen::generate`](campion_flow::generators::Netgen::generate).
    Netgen(flow::GeneratedNetgen),
    /// The output of [`Gridgen::generate`](campion_flow::generators::Gridgen::generate).
    Gridgen(flow::GeneratedGridgen),
    /// The output of [`Goto::generate`](campion_flow::generators::Goto::generate).
    Goto(flow::GeneratedGoto),
    /// The output of [`precedence_only`](campion_project_scheduling::generators::precedence_only), a project of
    /// lags without resources.
    PrecedenceOnly(project::GeneratedPrecedenceOnly),
    /// The output of [`maximum_lags`](campion_project_scheduling::generators::maximum_lags), a feasible project
    /// of minimum and maximum lags without resources.
    MaximumLags(project::GeneratedMaximumLags),
    /// The output of [`resource_constrained`](campion_project_scheduling::generators::resource_constrained), a
    /// classical RCPSP project.
    ResourceConstrained(project::GeneratedResourceConstrained),
    /// The output of [`generators::generate`](campion_machine_scheduling::generators::generate) on one machine.
    SingleMachine(machine::GeneratedSingleMachine),
    /// The output of [`generators::generate`](campion_machine_scheduling::generators::generate) on
    /// identical machines, without release dates, due dates, weights or precedences.
    IdenticalMachines(machine::GeneratedIdenticalMachines),
    /// The output of [`generators::generate`](campion_machine_scheduling::generators::generate) on
    /// unrelated machines, minimising the total completion without release dates, due dates,
    /// weights or precedences.
    UnrelatedMachines(machine::GeneratedUnrelatedMachines),
    /// The output of
    /// [`generate_intervals`](campion_machine_scheduling::generators::generate_intervals).
    Intervals(machine::GeneratedIntervals),
    /// The output of [`generators::generate`](campion_shop_scheduling::generators::generate), a flow, job or
    /// open shop in which every job visits every machine once.
    Shop(shop::GeneratedShop),
    /// One of Taillard's flow or job shops, which
    /// [`generators::taillard`](campion_shop_scheduling::generators::taillard) generates from his seeds.
    Taillard(shop::taillard::GeneratedTaillard),
    /// The output of [`UniformTwoSided::generate`](campion_stable_matching::generators::UniformTwoSided::generate).
    UniformTwoSided(stable_matching::GeneratedUniformTwoSided),
    /// The output of
    /// [`UniformRoommates::generate`](campion_stable_matching::generators::UniformRoommates::generate).
    UniformRoommates(stable_matching::GeneratedUniformRoommates),
    /// The output of [`CultureTwoSided::generate`](campion_stable_matching::generators::CultureTwoSided::generate).
    CultureTwoSided(stable_matching::GeneratedCultureTwoSided),
    /// The output of
    /// [`CultureRoommates::generate`](campion_stable_matching::generators::CultureRoommates::generate).
    CultureRoommates(stable_matching::GeneratedCultureRoommates),
    /// The output of [`IrvingLeather::generate`](campion_stable_matching::generators::IrvingLeather::generate).
    IrvingLeather(stable_matching::GeneratedIrvingLeather),
    /// The output of [`gaussian_mixture`](campion_clustering::generators::gaussian_mixture), with `f64`
    /// coordinates.
    GaussianMixture(clustering::GeneratedGaussianMixture),
    /// The output of [`line_clusters`](campion_clustering::generators::line_clusters), with `f64` coordinates.
    LineClusters(clustering::GeneratedLineClusters),
    /// The output of [`random_dissimilarity`](campion_clustering::generators::random_dissimilarity), as a
    /// p-median file of the complete graph whose edge weights are its entries, so its shortest distances are
    /// the least metric below the matrix.
    RandomDissimilarity(clustering::GeneratedRandomDissimilarity),
}

/// One member of a pinned `.tar.gz` archive.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArchiveMember {
    /// A URL of the archive for `curl` to fetch.
    pub url: String,
    /// The lower-case hex SHA-256 of the archive as fetched.
    pub sha256: String,
    /// The member's path as the archive lists it.
    pub member: String,
}

#[cfg(test)]
pub(crate) mod tests {
    use std::path::PathBuf;

    use super::*;

    pub(crate) const DIGEST: &str = "bf9ab5d802ad4b834ed9da78dad79c18c8bbf0bb6e597131e93e762207aa2f3f";

    fn entry(name: &str, sha256: &str) -> Entry {
        Entry {
            name: name.to_owned(),
            sha256: sha256.to_owned(),
            source: Source::Url("file:///unused".to_owned()),
            known: None,
            options: Options::default(),
            ground_truth: None,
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

        let archived = |archive_sha256: &str| Entry {
            source: Source::Archive(ArchiveMember {
                url: "file:///unused.tar.gz".to_owned(),
                sha256: archive_sha256.to_owned(),
                member: "set/tiny.pbqp".to_owned(),
            }),
            ..entry("tiny.pbqp", DIGEST)
        };
        assert!(archived(DIGEST).validate().is_ok());
        let message = archived(&DIGEST.to_uppercase()).validate().unwrap_err();
        assert!(message.contains("the archive of tiny.pbqp"), "{message}");

        let component = |graph_sha256: &str, file: &str| Entry {
            source: Source::LargestComponent(network::LargestComponent {
                url: "file:///unused.txt".to_owned(),
                sha256: graph_sha256.to_owned(),
                file: file.to_owned(),
            }),
            ..entry("tiny.dimacs", DIGEST)
        };
        assert!(component(DIGEST, "graph.txt").validate().is_ok());
        let message = component(&DIGEST[1..], "graph.txt").validate().unwrap_err();
        assert!(message.contains("the original graph of tiny.dimacs"), "{message}");
        let message = component(DIGEST, "../graph.txt").validate().unwrap_err();
        assert!(
            message.contains("'../graph.txt' of tiny.dimacs is not a plain file name"),
            "{message}"
        );

        let judged = |truth_sha256: &str| Entry {
            ground_truth: Some(GroundTruth::Centroids(clustering::TruthFile {
                url: "file:///unused.txt".to_owned(),
                sha256: truth_sha256.to_owned(),
            })),
            ..entry("tiny.points", DIGEST)
        };
        assert!(judged(DIGEST).validate().is_ok());
        let message = judged(&DIGEST[1..]).validate().unwrap_err();
        assert!(message.contains("the ground truth of tiny.points"), "{message}");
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
    fn a_node_limit_is_optional() {
        let manifest = |limit: &str| format!("solver = \"s\"\ntime_limit_seconds = 1\n{limit}instance = []\n");

        let limited: Manifest = toml::from_str(&manifest("node_limit = 5\n")).unwrap();
        let unlimited: Manifest = toml::from_str(&manifest("")).unwrap();

        assert_eq!(limited.limits().nodes, Some(5));
        assert_eq!(unlimited.limits().nodes, None);
    }
}
