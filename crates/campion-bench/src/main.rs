//! The `campion-bench` binary, which runs the solver that a manifest names over
//! the manifest's instances.
//!
//! Every solve goes through `campion-runner`, so that a benchmark run and a
//! command-line run of a solver behave alike. Each entry of the [manifest]
//! prints one JSON line, as [`BenchRecord`] defines, to standard output, so
//! `campion-bench manifest.toml > results.jsonl` stores the results.
//! Diagnostics go to standard error.
//!
//! All instances are fetched and verified before the first solve, so that a
//! bad checksum stops the run early and no download sits between timed solves.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::io::{self, Write};
use std::iter::zip;
use std::path::PathBuf;
use std::process::ExitCode;

use campion_flow::runner::Ssp;
use campion_graph::runner::{
    BatageljZaversnik, Dinic, EdgeIterator, Edmonds, FilterKruskal, GreedyColouring, Gusfield, HopcroftKarp, Kruskal,
    MinimumArborescence, Prim, ShortestAugmentingPath, StoerWagner, Tarjan, WeightedBlossom,
};
use campion_path_search::runner::{
    BellmanFord, ContractionHierarchy, DagPaths, Dijkstra, FloydWarshall, Johnson, MinMeanCycle, MinRatioCycle,
};
use campion_pbqp::runner::{BruteForce, Exact, Heuristic};
use campion_runner::{Adapter, RunError, run};
use clap::Parser;

use cache::Cache;
use environment::{Commit, Hardware};
use manifest::Manifest;
use record::BenchRecord;

mod cache;
mod environment;
mod known;
mod manifest;
mod record;

const ERROR_EXIT: u8 = 1;
const CONTRADICTION_EXIT: u8 = 3;

const EXIT_CODES: &str = "\
Exit codes:
  0  Every result agrees with the manifest
  1  The manifest, an instance, a run or the output failed
  2  The command line is invalid
  3  Every entry ran, and a result contradicts a known value";

#[derive(Parser)]
#[command(version, about = "Run Campion's solvers over an instance manifest", after_help = EXIT_CODES)]
struct Cli {
    /// The TOML manifest of instances
    manifest: PathBuf,

    /// The directory that holds fetched and generated instances
    #[arg(long, default_value = "target/bench-cache")]
    cache: PathBuf,
}

fn main() -> ExitCode {
    match bench(&Cli::parse(), &mut io::stdout().lock()) {
        Ok(0) => ExitCode::SUCCESS,
        Ok(contradictions) => {
            eprintln!("error: results that contradict the manifest: {contradictions}");
            ExitCode::from(CONTRADICTION_EXIT)
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(ERROR_EXIT)
        }
    }
}

/// Runs the solver that the manifest names and writes one line per entry to
/// `out`. Returns how many results contradict the manifest.
///
/// To add a solver, add an arm to the `match` below that maps its id to its
/// adapter, whose [`Adapter::solver`] reports the same id. The adapter's cost must
/// be `i64`, and a new family's crate must become a dependency of this one. If
/// the solver's instances are generated, add a generator to
/// [`Source`](manifest::Source) too.
fn bench(cli: &Cli, out: &mut impl Write) -> Result<usize, BenchError> {
    let manifest = Manifest::load(&cli.manifest)?;
    let cache = Cache::new(cli.cache.clone());
    match manifest.solver.as_str() {
        "pbqp.brute_force" => run_entries(&BruteForce::<i64>::default(), &manifest, &cache, out),
        "pbqp.rn_llvm" => run_entries(&Heuristic::<i64>::RN_LLVM, &manifest, &cache, out),
        "pbqp.rn_early_llvm" => run_entries(&Heuristic::<i64>::RN_EARLY_LLVM, &manifest, &cache, out),
        "pbqp.rn_early_ratio" => run_entries(&Heuristic::<i64>::RN_EARLY_RATIO, &manifest, &cache, out),
        "pbqp.dfs_bab" => run_entries(&Exact::<i64>::DFS_BAB, &manifest, &cache, out),
        "pbqp.dfs_bab_rii" => run_entries(&Exact::<i64>::DFS_BAB_RII, &manifest, &cache, out),
        "pbqp.dfs_bab_wdeg" => run_entries(&Exact::<i64>::DFS_BAB_WDEG, &manifest, &cache, out),
        "pbqp.dfs_bab_fdac" => run_entries(&Exact::<i64>::DFS_BAB_FDAC, &manifest, &cache, out),
        "pbqp.dfs_bab_edac" => run_entries(&Exact::<i64>::DFS_BAB_EDAC, &manifest, &cache, out),
        "pbqp.dfs_bab_ratio" => run_entries(&Exact::<i64>::DFS_BAB_RATIO, &manifest, &cache, out),
        "pbqp.dfs_bab_max_degree" => run_entries(&Exact::<i64>::DFS_BAB_MAX_DEGREE, &manifest, &cache, out),
        "pbqp.dfs_bab_wdeg_fdac" => run_entries(&Exact::<i64>::DFS_BAB_WDEG_FDAC, &manifest, &cache, out),
        "pbqp.dfs_bab_wdeg_edac" => run_entries(&Exact::<i64>::DFS_BAB_WDEG_EDAC, &manifest, &cache, out),
        "pbqp.dfs_bab_wdeg_fdac_rii" => run_entries(&Exact::<i64>::DFS_BAB_WDEG_FDAC_RII, &manifest, &cache, out),
        "pbqp.dfs_bab_wdeg_edac_rii" => run_entries(&Exact::<i64>::DFS_BAB_WDEG_EDAC_RII, &manifest, &cache, out),
        "graph.kruskal" => run_entries(&Kruskal, &manifest, &cache, out),
        "graph.filter_kruskal" => run_entries(&FilterKruskal, &manifest, &cache, out),
        "graph.prim" => run_entries(&Prim, &manifest, &cache, out),
        "graph.hopcroft_karp" => run_entries(&HopcroftKarp, &manifest, &cache, out),
        "graph.edmonds" => run_entries(&Edmonds, &manifest, &cache, out),
        "graph.weighted_blossom" => run_entries(&WeightedBlossom::default(), &manifest, &cache, out),
        "graph.assignment" => run_entries(&ShortestAugmentingPath, &manifest, &cache, out),
        "graph.dinic" => run_entries(&Dinic, &manifest, &cache, out),
        "graph.stoer_wagner" => run_entries(&StoerWagner, &manifest, &cache, out),
        "graph.cut_tree" => run_entries(&Gusfield, &manifest, &cache, out),
        "graph.scc" => run_entries(&Tarjan, &manifest, &cache, out),
        "graph.arborescence" => run_entries(&MinimumArborescence::default(), &manifest, &cache, out),
        "graph.degeneracy" => run_entries(&BatageljZaversnik, &manifest, &cache, out),
        "graph.dsatur" => run_entries(&GreedyColouring::Dsatur, &manifest, &cache, out),
        "graph.triangles" => run_entries(&EdgeIterator, &manifest, &cache, out),
        "path-search.dijkstra" => run_entries(&Dijkstra::default(), &manifest, &cache, out),
        "path-search.bellman_ford" => run_entries(&BellmanFord::default(), &manifest, &cache, out),
        "path-search.dag_paths" => run_entries(&DagPaths::default(), &manifest, &cache, out),
        "path-search.floyd_warshall" => run_entries(&FloydWarshall, &manifest, &cache, out),
        "path-search.johnson" => run_entries(&Johnson, &manifest, &cache, out),
        "path-search.contraction_hierarchy" => run_entries(&ContractionHierarchy::default(), &manifest, &cache, out),
        "path-search.min_mean_cycle" => run_entries(&MinMeanCycle, &manifest, &cache, out),
        "path-search.min_ratio_cycle" => run_entries(&MinRatioCycle, &manifest, &cache, out),
        "flow.ssp" => run_entries(&Ssp, &manifest, &cache, out),
        unknown => Err(BenchError::Manifest {
            path: cli.manifest.clone(),
            reason: format!("the solver '{unknown}' is unknown"),
        }),
    }
}

