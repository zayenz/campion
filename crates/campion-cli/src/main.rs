//! The `campion` binary, with a subcommand per family.
//!
//! Every solve goes through `campion-runner`, so that a command-line run and a
//! benchmark run of a solver behave alike.

use std::fmt::Display;
use std::fs;
use std::num::{NonZeroU32, NonZeroUsize};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use campion_clique::Problem;
use campion_clique::runner::{
    BruteForce as CliqueBruteForce, MaxClique, MaxIndependentSet, MinVertexCover, ProvedMaxClique,
};
#[cfg(feature = "clustering-experimental")]
use campion_clustering::experimental::e_means::{self, BatchSize, Epochs, PeakStep};
use campion_clustering::kmeans::seeding::Seeding;
use campion_clustering::runner::{
    BruteForce as KMeansBruteForce, Hamerly, KMeans1d, KMeansCertificate, Lloyd, MiniBatch, MiniBatchCertificate,
};
#[cfg(feature = "clustering-experimental")]
use campion_clustering::runner::{EMeans, EMeansCertificate};
use campion_clustering::{lloyd, minibatch};
use campion_core::{Limits, Status};
use campion_flow::runner::{ChinesePostman, NetworkSimplex, Ssp};
use campion_graph::degree::{self, AssortativityError};
use campion_graph::formats::pace_td::{self, GraphDecomposition};
use campion_graph::runner::{
    BatageljZaversnik, Dinic, EdgeIterator, Edmonds, FilterKruskal, GreedyColouring, GreedyElimination, Gusfield,
    HopcroftKarp, Kruskal, MaximumCardinalitySearch, MinimumArborescence, Prim, ShortestAugmentingPath, StoerWagner,
    Tarjan, WangCheng, WeightedBlossom,
};
use campion_graph::{NodeId, Ratio, SimpleGraph, triangles};
use campion_machine_scheduling::runner::{BruteForce as MachineBruteForce, Edd, LawlerMoore, MooreHodgson, Smith};
use campion_network::pagerank::Dangling;
use campion_network::runner::{Ifub, PageRankCertificate, PowerIteration};
use campion_path_search::runner::{
    AStar, BellmanFord, Bidirectional, ContractionHierarchy, DagPaths, Dijkstra, FloydWarshall, Johnson, MinMeanCycle,
    MinRatioCycle, Yen,
};
use campion_pbqp::Instance;
use campion_pbqp::formats::{cfn, pbqp, wcsp};
use campion_pbqp::proof::write_opb;
use campion_pbqp::runner::{BruteForce, Exact, Heuristic, ProvedExact};
use campion_project_scheduling::runner::{Cpm, Stn, StnCertificate};
use campion_runner::{Adapter, CostValue, RunRecord, read, run};
use campion_stable_matching::optimal::Objective;
use campion_stable_matching::runner::{GaleShapley, Irving, Optimal};
use clap::error::ErrorKind;
use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum};
use serde::{Serialize, Serializer};

const ERROR_EXIT: u8 = 1;
const INFEASIBLE_EXIT: u8 = 3;
const UNKNOWN_EXIT: u8 = 4;

const EXIT_CODES: &str = "\
Exit codes:
  0  A solution was found
  1  The instance could not be read or solved
  2  The command line is invalid
  3  The instance is infeasible
  4  The solver stopped without a solution or a proof";

#[derive(Parser)]
#[command(name = "campion", version, about = "Run Campion's solvers on instance files")]
struct Cli {
    #[command(subcommand)]
    family: Family,
}

#[derive(Subcommand)]
enum Family {
    /// Partitioned Boolean Quadratic Programming
    Pbqp {
        #[command(subcommand)]
        command: PbqpCommand,
    },
    /// Graph algorithms
    Graph {
        #[command(subcommand)]
        command: GraphCommand,
    },
    /// Shortest paths and minimum mean and ratio cycles
    PathSearch {
        #[command(subcommand)]
        command: PathSearchCommand,
    },
    /// Network analysis
    Network {
        #[command(subcommand)]
        command: NetworkCommand,
    },
    /// Maximum clique, maximum independent set and minimum vertex cover
    Clique {
        #[command(subcommand)]
        command: CliqueCommand,
    },
    /// Minimum-cost flow
    Flow {
        #[command(subcommand)]
        command: FlowCommand,
    },
    /// Project scheduling
    Project {
        #[command(subcommand)]
        command: ProjectCommand,
    },
    /// Single- and parallel-machine scheduling
    Machine {
        #[command(subcommand)]
        command: MachineCommand,
    },
    /// Stable matching under preferences
    StableMatching {
        #[command(subcommand)]
        command: StableMatchingCommand,
    },
    /// Clustering of points
    Clustering {
        #[command(subcommand)]
        command: ClusteringCommand,
    },
}

#[derive(Subcommand)]
enum PbqpCommand {
    /// Solve an instance with the chosen algorithm
    #[command(after_help = EXIT_CODES)]
    Solve(SolveArgs),
    /// Write an instance in another format, so that other solvers can read it
    Convert(ConvertArgs),
}

#[derive(Subcommand)]
enum GraphCommand {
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
    /// Decide whether a graph is chordal, and find a perfect elimination order and a
    /// maximum clique if it is
    #[command(after_help = EXIT_CODES)]
    Chordal(UnweightedArgs),
    /// Build a tree decomposition from a greedy elimination order, with the degeneracy as
    /// a lower bound on the treewidth
    #[command(after_help = EXIT_CODES)]
    TreeDecomposition(TreeDecompositionArgs),
}

#[derive(Subcommand)]
enum PathSearchCommand {
    /// Find shortest paths from a source to every node
    #[command(after_help = EXIT_CODES)]
    ShortestPaths(ShortestPathsArgs),
    /// Find shortest or longest paths from a source in a graph with no cycle
    #[command(after_help = EXIT_CODES)]
    DagPaths(DagPathsArgs),
    /// Find shortest paths between every pair of nodes
    #[command(after_help = EXIT_CODES)]
    AllPairs(AllPairsArgs),
    /// Find a shortest path between two nodes through a contraction hierarchy
    #[command(after_help = EXIT_CODES)]
    Hierarchy(HierarchyArgs),
    /// Find a shortest path between two nodes by bidirectional Dijkstra or A* search
    #[command(after_help = EXIT_CODES)]
    PointToPoint(PointToPointArgs),
    /// Find the k shortest simple paths between two nodes by Yen's algorithm
    #[command(after_help = EXIT_CODES)]
    Yen(YenArgs),
    /// Find a cycle of least mean weight, recorded to six decimal digits
    #[command(after_help = EXIT_CODES)]
    MinMeanCycle(MinMeanCycleArgs),
    /// Find a cycle of least weight over transit time, recorded to six decimal digits
    #[command(after_help = EXIT_CODES)]
    MinRatioCycle(MinRatioCycleArgs),
}

