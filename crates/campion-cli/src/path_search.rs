//! The `campion path-search` subcommands.

use std::path::PathBuf;
use std::process::ExitCode;

use campion_graph::NodeId;
use campion_path_search::runner::{
    AStar, BellmanFord, Bidirectional, ContractionHierarchy, DagPaths, Dijkstra, FloydWarshall, Johnson, MinMeanCycle,
    MinRatioCycle, Yen,
};
use clap::{Args, Subcommand, ValueEnum};

use crate::{EXIT_CODES, solve};

#[derive(Subcommand)]
pub(crate) enum Command {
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

/// Runs `command` and returns the exit code of its result.
pub(crate) fn run(command: Command) -> ExitCode {
    match command {
        Command::ShortestPaths(args) => {
            let source = NodeId::new(args.source - 1);
            match args.algorithm {
                PathAlgorithm::Dijkstra => solve(&Dijkstra { source }, &args.instance, args.json),
                PathAlgorithm::BellmanFord => solve(&BellmanFord { source }, &args.instance, args.json),
            }
        }
        Command::DagPaths(args) => {
            let adapter = DagPaths {
                source: NodeId::new(args.source - 1),
                longest: args.longest,
            };
            solve(&adapter, &args.instance, args.json)
        }
        Command::AllPairs(args) => match args.algorithm {
            AllPairsAlgorithm::Johnson => solve(&Johnson, &args.instance, args.json),
            AllPairsAlgorithm::FloydWarshall => solve(&FloydWarshall, &args.instance, args.json),
        },
        Command::Hierarchy(args) => {
            let adapter = ContractionHierarchy {
                source: NodeId::new(args.source - 1),
                target: args.target.map(|target| NodeId::new(target - 1)),
            };
            solve(&adapter, &args.instance, args.json)
        }
        Command::PointToPoint(args) => {
            let source = NodeId::new(args.source - 1);
            let target = args.target.map(|target| NodeId::new(target - 1));
            match args.algorithm {
                PointToPointAlgorithm::Bidirectional => {
                    solve(&Bidirectional { source, target }, &args.instance, args.json)
                }
                PointToPointAlgorithm::Astar => solve(&AStar { source, target }, &args.instance, args.json),
            }
        }
        Command::Yen(args) => {
            let yen = Yen {
                source: NodeId::new(args.source - 1),
                target: args.target.map(|target| NodeId::new(target - 1)),
                k: args.k,
            };
            solve(&yen, &args.instance, args.json)
        }
        Command::MinMeanCycle(args) => solve(&MinMeanCycle, &args.instance, args.json),
        Command::MinRatioCycle(args) => solve(&MinRatioCycle, &args.instance, args.json),
    }
}

#[derive(Args)]
pub(crate) struct ShortestPathsArgs {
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
pub(crate) struct DagPathsArgs {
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
pub(crate) struct AllPairsArgs {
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
pub(crate) struct HierarchyArgs {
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
pub(crate) struct PointToPointArgs {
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
pub(crate) struct YenArgs {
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
pub(crate) struct MinMeanCycleArgs {
    /// The DIMACS `p sp` file, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
pub(crate) struct MinRatioCycleArgs {
    /// The `p ratio` file, a weight and a transit time per arc, which may be compressed as
    /// `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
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