/// Runs `adapter` on every entry of the manifest and writes one line each to
/// `out`. Returns how many results contradict the manifest.
fn run_entries<A: Adapter<Cost = i64>>(
    adapter: &A,
    manifest: &Manifest,
    cache: &Cache,
    out: &mut impl Write,
) -> Result<usize, BenchError> {
    assert_eq!(
        adapter.solver().id,
        manifest.solver,
        "an arm of `bench` names the wrong adapter"
    );
    let paths = manifest
        .instances
        .iter()
        .map(|entry| cache.instance(entry))
        .collect::<Result<Vec<PathBuf>, BenchError>>()?;

    let commit = Commit::capture();
    warn_about(commit.as_ref());
    let hardware = Hardware::capture();

    let limits = manifest.limits();
    let mut contradictions = 0;
    for (entry, path) in zip(&manifest.instances, &paths) {
        let record = run(adapter, path, limits).map_err(|source| BenchError::Run {
            name: entry.name.clone(),
            source,
        })?;
        let contradiction = entry.known.as_ref().and_then(|known| known.contradiction(&record));
        let line = BenchRecord::new(entry, commit.as_ref(), &hardware, contradiction.as_deref(), &record);
        let json = serde_json::to_string(&line).expect("a bench record has only JSON-safe values");
        writeln!(out, "{json}").map_err(BenchError::Output)?;
        if let Some(message) = contradiction {
            eprintln!("contradiction: {}: {message}", entry.name);
            contradictions += 1;
        }
    }
    Ok(contradictions)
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
    /// The source of an entry could not be fetched.
    Fetch { name: String, reason: String },
    /// The parameters of a generated entry give no instance.
    Generate { name: String, reason: String },
    /// A fetched or generated file does not match the entry's checksum.
    Checksum {
        name: String,
        expected: String,
        actual: String,
    },
    /// A file already in the cache does not match the entry's checksum.
    CachedChecksum {
        name: String,
        path: PathBuf,
        expected: String,
        actual: String,
    },
    /// An entry gave no run record.
    Run { name: String, source: RunError },
    /// A line could not be written.
    Output(io::Error),
}

impl Display for BenchError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Manifest { path, reason } => {
                write!(formatter, "cannot load the manifest {}: {reason}", path.display())
            }
            Self::Cache { path, source } => write!(formatter, "cannot use the cache at {}: {source}", path.display()),
            Self::Fetch { name, reason } => write!(formatter, "cannot fetch {name}: {reason}"),
            Self::Generate { name, reason } => write!(formatter, "cannot generate {name}: {reason}"),
            Self::Checksum { name, expected, actual } => {
                write!(
                    formatter,
                    "checksum mismatch for {name}: expected {expected}, got {actual}"
                )
            }
            Self::CachedChecksum {
                name,
                path,
                expected,
                actual,
            } => write!(
                formatter,
                "checksum mismatch for {name}: expected {expected}, but {} has {actual}; delete it to fetch it again",
                path.display()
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
            | Self::Fetch { .. }
            | Self::Generate { .. }
            | Self::Checksum { .. }
            | Self::CachedChecksum { .. } => None,
        }
    }
}
