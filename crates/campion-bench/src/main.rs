//! The `campion-bench` binary, which runs the solver that a manifest names over
//! the manifest's instances.
//!
//! Every solve goes through `campion-runner`, so that a benchmark run and a
//! command-line run of a solver behave alike. Each entry of the [manifest]
//! prints one JSON line, as [`BenchRecord`] defines, to standard output, so
//! `campion-bench manifest.toml > results.jsonl` stores the results.
//! Diagnostics go to standard error.
//!
//! Every entry's adapter is built from its options before anything is fetched,
//! and all instances are fetched and verified before the first solve, so that
//! a bad option or checksum stops the run early and no download sits between
//! timed solves.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::fs;
use std::io::{self, Write};
use std::iter::zip;
use std::num::{NonZeroU32, NonZeroUsize};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use campion_clique::runner::{BranchAndReduce, MaxClique, MaxIndependentSet, MinVertexCover};
#[cfg(feature = "clustering-experimental")]
use campion_clustering::experimental::e_means::{self, BatchSize, Epochs, PeakStep};
use campion_clustering::kmeans::seeding::Seeding;
use campion_clustering::kmedoids::Initialisation;
use campion_clustering::linkage::ParseMethodError;
#[cfg(feature = "clustering-experimental")]
use campion_clustering::runner::EMeans;
use campion_clustering::runner::{
    BruteForce as KMeansBruteForce, Dbscan, FasterPamPmed, GonzalezPmed, Hamerly, KMeans1d, Linkage, Lloyd, MiniBatch,
    PointSet,
};
use campion_clustering::{fasterpam, gonzalez, lloyd, minibatch};
use campion_core::Lex;
use campion_flow::runner::{ChinesePostman, NetworkSimplex, Ssp};
use campion_graph::runner::{
    AspvallPlassTarjan, BatageljZaversnik, BottleneckThreshold, BronKerbosch, Circulation, Dinic, EdgeIterator,
    Edmonds, FilterKruskal, GreedyColouring, GreedyElimination, Gusfield, HaoOrlin, Hierholzer, HopcroftKarp, Kruskal,
    LengauerTarjan, MaximumCardinalitySearch, MinimumArborescence, Murty, Prim, PushRelabel, ShortestAugmentingPath,
    StoerWagner, Tarjan, WangCheng, WeightedBlossom,
};
use campion_machine_scheduling::runner::{
    ActivitySelection, Assignment, Carlier, Edd, IntervalPartitioning, Jps, Lawler, LawlerMoore, List, Lpt, McNaughton,
    MooreHodgson, Smith, Spt, SubsetDp, WeightedIntervals,
};
use campion_network::runner::{
    Brandes, ClosenessSearch, HitsIteration, Ifub, KatzIteration, Leiden, Louvain, PowerIteration,
    ShiftedPowerIteration, TakesKosters,
};
use campion_path_search::runner::{
    AStar, BellmanFord, Bidirectional, ContractionHierarchy, DagPaths, Dijkstra, FloydWarshall, Johnson, MinMeanCycle,
    MinRatioCycle, Yen,
};
use campion_pbqp::exact::{self, ExactCost};
use campion_pbqp::formats::{FileCost, pbqp};
use campion_pbqp::heuristic::beam;
use campion_pbqp::runner::{Beam, BruteForce, Exact, Fusion, Heuristic, Lns, LocalSearch, ParallelExact, Portfolio};
use campion_project_scheduling::runner::Sampling;
use campion_project_scheduling::runner::{Cpm, ForwardBackward, Multipass, ParallelSgs, SerialSgs, Stn};
use campion_project_scheduling::sampling;
use campion_project_scheduling::serial_sgs::Rule;
use campion_runner::{Adapter, RecordedCost, RunError, run};
use campion_shop_scheduling::giffler_thompson::Rule as DispatchingRule;
use campion_shop_scheduling::runner::{GifflerThompson, Johnson as ShopJohnson, Neh, ShiftingBottleneck, TabuSearch};
use campion_stable_matching::runner::{GaleShapley, Irving, Optimal};
use clap::{Parser, ValueEnum};
use serde::Deserialize;

use cache::Cache;
use environment::{Commit, Hardware};
use families::clustering::{Agreement, GroundTruth, Labelled};
use known::Disagreement;
use manifest::{Entry, Manifest};
use options::Options;
use record::BenchRecord;

mod cache;
mod environment;
mod families;
mod known;
mod manifest;
mod options;
mod record;

const ERROR_EXIT: u8 = 1;
const DISAGREEMENT_EXIT: u8 = 3;

const EXIT_CODES: &str = "\
Exit codes:
  0  Every result agrees with the manifest
  1  The manifest, an instance, a run or the output failed
  2  The command line is invalid
  3  Every entry ran, and a result contradicts a known value or changes a
     regression value";

#[derive(Parser)]
#[command(version, about = "Run Campion's solvers over an instance manifest", after_help = EXIT_CODES)]
struct Cli {
    /// The TOML manifest of instances
    manifest: PathBuf,

    /// The directory that holds fetched and generated instances
    #[arg(long, default_value = "target/bench-cache")]
    cache: PathBuf,

    /// Cost type of a pbqp solver's runs: `i64` (default); `i128`, which
    /// holds instances whose summed costs exceed i64, exactly but more slowly,
    /// with no certificate yet; or `lex`, for `.pbqp` files with a
    /// `cost lex W` line, compared lexicographically, for W up to 8. Other
    /// solvers refuse `i128` and `lex`; `network.louvain` and `network.leiden`
    /// always record their exact quality as `i128`
    #[arg(long, value_enum, default_value_t = CostType::I64)]
    cost_type: CostType,
}

/// The exact cost type of a pbqp solver's runs.
#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum CostType {
    #[value(name = "i64")]
    I64,
    #[value(name = "i128")]
    I128,
    // `Lex<K>`, with K the smallest shipped size that holds each entry's
    // width, as `lex_sizes` chooses it.
    #[value(name = "lex")]
    Lex,
}

fn main() -> ExitCode {
    match bench(&Cli::parse(), &mut io::stdout().lock()) {
        Ok(0) => ExitCode::SUCCESS,
        Ok(disagreements) => {
            eprintln!("error: results that disagree with the manifest: {disagreements}");
            ExitCode::from(DISAGREEMENT_EXIT)
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(ERROR_EXIT)
        }
    }
}

