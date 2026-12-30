//! The `campion graph` subcommands.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use campion_graph::degree::{self, AssortativityError};
use campion_graph::formats::pace_td::{self, GraphDecomposition};
use campion_graph::runner::{
    AspvallPlassTarjan, BatageljZaversnik, BottleneckThreshold, BronKerbosch, Circulation, Dinic, EdgeIterator,
    Edmonds, FilterKruskal, GreedyColouring, GreedyElimination, Gusfield, HaoOrlin, Hierholzer, HopcroftKarp, Kruskal,
    LeftRight, LengauerTarjan, MaximumCardinalitySearch, MinimumArborescence, MisraGries, Murty, Prim, PushRelabel,
    ShortestAugmentingPath, StoerWagner, Tarjan, WangCheng, WeightedBlossom,
};
use campion_graph::{NodeId, Ratio, SimpleGraph, triangles};
use campion_runner::read;
use clap::error::ErrorKind;
use clap::{Args, CommandFactory, Subcommand, ValueEnum};
use serde::{Serialize, Serializer};

use crate::{Cli, ERROR_EXIT, EXIT_CODES, GraphFileArgs, solve};

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Find a minimum spanning forest
    #[command(after_help = EXIT_CODES)]
    SpanningForest(SpanningForestArgs),
    /// Find a maximum matching of a bipartite graph
    #[command(after_help = EXIT_CODES)]
    BipartiteMatching(BipartiteMatchingArgs),
    /// Find a maximum matching of any graph
    #[command(after_help = EXIT_CODES)]
    Matching(MatchingArgs),
    /// Find a least-cost assignment
    #[command(after_help = EXIT_CODES)]
    Assignment(AssignmentArgs),
    /// Find an assignment whose largest pair cost is least
    #[command(after_help = EXIT_CODES)]
    BottleneckAssignment(AssignmentArgs),
    /// Find the k cheapest distinct assignments, in order of cost
    #[command(after_help = EXIT_CODES)]
    KBestAssignment(KBestAssignmentArgs),
    /// Find a maximum flow
    #[command(after_help = EXIT_CODES)]
    MaxFlow(MaxFlowArgs),
    /// Find a global minimum cut
    #[command(after_help = EXIT_CODES)]
    GlobalMinCut(GlobalMinCutArgs),
    /// Find a minimum cut between every pair of nodes, as a cut tree
    #[command(after_help = EXIT_CODES)]
    CutTree(CutTreeArgs),
    /// Find the strongly connected components of a directed graph
    #[command(after_help = EXIT_CODES)]
    Scc(SccArgs),
    /// Find a minimum spanning arborescence of a directed graph
    #[command(after_help = EXIT_CODES)]
    Arborescence(ArborescenceArgs),
    /// Find the immediate dominator of every node a root reaches in a directed graph, with
    /// a low-high order that proves them
    #[command(after_help = EXIT_CODES)]
    Dominators(DominatorsArgs),
    /// Decide whether a 2-SAT formula is satisfiable, and find an assignment that
    /// satisfies it if it is
    #[command(after_help = EXIT_CODES)]
    TwoSat(TwoSatArgs),
    /// Find an Euler circuit or trail, a walk that uses every edge of a graph or digraph
    /// once, or report that none exists
    #[command(after_help = EXIT_CODES)]
    Euler(EulerArgs),
    /// Find a flow that meets every arc's lower and upper bound and every node's supply,
    /// or report that none exists
    #[command(after_help = EXIT_CODES)]
    Circulation(CirculationArgs),
    /// Compute the degree statistics, degree assortativity, clustering and transitivity
    /// of the simple graph underneath a graph, which ignores self-loops and counts
    /// parallel edges once
    Statistics(StatisticsArgs),
    /// Find every node's core number and a degeneracy order
    #[command(after_help = EXIT_CODES)]
    Degeneracy(UnweightedArgs),
    /// Colour a graph greedily, with a greedy clique as a lower bound on the colours
    #[command(after_help = EXIT_CODES)]
    Colouring(ColouringArgs),
    /// Count the triangles that hold each node of the simple graph underneath a graph
    #[command(after_help = EXIT_CODES)]
    Triangles(GraphFileArgs),
    /// Find the truss number of each edge of the simple graph underneath a graph, and the
    /// order in which peeling removes the pairs
    #[command(after_help = EXIT_CODES)]
    KTruss(GraphFileArgs),
    /// Enumerate every maximal clique of the simple graph underneath a graph, and count
    /// them by size
    #[command(after_help = EXIT_CODES)]
    MaximalCliques(GraphFileArgs),
    /// Colour the edges of a graph so that no two of one colour share a node, with at most
    /// the maximum degree plus one colours, or exactly the maximum degree if it is bipartite
    #[command(after_help = EXIT_CODES)]
    EdgeColouring(GraphFileArgs),
    /// Decide whether a graph is chordal, and find a perfect elimination order and a
    /// maximum clique if it is
    #[command(after_help = EXIT_CODES)]
    Chordal(UnweightedArgs),
    /// Decide whether a graph is planar, and find the order of the edges around each node of
    /// a drawing without crossings, or a subdivision of K5 or K3,3
    #[command(after_help = EXIT_CODES)]
    Planarity(UnweightedArgs),
    /// Build a tree decomposition from a greedy elimination order, with the larger of the
    /// degeneracy and the minor-min-width bound as a lower bound on the treewidth
    #[command(after_help = EXIT_CODES)]
    TreeDecomposition(TreeDecompositionArgs),
}