#[derive(Subcommand)]
enum NetworkCommand {
    /// Find the diameter, the largest distance between two nodes, of a connected graph by
    /// iFUB, with two nodes that far apart, counted from zero. A distance counts edges,
    /// ignoring self-loops and counting parallel edges once
    #[command(after_help = EXIT_CODES)]
    Diameter(GraphFileArgs),
    /// Find each node's PageRank score by power iteration, with the residual that bounds
    /// the scores' error. The cost is the iteration count, and the status is feasible if
    /// the iteration limit stopped the scores before they converged. Every link counts,
    /// self-loops and parallel edges included
    #[command(after_help = EXIT_CODES)]
    Pagerank(PageRankArgs),
}

#[derive(Subcommand)]
enum FlowCommand {
    /// Find a minimum-cost flow, or report the network infeasible. An unbounded network
    /// is an error
    #[command(after_help = EXIT_CODES)]
    MinCost(MinCostArgs),
    /// Find a shortest closed walk over every edge of a graph or digraph, or report its
    /// edges not all connected
    #[command(after_help = EXIT_CODES)]
    ChinesePostman(ChinesePostmanArgs),
}

#[derive(Subcommand)]
enum StableMatchingCommand {
    /// Find the proposer-optimal stable matching of a marriage or hospitals/residents
    /// instance by Gale-Shapley
    #[command(after_help = EXIT_CODES)]
    TwoSided(TwoSidedArgs),
    /// Find a stable matching of a roommates instance by Irving's algorithm, or show
    /// that none exists
    #[command(after_help = EXIT_CODES)]
    Roommates(RoommatesArgs),
    /// Find an egalitarian stable marriage, or with `--weighted` one of least total
    /// weight, from the rotation poset by a minimum cut
    #[command(after_help = EXIT_CODES)]
    Optimal(OptimalArgs),
}

#[derive(Subcommand)]
enum ClusteringCommand {
    /// Split points into k clusters of least partition SSE, the sum of squared distances
    /// from each point to the mean of its cluster
    #[command(after_help = EXIT_CODES)]
    Kmeans(KMeansArgs),
}

#[derive(Subcommand)]
enum ProjectCommand {
    /// Find the project duration and earliest starts by the critical path method, which
    /// ignores resources. A cyclic lag network is an error, and a deadline below the
    /// duration makes the project infeasible
    #[command(after_help = EXIT_CODES)]
    Cpm(CpmArgs),
    /// Decide whether the minimum and maximum lags of a simple temporal network admit a
    /// schedule, ignoring resources. The cost is the sum of the earliest starts. A cycle of
    /// lags with a positive total, or a deadline below the earliest duration, makes the
    /// project infeasible
    #[command(after_help = EXIT_CODES)]
    Stn(StnArgs),
}

#[derive(Subcommand)]
enum MachineCommand {
    /// Solve the instance's problem with the chosen algorithm. Each rule refuses an
    /// instance outside the α|β|γ class it solves
    #[command(after_help = EXIT_CODES)]
    Solve(MachineSolveArgs),
}

#[derive(Subcommand)]
enum CliqueCommand {
    /// Solve a problem on a graph with the chosen algorithm
    #[command(after_help = EXIT_CODES)]
    Solve(CliqueSolveArgs),
}

#[derive(Args)]
struct SolveArgs {
    /// The instance file (`.pbqp`, `.pbqpgraph`, pbqp-papa `.json`, `.wcsp`,
    /// `.cfn`, `.uai` or QAPLIB `.dat`), which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// The algorithm to run, by default `dfs-bab-wdeg-edac`: depth-first
    /// branch and bound with dom/wdeg ordering and EDAC. The branch-and-bound
    /// solvers, of which `dfs-bab-wdeg-edac-alt` also propagates the root in
    /// the reverse DAC order, the `-rii` ones also run RII during search,
    /// `dfs-bab-wdeg-edac-dee` adds restricted dead-end elimination and
    /// `dfs-bab-wdeg-edac-dee-sns` soft neighbourhood substitutability at
    /// the root, neither of which writes proofs,
    /// `hbfs-wdeg-edac` searches hybrid best-first and
    /// `dfs-bab-wdeg-edac-luby` restarts on the Luby schedule, and brute force
    /// prove optimality, and the RN heuristics find a solution fast without
    /// proving it optimal
    #[arg(long, value_enum, default_value_t = PbqpAlgorithm::DfsBabWdegEdac)]
    algorithm: PbqpAlgorithm,

    /// Stop the solve after this many seconds, with the best solution found
    #[arg(long, value_name = "SECONDS", value_parser = parse_seconds)]
    time_limit: Option<Duration>,

    /// Write the OPB model that the proof refers to, with `--proof`
    #[arg(long, value_name = "PATH", requires = "proof")]
    opb: Option<PathBuf>,

    /// Write a VeriPB proof of the result's bounds, with `--opb`. The proof
    /// logs every solution found and the search. A finished solve proves its
    /// result; a stopped one proves the root's lower bound, or under
    /// `hbfs-wdeg-edac` the lower bound it reports. Only the branch-and-bound
    /// algorithms write proofs.
    /// Both files are removed if the solve fails
    #[arg(long, value_name = "PATH", requires = "opb")]
    proof: Option<PathBuf>,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

/// Parses a positive, finite number of seconds.
fn parse_seconds(text: &str) -> Result<Duration, String> {
    let seconds: f64 = text
        .parse()
        .map_err(|_| format!("'{text}' is not a number of seconds"))?;
    if !(seconds.is_finite() && seconds > 0.0) {
        return Err(format!("'{text}' is not a positive number of seconds"));
    }
    Duration::try_from_secs_f64(seconds).map_err(|error| error.to_string())
}

#[derive(Args)]
struct ConvertArgs {
    /// The instance file, in any format that `solve` reads
    instance: PathBuf,

