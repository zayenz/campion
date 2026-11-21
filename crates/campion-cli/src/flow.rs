//! The `campion flow` subcommands.

use std::path::PathBuf;
use std::process::ExitCode;

use campion_flow::runner::{ChinesePostman, NetworkSimplex, Ssp};
use clap::{Args, Subcommand, ValueEnum};

use crate::{EXIT_CODES, solve};

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Find a minimum-cost flow, or report the network infeasible. An unbounded network
    /// is an error
    #[command(after_help = EXIT_CODES)]
    MinCost(MinCostArgs),
    /// Find a shortest closed walk over every edge of a graph or digraph, or report its
    /// edges not all connected
    #[command(after_help = EXIT_CODES)]
    ChinesePostman(ChinesePostmanArgs),
}

/// Runs `command` and returns the exit code of its result.
pub(crate) fn run(command: Command) -> ExitCode {
    match command {
        Command::MinCost(args) => match args.algorithm {
            FlowAlgorithm::Ssp => solve(&Ssp, &args.instance, args.json),
            FlowAlgorithm::NetworkSimplex => solve(&NetworkSimplex, &args.instance, args.json),
        },
        Command::ChinesePostman(args) => solve(&ChinesePostman, &args.instance, args.json),
    }
}

#[derive(Args)]
pub(crate) struct MinCostArgs {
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
pub(crate) struct ChinesePostmanArgs {
    /// A DIMACS `p edge` file for a graph or `p sp` file for a digraph, which may be
    /// compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Clone, Copy, ValueEnum)]
enum FlowAlgorithm {
    Ssp,
    NetworkSimplex,
}