/// Runs `command` and returns the exit code of its result.
pub(crate) fn run(command: Command) -> ExitCode {
    match command {
        Command::SpanningForest(args) => match args.algorithm {
            SpanningAlgorithm::Kruskal => solve(&Kruskal, &args.instance, args.json),
            SpanningAlgorithm::FilterKruskal => solve(&FilterKruskal, &args.instance, args.json),
            SpanningAlgorithm::Prim => solve(&Prim, &args.instance, args.json),
        },
        Command::BipartiteMatching(args) => solve(&HopcroftKarp, &args.instance, args.json),
        Command::Matching(args) => match (args.weighted, args.max_cardinality, args.perfect) {
            (false, ..) => solve(&Edmonds, &args.instance, args.json),
            (true, false, false) => solve(&WeightedBlossom::MaximumWeight, &args.instance, args.json),
            (true, true, _) => solve(&WeightedBlossom::MaximumCardinality, &args.instance, args.json),
            (true, _, true) => solve(&WeightedBlossom::MinimumPerfect, &args.instance, args.json),
        },
        Command::Assignment(args) => solve(&ShortestAugmentingPath, &args.instance, args.json),
        Command::BottleneckAssignment(args) => solve(&BottleneckThreshold, &args.instance, args.json),
        Command::KBestAssignment(args) => solve(&Murty { k: args.k }, &args.instance, args.json),
        Command::MaxFlow(args) => match (args.algorithm, args.fifo) {
            (MaxFlowAlgorithm::Dinic, false) => solve(&Dinic, &args.instance, args.json),
            (MaxFlowAlgorithm::Dinic, true) => Cli::command()
                .error(ErrorKind::ArgumentConflict, "--fifo applies only to push-relabel")
                .exit(),
            (MaxFlowAlgorithm::PushRelabel, false) => solve(&PushRelabel::HighestLabel, &args.instance, args.json),
            (MaxFlowAlgorithm::PushRelabel, true) => solve(&PushRelabel::Fifo, &args.instance, args.json),
        },
        Command::GlobalMinCut(args) => match args.algorithm {
            GlobalMinCutAlgorithm::StoerWagner => solve(&StoerWagner, &args.instance, args.json),
            GlobalMinCutAlgorithm::HaoOrlin => solve(&HaoOrlin, &args.instance, args.json),
        },
        Command::CutTree(args) => solve(&Gusfield, &args.instance, args.json),
        Command::Scc(args) => solve(&Tarjan, &args.instance, args.json),
        Command::Arborescence(args) => {
            let adapter = MinimumArborescence {
                root: NodeId::new(args.root - 1),
            };
            solve(&adapter, &args.instance, args.json)
        }
        Command::Dominators(args) => {
            let adapter = LengauerTarjan {
                root: NodeId::new(args.root - 1),
            };
            solve(&adapter, &args.instance, args.json)
        }
        Command::TwoSat(args) => solve(&AspvallPlassTarjan, &args.instance, args.json),
        Command::Euler(args) => solve(&Hierholzer, &args.instance, args.json),
        Command::Circulation(args) => solve(&Circulation, &args.instance, args.json),
        Command::Statistics(args) => match graph_statistics(&args.instance) {
            Ok(statistics) => {
                print_statistics(&statistics, args.json);
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::from(ERROR_EXIT)
            }
        },
        Command::Degeneracy(args) => solve(&BatageljZaversnik, &args.instance, args.json),
        Command::Colouring(args) => {
            let heuristic = match args.algorithm {
                ColouringAlgorithm::Dsatur => GreedyColouring::Dsatur,
                ColouringAlgorithm::LargestFirst => GreedyColouring::LargestFirst,
                ColouringAlgorithm::SmallestLast => GreedyColouring::SmallestLast,
                ColouringAlgorithm::Rlf => GreedyColouring::Rlf,
            };
            solve(&heuristic, &args.instance, args.json)
        }
        Command::Triangles(args) => solve(&EdgeIterator, &args.instance, args.json),
        Command::KTruss(args) => solve(&WangCheng, &args.instance, args.json),
        Command::MaximalCliques(args) => solve(&BronKerbosch, &args.instance, args.json),
        Command::EdgeColouring(args) => solve(&MisraGries, &args.instance, args.json),
        Command::Chordal(args) => solve(&MaximumCardinalitySearch, &args.instance, args.json),
        Command::Planarity(args) => solve(&LeftRight, &args.instance, args.json),
        Command::TreeDecomposition(args) => {
            let heuristic = match args.algorithm {
                TreeDecompositionAlgorithm::MinFill => GreedyElimination::MinFill,
                TreeDecompositionAlgorithm::MinDegree => GreedyElimination::MinDegree,
            };
            let written = args.td.as_ref().map_or(Ok(()), |output| {
                write_tree_decomposition(heuristic, &args.instance, output)
            });
            match written {
                Ok(()) => solve(&heuristic, &args.instance, args.json),
                Err(error) => {
                    eprintln!("error: {error}");
                    ExitCode::from(ERROR_EXIT)
                }
            }
        }
    }
}