    /// The file to write. Its extension chooses the format: `.cfn`, `.wcsp`,
    /// `.pbqp`, or `.opb` for the local-polytope encoding that VeriPB reads.
    /// Nothing is written if the format cannot hold the instance: `.wcsp`
    /// holds only non-negative integer costs, with no decimal scale
    output: PathBuf,
}

#[derive(Args)]
struct SpanningForestArgs {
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
struct BipartiteMatchingArgs {
    /// The DIMACS `p edge` file, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct MatchingArgs {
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
struct AssignmentArgs {
    /// The DIMACS `p asn` file, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct MaxFlowArgs {
    /// The DIMACS `p max` file, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct GlobalMinCutArgs {
    /// The DIMACS `p edge` file, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct CutTreeArgs {
    /// The DIMACS `p edge` file, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct SccArgs {
    /// The DIMACS `p sp` file, which may be compressed as `.gz`, `.xz` or `.zst`. Its
    /// weights are ignored
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

/// The arguments of a command that reads a graph and ignores its weights.
#[derive(Args)]
struct UnweightedArgs {
    /// The DIMACS `p edge` file, which may be compressed as `.gz`, `.xz` or `.zst`. Its
    /// weights are ignored
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct GraphFileArgs {
    /// The graph file, which may be compressed as `.gz`, `.xz` or `.zst`. A `p` line
    /// makes it DIMACS `p edge` and a `%%MatrixMarket` banner Matrix Market. Otherwise
    /// the extension decides: `.txt`, `.edges`, `.el` and `.tsv` are edge lists,
    /// `.graph` and `.metis` METIS and `.mtx` Matrix Market. Its weights are ignored
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct PageRankArgs {
    /// The graph file, which may be compressed as `.gz`, `.xz` or `.zst`. A DIMACS `p sp`
    /// file is a digraph. Any other file is a graph, whose edges link both ways, and its
    /// layout is decided as for `campion network diameter`: another `p` line makes it
    /// DIMACS `p edge`, a `%%MatrixMarket` banner Matrix Market, and otherwise the
    /// extension decides. Its weights are ignored
    instance: PathBuf,

    /// The probability of following a link rather than jumping, strictly between 0 and 1
    #[arg(long, default_value_t = 0.85)]
    alpha: f64,

    /// Where a node without out-links sends its score: along the personalisation, as
    /// NetworkX does, or uniformly to every node
    #[arg(long, value_enum, default_value_t = DanglingPolicy::Personalisation)]
    dangling: DanglingPolicy,

    /// Jump only to these nodes, numbered from one, with equal shares. An edge list's
    /// nodes are its ids in ascending order. The default jumps to every node
    #[arg(long, value_name = "NODES", value_delimiter = ',', value_parser = clap::value_parser!(u32).range(1..))]
    personalise: Vec<u32>,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Clone, Copy, ValueEnum)]
enum DanglingPolicy {
    Personalisation,
    Uniform,
}

#[derive(Args)]
struct ColouringArgs {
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
struct TreeDecompositionArgs {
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
struct ArborescenceArgs {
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
struct StatisticsArgs {
    /// The DIMACS `p edge` file, which may be compressed as `.gz`, `.xz` or `.zst`. Its
    /// weights are ignored
    instance: PathBuf,

    /// Print the values as JSON instead of a summary. This is not a run record
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct ShortestPathsArgs {
    /// The DIMACS `p sp` file, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// The source, numbered from one as in the file
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..))]
    source: u32,

    /// The algorithm to run. Dijkstra refuses negative weights, which Bellman-Ford takes
    #[arg(long, value_enum, default_value_t = PathAlgorithm::Dijkstra)]
    algorithm: PathAlgorithm,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct DagPathsArgs {
    /// The DIMACS `p sp` file, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// The source, numbered from one as in the file
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..))]
    source: u32,

    /// Find longest paths rather than shortest. A node the source cannot reach shows `inf`
    #[arg(long)]
    longest: bool,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct AllPairsArgs {
    /// The DIMACS `p sp` file, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// The algorithm to run. Johnson suits sparse graphs and Floyd-Warshall dense ones
    #[arg(long, value_enum, default_value_t = AllPairsAlgorithm::Johnson)]
    algorithm: AllPairsAlgorithm,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct HierarchyArgs {
    /// The DIMACS `p sp` file, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// The source, numbered from one as in the file
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..))]
    source: u32,

    /// The target, numbered from one as in the file. The default is the last node
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
    target: Option<u32>,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct PointToPointArgs {
    /// The DIMACS `p sp` file, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// The source, numbered from one as in the file
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..))]
    source: u32,

    /// The target, numbered from one as in the file. The default is the last node
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
    target: Option<u32>,

    /// The algorithm to run. A* takes the zero heuristic, so it is Dijkstra's algorithm
    /// stopped at the target
    #[arg(long, value_enum, default_value_t = PointToPointAlgorithm::Bidirectional)]
    algorithm: PointToPointAlgorithm,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct YenArgs {
    /// The DIMACS `p sp` file, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// The source, numbered from one as in the file
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..))]
    source: u32,

    /// The target, numbered from one as in the file. The default is the last node
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
    target: Option<u32>,

    /// How many paths to find, at least one. Fewer simple paths give them all
    #[arg(
        short,
        long,
        default_value_t = Yen::DEFAULT_K,
        value_parser = clap::builder::RangedU64ValueParser::<usize>::new().range(1..)
    )]
    k: usize,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct MinMeanCycleArgs {
    /// The DIMACS `p sp` file, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct MinRatioCycleArgs {
    /// The `p ratio` file, a weight and a transit time per arc, which may be compressed as
    /// `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct MinCostArgs {
    /// The DIMACS `p min` file, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// The algorithm to run, both of which find the same optimal cost. Successive shortest
    /// paths suits networks that need few paths, and network simplex small and dense ones
    #[arg(long, value_enum, default_value_t = FlowAlgorithm::Ssp)]
    algorithm: FlowAlgorithm,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct ChinesePostmanArgs {
    /// A DIMACS `p edge` file for a graph or `p sp` file for a digraph, which may be
    /// compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct TwoSidedArgs {
    /// The `marriage` or `hospitals` file in Campion's stable matching format, which may
    /// be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct RoommatesArgs {
    /// The `roommates` file in Campion's stable matching format, which may be compressed
    /// as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct OptimalArgs {
    /// The `marriage` file in Campion's stable matching format, which may be compressed
    /// as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// Minimise the total weight of the pairs, from the file's weight lines, instead of
    /// the sum of ranks
    #[arg(long)]
    weighted: bool,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct CpmArgs {
    /// The native project file, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct MachineSolveArgs {
    /// The native machine-scheduling file, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// The algorithm to run. Smith's rule solves 1||sum wjCj, the EDD rule 1||Lmax,
    /// Moore-Hodgson 1||sum Uj and the Lawler-Moore dynamic program 1||sum wjUj. The
    /// dynamic program refuses an instance whose table would have more than 2^26 cells.
    /// Brute force tries every job order and machine assignment of a non-preemptive
    /// instance of any class, so it takes small instances only
    #[arg(long, value_enum)]
    algorithm: MachineAlgorithm,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Clone, Copy, ValueEnum)]
enum MachineAlgorithm {
    Smith,
    Edd,
    MooreHodgson,
    LawlerMoore,
    BruteForce,
}

#[derive(Args)]
struct StnArgs {
    /// The native project file, or an RCPSP/max file in the ProGen/max layout if it ends in
    /// `.sch`. Either may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// Find the minimal network too: the tightest lag that the network implies from each
    /// activity to each other, `-inf` where none
    #[arg(long)]
    minimal_network: bool,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct KMeansArgs {
    /// The points file, one point per line with its coordinates separated by spaces or
    /// tabs, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// The number of clusters
    #[arg(short = 'k', long)]
    clusters: NonZeroUsize,

    /// The algorithm to run. Lloyd finds a local optimum. Hamerly finds the same one
    /// with fewer distance computations. Minibatch trains on random batches of points,
    /// then labels every point with its nearest trained centroid. Kmeans-1d proves the optimum of points in one
    /// dimension by dynamic programming.
    #[cfg_attr(
        feature = "clustering-experimental",
        doc = "E-means, which is experimental, trains on shuffled batches for a budget of epochs,"
    )]
    #[cfg_attr(
        feature = "clustering-experimental",
        doc = "then labels every point with its nearest final centroid."
    )]
    /// Brute force tries every partition and proves the optimum, so it takes at most 12
    /// points
    #[arg(long, value_enum, default_value_t = KMeansAlgorithm::Lloyd)]
    algorithm: KMeansAlgorithm,

    /// The seed of the seeding and of any other random choices, by default 0
    #[arg(long)]
    seed: Option<u64>,

    /// How the seeded algorithms choose their initial centres: `uniform`, `k-means++` or
    /// `greedy-k-means++`, which is the default
    #[cfg_attr(
        feature = "clustering-experimental",
        doc = "except for e-means, which uses `uniform`"
    )]
    #[arg(long, value_name = "NAME")]
    seeding: Option<Seeding>,

    /// The most iterations Lloyd or Hamerly runs, by default 300, or the most batches
    /// Minibatch trains on, by default 100
    #[arg(long, value_name = "COUNT")]
    max_iterations: Option<NonZeroU32>,

    /// The points in each of Minibatch's batches, drawn with replacement, by default 1024
    #[cfg_attr(
        feature = "clustering-experimental",
        arg(
            help = "The points in each batch of Minibatch, drawn with replacement, by default 1024, \
                    or of e-means, by default from its scaling law"
        )
    )]
    #[arg(long, value_name = "COUNT")]
    batch_size: Option<NonZeroUsize>,

    /// The training budget of e-means in passes over the points, above zero and possibly
    /// fractional, such as 2.5. E-means needs it
    #[cfg(feature = "clustering-experimental")]
    #[arg(long, value_parser = parse_epochs)]
    epochs: Option<Epochs>,

    /// The step of e-means's first batch, in (0, 1], by default from its scaling law
    #[cfg(feature = "clustering-experimental")]
    #[arg(long, value_name = "STEP", value_parser = parse_peak_step)]
    peak_step: Option<PeakStep>,

    /// Stop the solve after this many seconds, with the best solution found
    #[arg(long, value_name = "SECONDS", value_parser = parse_seconds)]
    time_limit: Option<Duration>,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Clone, Copy, ValueEnum)]
