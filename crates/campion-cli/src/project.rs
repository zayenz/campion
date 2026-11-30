//! The `campion project` subcommands.

use std::path::PathBuf;
use std::process::ExitCode;

use campion_project_scheduling::runner::{
    Cpm, ForwardBackward, Multipass, ParallelSgs, SerialSgs, Stn, StnCertificate,
};
use campion_project_scheduling::serial_sgs::Rule;
use clap::{Args, Subcommand, ValueEnum};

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
    /// Schedule a classical resource-constrained project with the chosen heuristic, which
    /// reports a feasible schedule and the larger of the critical path and resource energy
    /// lower bounds. A lag below its first activity's duration, as every
    /// maximum lag is, is an error. The deadline is ignored while scheduling: one below the
    /// critical path duration makes the project infeasible, and a schedule that misses it
    /// leaves the status unknown
    #[command(after_help = EXIT_CODES)]
    Rcpsp(RcpspArgs),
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
        Command::Rcpsp(args) => match args.algorithm {
            RcpspAlgorithm::SerialSgs => solve(&SerialSgs { rule: args.rule.into() }, &args.instance, args.json),
            RcpspAlgorithm::ParallelSgs => solve(&ParallelSgs { rule: args.rule.into() }, &args.instance, args.json),
            RcpspAlgorithm::Multipass => solve(&Multipass, &args.instance, args.json),
            RcpspAlgorithm::ForwardBackward => solve(&ForwardBackward, &args.instance, args.json),
        },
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

#[derive(Args)]
pub(crate) struct RcpspArgs {
    /// The native project file, or a PSPLIB single-mode file if it ends in `.sm`. Either may
    /// be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// The algorithm to run. The serial schedule-generation scheme takes the activities in
    /// the order of the priority rule and starts each as early as its precedences and the
    /// resources allow. The parallel scheme moves forward in time and starts, in priority
    /// order, every activity that can start at each time. Multipass runs both schemes under
    /// every rule and keeps the shortest schedule. Forward-backward improves the multipass
    /// schedule by justifying it to the right and back to the left while that shortens it
    #[arg(long, value_enum, default_value_t = RcpspAlgorithm::SerialSgs)]
    algorithm: RcpspAlgorithm,

    /// The priority rule: latest finish time, latest start time, most total successors or
    /// greatest rank positional weight. Multipass and forward-backward try every rule and
    /// ignore this one
    #[arg(long, value_enum, default_value_t = RuleArg::Lft)]
    rule: RuleArg,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Clone, Copy, ValueEnum)]
enum RcpspAlgorithm {
    SerialSgs,
    ParallelSgs,
    Multipass,
    ForwardBackward,
}

/// The command line's names of the priority rules.
#[derive(Clone, Copy, ValueEnum)]
enum RuleArg {
    Lft,
    Lst,
    Mts,
    Grpw,
}

impl From<RuleArg> for Rule {
    fn from(rule: RuleArg) -> Self {
        match rule {
            RuleArg::Lft => Rule::Lft,
            RuleArg::Lst => Rule::Lst,
            RuleArg::Mts => Rule::Mts,
            RuleArg::Grpw => Rule::Grpw,
        }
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