#[derive(Args)]
pub(crate) struct SpanningForestArgs {
    /// The DIMACS `p edge` file, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// The algorithm to run, all of which return the same edges
    #[arg(long, value_enum, default_value_t = SpanningAlgorithm::Kruskal)]
    algorithm: SpanningAlgorithm,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
pub(crate) struct BipartiteMatchingArgs {
    /// The DIMACS `p edge` file, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
pub(crate) struct MatchingArgs {
    /// The DIMACS `p edge` file, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// Find a matching of greatest weight, of any size, instead of a largest one
    #[arg(long)]
    weighted: bool,

    /// With `--weighted`, find a heaviest matching among the largest
    #[arg(long, requires = "weighted")]
    max_cardinality: bool,

    /// With `--weighted`, find a perfect matching of least weight
    #[arg(long, requires = "weighted", conflicts_with = "max_cardinality")]
    perfect: bool,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
pub(crate) struct AssignmentArgs {
    /// The DIMACS `p asn` file, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
pub(crate) struct KBestAssignmentArgs {
    /// The DIMACS `p asn` file, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// How many assignments to find, at least one. Fewer assignments give them all
    #[arg(
        short,
        long,
        default_value_t = Murty::DEFAULT_K,
        value_parser = clap::builder::RangedU64ValueParser::<usize>::new().range(1..)
    )]
    k: usize,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
pub(crate) struct MaxFlowArgs {
    /// The DIMACS `p max` file, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// The algorithm to run, both of which find the same flow value
    #[arg(long, value_enum, default_value_t = MaxFlowAlgorithm::Dinic)]
    algorithm: MaxFlowAlgorithm,

    /// With `--algorithm push-relabel`, select active nodes first in, first out instead
    /// of highest label first
    #[arg(long)]
    fifo: bool,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
pub(crate) struct GlobalMinCutArgs {
    /// The DIMACS `p edge` file, or with `--algorithm hao-orlin` also a `p sp` file of a
    /// directed graph, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// The algorithm to run. Hao-Orlin also reads directed graphs, and on a `p edge` file
    /// it finds the same cut value as Stoer-Wagner
    #[arg(long, value_enum, default_value_t = GlobalMinCutAlgorithm::StoerWagner)]
    algorithm: GlobalMinCutAlgorithm,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
pub(crate) struct CutTreeArgs {
    /// The DIMACS `p edge` file, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
pub(crate) struct SccArgs {
    /// The DIMACS `p sp` file, which may be compressed as `.gz`, `.xz` or `.zst`. Its
    /// weights are ignored
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

/// The arguments of a command that reads a graph and ignores its weights.
#[derive(Args)]
pub(crate) struct UnweightedArgs {
    /// The DIMACS `p edge` file, which may be compressed as `.gz`, `.xz` or `.zst`. Its
    /// weights are ignored
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
pub(crate) struct ColouringArgs {
    /// The DIMACS `p edge` file, which may be compressed as `.gz`, `.xz` or `.zst`. Its
    /// weights are ignored
    instance: PathBuf,