/// Runs the solver that the manifest names and writes one line per entry to
/// `out`. Returns how many results disagree with the manifest.
///
/// To add a solver, add an arm to the `match` below, or for a PBQP solver to
/// the one in [`run_pbqp`], that maps its id to a run of its adapter, whose
/// [`Adapter::solver`] reports the same id. `--cost-type` picks the cost type
/// of a PBQP run, and other solvers refuse `i128` and `lex`. A solver without settings
/// passes its adapter to [`run_fixed`]. A solver with settings
/// passes [`run_entries`] a builder that reads an entry's [`Options`] with
/// [`Options::parse`] into a struct with `#[serde(deny_unknown_fields)]`, which
/// declares the keys it accepts, and an adapter that reports the settings it
/// uses in its [`SolverInfo`](campion_runner::SolverInfo). A k-means solver
/// passes its builder to [`run_kmeans_entries`] instead, so that its records
/// compare with an entry's ground truth. A new family's crate
/// must become a dependency of this one. If the solver's instances are generated, add a
/// generator to [`Source`](manifest::Source) too. The check of a known value follows
/// the direction that the adapter declares in [`Adapter::direction`].
fn bench(cli: &Cli, out: &mut impl Write) -> Result<usize, BenchError> {
    let manifest = Manifest::load(&cli.manifest)?;
    let cache = Cache::new(cli.cache.clone());
    if cli.cost_type == CostType::Lex && manifest.solver.starts_with("pbqp.") {
        // The width of an entry is known only once it is fetched, so the
        // solver and every entry are checked first, as the other cost types
        // check them before fetching anything.
        if let Some(checked) = run_pbqp::<Lex<2>>(&manifest.solver, &manifest, &mut Checking) {
            checked?;
            let sizes = lex_sizes(&manifest, &cache)?;
            return run_lex(manifest.into_runs(sizes), &cache, out);
        }
    }
    let solver = manifest.solver.as_str();
    let pbqp = match cli.cost_type {
        CostType::I64 => run_pbqp::<i64>(solver, &manifest, &mut Running { cache: &cache, out }),
        CostType::I128 => run_pbqp::<i128>(solver, &manifest, &mut Running { cache: &cache, out }),
        CostType::Lex => None,
    };
    if let Some(result) = pbqp {
        return result;
    }
    if cli.cost_type != CostType::I64 && !solver.starts_with("pbqp.") {
        return Err(BenchError::Manifest {
            path: cli.manifest.clone(),
            reason: format!("`--cost-type` applies only to pbqp solvers, not '{solver}'"),
        });
    }
    match solver {
        "graph.kruskal" => run_fixed(Kruskal, &manifest, &cache, out),
        "graph.filter_kruskal" => run_fixed(FilterKruskal, &manifest, &cache, out),
        "graph.prim" => run_fixed(Prim, &manifest, &cache, out),
        "graph.hopcroft_karp" => run_fixed(HopcroftKarp, &manifest, &cache, out),
        "graph.edmonds" => run_fixed(Edmonds, &manifest, &cache, out),
        "graph.weighted_blossom" => run_fixed(WeightedBlossom::default(), &manifest, &cache, out),
        "graph.assignment" => run_fixed(ShortestAugmentingPath, &manifest, &cache, out),
        "graph.bottleneck_assignment" => run_fixed(BottleneckThreshold, &manifest, &cache, out),
        "graph.k_best_assignment" => run_fixed(Murty::default(), &manifest, &cache, out),
        "graph.dinic" => run_fixed(Dinic, &manifest, &cache, out),
        "graph.push_relabel" => run_fixed(PushRelabel::default(), &manifest, &cache, out),
        "graph.stoer_wagner" => run_fixed(StoerWagner, &manifest, &cache, out),
        "graph.hao_orlin" => run_fixed(HaoOrlin, &manifest, &cache, out),
        "graph.cut_tree" => run_fixed(Gusfield, &manifest, &cache, out),
        "graph.scc" => run_fixed(Tarjan, &manifest, &cache, out),
        "graph.arborescence" => run_fixed(MinimumArborescence::default(), &manifest, &cache, out),
        "graph.dominators" => run_fixed(LengauerTarjan::default(), &manifest, &cache, out),
        "graph.two_sat" => run_fixed(AspvallPlassTarjan, &manifest, &cache, out),
        "graph.euler" => run_fixed(Hierholzer, &manifest, &cache, out),
        "graph.circulation" => run_fixed(Circulation, &manifest, &cache, out),
        "graph.degeneracy" => run_fixed(BatageljZaversnik, &manifest, &cache, out),
        "graph.dsatur" => run_fixed(GreedyColouring::Dsatur, &manifest, &cache, out),
        "graph.triangles" => run_fixed(EdgeIterator, &manifest, &cache, out),
        "graph.k_truss" => run_fixed(WangCheng, &manifest, &cache, out),
        "graph.maximal_cliques" => run_fixed(BronKerbosch, &manifest, &cache, out),
        "graph.chordal" => run_fixed(MaximumCardinalitySearch, &manifest, &cache, out),
        "graph.min_fill" => run_fixed(GreedyElimination::MinFill, &manifest, &cache, out),
        "graph.min_degree" => run_fixed(GreedyElimination::MinDegree, &manifest, &cache, out),
        "path-search.dijkstra" => run_fixed(Dijkstra::default(), &manifest, &cache, out),
        "path-search.bellman_ford" => run_fixed(BellmanFord::default(), &manifest, &cache, out),
        "path-search.dag_paths" => run_fixed(DagPaths::default(), &manifest, &cache, out),
        "path-search.floyd_warshall" => run_fixed(FloydWarshall, &manifest, &cache, out),
        "path-search.johnson" => run_fixed(Johnson, &manifest, &cache, out),
        "path-search.contraction_hierarchy" => run_fixed(ContractionHierarchy::default(), &manifest, &cache, out),
        "path-search.astar" => run_fixed(AStar::default(), &manifest, &cache, out),
        "path-search.bidirectional" => run_fixed(Bidirectional::default(), &manifest, &cache, out),
        "path-search.yen" => run_fixed(Yen::default(), &manifest, &cache, out),
        "path-search.min_mean_cycle" => run_fixed(MinMeanCycle, &manifest, &cache, out),
        "path-search.min_ratio_cycle" => run_fixed(MinRatioCycle, &manifest, &cache, out),
        "network.diameter" => run_entries(diameter_adapter, &manifest, &cache, out),
        "network.eccentricity" => run_entries(eccentricity_adapter, &manifest, &cache, out),
        "network.closeness" => run_entries(closeness_adapter, &manifest, &cache, out),
        "network.betweenness" => run_entries(betweenness_adapter, &manifest, &cache, out),
        "network.pagerank" => run_fixed(PowerIteration::default(), &manifest, &cache, out),
        "network.eigenvector" => run_fixed(ShiftedPowerIteration, &manifest, &cache, out),
        "network.katz" => run_fixed(KatzIteration::default(), &manifest, &cache, out),
        "network.hits" => run_fixed(HitsIteration, &manifest, &cache, out),
        "network.louvain" => run_entries(louvain_adapter, &manifest, &cache, out),
        "network.leiden" => run_entries(leiden_adapter, &manifest, &cache, out),
        "flow.ssp" => run_fixed(Ssp::default(), &manifest, &cache, out),
        "flow.network_simplex" => run_fixed(NetworkSimplex::default(), &manifest, &cache, out),
        "flow.chinese_postman" => run_fixed(ChinesePostman, &manifest, &cache, out),
        "project.cpm" => run_fixed(Cpm, &manifest, &cache, out),
        "project.stn" => run_fixed(Stn::default(), &manifest, &cache, out),
        "project.serial_sgs" => run_entries(serial_sgs_adapter, &manifest, &cache, out),
        "project.parallel_sgs" => run_entries(parallel_sgs_adapter, &manifest, &cache, out),
        "project.multipass" => run_fixed(Multipass, &manifest, &cache, out),
        "project.forward_backward" => run_fixed(ForwardBackward, &manifest, &cache, out),
        "project.sampling" => run_entries(sampling_adapter, &manifest, &cache, out),
        "machine.smith" => run_fixed(Smith, &manifest, &cache, out),
        "machine.edd" => run_fixed(Edd, &manifest, &cache, out),
        "machine.moore_hodgson" => run_fixed(MooreHodgson, &manifest, &cache, out),
        "machine.lawler_moore" => run_fixed(LawlerMoore, &manifest, &cache, out),
        "machine.lawler" => run_fixed(Lawler, &manifest, &cache, out),
        "machine.mcnaughton" => run_fixed(McNaughton, &manifest, &cache, out),
        "machine.jps" => run_fixed(Jps, &manifest, &cache, out),
        "machine.carlier" => run_fixed(Carlier, &manifest, &cache, out),
        "machine.subset_dp" => run_fixed(SubsetDp, &manifest, &cache, out),
        "machine.list" => run_fixed(List, &manifest, &cache, out),
        "machine.lpt" => run_fixed(Lpt, &manifest, &cache, out),
        "machine.spt" => run_fixed(Spt, &manifest, &cache, out),
        "machine.assignment" => run_fixed(Assignment, &manifest, &cache, out),
        "machine.activity_selection" => run_fixed(ActivitySelection, &manifest, &cache, out),
        "machine.weighted_intervals" => run_fixed(WeightedIntervals, &manifest, &cache, out),
        "machine.interval_partitioning" => run_fixed(IntervalPartitioning, &manifest, &cache, out),
        "shop.johnson" => run_fixed(ShopJohnson, &manifest, &cache, out),
        "shop.neh" => run_fixed(Neh, &manifest, &cache, out),
        "shop.giffler_thompson" => run_entries(giffler_thompson_adapter, &manifest, &cache, out),
        "shop.shifting_bottleneck" => run_fixed(ShiftingBottleneck, &manifest, &cache, out),
        "shop.tabu_search" => run_fixed(TabuSearch::default(), &manifest, &cache, out),
        "stable.gale_shapley" => run_fixed(GaleShapley, &manifest, &cache, out),
        "stable.roommates" => run_fixed(Irving, &manifest, &cache, out),
        "stable.optimal" => run_fixed(Optimal::default(), &manifest, &cache, out),
        "clique.max_clique" => run_fixed(MaxClique, &manifest, &cache, out),
        "clique.max_independent_set" => run_fixed(MaxIndependentSet, &manifest, &cache, out),
        "clique.min_vertex_cover" => run_fixed(MinVertexCover, &manifest, &cache, out),
        "clique.branch_and_reduce" => run_fixed(BranchAndReduce, &manifest, &cache, out),
        "clustering.lloyd" => run_kmeans_entries(lloyd_adapter, &manifest, &cache, out),
        "clustering.hamerly" => run_kmeans_entries(hamerly_adapter, &manifest, &cache, out),
        "clustering.minibatch" => run_kmeans_entries(minibatch_adapter, &manifest, &cache, out),
        "clustering.kmeans_1d" => run_kmeans_entries(kmeans_1d_adapter, &manifest, &cache, out),
        "clustering.brute_force" => run_kmeans_entries(kmeans_brute_force_adapter, &manifest, &cache, out),
        "clustering.fasterpam" => run_entries(fasterpam_adapter, &manifest, &cache, out),
        "clustering.gonzalez" => run_entries(gonzalez_adapter, &manifest, &cache, out),
        "clustering.dbscan" => run_entries(dbscan_adapter, &manifest, &cache, out),
        "clustering.linkage" => run_entries(linkage_adapter, &manifest, &cache, out),
        #[cfg(feature = "clustering-experimental")]
        "clustering.e_means" => run_kmeans_entries(e_means_adapter, &manifest, &cache, out),
        #[cfg(not(feature = "clustering-experimental"))]
        "clustering.e_means" => Err(BenchError::Manifest {
            path: cli.manifest.clone(),
            reason: "the experimental solver 'clustering.e_means' needs campion-bench built with the \
                     clustering-experimental feature"
                .to_owned(),
        }),
        unknown => Err(BenchError::Manifest {
            path: cli.manifest.clone(),
            reason: format!("the solver '{unknown}' is unknown"),
        }),
    }
}

/// Returns the K of the `Lex<K>` that runs each entry of `manifest`, after
/// materialising them: the smallest shipped size, 2, 4 or 8, that holds the
/// entry's `cost lex` width, so a narrower file's costs gain as few zeros as
/// they can. A file without such a line counts as width 1, and its run then
/// reports the problem. `campion pbqp solve` chooses K by the same rule.
fn lex_sizes(manifest: &Manifest, cache: &Cache) -> Result<Vec<usize>, BenchError> {
    let mut sizes = Vec::with_capacity(manifest.instances.len());
    for entry in &manifest.instances {
        let path = cache.instance(entry)?;
        let width = campion_runner::open(&path)
            .ok()
            .filter(|file| file.format == "pbqp")
            .and_then(|file| pbqp::cost_width(&file.bytes))
            .unwrap_or(1);
        sizes.push(match width {
            0..=2 => 2,
            3..=4 => 4,
            5..=8 => 8,
            _ => {
                return Err(BenchError::Width {
                    name: entry.name.clone(),
                    width,
                });
            }
        });
    }
    Ok(sizes)
}

/// Runs each of `runs`, a lexicographic PBQP manifest split by the K of
/// [`lex_sizes`], with `Lex<K>`, and returns the disagreements of them all.
/// A manifest of one width runs as one.
fn run_lex(runs: Vec<(usize, Manifest)>, cache: &Cache, out: &mut impl Write) -> Result<usize, BenchError> {
    let mut disagreements = 0;
    for (size, manifest) in runs {
        let solver = manifest.solver.as_str();
        let runner = &mut Running { cache, out: &mut *out };
        let result = match size {
            2 => run_pbqp::<Lex<2>>(solver, &manifest, runner),
            4 => run_pbqp::<Lex<4>>(solver, &manifest, runner),
            _ => run_pbqp::<Lex<8>>(solver, &manifest, runner),
        };
        disagreements += result.expect("the solver was checked as a PBQP solver")?;
    }
    Ok(disagreements)
}