enum KMeansAlgorithm {
    Lloyd,
    Hamerly,
    #[value(name = "minibatch")]
    MiniBatch,
    #[value(name = "kmeans-1d")]
    KMeans1d,
    BruteForce,
    #[cfg(feature = "clustering-experimental")]
    #[value(name = "e-means")]
    EMeans,
}

#[derive(Args)]
struct CliqueSolveArgs {
    /// The graph file, which may be compressed as `.gz`, `.xz` or `.zst`. A `p edge` or
    /// `p col` line makes it DIMACS and a `p td` or `p tw` line PACE `.gr`, whatever the
    /// extension. Files without a `p` line are read as `campion graph tree-decomposition`
    /// reads them. Its costs are ignored
    instance: PathBuf,

    /// The problem to solve
    #[arg(long, value_enum, default_value_t = CliqueProblem::MaxClique)]
    problem: CliqueProblem,

    /// The algorithm to run. Brute force tries every set of nodes, so it takes graphs of
    /// at most 32 nodes. Branch and bound solves max-clique directly. For the other two
    /// problems it first reduces the graph with degree rules and the Nemhauser-Trotter
    /// kernel, then solves each remaining component, of at most 2048 nodes, as max-clique
    /// on its complement
    #[arg(long, value_enum, default_value_t = CliqueAlgorithm::BruteForce)]
    algorithm: CliqueAlgorithm,

    /// Stop the solve after this many seconds, with the best solution found
    #[arg(long, value_name = "SECONDS", value_parser = parse_seconds)]
    time_limit: Option<Duration>,

    /// Write the OPB model that the proof refers to, with `--proof`. Node v of the file
    /// is the variable `x{v-1}`, and the objective is minus the clique size
    #[arg(long, value_name = "PATH", requires = "proof")]
    opb: Option<PathBuf>,

    /// Write a VeriPB proof of the result, with `--opb`. A clique of size k appears as
    /// the objective value -k. A finished solve proves it optimal, concluding
    /// `BOUNDS -k : id -k`; a stopped one proves only the bounds -n and -k for a graph of
    /// n nodes. Only branch-and-bound on max-clique writes proofs.
    /// Both files are removed if the solve fails
    #[arg(long, value_name = "PATH", requires = "opb")]
    proof: Option<PathBuf>,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Clone, Copy, ValueEnum)]
enum FlowAlgorithm {
    Ssp,
    NetworkSimplex,
}

#[derive(Clone, Copy, ValueEnum)]
enum CliqueProblem {
    MaxClique,
    MaxIndependentSet,
    MinVertexCover,
}

#[derive(Clone, Copy, ValueEnum)]
enum CliqueAlgorithm {
    BruteForce,
    BranchAndBound,
}

#[derive(Clone, Copy, ValueEnum)]
enum PbqpAlgorithm {
    BruteForce,
    RnLlvm,
    RnEarlyLlvm,
    RnEarlyRatio,
    DfsBab,
    DfsBabWdegEdac,
    DfsBabRii,
    DfsBabWdegEdacRii,
    HbfsWdegEdac,
    DfsBabWdegEdacLuby,
    DfsBabWdegEdacAlt,
    DfsBabWdegEdacDee,
    DfsBabWdegEdacDeeSns,
}

#[derive(Clone, Copy, ValueEnum)]
enum AllPairsAlgorithm {
    Johnson,
    FloydWarshall,
}

#[derive(Clone, Copy, ValueEnum)]
enum PointToPointAlgorithm {
    Bidirectional,
    Astar,
}

