//! The `campion project` subcommands.

use std::path::PathBuf;
use std::process::ExitCode;

use campion_project_scheduling::runner::{Cpm, Stn, StnCertificate};
use clap::{Args, Subcommand};

use crate::{Certificate, EXIT_CODES, solve, spaced};

#[derive(Subcommand)]
pub(crate) enum Command {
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

/// Runs `command` and returns the exit code of its result.
pub(crate) fn run(command: Command) -> ExitCode {
    match command {
        Command::Cpm(args) => solve(&Cpm, &args.instance, args.json),
        Command::Stn(args) => solve(
            &Stn {
                minimal_network: args.minimal_network,
            },
            &args.instance,
            args.json,
        ),
    }
}

#[derive(Args)]
pub(crate) struct CpmArgs {
    /// The native project file, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
pub(crate) struct StnArgs {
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
