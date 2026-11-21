//! The `campion stable-matching` subcommands.

use std::path::PathBuf;
use std::process::ExitCode;

use campion_stable_matching::optimal::Objective;
use campion_stable_matching::runner::{GaleShapley, Irving, Optimal};
use clap::{Args, Subcommand};

use crate::{EXIT_CODES, solve};

#[derive(Subcommand)]
pub(crate) enum Command {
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

/// Runs `command` and returns the exit code of its result.
pub(crate) fn run(command: Command) -> ExitCode {
    match command {
        Command::TwoSided(args) => solve(&GaleShapley, &args.instance, args.json),
        Command::Roommates(args) => solve(&Irving, &args.instance, args.json),
        Command::Optimal(args) => {
            let objective = if args.weighted {
                Objective::Weight
            } else {
                Objective::Egalitarian
            };
            solve(&Optimal { objective }, &args.instance, args.json)
        }
    }
}

#[derive(Args)]
pub(crate) struct TwoSidedArgs {
    /// The `marriage` or `hospitals` file in Campion's stable matching format, which may
    /// be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
pub(crate) struct RoommatesArgs {
    /// The `roommates` file in Campion's stable matching format, which may be compressed
    /// as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
pub(crate) struct OptimalArgs {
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
