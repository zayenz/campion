//! The `campion machine` subcommands.

use std::path::PathBuf;
use std::process::ExitCode;

use campion_machine_scheduling::runner::{BruteForce, Edd, Lawler, LawlerMoore, MooreHodgson, Smith};
use clap::{Args, Subcommand, ValueEnum};

use crate::{EXIT_CODES, solve};

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Solve the instance's problem with the chosen algorithm. Each rule refuses an
    /// instance outside the α|β|γ class it solves
    #[command(after_help = EXIT_CODES)]
    Solve(MachineSolveArgs),
}

/// Runs `command` and returns the exit code of its result.
pub(crate) fn run(command: Command) -> ExitCode {
    match command {
        Command::Solve(args) => match args.algorithm {
            MachineAlgorithm::Smith => solve(&Smith, &args.instance, args.json),
            MachineAlgorithm::Edd => solve(&Edd, &args.instance, args.json),
            MachineAlgorithm::MooreHodgson => solve(&MooreHodgson, &args.instance, args.json),
            MachineAlgorithm::LawlerMoore => solve(&LawlerMoore, &args.instance, args.json),
            MachineAlgorithm::Lawler => solve(&Lawler, &args.instance, args.json),
            MachineAlgorithm::BruteForce => solve(&BruteForce, &args.instance, args.json),
        },
    }
}

#[derive(Args)]
pub(crate) struct MachineSolveArgs {
    /// The native machine-scheduling file, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// The algorithm to run. Smith's rule solves 1||sum wjCj, the EDD rule 1||Lmax,
    /// Moore-Hodgson 1||sum Uj, the Lawler-Moore dynamic program 1||sum wjUj and Lawler's
    /// algorithm 1|prec|fmax. The dynamic program refuses an instance whose table would
    /// have more than 2^26 cells.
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
    Lawler,
    BruteForce,
}
