//! The `campion shop` subcommands.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use campion_core::Limits;
use campion_shop_scheduling::giffler_thompson::Rule;
use campion_shop_scheduling::runner::{
    BruteForce, GifflerThompson, Johnson, Neh, SelectionCertificate, ShiftingBottleneck, TabuSearch,
};
use clap::{Args, Subcommand, ValueEnum};

use crate::{Certificate, EXIT_CODES, parse_seconds, solve_with_limits, spaced};

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Minimise the makespan of the instance with the chosen algorithm. Each algorithm
    /// refuses an instance outside the α|β|γ class it solves
    #[command(after_help = EXIT_CODES)]
    Solve(ShopSolveArgs),
}

/// Runs `command` and returns the exit code of its result.
pub(crate) fn run(command: Command) -> ExitCode {
    match command {
        Command::Solve(args) => solve_shop(&args),
    }
}

#[derive(Args)]
pub(crate) struct ShopSolveArgs {
    /// The shop file: Taillard's layout if it ends in `.taillard`, the OR-Library and
    /// JSPLIB job-shop layout if it ends in `.jobshop`, and Campion's native shop format
    /// otherwise. Any of them may be compressed as `.gz`, `.xz` or `.zst`. A file with
    /// several instances is an error
    instance: PathBuf,

    /// The algorithm to run. Johnson's rule solves F2||Cmax. NEH builds a permutation
    /// schedule of any flow shop, proven optimal only when it meets the lower bound.
    /// Giffler-Thompson builds a schedule of a flow or job shop under a dispatching rule, a
    /// heuristic for J||Cmax. Shifting bottleneck and tabu search improve on the
    /// Giffler-Thompson (MWKR) schedule of a flow or job shop: shifting bottleneck by
    /// sequencing one machine at a time with Carlier's algorithm, and tabu search with N5
    /// moves. Brute force tries every machine order, and in an open shop every job order,
    /// of a flow, job or open shop, so it takes small instances only
    #[arg(long, value_enum)]
    algorithm: ShopAlgorithm,

    /// The dispatching rule of Giffler-Thompson: shortest or longest processing time, or
    /// most or least work remaining in the job. The other algorithms ignore it; shifting
    /// bottleneck and tabu search always start from MWKR
    #[arg(long, value_enum, default_value_t = RuleArg::Mwkr)]
    rule: RuleArg,

    /// Stop the solve after this many seconds. Brute force, shifting bottleneck and tabu
    /// search honour it, and then report the best schedule found; the others run to
    /// completion
    #[arg(long, value_name = "SECONDS", value_parser = parse_seconds)]
    time_limit: Option<Duration>,

    /// Stop the solve after this many work units: complete selections for brute force,
    /// nodes of Carlier's branch and bound for shifting bottleneck, and iterations for tabu
    /// search. Unlike a time limit, it stops at the same point on every run. The others
    /// refuse it
    #[arg(long, value_name = "N")]
    node_limit: Option<u64>,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

fn solve_shop(args: &ShopSolveArgs) -> ExitCode {
    let limits = Limits {
        time: args.time_limit,
        nodes: args.node_limit,
    };
    match args.algorithm {
        ShopAlgorithm::Johnson => solve_with_limits(&Johnson, &args.instance, limits, args.json),
        ShopAlgorithm::Neh => solve_with_limits(&Neh, &args.instance, limits, args.json),
        ShopAlgorithm::GifflerThompson => solve_with_limits(
            &GifflerThompson { rule: args.rule.into() },
            &args.instance,
            limits,
            args.json,
        ),
        ShopAlgorithm::BruteForce => solve_with_limits(&BruteForce, &args.instance, limits, args.json),
        ShopAlgorithm::ShiftingBottleneck => solve_with_limits(&ShiftingBottleneck, &args.instance, limits, args.json),
        ShopAlgorithm::TabuSearch => solve_with_limits(&TabuSearch::default(), &args.instance, limits, args.json),
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum ShopAlgorithm {
    Johnson,
    Neh,
    GifflerThompson,
    ShiftingBottleneck,
    TabuSearch,
    BruteForce,
}

/// The command line's names of the dispatching rules.
#[derive(Clone, Copy, ValueEnum)]
enum RuleArg {
    Spt,
    Lpt,
    Mwkr,
    Lwkr,
}

impl From<RuleArg> for Rule {
    fn from(rule: RuleArg) -> Self {
        match rule {
            RuleArg::Spt => Rule::Spt,
            RuleArg::Lpt => Rule::Lpt,
            RuleArg::Mwkr => Rule::Mwkr,
            RuleArg::Lwkr => Rule::Lwkr,
        }
    }
}

/// The operations of each machine's order on one `machine orders` line, and in an open
/// shop those of each job's order on a `job orders` line, with the orders separated by
/// semicolons.
impl Certificate for SelectionCertificate {
    fn summary(&self) -> String {
        let machine_orders = format!("machine orders: {}", orders(&self.machine_orders));
        let Some(job_orders) = &self.job_orders else {
            return machine_orders;
        };
        format!("{machine_orders}\njob orders: {}", orders(job_orders))
    }
}

/// Joins the operations of each order with spaces, and the orders with semicolons.
fn orders(orders: &[Vec<usize>]) -> String {
    let orders: Vec<String> = orders.iter().map(|order| spaced(order)).collect();
    orders.join("; ")
}