/// Runs a PBQP solver's manifest with cost type `C` through `runner`, as
/// [`bench()`] does for the other solvers, or returns `None` if `solver` is
/// not a PBQP solver.
fn run_pbqp<C: FileCost + RecordedCost + ExactCost>(
    solver: &str,
    manifest: &Manifest,
    runner: &mut impl EntryRunner,
) -> Option<Result<usize, BenchError>> {
    if let Some(adapter) = Exact::<C>::from_id(solver) {
        return Some(runner.run(|options| exact_adapter(options, adapter), manifest));
    }
    Some(match solver {
        "pbqp.brute_force" => runner.run(no_options(BruteForce::<C>::default()), manifest),
        "pbqp.rn_llvm" => runner.run(no_options(Heuristic::<C>::RN_LLVM), manifest),
        "pbqp.rn_early_llvm" => runner.run(no_options(Heuristic::<C>::RN_EARLY_LLVM), manifest),
        "pbqp.rn_early_ratio" => runner.run(no_options(Heuristic::<C>::RN_EARLY_RATIO), manifest),
        "pbqp.rn_beam" => runner.run(beam_adapter::<C>, manifest),
        "pbqp.phbfs_wdeg_edac" => runner.run(phbfs_adapter::<C>, manifest),
        "pbqp.dhbfs_wdeg_edac" => runner.run(dhbfs_adapter::<C>, manifest),
        "pbqp.portfolio" => runner.run(portfolio_adapter::<C>, manifest),
        "pbqp.portfolio_primal" => runner.run(
            |options| {
                let parsed = parallel_options(options)?;
                Ok(Portfolio::<C>::primal(parsed.threads).record_certificate(parsed.record_certificate))
            },
            manifest,
        ),
        "pbqp.ls_descent" => runner.run(|options| seeded_adapter(options, LocalSearch::<C>::descent), manifest),
        "pbqp.ls_tabu" => runner.run(|options| seeded_adapter(options, LocalSearch::<C>::tabu), manifest),
        "pbqp.lns" => runner.run(|options| seeded_adapter(options, Lns::<C>::new), manifest),
        "pbqp.fusion" => runner.run(|options| seeded_adapter(options, Fusion::<C>::new), manifest),
        _ => return None,
    })
}

/// What [`run_pbqp`] does with the adapter builder of its solver.
trait EntryRunner {
    /// Runs or checks every entry of `manifest` with the adapter that `build`
    /// makes from its options, and returns the number of disagreements.
    fn run<A: Adapter>(
        &mut self,
        build: impl Fn(&Options) -> Result<A, String>,
        manifest: &Manifest,
    ) -> Result<usize, BenchError>;
}

/// Runs the entries, as [`run_entries`] does.
struct Running<'a, W> {
    cache: &'a Cache,
    out: &'a mut W,
}

impl<W: Write> EntryRunner for Running<'_, W> {
    fn run<A: Adapter>(
        &mut self,
        build: impl Fn(&Options) -> Result<A, String>,
        manifest: &Manifest,
    ) -> Result<usize, BenchError> {
        run_entries(build, manifest, self.cache, self.out)
    }
}

/// Only makes the entries' adapters and checks them as [`run_entries`] does
/// before it fetches anything, and runs nothing.
struct Checking;

impl EntryRunner for Checking {
    fn run<A: Adapter>(
        &mut self,
        build: impl Fn(&Options) -> Result<A, String>,
        manifest: &Manifest,
    ) -> Result<usize, BenchError> {
        checked_adapters(build, false, manifest).map(|_| 0)
    }
}

/// Runs every entry of the manifest with the adapter that `build` makes from
/// the entry's options, and writes one line each to `out`. Returns how many
/// results disagree with the manifest. An entry with ground truth is refused.
fn run_entries<A: Adapter>(
    build: impl Fn(&Options) -> Result<A, String>,
    manifest: &Manifest,
    cache: &Cache,
    out: &mut impl Write,
) -> Result<usize, BenchError> {
    run_compared_entries(build, None, manifest, cache, out)
}

/// Runs every entry as [`run_entries`] does, for a k-means solver, whose
/// records of an entry with ground truth hold their agreement with it.
fn run_kmeans_entries<A>(
    build: impl Fn(&Options) -> Result<A, String>,
    manifest: &Manifest,
    cache: &Cache,
    out: &mut impl Write,
) -> Result<usize, BenchError>
where
    A: Adapter<Instance = PointSet>,
    A::Assignment: Labelled,
{
    let comparison = Comparison {
        truth_labels: GroundTruth::labels,
        found_labels: <A::Assignment as Labelled>::labels,
    };
    run_compared_entries(build, Some(comparison), manifest, cache, out)
}

/// How a solver's runs compare with an entry's ground truth.
struct Comparison<A: Adapter> {
    truth_labels: TruthLabels<A::Instance>,
    /// Returns the cluster of each point in a solution's certificate.
    found_labels: fn(&A::Assignment) -> &[usize],
}

/// Returns the true cluster of each point of an instance, from the bytes of a
/// ground truth's file, or why the file does not fit.
type TruthLabels<I> = fn(&GroundTruth, &I, &[u8]) -> Result<Vec<usize>, String>;

/// Runs every entry as [`run_entries`] does, and records the agreement of each
/// solution with its entry's ground truth through `comparison`. Without
/// `comparison`, an entry with ground truth is refused before anything is
/// fetched.
fn run_compared_entries<A: Adapter>(
    build: impl Fn(&Options) -> Result<A, String>,
    comparison: Option<Comparison<A>>,
    manifest: &Manifest,
    cache: &Cache,
    out: &mut impl Write,
) -> Result<usize, BenchError> {
    let adapters = checked_adapters(build, comparison.is_some(), manifest)?;
    let paths = manifest
        .instances
        .iter()
        .map(|entry| cache.instance(entry))
        .collect::<Result<Vec<PathBuf>, BenchError>>()?;
    let truths = match &comparison {
        Some(comparison) => zip(&manifest.instances, zip(&adapters, &paths))
            .map(|(entry, (adapter, path))| true_labels(comparison, entry, adapter, path, cache))
            .collect::<Result<Vec<Option<Vec<usize>>>, BenchError>>()?,
        None => manifest.instances.iter().map(|_| None).collect(),
    };

    let commit = Commit::capture();
    warn_about(commit.as_ref());
    let hardware = Hardware::capture();

    let limits = manifest.limits();
    let mut disagreements = 0;
    for (entry, (adapter, (path, truth))) in zip(&manifest.instances, zip(&adapters, zip(&paths, &truths))) {
        let record = run(adapter, path, limits).map_err(|source| BenchError::Run {
            name: entry.name.clone(),
            source,
        })?;
        let disagreement = entry.known.as_ref().and_then(|known| known.disagreement(&record));
        let agreement = match (&comparison, truth, &record.solution) {
            (Some(comparison), Some(truth), Some(solution)) => {
                let found = (comparison.found_labels)(&solution.certificate);
                let agreement = Agreement::between(truth, found).map_err(|reason| BenchError::GroundTruth {
                    name: entry.name.clone(),
                    reason,
                })?;
                Some(agreement)
            }
            _ => None,
        };
        let line = BenchRecord::new(
            entry,
            commit.as_ref(),
            &hardware,
            disagreement.as_ref(),
            &record,
            agreement.as_ref(),
        );
        let mut writer = io::BufWriter::new(&mut *out);
        serde_json::to_writer(&mut writer, &line).map_err(|error| BenchError::Output(error.into()))?;
        writeln!(writer)
            .and_then(|()| writer.flush())
            .map_err(BenchError::Output)?;
        match &disagreement {
            Some(Disagreement::Contradiction(message)) => eprintln!("contradiction: {}: {message}", entry.name),
            Some(Disagreement::ChangedRegression(message)) => {
                eprintln!("changed regression value: {}: {message}", entry.name);
            }
            None => {}
        }
        disagreements += usize::from(disagreement.is_some());
    }
    Ok(disagreements)
}

/// Returns each entry's adapter, as [`build_adapters`] does. Unless the
/// solver's runs are `compared` with ground truth, an entry with ground truth
/// is refused, and so is a known value that does not apply to the adapter's
/// cost role. Nothing is fetched.
fn checked_adapters<A: Adapter>(
    build: impl Fn(&Options) -> Result<A, String>,
    compared: bool,
    manifest: &Manifest,
) -> Result<Vec<A>, BenchError> {
    let adapters = build_adapters(build, manifest)?;
    if !compared && let Some(entry) = manifest.instances.iter().find(|entry| entry.ground_truth.is_some()) {
        return Err(BenchError::GroundTruth {
            name: entry.name.clone(),
            reason: format!("{} records no k-means labels to compare with it", manifest.solver),
        });
    }
    for (entry, adapter) in zip(&manifest.instances, &adapters) {
        if let Some(known) = &entry.known
            && !known.applies_to(adapter.cost_role())
        {
            return Err(BenchError::Known {
                name: entry.name.clone(),
                reason: format!(
                    "the {known} does not apply to the summary cost of {}; record it as a regression value",
                    manifest.solver
                ),
            });
        }
    }
    Ok(adapters)
}

/// Returns the true cluster of each point of the entry's instance at `path`,
/// after fetching the entry's ground truth, or `None` for an entry without.
fn true_labels<A: Adapter>(
    comparison: &Comparison<A>,
    entry: &Entry,
    adapter: &A,
    path: &Path,
    cache: &Cache,
) -> Result<Option<Vec<usize>>, BenchError> {
    let Some(truth) = &entry.ground_truth else {
        return Ok(None);
    };
    let file = cache.ground_truth(entry, truth.file())?;
    let bytes = fs::read(&file).map_err(|source| BenchError::Cache { path: file, source })?;
    let instance = campion_runner::read(adapter, path).map_err(|source| BenchError::Run {
        name: entry.name.clone(),
        source,
    })?;
    let labels = (comparison.truth_labels)(truth, &instance, &bytes).map_err(|reason| BenchError::GroundTruth {
        name: entry.name.clone(),
        reason,
    })?;
    Ok(Some(labels))
}

/// Runs every entry with the one `adapter`, as [`run_entries`] does, for a
/// solver that takes no options. An entry with options is refused.
fn run_fixed<A: Adapter + Clone>(
    adapter: A,
    manifest: &Manifest,
    cache: &Cache,
    out: &mut impl Write,
) -> Result<usize, BenchError> {
    run_entries(no_options(adapter), manifest, cache, out)
}

/// Returns the builder of a solver that takes no options: it refuses an
/// entry with options and otherwise gives `adapter`.
fn no_options<A: Clone>(adapter: A) -> impl Fn(&Options) -> Result<A, String> {
    /// The settings of a solver that has none.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct NoOptions {}

    move |options: &Options| {
        options.parse::<NoOptions>()?;
        Ok(adapter.clone())
    }
}

/// Builds the `pbqp.rn_beam` adapter of an entry from its options: an
/// optional `width`, by default that of [`beam::Config::default`].
fn beam_adapter<C>(options: &Options) -> Result<Beam<C>, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct BeamOptions {
        width: Option<NonZeroUsize>,
    }

    let parsed: BeamOptions = options.parse()?;
    Ok(Beam::new(parsed.width.unwrap_or(beam::Config::default().width)))
}

/// Builds the `network.diameter` adapter of an entry from its options, as
/// [`distance_weighted`] reads them.
fn diameter_adapter(options: &Options) -> Result<Ifub, String> {
    distance_weighted(options).map(|weighted| Ifub { weighted })
}

/// Builds the `network.eccentricity` adapter of an entry from its options, as
/// [`distance_weighted`] reads them.
fn eccentricity_adapter(options: &Options) -> Result<TakesKosters, String> {
    distance_weighted(options).map(|weighted| TakesKosters { weighted })
}