#[derive(Clone, Copy, ValueEnum)]
enum PathAlgorithm {
    Dijkstra,
    BellmanFord,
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
enum SpanningAlgorithm {
    Kruskal,
    FilterKruskal,
    Prim,
}

fn main() -> ExitCode {
    match Cli::parse().family {
        Family::Pbqp {
            command: PbqpCommand::Solve(args),
        } => solve_pbqp(&args),
        Family::Pbqp {
            command: PbqpCommand::Convert(args),
        } => match convert(&args.instance, &args.output) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::from(ERROR_EXIT)
            }
        },
        Family::Graph {
            command: GraphCommand::SpanningForest(args),
        } => match args.algorithm {
            SpanningAlgorithm::Kruskal => solve(&Kruskal, &args.instance, args.json),
            SpanningAlgorithm::FilterKruskal => solve(&FilterKruskal, &args.instance, args.json),
            SpanningAlgorithm::Prim => solve(&Prim, &args.instance, args.json),
        },
        Family::Graph {
            command: GraphCommand::BipartiteMatching(args),
        } => solve(&HopcroftKarp, &args.instance, args.json),
        Family::Graph {
            command: GraphCommand::Matching(args),
        } => match (args.weighted, args.max_cardinality, args.perfect) {
            (false, ..) => solve(&Edmonds, &args.instance, args.json),
            (true, false, false) => solve(&WeightedBlossom::MaximumWeight, &args.instance, args.json),
            (true, true, _) => solve(&WeightedBlossom::MaximumCardinality, &args.instance, args.json),
            (true, _, true) => solve(&WeightedBlossom::MinimumPerfect, &args.instance, args.json),
        },
        Family::Graph {
            command: GraphCommand::Assignment(args),
        } => solve(&ShortestAugmentingPath, &args.instance, args.json),
        Family::Graph {
            command: GraphCommand::MaxFlow(args),
        } => solve(&Dinic, &args.instance, args.json),
        Family::Graph {
            command: GraphCommand::GlobalMinCut(args),
        } => solve(&StoerWagner, &args.instance, args.json),
        Family::Graph {
            command: GraphCommand::CutTree(args),
        } => solve(&Gusfield, &args.instance, args.json),
        Family::Graph {
            command: GraphCommand::Scc(args),
        } => solve(&Tarjan, &args.instance, args.json),
        Family::Graph {
            command: GraphCommand::Arborescence(args),
        } => {
            let adapter = MinimumArborescence {
                root: NodeId::new(args.root - 1),
            };
            solve(&adapter, &args.instance, args.json)
        }
        Family::Graph {
            command: GraphCommand::Statistics(args),
        } => match graph_statistics(&args.instance) {
            Ok(statistics) => {
                print_statistics(&statistics, args.json);
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::from(ERROR_EXIT)
            }
        },
        Family::Graph {
            command: GraphCommand::Degeneracy(args),
        } => solve(&BatageljZaversnik, &args.instance, args.json),
        Family::Graph {
            command: GraphCommand::Colouring(args),
        } => {
            let heuristic = match args.algorithm {
                ColouringAlgorithm::Dsatur => GreedyColouring::Dsatur,
                ColouringAlgorithm::LargestFirst => GreedyColouring::LargestFirst,
                ColouringAlgorithm::SmallestLast => GreedyColouring::SmallestLast,
                ColouringAlgorithm::Rlf => GreedyColouring::Rlf,
            };
            solve(&heuristic, &args.instance, args.json)
        }
        Family::Graph {
            command: GraphCommand::Triangles(args),
        } => solve(&EdgeIterator, &args.instance, args.json),
        Family::Graph {
            command: GraphCommand::KTruss(args),
        } => solve(&WangCheng, &args.instance, args.json),
        Family::Graph {
            command: GraphCommand::Chordal(args),
        } => solve(&MaximumCardinalitySearch, &args.instance, args.json),
        Family::Graph {
            command: GraphCommand::TreeDecomposition(args),
        } => {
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
        Family::PathSearch {
            command: PathSearchCommand::ShortestPaths(args),
        } => {
            let source = NodeId::new(args.source - 1);
            match args.algorithm {
                PathAlgorithm::Dijkstra => solve(&Dijkstra { source }, &args.instance, args.json),
                PathAlgorithm::BellmanFord => solve(&BellmanFord { source }, &args.instance, args.json),
            }
        }
        Family::PathSearch {
            command: PathSearchCommand::DagPaths(args),
        } => {
            let adapter = DagPaths {
                source: NodeId::new(args.source - 1),
                longest: args.longest,
            };
            solve(&adapter, &args.instance, args.json)
        }
        Family::PathSearch {
            command: PathSearchCommand::AllPairs(args),
        } => match args.algorithm {
            AllPairsAlgorithm::Johnson => solve(&Johnson, &args.instance, args.json),
            AllPairsAlgorithm::FloydWarshall => solve(&FloydWarshall, &args.instance, args.json),
        },
        Family::PathSearch {
            command: PathSearchCommand::Hierarchy(args),
        } => {
            let adapter = ContractionHierarchy {
                source: NodeId::new(args.source - 1),
                target: args.target.map(|target| NodeId::new(target - 1)),
            };
            solve(&adapter, &args.instance, args.json)
        }
        Family::PathSearch {
            command: PathSearchCommand::PointToPoint(args),
        } => {
            let source = NodeId::new(args.source - 1);
            let target = args.target.map(|target| NodeId::new(target - 1));
            match args.algorithm {
                PointToPointAlgorithm::Bidirectional => {
                    solve(&Bidirectional { source, target }, &args.instance, args.json)
                }
                PointToPointAlgorithm::Astar => solve(&AStar { source, target }, &args.instance, args.json),
            }
        }
        Family::PathSearch {
            command: PathSearchCommand::Yen(args),
        } => {
            let yen = Yen {
                source: NodeId::new(args.source - 1),
                target: args.target.map(|target| NodeId::new(target - 1)),
                k: args.k,
            };
            solve(&yen, &args.instance, args.json)
        }
        Family::PathSearch {
            command: PathSearchCommand::MinMeanCycle(args),
        } => solve(&MinMeanCycle, &args.instance, args.json),
        Family::PathSearch {
            command: PathSearchCommand::MinRatioCycle(args),
        } => solve(&MinRatioCycle, &args.instance, args.json),
        Family::Network {
            command: NetworkCommand::Diameter(args),
        } => solve(&Ifub, &args.instance, args.json),
        Family::Network {
            command: NetworkCommand::Pagerank(args),
        } => {
            let adapter = PowerIteration {
                alpha: args.alpha,
                dangling: match args.dangling {
                    DanglingPolicy::Personalisation => Dangling::Personalisation,
                    DanglingPolicy::Uniform => Dangling::Uniform,
                },
                personalised: args.personalise.iter().map(|&node| NodeId::new(node - 1)).collect(),
            };
            solve(&adapter, &args.instance, args.json)
        }
        Family::Clique {
            command: CliqueCommand::Solve(args),
        } => solve_clique(&args),
        Family::Flow {
            command: FlowCommand::MinCost(args),
        } => match args.algorithm {
            FlowAlgorithm::Ssp => solve(&Ssp, &args.instance, args.json),
            FlowAlgorithm::NetworkSimplex => solve(&NetworkSimplex, &args.instance, args.json),
        },
        Family::Flow {
            command: FlowCommand::ChinesePostman(args),
        } => solve(&ChinesePostman, &args.instance, args.json),
        Family::Project {
            command: ProjectCommand::Cpm(args),
        } => solve(&Cpm, &args.instance, args.json),
        Family::Project {
            command: ProjectCommand::Stn(args),
        } => solve(
            &Stn {
                minimal_network: args.minimal_network,
            },
            &args.instance,
            args.json,
        ),
        Family::Machine {
            command: MachineCommand::Solve(args),
        } => match args.algorithm {
            MachineAlgorithm::Smith => solve(&Smith, &args.instance, args.json),
            MachineAlgorithm::Edd => solve(&Edd, &args.instance, args.json),
            MachineAlgorithm::MooreHodgson => solve(&MooreHodgson, &args.instance, args.json),
            MachineAlgorithm::LawlerMoore => solve(&LawlerMoore, &args.instance, args.json),
            MachineAlgorithm::BruteForce => solve(&MachineBruteForce, &args.instance, args.json),
        },
        Family::StableMatching {
            command: StableMatchingCommand::TwoSided(args),
        } => solve(&GaleShapley, &args.instance, args.json),
        Family::StableMatching {
            command: StableMatchingCommand::Roommates(args),
        } => solve(&Irving, &args.instance, args.json),
        Family::StableMatching {
            command: StableMatchingCommand::Optimal(args),
        } => {
            let objective = if args.weighted {
                Objective::Weight
            } else {
                Objective::Egalitarian
            };
            solve(&Optimal { objective }, &args.instance, args.json)
        }
        Family::Clustering {
            command: ClusteringCommand::Kmeans(args),
        } => solve_kmeans(&args),
    }
}

