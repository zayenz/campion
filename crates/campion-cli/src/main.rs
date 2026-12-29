//! The `campion` binary, with a subcommand per family.
//!
//! Every solve goes through `campion-runner`, so that a command-line run and a
//! benchmark run of a solver behave alike. Each family's subcommands live in
//! their own module.

use std::fmt::Display;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use campion_core::{Direction, Limits, Status};
use campion_flow::runner::proves_unbounded;
use campion_runner::{Adapter, CostRole, CostValue, RefusalRecord, RunError, RunRecord, run};
use clap::{Args, Parser, Subcommand};
use serde::Serialize;

/// Returns the exit codes that `--help` lists after a command, with the lines of codes
/// that only some commands use after the shared ones.
macro_rules! exit_codes {
    ($($line:literal),*) => {
        concat!(
            "Exit codes:\n",
            "  0  A solution was found\n",
            "  1  The instance could not be read or solved\n",
            "  2  The command line is invalid\n",
            "  3  The instance is infeasible\n",
            "  4  The solver stopped without a solution or a proof"
            $(, "\n", $line)*
        )
    };
}

mod clique;
mod clustering;
mod flow;
mod graph;
mod machine;
mod network;
mod path_search;
mod pbqp;
mod project;
mod shop;
mod stable_matching;

const ERROR_EXIT: u8 = 1;
const INFEASIBLE_EXIT: u8 = 3;
const UNKNOWN_EXIT: u8 = 4;
const UNBOUNDED_EXIT: u8 = 5;

const EXIT_CODES: &str = exit_codes!();

#[derive(Parser)]
#[command(name = "campion", version, about = "Run Campion's solvers on instance files")]
struct Cli {
    #[command(subcommand)]
    family: Family,
}

#[derive(Subcommand)]
enum Family {
    /// Partitioned Boolean Quadratic Programming
    Pbqp {
        #[command(subcommand)]
        command: pbqp::Command,
    },
    /// Graph algorithms
    Graph {
        #[command(subcommand)]
        command: graph::Command,
    },
    /// Shortest paths and minimum mean and ratio cycles
    PathSearch {
        #[command(subcommand)]
        command: path_search::Command,
    },
    /// Network analysis
    Network {
        #[command(subcommand)]
        command: network::Command,
    },
    /// Maximum clique, maximum independent set and minimum vertex cover
    Clique {
        #[command(subcommand)]
        command: clique::Command,
    },
    /// Minimum-cost flow
    Flow {
        #[command(subcommand)]
        command: flow::Command,
    },
    /// Project scheduling
    Project {
        #[command(subcommand)]
        command: project::Command,
    },
    /// Single- and parallel-machine scheduling and fixed intervals
    Machine {
        #[command(subcommand)]
        command: machine::Command,
    },
    /// Flow-, job- and open-shop scheduling
    Shop {
        #[command(subcommand)]
        command: shop::Command,
    },
    /// Stable matching under preferences
    StableMatching {
        #[command(subcommand)]
        command: stable_matching::Command,
    },
    /// Clustering of points
    Clustering {
        #[command(subcommand)]
        command: clustering::Command,
    },
}

fn main() -> ExitCode {
    match Cli::parse().family {
        Family::Pbqp { command } => pbqp::run(command),
        Family::Graph { command } => graph::run(command),
        Family::PathSearch { command } => path_search::run(command),
        Family::Network { command } => network::run(command),
        Family::Clique { command } => clique::run(command),
        Family::Flow { command } => flow::run(command),
        Family::Project { command } => project::run(command),
        Family::Machine { command } => machine::run(command),
        Family::Shop { command } => shop::run(command),
        Family::StableMatching { command } => stable_matching::run(command),
        Family::Clustering { command } => clustering::run(command),
    }
}

/// Parses a positive, finite number of seconds.
fn parse_seconds(text: &str) -> Result<Duration, String> {
    let seconds: f64 = text
        .parse()
        .map_err(|_| format!("'{text}' is not a number of seconds"))?;
    if !(seconds.is_finite() && seconds > 0.0) {
        return Err(format!("'{text}' is not a positive number of seconds"));
    }
    Duration::try_from_secs_f64(seconds).map_err(|error| error.to_string())
}

// The graph and network commands share these arguments.
#[derive(Args)]
struct GraphFileArgs {
    /// The graph file, which may be compressed as `.gz`, `.xz` or `.zst`. A `p` line
    /// makes it DIMACS `p edge` and a `%%MatrixMarket` banner Matrix Market. Otherwise
    /// the extension decides: `.txt`, `.edges`, `.el` and `.tsv` are edge lists,
    /// `.graph` and `.metis` METIS and `.mtx` Matrix Market. Its weights are ignored
    instance: PathBuf,

    /// Print the JSON run record instead of a summary
    #[arg(long)]
    json: bool,
}

fn overwrites_input(instance: &Path, model: &Path, proof: &Path) -> bool {
    let Ok(input) = instance.canonicalize() else {
        return false;
    };
    [model, proof]
        .iter()
        .any(|path| path.canonicalize().is_ok_and(|output| output == input))
}

fn solve<A>(adapter: &A, instance: &Path, json: bool) -> ExitCode
where
    A: Adapter,
    A::Assignment: Certificate,
{
    solve_with_limits(adapter, instance, Limits::default(), json)
}

fn solve_with_limits<A>(adapter: &A, instance: &Path, limits: Limits, json: bool) -> ExitCode
where
    A: Adapter,
    A::Assignment: Certificate,
{
    print_run(run(adapter, instance, limits), json)
}