/// Builds the `network.closeness` adapter of an entry from its options: an optional
/// `weighted`, as for the other distance solvers, and an optional `harmonic`, which
/// records the harmonic closeness, both by default false.
fn closeness_adapter(options: &Options) -> Result<ClosenessSearch, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct ClosenessOptions {
        weighted: Option<bool>,
        harmonic: Option<bool>,
    }

    let parsed: ClosenessOptions = options.parse()?;
    Ok(ClosenessSearch {
        weighted: parsed.weighted.unwrap_or_default(),
        harmonic: parsed.harmonic.unwrap_or_default(),
    })
}

/// Builds the `network.betweenness` adapter of an entry from its options: an optional
/// `weighted`, as for the other distance solvers. It records the node values only, since
/// the cost is the largest of them.
fn betweenness_adapter(options: &Options) -> Result<Brandes, String> {
    distance_weighted(options).map(|weighted| Brandes { weighted, edges: false })
}

/// Builds the `network.louvain` adapter of an entry from its options, as [`seeded_adapter`]
/// reads them, at the default resolution.
fn louvain_adapter(options: &Options) -> Result<Louvain, String> {
    seeded_adapter(options, |seed| Louvain {
        seed,
        ..Louvain::default()
    })
}

/// Builds the `network.leiden` adapter of an entry from its options, as [`seeded_adapter`]
/// reads them, for modularity at the default resolution.
fn leiden_adapter(options: &Options) -> Result<Leiden, String> {
    seeded_adapter(options, |seed| Leiden {
        seed,
        ..Leiden::default()
    })
}

/// Returns whether a distance solver's entry reads each edge's weight as its length: its
/// only option, an optional `weighted`, by default false.
fn distance_weighted(options: &Options) -> Result<bool, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct DistanceOptions {
        weighted: Option<bool>,
    }

    let parsed: DistanceOptions = options.parse()?;
    Ok(parsed.weighted.unwrap_or_default())
}

/// Builds the adapter of an entry for a sequential exact PBQP solver, from
/// `adapter` and the entry's options: an optional `record_certificate`, by
/// default false, which makes the records keep the root certificate; see
/// [`campion_pbqp::runner`].
fn exact_adapter<C>(options: &Options, adapter: Exact<C>) -> Result<Exact<C>, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct ExactOptions {
        #[serde(default)]
        record_certificate: bool,
    }

    let parsed: ExactOptions = options.parse()?;
    Ok(adapter.record_certificate(parsed.record_certificate))
}

/// Builds the `pbqp.phbfs_wdeg_edac` adapter of an entry from its options,
/// as [`parallel_options`] reads them.
fn phbfs_adapter<C>(options: &Options) -> Result<ParallelExact<C>, String> {
    let parsed = parallel_options(options)?;
    Ok(ParallelExact::phbfs_wdeg_edac(parsed.threads).record_certificate(parsed.record_certificate))
}

/// Builds the `pbqp.dhbfs_wdeg_edac` adapter of an entry from its options,
/// as [`parallel_options`] reads them. The id fixes the tasks per round.
fn dhbfs_adapter<C>(options: &Options) -> Result<ParallelExact<C>, String> {
    let parsed = parallel_options(options)?;
    Ok(ParallelExact::dhbfs_wdeg_edac(parsed.threads).record_certificate(parsed.record_certificate))
}

/// The options of a parallel exact PBQP solver's entry.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ParallelOptions {
    /// The thread count, which every entry gives, so that no run uses one
    /// thread by omission.
    threads: NonZeroUsize,
    /// Whether the records keep the root certificate, by default false; see
    /// [`campion_pbqp::runner`].
    #[serde(default)]
    record_certificate: bool,
}

/// Reads the options of a parallel exact PBQP solver's entry.
fn parallel_options(options: &Options) -> Result<ParallelOptions, String> {
    options.parse()
}

/// Builds the `pbqp.portfolio` adapter of an entry from its options: `threads`
/// and `record_certificate`, as in [`ParallelOptions`], and optionally
/// `workers`, the portfolio in its text form, by default
/// [`exact::Portfolio::default`].
fn portfolio_adapter<C>(options: &Options) -> Result<Portfolio<C>, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct PortfolioOptions {
        threads: NonZeroUsize,
        workers: Option<String>,
        #[serde(default)]
        record_certificate: bool,
    }

    let parsed: PortfolioOptions = options.parse()?;
    let portfolio = match parsed.workers {
        Some(text) => text.parse::<exact::Portfolio>().map_err(|error| error.to_string())?,
        None => exact::Portfolio::default(),
    };
    Ok(Portfolio::new(portfolio, parsed.threads).record_certificate(parsed.record_certificate))
}

/// Builds the adapter of an entry for a seeded solver, `pbqp.ls_descent`,
/// `pbqp.ls_tabu`, `pbqp.lns`, `pbqp.fusion`, `network.louvain` or
/// `network.leiden`, as `adapter` makes it from a seed, from the entry's
/// options: an optional `seed`, by default 0, the seed of
/// [`campion_pbqp::local_search::Config::default`],
/// [`campion_pbqp::lns::Config::default`],
/// [`campion_pbqp::fusion::Config::default`] and the network adapters'
/// defaults.
fn seeded_adapter<A>(options: &Options, adapter: fn(u64) -> A) -> Result<A, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct SeedOptions {
        seed: Option<u64>,
    }

    let parsed: SeedOptions = options.parse()?;
    Ok(adapter(parsed.seed.unwrap_or_default()))
}

/// Builds the `project.serial_sgs` adapter of an entry from its options, as
/// [`rule_option`] reads them.
fn serial_sgs_adapter(options: &Options) -> Result<SerialSgs, String> {
    Ok(SerialSgs {
        rule: rule_option(options)?,
    })
}

/// Builds the `project.parallel_sgs` adapter of an entry from its options, as
/// [`rule_option`] reads them.
fn parallel_sgs_adapter(options: &Options) -> Result<ParallelSgs, String> {
    Ok(ParallelSgs {
        rule: rule_option(options)?,
    })
}

/// Reads the priority rule of a schedule-generation scheme from an entry's options:
/// `rule`, the rule's name, `lft`, `lst`, `mts` or `grpw`, which defaults to `lft`.
fn rule_option(options: &Options) -> Result<Rule, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct RuleOptions {
        rule: Option<String>,
    }

    let parsed: RuleOptions = options.parse()?;
    rule_named(parsed.rule)
}

/// Returns the priority rule of `name`, `lft`, `lst`, `mts` or `grpw`, or `lft`
/// without a name.
fn rule_named(name: Option<String>) -> Result<Rule, String> {
    let Some(name) = name else {
        return Ok(Rule::Lft);
    };
    Rule::ALL
        .into_iter()
        .find(|rule| rule.name() == name)
        .ok_or_else(|| format!("the rule '{name}' is not lft, lst, mts or grpw"))
}

/// Builds the `project.sampling` adapter of an entry from its options: `rule`,
/// as [`rule_named`] reads it, and `max_schedules` and `seed`, each by default
/// that of [`sampling::Options::default`].
fn sampling_adapter(options: &Options) -> Result<Sampling, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct SamplingOptions {
        rule: Option<String>,
        max_schedules: Option<u64>,
        seed: Option<u64>,
    }

    let parsed: SamplingOptions = options.parse()?;
    let defaults = sampling::Options::default();
    Ok(Sampling {
        options: sampling::Options {
            rule: rule_named(parsed.rule)?,
            max_schedules: parsed.max_schedules.unwrap_or(defaults.max_schedules),
            seed: parsed.seed.unwrap_or(defaults.seed),
        },
    })
}

/// Builds the `shop.giffler_thompson` adapter of an entry from its options: `rule`, the
/// dispatching rule's name, `spt`, `lpt`, `mwkr` or `lwkr`, which defaults to `mwkr`.
fn giffler_thompson_adapter(options: &Options) -> Result<GifflerThompson, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct RuleOptions {
        rule: Option<String>,
    }

    let parsed: RuleOptions = options.parse()?;
    let Some(name) = parsed.rule else {
        return Ok(GifflerThompson::default());
    };
    let rule = DispatchingRule::ALL
        .into_iter()
        .find(|rule| rule.name() == name)
        .ok_or_else(|| format!("the rule '{name}' is not spt, lpt, mwkr or lwkr"))?;
    Ok(GifflerThompson { rule })
}

/// Builds the `clustering.lloyd` adapter of an entry from its options, as
/// [`iteration_options`] reads them.
fn lloyd_adapter(options: &Options) -> Result<Lloyd, String> {
    let parsed = iteration_options(options)?;
    Ok(Lloyd {
        clusters: parsed.clusters,
        rows: parsed.rows,
        options: parsed.options,
        initial_centres: None,
    })
}

/// Builds the `clustering.hamerly` adapter of an entry from its options, as
/// [`iteration_options`] reads them.
fn hamerly_adapter(options: &Options) -> Result<Hamerly, String> {
    let parsed = iteration_options(options)?;
    Ok(Hamerly {
        clusters: parsed.clusters,
        rows: parsed.rows,
        options: parsed.options,
        initial_centres: None,
    })
}

/// The settings of Lloyd's iterations, which Hamerly shares.
struct IterationSettings {
    clusters: usize,
    rows: Option<NonZeroUsize>,
    options: lloyd::Options,
}

/// Reads the options of Lloyd's iterations, which Hamerly shares: `k`, the number of
/// clusters, and optionally `rows`, the points to read from the start of the file,
/// `seed`, `seeding` by its name, and `max_iterations`. An option left out takes the
/// value of [`lloyd::Options::default`], or all rows, as on the command line.
fn iteration_options(options: &Options) -> Result<IterationSettings, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct IterationOptions {
        k: NonZeroUsize,
        rows: Option<NonZeroUsize>,
        seed: Option<u64>,
        seeding: Option<String>,
        max_iterations: Option<NonZeroU32>,
    }

    let parsed: IterationOptions = options.parse()?;
    let defaults = lloyd::Options::default();
    let seeding = match parsed.seeding {
        Some(name) => name.parse::<Seeding>().map_err(|error| error.to_string())?,
        None => defaults.seeding,
    };
    let options = lloyd::Options {
        seeding,
        seed: parsed.seed.unwrap_or(defaults.seed),
        max_iterations: parsed.max_iterations.or(defaults.max_iterations),
    };
    Ok(IterationSettings {
        clusters: parsed.k.get(),
        rows: parsed.rows,
        options,
    })
}