fn solve_kmeans(args: &KMeansArgs) -> ExitCode {
    let limits = Limits {
        time: args.time_limit,
        ..Limits::default()
    };
    let clusters = args.clusters.get();
    if args.batch_size.is_some() && !takes_batch_size(args.algorithm) {
        Cli::command()
            .error(ErrorKind::ArgumentConflict, BATCH_SIZE_CONFLICT)
            .exit();
    }
    #[cfg(feature = "clustering-experimental")]
    refuse_e_means_options(args);
    let defaults = lloyd::Options::default();
    let options = lloyd::Options {
        seeding: args.seeding.unwrap_or(defaults.seeding),
        seed: args.seed.unwrap_or(defaults.seed),
        max_iterations: args.max_iterations.or(defaults.max_iterations),
    };
    match args.algorithm {
        KMeansAlgorithm::Lloyd => solve_with_limits(&Lloyd { clusters, options }, &args.instance, limits, args.json),
        KMeansAlgorithm::Hamerly => {
            solve_with_limits(&Hamerly { clusters, options }, &args.instance, limits, args.json)
        }
        KMeansAlgorithm::MiniBatch => {
            let options = minibatch_options(args);
            solve_with_limits(&MiniBatch { clusters, options }, &args.instance, limits, args.json)
        }
        KMeansAlgorithm::KMeans1d => {
            refuse_iteration_options(args);
            solve_with_limits(&KMeans1d { clusters }, &args.instance, limits, args.json)
        }
        KMeansAlgorithm::BruteForce => {
            refuse_iteration_options(args);
            solve_with_limits(&KMeansBruteForce { clusters }, &args.instance, limits, args.json)
        }
        #[cfg(feature = "clustering-experimental")]
        KMeansAlgorithm::EMeans => {
            let options = e_means_options(args);
            solve_with_limits(&EMeans { clusters, options }, &args.instance, limits, args.json)
        }
    }
}

#[cfg(not(feature = "clustering-experimental"))]
const BATCH_SIZE_CONFLICT: &str = "--batch-size applies only to minibatch";
#[cfg(feature = "clustering-experimental")]
const BATCH_SIZE_CONFLICT: &str = "--batch-size applies only to minibatch and e-means";

#[cfg(not(feature = "clustering-experimental"))]
const ITERATION_OPTIONS_CONFLICT: &str =
    "--seed, --seeding and --max-iterations apply only to lloyd, hamerly and minibatch";
#[cfg(feature = "clustering-experimental")]
const ITERATION_OPTIONS_CONFLICT: &str =
    "--seed and --seeding apply only to lloyd, hamerly, minibatch and e-means, and --max-iterations to the first three";

/// Returns whether `algorithm` trains on batches of points, whose size `--batch-size`
/// sets.
fn takes_batch_size(algorithm: KMeansAlgorithm) -> bool {
    match algorithm {
        KMeansAlgorithm::MiniBatch => true,
        #[cfg(feature = "clustering-experimental")]
        KMeansAlgorithm::EMeans => true,
        KMeansAlgorithm::Lloyd | KMeansAlgorithm::Hamerly | KMeansAlgorithm::KMeans1d | KMeansAlgorithm::BruteForce => {
            false
        }
    }
}

/// Returns the options of mini-batch k-means that `args` give, with
/// [`minibatch::Options::default`] for any left out.
fn minibatch_options(args: &KMeansArgs) -> minibatch::Options {
    let defaults = minibatch::Options::default();
    minibatch::Options {
        seeding: args.seeding.unwrap_or(defaults.seeding),
        seed: args.seed.unwrap_or(defaults.seed),
        batch_size: args.batch_size.unwrap_or(defaults.batch_size),
        max_iterations: args.max_iterations.unwrap_or(defaults.max_iterations),
    }
}

/// Exits with a usage error if `args` give an option of the iterative algorithms, which
/// the exact ones do not take.
fn refuse_iteration_options(args: &KMeansArgs) {
    let has_iteration_option = args.seed.is_some() || args.seeding.is_some() || args.max_iterations.is_some();
    if has_iteration_option {
        Cli::command()
            .error(ErrorKind::ArgumentConflict, ITERATION_OPTIONS_CONFLICT)
            .exit();
    }
}

/// Returns the options of e-means that `args` give, with uniform seeding, as in the
/// reference code, and seed 0 for any left out, and the scaling laws for a batch size
/// or peak step left out. Exits with a usage error without `--epochs`, which has no
/// default, or with `--max-iterations`.
#[cfg(feature = "clustering-experimental")]
fn e_means_options(args: &KMeansArgs) -> e_means::Options {
    if args.max_iterations.is_some() {
        Cli::command()
            .error(
                ErrorKind::ArgumentConflict,
                "--max-iterations does not apply to e-means, whose training --epochs bounds",
            )
            .exit();
    }
    let Some(epochs) = args.epochs else {
        Cli::command()
            .error(ErrorKind::MissingRequiredArgument, "e-means needs --epochs")
            .exit()
    };
    e_means::Options {
        seeding: args.seeding.unwrap_or(Seeding::Uniform),
        seed: args.seed.unwrap_or(0),
        epochs,
        batch_size: args.batch_size.map(BatchSize::from),
        peak_step: args.peak_step,
    }
}