    /// The heuristic to run. Each uses at most the maximum degree plus one colours, and
    /// smallest-last at most the degeneracy plus one
    #[arg(long, value_enum, default_value_t = ColouringAlgorithm::Dsatur)]
    algorithm: ColouringAlgorithm,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
pub(crate) struct TreeDecompositionArgs {
    /// The graph file, which may be compressed as `.gz`, `.xz` or `.zst`. A `p tw` or
    /// `p td` line makes it PACE `.gr`, another `p` line DIMACS `p edge` and a
    /// `%%MatrixMarket` banner Matrix Market. Otherwise the extension decides: `.txt`,
    /// `.edges`, `.el` and `.tsv` are edge lists, `.graph` and `.metis` METIS and `.mtx`
    /// Matrix Market. Its weights are ignored
    instance: PathBuf,

    /// The heuristic to run. Min-fill adds no fill on a chordal graph, so its width is
    /// the treewidth there
    #[arg(long, value_enum, default_value_t = TreeDecompositionAlgorithm::MinFill)]
    algorithm: TreeDecompositionAlgorithm,

    /// Also write the tree decomposition to this file, in the PACE `.td` format
    #[arg(long, value_name = "FILE")]
    td: Option<PathBuf>,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
pub(crate) struct ArborescenceArgs {
    /// The DIMACS `p sp` file, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// The root, numbered from one as in the file
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..))]
    root: u32,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
pub(crate) struct DominatorsArgs {
    /// The DIMACS `p sp` file, which may be compressed as `.gz`, `.xz` or `.zst`. Its
    /// weights are ignored
    instance: PathBuf,

    /// The root, numbered from one as in the file
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..))]
    root: u32,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
pub(crate) struct TwoSatArgs {
    /// The DIMACS `p cnf` file, which may be compressed as `.gz`, `.xz` or `.zst`. Each
    /// clause has one or two literals
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
pub(crate) struct EulerArgs {
    /// A DIMACS `p edge` file for a graph or `p sp` file for a digraph, which may be
    /// compressed as `.gz`, `.xz` or `.zst`. Its weights are ignored
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
pub(crate) struct CirculationArgs {
    /// The DIMACS `p min` file, which may be compressed as `.gz`, `.xz` or `.zst`. Its
    /// costs are ignored, and its supplies must sum to zero
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
pub(crate) struct StatisticsArgs {
    /// The DIMACS `p edge` file, which may be compressed as `.gz`, `.xz` or `.zst`. Its
    /// weights are ignored
    instance: PathBuf,