/// Builds the `clustering.minibatch` adapter of an entry from its options: `k`, the
/// number of clusters, and optionally `rows`, `seed`, `seeding` by its name,
/// `batch_size` and `max_iterations`, the batch cap. An option left out takes the value
/// of [`minibatch::Options::default`], or all rows, as on the command line.
fn minibatch_adapter(options: &Options) -> Result<MiniBatch, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct MiniBatchOptions {
        k: NonZeroUsize,
        rows: Option<NonZeroUsize>,
        seed: Option<u64>,
        seeding: Option<String>,
        batch_size: Option<NonZeroUsize>,
        max_iterations: Option<NonZeroU32>,
    }

    let parsed: MiniBatchOptions = options.parse()?;
    let defaults = minibatch::Options::default();
    let seeding = match parsed.seeding {
        Some(name) => name.parse::<Seeding>().map_err(|error| error.to_string())?,
        None => defaults.seeding,
    };
    let options = minibatch::Options {
        seeding,
        seed: parsed.seed.unwrap_or(defaults.seed),
        batch_size: parsed.batch_size.unwrap_or(defaults.batch_size),
        max_iterations: parsed.max_iterations.unwrap_or(defaults.max_iterations),
    };
    Ok(MiniBatch {
        clusters: parsed.k.get(),
        rows: parsed.rows,
        options,
    })
}

/// Builds the `clustering.e_means` adapter of an entry from its options: `k`, the number
/// of clusters, `epochs`, the training budget, which has no default, and optionally
/// `rows`, by default all, `seed`, by default 0, `seeding` by its name, by default
/// `uniform` as in the reference code, and `batch_size` and `peak_step`, by default from
/// the scaling laws, as on the command line.
#[cfg(feature = "clustering-experimental")]
fn e_means_adapter(options: &Options) -> Result<EMeans, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct EMeansOptions {
        k: NonZeroUsize,
        rows: Option<NonZeroUsize>,
        seed: Option<u64>,
        seeding: Option<String>,
        epochs: f64,
        batch_size: Option<NonZeroUsize>,
        peak_step: Option<f64>,
    }

    let parsed: EMeansOptions = options.parse()?;
    let seeding = match parsed.seeding {
        Some(name) => name.parse::<Seeding>().map_err(|error| error.to_string())?,
        None => Seeding::Uniform,
    };
    let peak_step = parsed.peak_step.map(PeakStep::new).transpose();
    let options = e_means::Options {
        seeding,
        seed: parsed.seed.unwrap_or(0),
        epochs: Epochs::new(parsed.epochs).map_err(|error| error.to_string())?,
        batch_size: parsed.batch_size.map(BatchSize::from),
        peak_step: peak_step.map_err(|error| error.to_string())?,
    };
    Ok(EMeans {
        clusters: parsed.k.get(),
        rows: parsed.rows,
        options,
    })
}

/// Builds the `clustering.kmeans_1d` adapter of an entry from its options, as
/// [`ExactOptions`] holds them.
fn kmeans_1d_adapter(options: &Options) -> Result<KMeans1d, String> {
    let parsed: ExactOptions = options.parse()?;
    Ok(KMeans1d {
        clusters: parsed.k.get(),
        rows: parsed.rows,
    })
}

/// Builds the `clustering.brute_force` adapter of an entry from its options, as
/// [`ExactOptions`] holds them.
fn kmeans_brute_force_adapter(options: &Options) -> Result<KMeansBruteForce, String> {
    let parsed: ExactOptions = options.parse()?;
    Ok(KMeansBruteForce {
        clusters: parsed.k.get(),
        rows: parsed.rows,
    })
}

/// The options of an exact k-means solver: `k` and optionally `rows`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExactOptions {
    /// The number of clusters.
    k: NonZeroUsize,
    /// The points to read from the start of the file, by default all.
    rows: Option<NonZeroUsize>,
}

/// Builds the `clustering.fasterpam` adapter of an entry, whose instance is a p-median
/// file, from its options: optionally `k`, which overrides the file's p,
/// `initialisation` by its name, `seed`, which only a random initialisation takes, and
/// `max_iterations`, the pass cap. An option left out takes the value of
/// [`fasterpam::Options::default`], or the file's p, as on the command line.
fn fasterpam_adapter(options: &Options) -> Result<FasterPamPmed, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct FasterPamOptions {
        k: Option<NonZeroUsize>,
        initialisation: Option<String>,
        seed: Option<u64>,
        max_iterations: Option<NonZeroU32>,
    }

    let parsed: FasterPamOptions = options.parse()?;
    let defaults = fasterpam::Options::default();
    let initialisation = match parsed.initialisation {
        Some(name) => name.parse::<Initialisation>().map_err(|error| error.to_string())?,
        None => defaults.initialisation,
    };
    if parsed.seed.is_some() && initialisation != Initialisation::Random {
        return Err("seed applies only to the random initialisation".to_owned());
    }
    let options = fasterpam::Options {
        initialisation,
        seed: parsed.seed.unwrap_or(defaults.seed),
        max_iterations: parsed.max_iterations.or(defaults.max_iterations),
    };
    Ok(FasterPamPmed {
        clusters: parsed.k.map(NonZeroUsize::get),
        options,
    })
}

/// Builds the `clustering.gonzalez` adapter of an entry, whose instance is a p-median
/// file, from its options: optionally `k`, which overrides the file's p, and either
/// `start`, the first centre's object index, or `seed`, which draws it at random. Without
/// either, the traversal starts from object 0, as on the command line.
fn gonzalez_adapter(options: &Options) -> Result<GonzalezPmed, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct GonzalezOptions {
        k: Option<NonZeroUsize>,
        start: Option<usize>,
        seed: Option<u64>,
    }

    let parsed: GonzalezOptions = options.parse()?;
    let start = match (parsed.start, parsed.seed) {
        (Some(_), Some(_)) => return Err("start and seed are alternatives".to_owned()),
        (Some(object), None) => gonzalez::Start::Object(object),
        (None, Some(seed)) => gonzalez::Start::Random { seed },
        (None, None) => gonzalez::Start::default(),
    };
    Ok(GonzalezPmed {
        clusters: parsed.k.map(NonZeroUsize::get),
        options: gonzalez::Options { start },
    })
}

/// Builds the `clustering.dbscan` adapter of an entry, whose instance is a p-median or
/// points file, from its options: `eps`, the radius of a neighbourhood, which must not be
/// negative, and `min_points`, the least number of objects in a core object's
/// neighbourhood, itself included.
fn dbscan_adapter(options: &Options) -> Result<Dbscan, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct DbscanOptions {
        eps: f64,
        min_points: NonZeroUsize,
    }

    let parsed: DbscanOptions = options.parse()?;
    if parsed.eps.is_nan() || parsed.eps < 0.0 {
        return Err(format!("eps {} is negative or not a number", parsed.eps));
    }
    Ok(Dbscan {
        eps: parsed.eps,
        min_points: parsed.min_points.get(),
    })
}

/// Builds the `clustering.linkage` adapter of an entry, whose instance is a points file,
/// from its options: `method`, the linkage by its name, and optionally `k`, the number of
/// flat clusters to cut the dendrogram into.
fn linkage_adapter(options: &Options) -> Result<Linkage, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct LinkageOptions {
        method: String,
        k: Option<NonZeroUsize>,
    }

    let parsed: LinkageOptions = options.parse()?;
    Ok(Linkage {
        method: parsed
            .method
            .parse()
            .map_err(|error: ParseMethodError| error.to_string())?,
        clusters: parsed.k,
    })
}

/// Builds the adapter of every entry, in order, before any entry runs.
fn build_adapters<A: Adapter>(
    build: impl Fn(&Options) -> Result<A, String>,
    manifest: &Manifest,
) -> Result<Vec<A>, BenchError> {
    manifest
        .instances
        .iter()
        .map(|entry| {
            let adapter = build(&entry.options).map_err(|reason| BenchError::Options {
                name: entry.name.clone(),
                reason,
            })?;
            assert_eq!(
                adapter.solver().id,
                manifest.solver,
                "an arm of `bench` names the wrong adapter"
            );
            Ok(adapter)
        })
        .collect()
}

fn warn_about(commit: Option<&Commit>) {
    match commit {
        None => eprintln!("warning: no git commit found, so the records name none"),
        Some(commit) if commit.dirty => eprintln!("warning: tracked files have uncommitted changes"),
        Some(_) => {}
    }
}

/// The reason a benchmark run stopped.
#[derive(Debug)]
enum BenchError {
    /// The manifest could not be read, or its content is invalid.
    Manifest { path: PathBuf, reason: String },
    /// A file of the cache could not be read or written.
    Cache { path: PathBuf, source: io::Error },
    /// The options of an entry give no adapter.
    Options { name: String, reason: String },
    /// The source of an entry could not be fetched.
    Fetch { name: String, reason: String },
    /// The member of an entry's archive could not be extracted.
    Extract { name: String, reason: String },
    /// The parameters of a generated entry give no instance.
    Generate { name: String, reason: String },
    /// A fetched, extracted or generated file does not match its checksum.
    Checksum {
        name: String,
        pinned: Pinned,
        expected: String,
        actual: String,
    },
    /// A file already in the cache does not match its checksum.
    CachedChecksum {
        name: String,
        pinned: Pinned,
        path: PathBuf,
        expected: String,
        actual: String,
    },
    /// The ground truth of an entry cannot be compared with its runs.
    GroundTruth { name: String, reason: String },
    /// The known value of an entry cannot describe its solver's cost.
    Known { name: String, reason: String },
    /// An entry's lexicographic costs are wider than every shipped `Lex<K>`.
    Width { name: String, width: usize },
    /// An entry gave no run record.
    Run { name: String, source: RunError },
    /// A line could not be written.
    Output(io::Error),
}

/// Which of an entry's files a checksum pins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pinned {
    /// The instance file, which the entry's `sha256` covers.
    Instance,
    /// The archive that the instance file is extracted from, which the source's `sha256` covers.
    Archive,
    /// The graph that the instance's largest component is taken from, which the source's
    /// `sha256` covers.
    Original,
    /// The ground-truth file, which the `sha256` of the entry's `ground_truth` covers.
    GroundTruth,
}

impl Pinned {
    /// Describes the pinned file of the entry `name`.
    fn file_of(self, name: &str) -> String {
        match self {
            Self::Instance => name.to_owned(),
            Self::Archive => format!("the archive of {name}"),
            Self::Original => format!("the original graph of {name}"),
            Self::GroundTruth => format!("the ground truth of {name}"),
        }
    }
}