/// Exits with a usage error if `args` give an option of e-means for another algorithm.
#[cfg(feature = "clustering-experimental")]
fn refuse_e_means_options(args: &KMeansArgs) {
    let is_e_means = matches!(args.algorithm, KMeansAlgorithm::EMeans);
    if !is_e_means && (args.epochs.is_some() || args.peak_step.is_some()) {
        Cli::command()
            .error(
                ErrorKind::ArgumentConflict,
                "--epochs and --peak-step apply only to e-means",
            )
            .exit();
    }
}

/// Parses an epoch budget for e-means.
#[cfg(feature = "clustering-experimental")]
fn parse_epochs(text: &str) -> Result<Epochs, String> {
    Epochs::new(parse_number(text)?).map_err(|error| error.to_string())
}

/// Parses a peak step for e-means.
#[cfg(feature = "clustering-experimental")]
fn parse_peak_step(text: &str) -> Result<PeakStep, String> {
    PeakStep::new(parse_number(text)?).map_err(|error| error.to_string())
}

#[cfg(feature = "clustering-experimental")]
fn parse_number(text: &str) -> Result<f64, String> {
    text.parse().map_err(|_| format!("'{text}' is not a number"))
}

fn solve_clique(args: &CliqueSolveArgs) -> ExitCode {
    let limits = Limits {
        time: args.time_limit,
        ..Limits::default()
    };
    let problem = match args.problem {
        CliqueProblem::MaxClique => Problem::MaxClique,
        CliqueProblem::MaxIndependentSet => Problem::MaxIndependentSet,
        CliqueProblem::MinVertexCover => Problem::MinVertexCover,
    };
    let proof_files = args.opb.clone().zip(args.proof.clone());
    match (args.algorithm, problem) {
        (CliqueAlgorithm::BruteForce, _) if proof_files.is_some() => Cli::command()
            .error(ErrorKind::ArgumentConflict, "only branch-and-bound writes proofs")
            .exit(),
        (CliqueAlgorithm::BruteForce, problem) => {
            solve_with_limits(&CliqueBruteForce { problem }, &args.instance, limits, args.json)
        }
        (CliqueAlgorithm::BranchAndBound, Problem::MaxClique) => match proof_files {
            Some((opb, proof)) => solve_with_limits(&ProvedMaxClique { opb, proof }, &args.instance, limits, args.json),
            None => solve_with_limits(&MaxClique, &args.instance, limits, args.json),
        },
        (CliqueAlgorithm::BranchAndBound, _) if proof_files.is_some() => Cli::command()
            .error(ErrorKind::ArgumentConflict, "only max-clique writes proofs")
            .exit(),
        (CliqueAlgorithm::BranchAndBound, Problem::MaxIndependentSet) => {
            solve_with_limits(&MaxIndependentSet, &args.instance, limits, args.json)
        }
        (CliqueAlgorithm::BranchAndBound, Problem::MinVertexCover) => {
            solve_with_limits(&MinVertexCover, &args.instance, limits, args.json)
        }
    }
}

fn solve_pbqp(args: &SolveArgs) -> ExitCode {
    let limits = Limits {
        time: args.time_limit,
        ..Limits::default()
    };
    let (instance, json) = (&args.instance, args.json);
    if let (Some(opb), Some(proof)) = (&args.opb, &args.proof) {
        let exact = match args.algorithm {
            PbqpAlgorithm::DfsBab => Exact::<i64>::DFS_BAB,
            PbqpAlgorithm::DfsBabWdegEdac => Exact::<i64>::DFS_BAB_WDEG_EDAC,
            PbqpAlgorithm::DfsBabRii => Exact::<i64>::DFS_BAB_RII,
            PbqpAlgorithm::DfsBabWdegEdacRii => Exact::<i64>::DFS_BAB_WDEG_EDAC_RII,
            PbqpAlgorithm::HbfsWdegEdac => Exact::<i64>::HBFS_WDEG_EDAC,
            PbqpAlgorithm::DfsBabWdegEdacLuby => Exact::<i64>::DFS_BAB_WDEG_EDAC_LUBY,
            PbqpAlgorithm::DfsBabWdegEdacAlt => Exact::<i64>::DFS_BAB_WDEG_EDAC_ALT,
            // The solve refuses these with its typed error.
            PbqpAlgorithm::DfsBabWdegEdacDee => Exact::<i64>::DFS_BAB_WDEG_EDAC_DEE,
            PbqpAlgorithm::DfsBabWdegEdacDeeSns => Exact::<i64>::DFS_BAB_WDEG_EDAC_DEE_SNS,
            _ => Cli::command()
                .error(
                    ErrorKind::ArgumentConflict,
                    "only the branch-and-bound algorithms write proofs",
                )
                .exit(),
        };
        return solve_with_limits(&ProvedExact::new(exact, opb, proof), instance, limits, json);
    }
    match args.algorithm {
        PbqpAlgorithm::BruteForce => solve_with_limits(&BruteForce::<i64>::default(), instance, limits, json),
        PbqpAlgorithm::RnLlvm => solve_with_limits(&Heuristic::<i64>::RN_LLVM, instance, limits, json),
        PbqpAlgorithm::RnEarlyLlvm => solve_with_limits(&Heuristic::<i64>::RN_EARLY_LLVM, instance, limits, json),
        PbqpAlgorithm::RnEarlyRatio => solve_with_limits(&Heuristic::<i64>::RN_EARLY_RATIO, instance, limits, json),
        PbqpAlgorithm::DfsBab => solve_with_limits(&Exact::<i64>::DFS_BAB, instance, limits, json),
        PbqpAlgorithm::DfsBabWdegEdac => solve_with_limits(&Exact::<i64>::DFS_BAB_WDEG_EDAC, instance, limits, json),
        PbqpAlgorithm::DfsBabRii => solve_with_limits(&Exact::<i64>::DFS_BAB_RII, instance, limits, json),
        PbqpAlgorithm::DfsBabWdegEdacRii => {
            solve_with_limits(&Exact::<i64>::DFS_BAB_WDEG_EDAC_RII, instance, limits, json)
        }
        PbqpAlgorithm::HbfsWdegEdac => solve_with_limits(&Exact::<i64>::HBFS_WDEG_EDAC, instance, limits, json),
        PbqpAlgorithm::DfsBabWdegEdacLuby => {
            solve_with_limits(&Exact::<i64>::DFS_BAB_WDEG_EDAC_LUBY, instance, limits, json)
        }
        PbqpAlgorithm::DfsBabWdegEdacAlt => {
            solve_with_limits(&Exact::<i64>::DFS_BAB_WDEG_EDAC_ALT, instance, limits, json)
        }
        PbqpAlgorithm::DfsBabWdegEdacDee => {
            solve_with_limits(&Exact::<i64>::DFS_BAB_WDEG_EDAC_DEE, instance, limits, json)
        }
        PbqpAlgorithm::DfsBabWdegEdacDeeSns => {
            solve_with_limits(&Exact::<i64>::DFS_BAB_WDEG_EDAC_DEE_SNS, instance, limits, json)
        }
    }
}