/// Solves as [`solve_with_limits`] does, but under `--json` a run that the
/// runner refuses prints its [`RefusalRecord`].
fn solve_or_record_refusal<A>(adapter: &A, instance: &Path, limits: Limits, json: bool) -> ExitCode
where
    A: Adapter,
    A::Assignment: Certificate,
{
    let result = run(adapter, instance, limits);
    print_run_or_refusal(adapter, instance, limits, result, json)
}

/// Prints the result of `adapter`'s run on `instance`, with a refusal as a
/// refusal record too if `json` is set, and returns the run's exit code.
fn print_run_or_refusal<A>(
    adapter: &A,
    instance: &Path,
    limits: Limits,
    result: Result<RunRecord<A::Assignment, A::Witness>, RunError>,
    json: bool,
) -> ExitCode
where
    A: Adapter,
    A::Assignment: Certificate,
{
    if json
        && let Err(refusal) = &result
        && let Err(error) = print_json(&RefusalRecord::new(adapter, instance, limits, refusal))
    {
        eprintln!("error: cannot write the refusal record: {error}");
    }
    print_run(result, json)
}

/// Prints the record of a run as JSON or as a summary, or the error that
/// refused it, and returns the run's exit code.
fn print_run<A: Certificate + Serialize, W: Serialize>(
    result: Result<RunRecord<A, W>, RunError>,
    json: bool,
) -> ExitCode {
    let record = match result {
        Ok(record) => record,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::from(ERROR_EXIT);
        }
    };
    if json {
        if let Err(error) = print_json(&record) {
            eprintln!("error: cannot write the run record: {error}");
            return ExitCode::from(ERROR_EXIT);
        }
    } else {
        print_summary(&record);
    }
    exit_code(&record)
}

/// Prints `record` as one line of JSON.
fn print_json(record: &impl Serialize) -> io::Result<()> {
    let mut output = io::BufWriter::new(io::stdout().lock());
    serde_json::to_writer(&mut output, record)?;
    writeln!(output)?;
    output.flush()
}

/// A certificate that the summary of a run can show.
trait Certificate {
    /// Returns the lines that follow the cost in a summary, without a final newline.
    fn summary(&self) -> String;
}

/// A list of values, such as one per node, on one `assignment` line.
impl<T: Display> Certificate for Vec<T> {
    fn summary(&self) -> String {
        format!("assignment: {}", spaced(self))
    }
}

/// Joins the values with single spaces.
fn spaced<T: Display>(values: &[T]) -> String {
    let values: Vec<String> = values.iter().map(ToString::to_string).collect();
    values.join(" ")
}

fn print_summary<A: Certificate, W>(record: &RunRecord<A, W>) {
    println!("status: {:?}", record.status);
    if let Some(evidence) = &record.evidence {
        println!("evidence: {}", evidence.kind);
    }
    if let Some(solution) = &record.solution {
        let label = match record.cost_role {
            CostRole::Objective => "cost",
            CostRole::Summary => "summary",
        };
        println!("{label}: {}", real_cost(&solution.cost, record.costs.digits));
        println!("{}", solution.certificate.summary());
    }
    // An optimum is its own bound, so only an unproven result shows one.
    if matches!(record.status, Status::Feasible | Status::Unknown)
        && let Some(bound) = &record.bound
    {
        let side = match record.direction {
            Direction::Minimise => "lower bound",
            Direction::Maximise => "upper bound",
        };
        println!("{side}: {}", real_cost(bound, record.costs.digits));
    }
}

/// Returns the exit code of a run, which `--help` lists. A flow network whose evidence
/// proves it unbounded has its own code, because its status is only `unknown`.
fn exit_code<A, W>(record: &RunRecord<A, W>) -> ExitCode {
    if proves_unbounded(record) {
        return ExitCode::from(UNBOUNDED_EXIT);
    }
    match record.status {
        Status::Optimal | Status::Feasible => ExitCode::SUCCESS,
        Status::Infeasible => ExitCode::from(INFEASIBLE_EXIT),
        Status::Unknown => ExitCode::from(UNKNOWN_EXIT),
    }
}

/// Returns the real value of a recorded cost. The decimal point is placed in
/// the text of an integer cost, because a float would round a large one.
fn real_cost(cost: &CostValue, digits: u32) -> String {
    match *cost {
        CostValue::Integer(cost) if digits > 0 => {
            let sign = if cost < 0 { "-" } else { "" };
            let digits = digits as usize;
            // One digit more than the fraction, so that the whole part is never empty.
            let magnitude = format!("{:0width$}", cost.unsigned_abs(), width = digits + 1);
            let (whole, fraction) = magnitude.split_at(magnitude.len() - digits);
            format!("{sign}{whole}.{fraction}")
        }
        _ => cost.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_cost_moves_the_decimal_point_exactly() {
        assert_eq!(real_cost(&CostValue::Integer(1_750_000), 6), "1.750000");
        assert_eq!(real_cost(&CostValue::Integer(-25), 3), "-0.025");
        assert_eq!(real_cost(&CostValue::Integer(42), 0), "42");
        assert_eq!(
            real_cost(&CostValue::Integer(i64::MAX.into()), 6),
            "9223372036854.775807"
        );
        assert_eq!(
            real_cost(&CostValue::Integer(i64::MIN.into()), 6),
            "-9223372036854.775808"
        );
    }
}
