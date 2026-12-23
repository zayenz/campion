//! The `campion machine` subcommands.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use campion_core::Limits;
use campion_machine_scheduling::runner::{
    ActivitySelection, Assignment, BruteForce, Carlier, Edd, IntervalPartitioning, Jps, Lawler, LawlerMoore, List, Lpt,
    McNaughton, MooreHodgson, Smith, Spt, SubsetDp, WeightedIntervals,
};
use clap::{Args, Subcommand, ValueEnum};

use crate::{EXIT_CODES, parse_seconds, solve, solve_with_limits};

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Solve the instance's problem with the chosen algorithm. Each rule refuses an
    /// instance outside the α|β|γ class it solves
    #[command(after_help = EXIT_CODES)]
    Solve(MachineSolveArgs),
    /// Select pairwise disjoint intervals of a fixed-interval instance, or partition its
    /// intervals over the fewest machines, with the chosen algorithm
    #[command(after_help = EXIT_CODES)]
    Intervals(IntervalsArgs),
}

/// Runs `command` and returns the exit code of its result.
pub(crate) fn run(command: Command) -> ExitCode {
    match command {
        Command::Solve(args) => solve_machine(&args),
        Command::Intervals(args) => match args.algorithm {
            IntervalAlgorithm::ActivitySelection => solve(&ActivitySelection, &args.instance, args.json),
            IntervalAlgorithm::WeightedIntervals => solve(&WeightedIntervals, &args.instance, args.json),
            IntervalAlgorithm::IntervalPartitioning => solve(&IntervalPartitioning, &args.instance, args.json),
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
    /// have more than 2^26 cells. McNaughton's rule solves P|pmtn|Cmax, printing each piece
    /// as job:start-end@machine, and SPT solves P||sum Cj. Jackson's preemptive schedule
    /// solves 1|rj,pmtn|Lmax, printing its pieces in time order and recording as the witness
    /// a set of jobs whose bound min r + sum p - max d equals the maximum lateness. Carlier's
    /// branch and bound solves 1|rj|Lmax without preemption. The subset dynamic program
    /// solves 1||sum wjTj and refuses more than 23 jobs, whose table of 8 * 2^n bytes for
    /// n jobs would exceed 2^26 bytes. List scheduling and LPT
    /// approximate P||Cmax within 2 - 1/m and 4/3 - 1/(3m) and report a feasible schedule
    /// with a lower bound. The assignment reduction solves R||sum Cj, recording its
    /// potentials as the witness, and refuses a cost matrix of more than 2^24 cells.
    /// Brute force tries every job order and machine assignment of a non-preemptive
    /// instance of any class, so it takes small instances only
    #[arg(long, value_enum)]
    algorithm: MachineAlgorithm,

    /// Stop the solve after this many seconds. Only Carlier, the subset dynamic program
    /// and brute force honour it; the others run to completion. Carlier and brute force
    /// then report the best schedule found, Carlier with a lower bound, and the subset
    /// dynamic program reports no schedule
    #[arg(long, value_name = "SECONDS", value_parser = parse_seconds)]
    time_limit: Option<Duration>,

    /// Stop the solve after this many search nodes, which Carlier counts as evaluated
    /// nodes of its branch and bound, the subset dynamic program as subsets of jobs and
    /// brute force as complete schedules. Unlike a time limit, it stops at the same point
    /// on every run. The other algorithms refuse it
    #[arg(long, value_name = "N")]
    node_limit: Option<u64>,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

fn solve_machine(args: &MachineSolveArgs) -> ExitCode {
    let instance = &args.instance;
    let json = args.json;
    let limits = Limits {
        time: args.time_limit,
        nodes: args.node_limit,
    };
    match args.algorithm {
        MachineAlgorithm::Smith => solve_with_limits(&Smith, instance, limits, json),
        MachineAlgorithm::Edd => solve_with_limits(&Edd, instance, limits, json),
        MachineAlgorithm::MooreHodgson => solve_with_limits(&MooreHodgson, instance, limits, json),
        MachineAlgorithm::LawlerMoore => solve_with_limits(&LawlerMoore, instance, limits, json),
        MachineAlgorithm::Lawler => solve_with_limits(&Lawler, instance, limits, json),
        MachineAlgorithm::Mcnaughton => solve_with_limits(&McNaughton, instance, limits, json),
        MachineAlgorithm::Jps => solve_with_limits(&Jps, instance, limits, json),
        MachineAlgorithm::Carlier => solve_with_limits(&Carlier, instance, limits, json),
        MachineAlgorithm::SubsetDp => solve_with_limits(&SubsetDp, instance, limits, json),
        MachineAlgorithm::List => solve_with_limits(&List, instance, limits, json),
        MachineAlgorithm::Lpt => solve_with_limits(&Lpt, instance, limits, json),
        MachineAlgorithm::Spt => solve_with_limits(&Spt, instance, limits, json),
        MachineAlgorithm::Assignment => solve_with_limits(&Assignment, instance, limits, json),
        MachineAlgorithm::BruteForce => solve_with_limits(&BruteForce, instance, limits, json),
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum MachineAlgorithm {
    Smith,
    Edd,
    MooreHodgson,
    LawlerMoore,
    Lawler,
    Mcnaughton,
    Jps,
    Carlier,
    SubsetDp,
    List,
    Lpt,
    Spt,
    Assignment,
    BruteForce,
}

#[derive(Args)]
pub(crate) struct IntervalsArgs {
    /// The native fixed-interval file, which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// The algorithm to run. Activity selection selects the most disjoint intervals of an
    /// instance whose weights are all 1, recording one stabbing point per selected interval
    /// as the witness, weighted interval scheduling the disjoint intervals of the largest
    /// total weight, and interval partitioning puts every interval on one of the fewest
    /// machines, recording a time that lies in that many intervals as the witness
    #[arg(long, value_enum)]
    algorithm: IntervalAlgorithm,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

#[derive(Clone, Copy, ValueEnum)]
enum IntervalAlgorithm {
    ActivitySelection,
    WeightedIntervals,
    IntervalPartitioning,
}