impl Display for BenchError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Manifest { path, reason } => {
                write!(formatter, "cannot load the manifest {}: {reason}", path.display())
            }
            Self::Cache { path, source } => write!(formatter, "cannot use the cache at {}: {source}", path.display()),
            Self::Options { name, reason } => write!(formatter, "invalid options for {name}: {reason}"),
            Self::Fetch { name, reason } => write!(formatter, "cannot fetch {name}: {reason}"),
            Self::Extract { name, reason } => write!(formatter, "cannot extract {name}: {reason}"),
            Self::Generate { name, reason } => write!(formatter, "cannot generate {name}: {reason}"),
            Self::Checksum {
                name,
                pinned,
                expected,
                actual,
            } => {
                write!(
                    formatter,
                    "checksum mismatch for {}: expected {expected}, got {actual}",
                    pinned.file_of(name)
                )
            }
            Self::CachedChecksum {
                name,
                pinned,
                path,
                expected,
                actual,
            } => write!(
                formatter,
                "checksum mismatch for {}: expected {expected}, but {} has {actual}; delete it to fetch it again",
                pinned.file_of(name),
                path.display()
            ),
            Self::GroundTruth { name, reason } => write!(formatter, "invalid ground truth for {name}: {reason}"),
            Self::Known { name, reason } => write!(formatter, "invalid known value for {name}: {reason}"),
            Self::Width { name, width } => write!(
                formatter,
                "the lexicographic width {width} of {name} exceeds the largest shipped size, 8"
            ),
            Self::Run { name, source } => write!(formatter, "cannot run {name}: {source}"),
            Self::Output(source) => write!(formatter, "cannot write a result: {source}"),
        }
    }
}

