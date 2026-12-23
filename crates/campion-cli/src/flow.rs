//! The `campion flow` subcommands.

use std::path::PathBuf;
use std::process::ExitCode;

use campion_flow::runner::{ChinesePostman, NetworkSimplex, Ssp};
use clap::{Args, Subcommand, ValueEnum};

use crate::{EXIT_CODES, solve};

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Find a minimum-cost flow, or report the network infeasible or unbounded
    #[command(after_help = exit_codes!("  5  The network is unbounded"))]
    MinCost(MinCostArgs),
    /// Find a shortest closed walk over every edge of a graph or digraph, or report its
    /// edges not all connected
    #[command(after_help = EXIT_CODES)]
    ChinesePostman(ChinesePostmanArgs),
}

/// Runs `command` and returns the exit code of its result.
pub(crate) fn run(command: Command) -> ExitCode {
    match command {
        Command::MinCost(args) => {
            let record = args.record_evidence;
            match args.algorithm {
                FlowAlgorithm::Ssp => {
                    let adapter = Ssp::default().record_evidence(record);
                    solve(&adapter, &args.instance, args.json)
                }
                FlowAlgorithm::NetworkSimplex => {
                    let adapter = NetworkSimplex::default().record_evidence(record);
                    solve(&adapter, &args.instance, args.json)
                }
            }
        }
        Command::ChinesePostman(args) => solve(&ChinesePostman, &args.instance, args.json),
    }
}

#[derive(Args)]
pub(crate) struct MinCostArgs {
    /// The DIMACS `p min` file, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// The algorithm to run, both of which find the same optimal cost. Network simplex was
    /// the faster on every network of the flow benchmarks, sparse, dense, grid and torus
    #[arg(long, value_enum, default_value_t = FlowAlgorithm::Ssp)]
    algorithm: FlowAlgorithm,

    /// Keep the proof of the outcome in the run record: the node potentials of an
    /// optimal flow as the witness, the cut of an infeasible network or the feasible
    /// flow and negative cycle of an unbounded one as the evidence's payload. Without
    /// the flag the witness and the payload are null
    #[arg(long)]
    record_evidence: bool,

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
