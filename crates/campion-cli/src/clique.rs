//! The `campion clique` subcommands.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use campion_clique::Problem;
use campion_clique::runner::{BruteForce, MaxClique, MaxIndependentSet, MinVertexCover, ProvedMaxClique};
use campion_core::Limits;
use clap::error::ErrorKind;
use clap::{Args, CommandFactory, Subcommand, ValueEnum};

use crate::{Cli, EXIT_CODES, parse_seconds, solve_with_limits};

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Solve a problem on a graph with the chosen algorithm
    #[command(after_help = EXIT_CODES)]
    Solve(CliqueSolveArgs),
}

/// Runs `command` and returns the exit code of its result.
pub(crate) fn run(command: Command) -> ExitCode {
    match command {
        Command::Solve(args) => solve_clique(&args),
    }
}

#[derive(Args)]
pub(crate) struct CliqueSolveArgs {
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
    /// problems it first reduces the graph with degree, degree-2 folding, domination and
    /// twin rules and the Nemhauser-Trotter kernel, then solves each remaining component,
    /// of at most 2048 nodes, as max-clique on its complement
    #[arg(long, value_enum, default_value_t = CliqueAlgorithm::BranchAndBound)]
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
    /// `BOUNDS -k : id -k`; a stopped one concludes `BOUNDS -c : id -k`, where c is
    /// the number of colours of the initial colouring, so no clique has more than c nodes.
    /// Only branch-and-bound on max-clique writes proofs.
    /// A failed solve leaves existing files untouched
    #[arg(long, value_name = "PATH", requires = "opb")]
    proof: Option<PathBuf>,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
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
    if let Some((opb, proof)) = &proof_files
        && crate::overwrites_input(&args.instance, opb, proof)
    {
        eprintln!("error: the model and proof must differ from the input file");
        return ExitCode::from(crate::ERROR_EXIT);
    }
    match (args.algorithm, problem) {
        (CliqueAlgorithm::BruteForce, _) if proof_files.is_some() => Cli::command()
            .error(ErrorKind::ArgumentConflict, "only branch-and-bound writes proofs")
            .exit(),
        (CliqueAlgorithm::BruteForce, problem) => {
            solve_with_limits(&BruteForce { problem }, &args.instance, limits, args.json)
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