fn solve<A>(adapter: &A, instance: &Path, json: bool) -> ExitCode
where
    A: Adapter,
    A::Assignment: Certificate,
{
    solve_with_limits(adapter, instance, Limits::default(), json)
}

fn solve_with_limits<A>(adapter: &A, instance: &Path, limits: Limits, json: bool) -> ExitCode
where
    A: Adapter,
    A::Assignment: Certificate,
{
    let record = match run(adapter, instance, limits) {
        Ok(record) => record,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::from(ERROR_EXIT);
        }
    };
    if json {
        let json = serde_json::to_string(&record).expect("a run record has only JSON-safe values");
        println!("{json}");
    } else {
        print_summary(&record);
    }
    exit_code(record.status)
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

/// Reads `instance` with `i64` costs, as `solve` does, and writes it to
/// `output` in the format of its extension.
fn convert(instance: &Path, output: &Path) -> Result<(), String> {
    // Every adapter of the family reads the same formats.
    let instance: Instance<i64> = read(&BruteForce::<i64>::default(), instance).map_err(|error| error.to_string())?;
    let mut bytes = Vec::new();
    let written = match output.extension().and_then(|extension| extension.to_str()) {
        Some("cfn") => cfn::write(&instance, &mut bytes).map_err(|error| error.to_string()),
        Some("wcsp") => wcsp::write(&instance, &mut bytes).map_err(|error| error.to_string()),
        Some("pbqp") => pbqp::write(&instance, &mut bytes).map_err(|error| error.to_string()),
        Some("opb") => write_opb(&instance, &mut bytes).map_err(|error| error.to_string()),
        _ => Err("the output must end in .cfn, .wcsp, .pbqp or .opb".to_owned()),
    };
    let cannot_write = |reason: String| format!("cannot write {}: {reason}", output.display());
    written.map_err(cannot_write)?;
    fs::write(output, bytes).map_err(|error| cannot_write(error.to_string()))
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

/// A certificate that the summary of a run can show.
trait Certificate {
    /// Returns the lines that follow the cost in a summary, without a final newline.
    fn summary(&self) -> String;
}

/// A list of values, such as one per node, on one `assignment` line.
impl<T: Display> Certificate for Vec<T> {
    fn summary(&self) -> String {
        format!("assignment: {}", spaced(self))
    }
}

/// The labels on one line and the centroids on another, separated by semicolons.
impl Certificate for KMeansCertificate {
    fn summary(&self) -> String {
        let centroids: Vec<String> = self.centroids.iter().map(|centroid| spaced(centroid)).collect();
        format!("labels: {}\ncentroids: {}", spaced(&self.labels), centroids.join("; "))
    }
}

/// The labels and centroids as for [`KMeansCertificate`], then the training batches and
/// rows on one line and the rows of the final assignment pass on another.
impl Certificate for MiniBatchCertificate {
    fn summary(&self) -> String {
        format!(
            "{}\ntraining: {} batches, {} rows\nfinal pass: {} rows",
            self.clustering.summary(),
            self.training.batches,
            self.training.rows,
            self.final_pass.rows
        )
    }
}

/// The labels and centroids as for [`KMeansCertificate`], then the training batches,
/// rows and epochs on one line and the rows of the final assignment pass on another.
#[cfg(feature = "clustering-experimental")]
impl Certificate for EMeansCertificate {
    fn summary(&self) -> String {
        format!(
            "{}\ntraining: {} batches, {} rows, {} epochs\nfinal pass: {} rows",
            self.clustering.summary(),
            self.training.batches,
            self.training.rows,
            self.training.epochs,
            self.final_pass.rows
        )
    }
}

/// The scores on one `scores` line, then the residual and the error bound it gives.
impl Certificate for PageRankCertificate {
    fn summary(&self) -> String {
        format!(
            "scores: {}\nresidual: {:e}\nerror bound: {:e}",
            spaced(&self.scores),
            self.residual,
            self.error_bound
        )
    }
}

/// The earliest starts on one `assignment` line, and the minimal network's rows on a
/// `minimal network` line, separated by semicolons, with `-inf` where no lag is implied.
impl Certificate for StnCertificate {
    fn summary(&self) -> String {
        let starts = format!("assignment: {}", spaced(&self.earliest_starts));
        let Some(network) = &self.minimal_network else {
            return starts;
        };
        let rows: Vec<String> = network
            .iter()
            .map(|row| {
                let lags: Vec<String> = row
                    .iter()
                    .map(|lag| lag.map_or_else(|| "-inf".to_owned(), |lag| lag.to_string()))
                    .collect();
                lags.join(" ")
            })
            .collect();
        format!("{starts}\nminimal network: {}", rows.join("; "))
    }
}

/// Joins the values with single spaces.
fn spaced<T: Display>(values: &[T]) -> String {
    let values: Vec<String> = values.iter().map(ToString::to_string).collect();
    values.join(" ")
}

fn print_summary<A: Certificate>(record: &RunRecord<A>) {
    println!("status: {:?}", record.status);
    if let Some(solution) = &record.solution {
        println!("cost: {}", real_cost(solution.cost, record.costs.digits));
        println!("{}", solution.certificate.summary());
    }
}

fn exit_code(status: Status) -> ExitCode {
    match status {
        Status::Optimal | Status::Feasible => ExitCode::SUCCESS,
        Status::Infeasible => ExitCode::from(INFEASIBLE_EXIT),
        Status::Unknown => ExitCode::from(UNKNOWN_EXIT),
    }
}

/// Returns the real value of a recorded cost. The decimal point is placed in
/// the text of an integer cost, because a float would round a large one.
fn real_cost(cost: CostValue, digits: u32) -> String {
    match cost {
        CostValue::Integer(cost) if digits > 0 => {
            let sign = if cost < 0 { "-" } else { "" };
            let digits = digits as usize;
            // One digit more than the fraction, so that the whole part is never empty.
            let magnitude = format!("{:0width$}", cost.unsigned_abs(), width = digits + 1);
            let (whole, fraction) = magnitude.split_at(magnitude.len() - digits);
            format!("{sign}{whole}.{fraction}")
        }
        CostValue::Integer(cost) => cost.to_string(),
        CostValue::Float(cost) => cost.to_string(),
        CostValue::Infinite => "inf".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_cost_moves_the_decimal_point_exactly() {
        assert_eq!(real_cost(CostValue::Integer(1_750_000), 6), "1.750000");
        assert_eq!(real_cost(CostValue::Integer(-25), 3), "-0.025");
        assert_eq!(real_cost(CostValue::Integer(42), 0), "42");
        assert_eq!(real_cost(CostValue::Integer(i64::MAX), 6), "9223372036854.775807");
        assert_eq!(real_cost(CostValue::Integer(i64::MIN), 6), "-9223372036854.775808");
    }
}