impl Error for BenchError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Cache { source, .. } | Self::Output(source) => Some(source),
            Self::Run { source, .. } => Some(source),
            Self::Manifest { .. }
            | Self::Options { .. }
            | Self::Fetch { .. }
            | Self::Extract { .. }
            | Self::Generate { .. }
            | Self::GroundTruth { .. }
            | Self::Known { .. }
            | Self::Width { .. }
            | Self::Checksum { .. }
            | Self::CachedChecksum { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::{env, fs, process};

    use campion_core::{Direction, Limits, Outcome, Report, Solution, Statistics};
    use campion_runner::{CostRole, FamilyError, SolverInfo};
    use serde_json::{Value, json};

    use super::*;

    const TINY_GZ_DIGEST: &str = "bf9ab5d802ad4b834ed9da78dad79c18c8bbf0bb6e597131e93e762207aa2f3f";

    /// An adapter with `f64` costs that solves any file to the cost, status
    /// and cost role its options give.
    #[derive(Clone, Copy, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Echo {
        cost: f64,
        optimal: bool,
        #[serde(default)]
        summary: bool,
    }

    impl Adapter for Echo {
        type Instance = ();
        type Cost = f64;
        type Assignment = ();
        type Witness = ();

        fn direction(&self) -> Direction {
            Direction::Minimise
        }

        fn cost_role(&self) -> CostRole {
            if self.summary {
                CostRole::Summary
            } else {
                CostRole::Objective
            }
        }

        fn solver(&self) -> SolverInfo {
            SolverInfo {
                id: "test.echo".to_owned(),
                configuration: [("cost".to_owned(), self.cost.to_string())].into(),
                seed: None,
            }
        }

        fn read(&self, _format: &str, _bytes: &[u8]) -> Result<(), FamilyError> {
            Ok(())
        }

        fn digits(&self, _instance: &()) -> u32 {
            0
        }

        fn solve(&self, _instance: &(), _limits: Limits) -> Result<Report<f64, ()>, FamilyError> {
            let solution = Solution::new((), self.cost).expect("the test costs are finite");
            let outcome = if self.optimal {
                Outcome::Optimal { solution, witness: () }
            } else {
                Outcome::Feasible { solution, bound: None }
            };
            Ok(Report {
                outcome,
                statistics: Statistics::default(),
            })
        }
    }

    fn echo(options: &Options) -> Result<Echo, String> {
        options.parse()
    }

    /// An entry for the tiny fixture, under `name`, with the given TOML lines.
    fn entry(name: &str, url: &str, lines: &str) -> String {
        format!(
            "[[instance]]\nname = \"{name}\"\nsha256 = \"{TINY_GZ_DIGEST}\"\nsource = {{ url = \"{url}\" }}\n{lines}\n"
        )
    }

    fn tiny_url() -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../campion-pbqp/tests/fixtures/tiny.pbqp.gz");
        format!("file://{}", path.display())
    }

    fn echo_manifest(entries: &str) -> Manifest {
        toml::from_str(&format!("solver = \"test.echo\"\ntime_limit_seconds = 60\n{entries}")).unwrap()
    }

    /// Runs the echo adapter over the manifest with a cache of its own, and
    /// returns the result and the lines written.
    fn run_echo(test: &str, manifest: &Manifest) -> (Result<usize, BenchError>, Vec<Value>) {
        let directory = env::temp_dir().join(format!("campion-bench-{test}-{}", process::id()));
        let mut out = Vec::new();
        let result = run_entries(echo, manifest, &Cache::new(directory.clone()), &mut out);
        if directory.exists() {
            fs::remove_dir_all(directory).unwrap();
        }
        let lines = str::from_utf8(&out)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        (result, lines)
    }

    #[test]
    fn options_build_the_entry_adapter_and_reach_the_record() {
        let manifest = echo_manifest(&entry(
            "tiny.pbqp.gz",
            &tiny_url(),
            "options = { cost = 1.75, optimal = true }",
        ));

        let (result, lines) = run_echo("options", &manifest);

        assert_eq!(result.unwrap(), 0);
        let line = &lines[0];
        assert_eq!(line["options"], json!({ "cost": 1.75, "optimal": true }));
        assert_eq!(line["run"]["solver"]["configuration"], json!({ "cost": "1.75" }));
        assert_eq!(line["run"]["costs"]["type"], "f64");
        assert_eq!(line["run"]["solution"]["cost"], 1.75);
    }

    #[test]
    fn f64_results_are_checked_against_known_values_with_the_tolerance() {
        let url = tiny_url();
        let entries = [
            entry(
                "inside.pbqp.gz",
                &url,
                "known = { optimum = \"1.75\" }\noptions = { cost = 1.7500000005, optimal = true }",
            ),
            entry(
                "outside.pbqp.gz",
                &url,
                "known = { optimum = \"1.75\" }\noptions = { cost = 1.7500001, optimal = true }",
            ),
        ];
        let manifest = echo_manifest(&entries.concat());

        let (result, lines) = run_echo("tolerance", &manifest);

        assert_eq!(result.unwrap(), 1);
        assert_eq!(lines[0]["contradiction"], Value::Null);
        let message = lines[1]["contradiction"].as_str().unwrap();
        assert!(message.contains("above the optimum 1.75"), "{message}");
    }

    #[test]
    fn an_unknown_option_stops_the_run_before_any_fetch() {
        let manifest = echo_manifest(&entry(
            "missing.pbqp.gz",
            "file:///nonexistent/missing.pbqp.gz",
            "options = { cost = 1.75, optimal = true, k = 3 }",
        ));

        let (result, lines) = run_echo("unknown-option", &manifest);

        let Err(BenchError::Options { name, reason }) = result else {
            panic!("expected an options error, got {result:?}");
        };
        assert_eq!(name, "missing.pbqp.gz");
        assert!(reason.contains("unknown field `k`"), "{reason}");
        assert!(lines.is_empty());
    }

    #[test]
    fn an_optimum_or_best_known_cost_of_a_summary_stops_the_run_before_any_fetch() {
        for known in ["optimum", "best_known"] {
            let manifest = echo_manifest(&entry(
                "missing.pbqp.gz",
                "file:///nonexistent/missing.pbqp.gz",
                &format!("known = {{ {known} = \"2\" }}\noptions = {{ cost = 2, optimal = true, summary = true }}"),
            ));

            let (result, lines) = run_echo("summary-known", &manifest);

            let Err(BenchError::Known { name, reason }) = result else {
                panic!("expected a known-value error for {known}, got {result:?}");
            };
            assert_eq!(name, "missing.pbqp.gz");
            assert!(reason.contains("record it as a regression value"), "{reason}");
            assert!(lines.is_empty());
        }
    }

    #[test]
    fn a_summary_is_checked_against_a_regression_value_only() {
        let url = tiny_url();
        let entries = [
            entry(
                "same.pbqp.gz",
                &url,
                "known = { regression = \"2\" }\noptions = { cost = 2, optimal = true, summary = true }",
            ),
            entry(
                "changed.pbqp.gz",
                &url,
                "known = { regression = \"2\" }\noptions = { cost = 3, optimal = true, summary = true }",
            ),
        ];
        let manifest = echo_manifest(&entries.concat());

        let (result, lines) = run_echo("summary-regression", &manifest);

        assert_eq!(result.unwrap(), 1);
        let run = &lines[0]["run"];
        assert_eq!(
            (&run["cost_role"], &run["status"], &run["bound"]),
            (&json!("summary"), &json!("feasible"), &Value::Null)
        );
        assert_eq!(lines[0]["changed_regression"], Value::Null);
        let message = lines[1]["changed_regression"].as_str().unwrap();
        assert!(message.contains("not the regression value 2"), "{message}");
    }

    fn portfolio_manifest(url: &str, options: &str) -> Manifest {
        toml::from_str(&format!(
            "solver = \"pbqp.portfolio\"\ntime_limit_seconds = 60\n{}",
            entry("tiny.pbqp.gz", url, &format!("options = {options}"))
        ))
        .unwrap()
    }

    #[test]
    fn portfolio_entries_record_the_threads_and_workers() {
        let manifest = portfolio_manifest(
            &tiny_url(),
            "{ threads = 2, workers = \"pbqp.dfs_bab, pbqp.hbfs_wdeg_edac\" }",
        );
        let directory = env::temp_dir().join(format!("campion-bench-portfolio-{}", process::id()));
        let mut out = Vec::new();

        let result = run_entries(
            portfolio_adapter::<i64>,
            &manifest,
            &Cache::new(directory.clone()),
            &mut out,
        );

        fs::remove_dir_all(directory).unwrap();
        assert_eq!(result.unwrap(), 0);
        let line: Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(
            line["options"],
            json!({ "threads": 2, "workers": "pbqp.dfs_bab, pbqp.hbfs_wdeg_edac" })
        );
        assert_eq!(line["run"]["solver"]["id"], "pbqp.portfolio");
        assert_eq!(
            line["run"]["solver"]["configuration"],
            json!({ "threads": "2", "workers": "pbqp.dfs_bab, pbqp.hbfs_wdeg_edac" })
        );
        assert_eq!(line["run"]["status"], "optimal");
    }

    #[test]
    fn portfolio_options_are_refused_before_any_fetch() {
        let missing = "file:///nonexistent/tiny.pbqp.gz";
        let cases = [
            ("{ workers = \"pbqp.dfs_bab\" }", "missing field `threads`"),
            ("{ threads = 2, seed = 1 }", "unknown field `seed`"),
            ("{ threads = 2, workers = \"pbqp.dfs_bab(\" }", "expected a setting"),
        ];
        for (options, message) in cases {
            let manifest = portfolio_manifest(missing, options);
            let cache = Cache::new(env::temp_dir().join("campion-bench-never-created"));
            let mut out = Vec::new();

            let result = run_entries(portfolio_adapter::<i64>, &manifest, &cache, &mut out);

            let Err(BenchError::Options { reason, .. }) = result else {
                panic!("expected an options error for {options}, got {result:?}");
            };
            assert!(reason.contains(message), "{reason}");
        }
    }

    fn phbfs_manifest(url: &str, options: &str) -> Manifest {
        toml::from_str(&format!(
            "solver = \"pbqp.phbfs_wdeg_edac\"\ntime_limit_seconds = 60\n{}",
            entry("tiny.pbqp.gz", url, &format!("options = {options}"))
        ))
        .unwrap()
    }

    #[test]
    fn phbfs_entries_record_the_threads() {
        let manifest = phbfs_manifest(&tiny_url(), "{ threads = 2 }");
        let directory = env::temp_dir().join(format!("campion-bench-phbfs-{}", process::id()));
        let mut out = Vec::new();

        let result = run_entries(
            phbfs_adapter::<i64>,
            &manifest,
            &Cache::new(directory.clone()),
            &mut out,
        );

        fs::remove_dir_all(directory).unwrap();
        assert_eq!(result.unwrap(), 0);
        let line: Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(line["options"], json!({ "threads": 2 }));
        assert_eq!(line["run"]["solver"]["id"], "pbqp.phbfs_wdeg_edac");
        assert_eq!(line["run"]["solver"]["configuration"], json!({ "threads": "2" }));
        assert_eq!(line["run"]["status"], "optimal");
    }

    #[test]
    fn dhbfs_entries_record_the_threads_and_tasks() {
        let manifest: Manifest = toml::from_str(&format!(
            "solver = \"pbqp.dhbfs_wdeg_edac\"\ntime_limit_seconds = 60\n{}",
            entry("tiny.pbqp.gz", &tiny_url(), "options = { threads = 2 }")
        ))
        .unwrap();
        let directory = env::temp_dir().join(format!("campion-bench-dhbfs-{}", process::id()));
        let mut out = Vec::new();

        let result = run_entries(
            dhbfs_adapter::<i64>,
            &manifest,
            &Cache::new(directory.clone()),
            &mut out,
        );

        fs::remove_dir_all(directory).unwrap();
        assert_eq!(result.unwrap(), 0);
        let line: Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(line["run"]["solver"]["id"], "pbqp.dhbfs_wdeg_edac");
        assert_eq!(
            line["run"]["solver"]["configuration"],
            json!({ "threads": "2", "tasks": "8" })
        );
        assert_eq!(line["run"]["status"], "optimal");
    }

    #[test]
    fn phbfs_options_are_refused_before_any_fetch() {
        let missing = "file:///nonexistent/tiny.pbqp.gz";
        let cases = [
            ("{}", "missing field `threads`"),
            ("{ threads = 2, workers = \"pbqp.dfs_bab\" }", "unknown field `workers`"),
            ("{ threads = 0 }", "nonzero"),
        ];
        for (options, message) in cases {
            let manifest = phbfs_manifest(missing, options);
            let cache = Cache::new(env::temp_dir().join("campion-bench-never-created"));
            let mut out = Vec::new();

            let result = run_entries(phbfs_adapter::<i64>, &manifest, &cache, &mut out);

            let Err(BenchError::Options { reason, .. }) = result else {
                panic!("expected an options error for {options}, got {result:?}");
            };
            assert!(reason.contains(message), "{reason}");
        }
    }

    /// The `file://` URL and checksum of `two-pairs.points`: two pairs of points, one
    /// around (0, 0.5) and one around (10, 10.5).
    fn two_pairs_source() -> (String, &'static str) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../campion-clustering/tests/fixtures/two-pairs.points");
        let digest = "3466c21276dde4dce86ca1749660aae3c3844421641e8c6fdc2d4f60a10b3714";
        (format!("file://{}", path.display()), digest)
    }

    fn clustering_manifest(solver: &str, url: &str, digest: &str, options: &str) -> Manifest {
        toml::from_str(&format!(
            "solver = \"{solver}\"\ntime_limit_seconds = 60\n[[instance]]\nname = \"two-pairs.points\"\n\
             sha256 = \"{digest}\"\nsource = {{ url = \"{url}\" }}\noptions = {options}\n"
        ))
        .unwrap()
    }

    #[test]
    fn lloyd_entries_record_what_the_command_line_does() {
        let (url, digest) = two_pairs_source();
        let manifest = clustering_manifest("clustering.lloyd", &url, digest, "{ k = 2, seed = 1 }");
        let directory = env::temp_dir().join(format!("campion-bench-lloyd-{}", process::id()));
        let mut out = Vec::new();

        let result = run_entries(lloyd_adapter, &manifest, &Cache::new(directory.clone()), &mut out);

        fs::remove_dir_all(directory).unwrap();
        assert_eq!(result.unwrap(), 0);
        let line: Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(line["run"]["solver"]["seed"], 1);
        // The command-line test `the_json_record_holds_labels_that_pass_the_checker`
        // expects the same of `campion clustering kmeans two-pairs.points -k 2 --seed 1`.
        assert_eq!(
            line["run"]["solution"],
            json!({ "cost": 1.0, "certificate": { "labels": [0, 0, 1, 1], "centroids": [[0.0, 0.5], [10.0, 10.5]] } })
        );
    }

    /// Writes `content` to `file_name` in `directory`, and returns the TOML of a
    /// `ground_truth` table of that `kind` that names it.
    fn ground_truth(directory: &Path, kind: &str, file_name: &str, content: &str) -> String {
        fs::create_dir_all(directory).unwrap();
        let path = directory.join(file_name);
        fs::write(&path, content).unwrap();
        let digest = campion_runner::sha256_hex(content.as_bytes());
        format!(
            "ground_truth = {{ {kind} = {{ url = \"file://{}\", sha256 = \"{digest}\" }} }}",
            path.display()
        )
    }

    /// A Lloyd manifest of `two-pairs.points` entries, each with the given TOML lines.
    fn lloyd_manifest(entries: &[&str]) -> Manifest {
        let (url, digest) = two_pairs_source();
        let entries: String = entries
            .iter()
            .map(|lines| {
                format!(
                    "[[instance]]\nname = \"two-pairs.points\"\nsha256 = \"{digest}\"\nsource = {{ url = \"{url}\" }}\n\
                     options = {{ k = 2, seed = 1 }}\n{lines}\n"
                )
            })
            .collect();
        toml::from_str(&format!(
            "solver = \"clustering.lloyd\"\ntime_limit_seconds = 60\n{entries}"
        ))
        .unwrap()
    }

    #[test]
    fn kmeans_records_hold_their_agreement_with_ground_truth_where_an_entry_has_it() {
        let directory = env::temp_dir().join(format!("campion-bench-ground-truth-{}", process::id()));
        let truths = directory.join("truths");
        // Lloyd finds the labels 0, 0, 1, 1.
        let centroids = ground_truth(&truths, "centroids", "centroids.txt", "0 0.4\n10 10.4\n");
        let matching = ground_truth(&truths, "labels", "matching.labels", "5\n5\n2\n2\n");
        let splitting = ground_truth(&truths, "labels", "splitting.labels", "0\n1\n2\n3\n");
        let manifest = lloyd_manifest(&[&centroids, &matching, &splitting, ""]);
        let mut out = Vec::new();

        let result = run_kmeans_entries(lloyd_adapter, &manifest, &Cache::new(directory.join("cache")), &mut out);

        fs::remove_dir_all(directory).unwrap();
        assert_eq!(result.unwrap(), 0);
        let lines: Vec<Value> = str::from_utf8(&out)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(lines[0]["agreement"], json!({ "ari": 1.0, "nmi": 1.0 }));
        assert_eq!(lines[1]["agreement"], json!({ "ari": 1.0, "nmi": 1.0 }));
        // Every point alone shares no pair with the found clusters.
        assert_eq!(lines[2]["agreement"]["ari"], 0.0);
        assert!(lines[2]["agreement"]["nmi"].as_f64().unwrap() < 1.0);
        assert!(lines[3].get("agreement").is_none());
        assert_eq!(lines[3]["run"]["solution"]["cost"], 1.0);
    }

    #[test]
    fn ground_truth_that_does_not_fit_the_points_is_an_error_naming_the_instance() {
        let directory = env::temp_dir().join(format!("campion-bench-unfit-truth-{}", process::id()));
        let truths = directory.join("truths");
        let cases = [
            (
                ground_truth(&truths, "centroids", "deep.txt", "0 0 0\n10 10 10\n"),
                "its centroids have 3 coordinates, but the points have 2",
            ),
            (
                ground_truth(&truths, "labels", "short.labels", "0\n0\n1\n"),
                "it has 3 labels for 4 points",
            ),
            (
                ground_truth(&truths, "labels", "negative.labels", "0\n-1\n"),
                "its labels file, line 2",
            ),
        ];
        for (truth, message) in cases {
            let manifest = lloyd_manifest(&[&truth]);
            let mut out = Vec::new();

            let result = run_kmeans_entries(lloyd_adapter, &manifest, &Cache::new(directory.join("cache")), &mut out);

            let Err(BenchError::GroundTruth { name, reason }) = result else {
                panic!("expected a ground-truth error for {truth}, got {result:?}");
            };
            assert_eq!(name, "two-pairs.points");
            assert!(reason.contains(message), "{reason}");
            assert!(out.is_empty());
        }
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn a_solver_without_kmeans_labels_refuses_ground_truth_before_any_fetch() {
        let (_, digest) = two_pairs_source();
        let truth = format!("{{ labels = {{ url = \"file:///nonexistent/truth\", sha256 = \"{digest}\" }} }}");
        let manifest = clustering_manifest(
            "clustering.dbscan",
            "file:///nonexistent/two-pairs.points",
            digest,
            &format!("{{ eps = 1.0, min_points = 2 }}\nground_truth = {truth}"),
        );
        let cache = Cache::new(env::temp_dir().join("campion-bench-never-created"));

        let result = run_entries(dbscan_adapter, &manifest, &cache, &mut Vec::new());

        let Err(BenchError::GroundTruth { name, reason }) = result else {
            panic!("expected a ground-truth error, got {result:?}");
        };
        assert_eq!(name, "two-pairs.points");
        assert!(
            reason.contains("clustering.dbscan records no k-means labels"),
            "{reason}"
        );
    }

    #[test]
    fn rows_in_an_entry_limits_the_points_and_is_recorded() {
        let (url, digest) = two_pairs_source();
        let manifest = clustering_manifest("clustering.brute_force", &url, digest, "{ k = 2, rows = 3 }");
        let directory = env::temp_dir().join(format!("campion-bench-rows-{}", process::id()));
        let mut out = Vec::new();

        let result = run_entries(
            kmeans_brute_force_adapter,
            &manifest,
            &Cache::new(directory.clone()),
            &mut out,
        );

        fs::remove_dir_all(directory).unwrap();
        assert_eq!(result.unwrap(), 0);
        let line: Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(line["options"], json!({ "k": 2, "rows": 3 }));
        assert_eq!(line["run"]["solver"]["configuration"]["rows"], "3");
        assert_eq!(line["run"]["solution"]["certificate"]["labels"], json!([0, 0, 1]));
    }

    #[test]
    fn minibatch_entries_record_training_apart_from_the_final_pass() {
        let (url, digest) = two_pairs_source();
        let options = "{ k = 2, seed = 1, batch_size = 3, max_iterations = 5 }";
        let manifest = clustering_manifest("clustering.minibatch", &url, digest, options);
        let directory = env::temp_dir().join(format!("campion-bench-minibatch-{}", process::id()));
        let mut out = Vec::new();

        let result = run_entries(minibatch_adapter, &manifest, &Cache::new(directory.clone()), &mut out);

        fs::remove_dir_all(directory).unwrap();
        assert_eq!(result.unwrap(), 0);
        let line: Value = serde_json::from_slice(&out).unwrap();
        let run = &line["run"];
        assert_eq!(
            run["solver"]["configuration"],
            json!({
                "clusters": "2",
                "rows": "all",
                "seeding": "greedy-k-means++",
                "batch_size": "3",
                "max_iterations": "5"
            })
        );
        assert_eq!(run["solver"]["seed"], 1);
        assert_eq!(run["statistics"]["nodes"], 5);
        let certificate = &run["solution"]["certificate"];
        assert_eq!(certificate["labels"], json!([0, 0, 1, 1]));
        assert_eq!(certificate["training"], json!({ "batches": 5, "rows": 15 }));
        assert_eq!(certificate["final_pass"], json!({ "rows": 4 }));
    }

    #[test]
    #[cfg(feature = "clustering-experimental")]
    fn e_means_entries_record_training_apart_from_the_final_pass() {
        let (url, digest) = two_pairs_source();
        // Three epochs of two batches, and a tenth of an epoch, whose 0.4 rows round to
        // none, so no batch runs.
        let cases = [
            (
                "{ k = 2, epochs = 3, batch_size = 2, peak_step = 0.5 }",
                "3",
                6,
                12,
                3.0,
            ),
            (
                "{ k = 2, epochs = 0.1, batch_size = 2, peak_step = 0.5 }",
                "0.1",
                0,
                0,
                0.0,
            ),
        ];
        for (options, epochs, batches, rows, trained_epochs) in cases {
            let manifest = clustering_manifest("clustering.e_means", &url, digest, options);
            let directory = env::temp_dir().join(format!("campion-bench-e-means-{}", process::id()));
            let mut out = Vec::new();

            let result = run_entries(e_means_adapter, &manifest, &Cache::new(directory.clone()), &mut out);

            fs::remove_dir_all(directory).unwrap();
            assert_eq!(result.unwrap(), 0);
            let line: Value = serde_json::from_slice(&out).unwrap();
            let run = &line["run"];
            assert_eq!(
                run["solver"]["configuration"],
                json!({
                    "clusters": "2",
                    "rows": "all",
                    "seeding": "uniform",
                    "epochs": epochs,
                    "batch_size": "2",
                    "peak_step": "0.5"
                })
            );
            assert_eq!(run["solver"]["seed"], 0);
            assert_eq!(run["statistics"]["nodes"], batches);
            let certificate = &run["solution"]["certificate"];
            assert_eq!(certificate["labels"].as_array().unwrap().len(), 4);
            assert_eq!(
                certificate["training"],
                json!({ "batches": batches, "rows": rows, "epochs": trained_epochs })
            );
            assert_eq!(certificate["final_pass"], json!({ "rows": 4 }));
        }
    }

    #[test]
    #[cfg(feature = "clustering-experimental")]
    fn e_means_options_are_refused_before_any_fetch() {
        let missing = "file:///nonexistent/two-pairs.points";
        let (_, digest) = two_pairs_source();
        let cases = [
            ("{ k = 2 }", "missing field `epochs`"),
            (
                "{ k = 2, epochs = 0 }",
                "the epoch budget 0 is not a finite number above zero",
            ),
            ("{ k = 2, epochs = 1, batch_size = 0 }", "nonzero"),
            ("{ k = 2, epochs = 1, peak_step = 1.5 }", "the peak step 1.5 is not"),
            (
                "{ k = 2, epochs = 1, max_iterations = 5 }",
                "unknown field `max_iterations`",
            ),
        ];
        for (options, message) in cases {
            let manifest = clustering_manifest("clustering.e_means", missing, digest, options);
            let cache = Cache::new(env::temp_dir().join("campion-bench-never-created"));
            let mut out = Vec::new();

            let result = run_entries(e_means_adapter, &manifest, &cache, &mut out);

            let Err(BenchError::Options { reason, .. }) = result else {
                panic!("expected an options error for {options}, got {result:?}");
            };
            assert!(reason.contains(message), "{reason}");
        }
    }

    #[test]
    fn fasterpam_entries_take_k_from_the_pmed_file_unless_given() {
        // Four nodes whose best two medians, 0 and 2, cost 2.
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../campion-clustering/tests/fixtures/repeated-edge.pmed");
        let url = format!("file://{}", path.display());
        let digest = "d632796f10591f41f945444282443184bd257419eb690f3f5e2aa6235db5e1fc";
        let manifest: Manifest = toml::from_str(&format!(
            "solver = \"clustering.fasterpam\"\ntime_limit_seconds = 60\n\
             [[instance]]\nname = \"repeated-edge.pmed\"\nsha256 = \"{digest}\"\nsource = {{ url = \"{url}\" }}\n\
             known = {{ optimum = \"2\" }}\n\
             [[instance]]\nname = \"repeated-edge.pmed\"\nsha256 = \"{digest}\"\nsource = {{ url = \"{url}\" }}\n\
             options = {{ k = 1, initialisation = \"random\", seed = 4 }}\n"
        ))
        .unwrap();
        let directory = env::temp_dir().join(format!("campion-bench-fasterpam-{}", process::id()));
        let mut out = Vec::new();

        let result = run_entries(fasterpam_adapter, &manifest, &Cache::new(directory.clone()), &mut out);

        fs::remove_dir_all(directory).unwrap();
        assert_eq!(result.unwrap(), 0);
        let lines: Vec<Value> = out
            .split(|&byte| byte == b'\n')
            .filter(|line| !line.is_empty())
            .map(|line| serde_json::from_slice(line).unwrap())
            .collect();
        let from_file = &lines[0]["run"];
        assert_eq!(
            from_file["solver"],
            json!({
                "id": "clustering.fasterpam",
                "configuration": { "clusters": "file", "initialisation": "build", "max_iterations": "100" },
                "seed": null
            })
        );
        assert_eq!(
            from_file["solution"],
            json!({ "cost": 2, "certificate": { "medoids": [2, 0], "labels": [1, 0, 0, 0] } })
        );
        let overridden = &lines[1]["run"];
        assert_eq!(overridden["solver"]["configuration"]["clusters"], "1");
        assert_eq!(overridden["solver"]["seed"], 4);
        // Node 1 or 2, each at total distance 8.
        assert_eq!(overridden["solution"]["cost"], 8);
    }

    #[test]
    fn clustering_options_are_refused_before_any_fetch() {
        let missing = "file:///nonexistent/two-pairs.points";
        let (_, digest) = two_pairs_source();
        let cases = [
            ("clustering.lloyd", "{ k = 0 }", "nonzero"),
            (
                "clustering.lloyd",
                "{ k = 2, seeding = \"kmeans++\" }",
                "'kmeans++' is not a seeding",
            ),
            ("clustering.brute_force", "{ k = 2, seed = 1 }", "unknown field `seed`"),
            ("clustering.minibatch", "{ k = 2, batch_size = 0 }", "nonzero"),
            (
                "clustering.fasterpam",
                "{ seed = 1 }",
                "seed applies only to the random",
            ),
            (
                "clustering.fasterpam",
                "{ initialisation = \"pam\" }",
                "'pam' is not an initialisation",
            ),
            ("clustering.fasterpam", "{ rows = 3 }", "unknown field `rows`"),
            (
                "clustering.gonzalez",
                "{ start = 1, seed = 2 }",
                "start and seed are alternatives",
            ),
            ("clustering.gonzalez", "{ k = 0 }", "nonzero"),
            ("clustering.dbscan", "{ eps = 1.0 }", "missing field `min_points`"),
            (
                "clustering.dbscan",
                "{ eps = -1.0, min_points = 2 }",
                "eps -1 is negative",
            ),
            ("clustering.dbscan", "{ eps = 1.0, min_points = 0 }", "nonzero"),
            ("clustering.linkage", "{ k = 2 }", "missing field `method`"),
            (
                "clustering.linkage",
                "{ method = \"median\" }",
                "'median' is not a linkage method",
            ),
            ("clustering.linkage", "{ method = \"ward\", k = 0 }", "nonzero"),
        ];
        for (solver, options, message) in cases {
            let manifest = clustering_manifest(solver, missing, digest, options);
            let cache = Cache::new(env::temp_dir().join("campion-bench-never-created"));
            let mut out = Vec::new();

            let result = match solver {
                "clustering.lloyd" => run_entries(lloyd_adapter, &manifest, &cache, &mut out),
                "clustering.minibatch" => run_entries(minibatch_adapter, &manifest, &cache, &mut out),
                "clustering.fasterpam" => run_entries(fasterpam_adapter, &manifest, &cache, &mut out),
                "clustering.gonzalez" => run_entries(gonzalez_adapter, &manifest, &cache, &mut out),
                "clustering.dbscan" => run_entries(dbscan_adapter, &manifest, &cache, &mut out),
                "clustering.linkage" => run_entries(linkage_adapter, &manifest, &cache, &mut out),
                _ => run_entries(kmeans_brute_force_adapter, &manifest, &cache, &mut out),
            };

            let Err(BenchError::Options { reason, .. }) = result else {
                panic!("expected an options error for {options}, got {result:?}");
            };
            assert!(reason.contains(message), "{reason}");
        }
    }
}