    /// Print the values as JSON instead of a summary. This is not a run record
    #[arg(long)]
    json: bool,
}

#[derive(Clone, Copy, ValueEnum)]
enum ColouringAlgorithm {
    Dsatur,
    LargestFirst,
    SmallestLast,
    Rlf,
}

#[derive(Clone, Copy, ValueEnum)]
enum TreeDecompositionAlgorithm {
    MinFill,
    MinDegree,
}

#[derive(Clone, Copy, ValueEnum)]
enum MaxFlowAlgorithm {
    Dinic,
    PushRelabel,
}

#[derive(Clone, Copy, ValueEnum)]
enum GlobalMinCutAlgorithm {
    StoerWagner,
    HaoOrlin,
}

#[derive(Clone, Copy, ValueEnum)]
enum SpanningAlgorithm {
    Kruskal,
    FilterKruskal,
    Prim,
}

/// Reads `instance` as `heuristic` does, and writes the tree decomposition that
/// `heuristic` finds to `output` in the PACE `.td` format.
fn write_tree_decomposition(heuristic: GreedyElimination, instance: &Path, output: &Path) -> Result<(), String> {
    let graph = read(&heuristic, instance).map_err(|error| error.to_string())?;
    let file = GraphDecomposition {
        node_count: graph.node_count(),
        decomposition: heuristic.eliminate(&graph).decomposition,
    };
    let mut bytes = Vec::new();
    pace_td::write(&file, &mut bytes).expect("writing to memory cannot fail");
    fs::write(output, bytes).map_err(|error| format!("cannot write {}: {error}", output.display()))
}

/// The values that `campion graph statistics` prints. Each ratio is exact, with its
/// value as a float beside it.
#[derive(Serialize)]
struct GraphStatistics {
    nodes: u32,
    /// The number of distinct pairs of adjacent nodes.
    edges: u32,
    degrees: Vec<u32>,
    histogram: Vec<u32>,
    /// `None`, like `maximum` and `mean`, for a graph with no nodes.
    minimum: Option<u32>,
    maximum: Option<u32>,
    #[serde(serialize_with = "serialize_ratio")]
    mean: Option<Ratio>,
    /// `None` when every end of an edge has the same degree.
    #[serde(serialize_with = "serialize_ratio")]
    assortativity: Option<Ratio>,
    /// Each node's local clustering coefficient.
    #[serde(serialize_with = "serialize_ratios")]
    clustering: Vec<Ratio>,
    /// The mean of `clustering`, summed as floats in node order, or zero for a graph
    /// with no nodes.
    average_clustering: f64,
    #[serde(serialize_with = "serialize_exact")]
    transitivity: Ratio,
}

fn serialize_ratio<S: Serializer>(ratio: &Option<Ratio>, serializer: S) -> Result<S::Ok, S::Error> {
    ratio.map(ExactRatio::from).serialize(serializer)
}

fn serialize_exact<S: Serializer>(ratio: &Ratio, serializer: S) -> Result<S::Ok, S::Error> {
    ExactRatio::from(*ratio).serialize(serializer)
}

fn serialize_ratios<S: Serializer>(ratios: &[Ratio], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(ratios.iter().copied().map(ExactRatio::from))
}

/// The JSON form of a [`Ratio`].
#[derive(Serialize)]
struct ExactRatio {
    numerator: i128,
    denominator: i128,
    value: f64,
}

impl From<Ratio> for ExactRatio {
    fn from(ratio: Ratio) -> Self {
        Self {
            numerator: ratio.numerator(),
            denominator: ratio.denominator(),
            value: ratio.to_f64(),
        }
    }
}

/// Reads the `p edge` file at `instance` and computes the statistics of its simple
/// graph. An assortativity that overflows is an error.
fn graph_statistics(instance: &Path) -> Result<GraphStatistics, String> {
    // Every `p edge` adapter reads the same format.
    let graph = read(&Kruskal, instance).map_err(|error| error.to_string())?.graph;
    let simple = SimpleGraph::new(&graph);
    let statistics = degree::statistics(&simple);
    let assortativity = match degree::assortativity(&simple) {
        Ok(assortativity) => Some(assortativity),
        Err(AssortativityError::Undefined) => None,
        Err(error @ AssortativityError::Overflow) => return Err(error.to_string()),
    };
    let summary = statistics.summary;
    let clustering = triangles::clustering(&simple);
    Ok(GraphStatistics {
        nodes: simple.node_count(),
        edges: simple.edge_count(),
        degrees: statistics.degrees,
        histogram: statistics.histogram,
        minimum: summary.map(|summary| summary.minimum),
        maximum: summary.map(|summary| summary.maximum),
        mean: summary.map(|summary| summary.mean),
        assortativity,
        clustering: clustering.local,
        average_clustering: clustering.average,
        transitivity: clustering.transitivity,
    })
}

fn print_statistics(statistics: &GraphStatistics, json: bool) {
    if json {
        let json = serde_json::to_string(statistics).expect("the statistics have only JSON-safe values");
        println!("{json}");
        return;
    }
    let list = |values: &[u32]| values.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ");
    let optional = |value: Option<String>| value.unwrap_or_else(|| "none".to_owned());
    println!("nodes: {}", statistics.nodes);
    println!("edges: {}", statistics.edges);
    println!("degrees: {}", list(&statistics.degrees));
    println!("histogram: {}", list(&statistics.histogram));
    println!(
        "minimum: {}",
        optional(statistics.minimum.map(|minimum| minimum.to_string()))
    );
    println!(
        "maximum: {}",
        optional(statistics.maximum.map(|maximum| maximum.to_string()))
    );
    println!("mean: {}", optional(statistics.mean.map(|mean| mean.to_string())));
    println!(
        "assortativity: {}",
        optional(statistics.assortativity.map(|ratio| ratio.to_string()))
    );
    let clustering: Vec<String> = statistics.clustering.iter().map(ToString::to_string).collect();
    println!("clustering: {}", clustering.join(" "));
    println!("average clustering: {}", statistics.average_clustering);
    println!("transitivity: {}", statistics.transitivity);
}
