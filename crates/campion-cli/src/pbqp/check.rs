//! The `campion pbqp check` subcommand.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use campion_core::{HeapLex, Lex, SolutionChecker};
use campion_pbqp::formats::FileCost;
use campion_pbqp::{Assignment, Violation};
use campion_runner::RecordedCost;
use clap::Args;
use serde_json::Value;

use super::{CostType, LexForm, error_exit, lex_form, read_as};
use crate::real_cost;

/// The exit code of an assignment that is not a solution.
const VIOLATION_EXIT: u8 = 3;

pub(super) const EXIT_CODES: &str = "\
Exit codes:
  0  The assignment is a solution, and its cost is printed
  1  The instance or the assignment could not be read
  2  The command line is invalid
  3  The assignment is not a solution, and the violation is printed";

#[derive(Args)]
pub(crate) struct CheckArgs {
    /// The instance file, in any format that `solve` reads
    instance: PathBuf,

    /// The assignment: one zero-based option position per node, in node
    /// order, separated by spaces or commas, such as `1 0 2`. If ASSIGNMENT
    /// names a file, the file holds it; otherwise ASSIGNMENT is the
    /// assignment itself. Either may also be a JSON array, the summary that
    /// `solve` prints, whose `assignment:` line is read, or the JSON record
    /// that `solve --json` prints, whose solution is read, so the solver's
    /// output checks unchanged
    assignment: String,

    /// Cost type to read the instance with, as for `solve`. The cost is
    /// recomputed from the instance's original tables and printed exactly:
    /// with the instance's decimal digits for `i64` and `i128`, and as its
    /// comma-separated components, most important first, for `lex`
    #[arg(long, value_enum, default_value_t = CostType::I64)]
    cost_type: CostType,
}

/// Checks the assignment of `args` against its instance and prints the
/// result, and returns the exit code that [`EXIT_CODES`] gives it.
pub(super) fn check(args: &CheckArgs) -> ExitCode {
    let assignment = match read_assignment(&args.assignment) {
        Ok(assignment) => assignment,
        Err(error) => return error_exit(&error),
    };
    let instance = args.instance.as_path();
    match args.cost_type {
        CostType::I64 => check_as::<i64>(instance, &assignment),
        CostType::I128 => check_as::<i128>(instance, &assignment),
        CostType::Lex => match lex_form(instance) {
            LexForm::Two => check_as::<Lex<2>>(instance, &assignment),
            LexForm::Four => check_as::<Lex<4>>(instance, &assignment),
            LexForm::Eight => check_as::<Lex<8>>(instance, &assignment),
            LexForm::Heap => check_as::<HeapLex>(instance, &assignment),
        },
    }
}

/// Reads `instance` with `C` costs, recomputes the cost of `assignment` from
/// its original tables and prints the cost or the violation.
fn check_as<C: FileCost + RecordedCost>(instance: &Path, assignment: &Assignment) -> ExitCode {
    let instance = match read_as::<C>(instance) {
        Ok(instance) => instance,
        Err(error) => return error_exit(&error),
    };
    match instance.recompute_cost(assignment) {
        Ok(cost) => {
            println!("status: valid");
            println!("cost: {}", real_cost(&cost.to_value(), instance.digits()));
            ExitCode::SUCCESS
        }
        Err(violation) => {
            println!("status: invalid");
            println!("violation: {}", violation_kind(violation));
            println!("detail: {violation}");
            ExitCode::from(VIOLATION_EXIT)
        }
    }
}

/// Returns the name that `check` prints for the kind of `violation`.
fn violation_kind(violation: Violation) -> &'static str {
    match violation {
        Violation::WrongLength { .. } => "wrong_length",
        Violation::OutOfDomain { .. } => "out_of_domain",
        Violation::ForbiddenOption { .. } => "forbidden_option",
        Violation::ForbiddenPair { .. } => "forbidden_pair",
    }
}

/// Returns the assignment that `argument` gives: the content of the file it
/// names, if there is one, and otherwise the argument itself.
fn read_assignment(argument: &str) -> Result<Assignment, String> {
    let path = Path::new(argument);
    if !path.is_file() {
        return parse_assignment(argument);
    }
    let text = fs::read_to_string(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    parse_assignment(&text).map_err(|error| format!("cannot read the assignment in {}: {error}", path.display()))
}

/// Parses an assignment in any form that [`CheckArgs::assignment`] names.
fn parse_assignment(text: &str) -> Result<Assignment, String> {
    let text = text.trim();
    if text.starts_with('{') {
        return certificate_of_record(text);
    }
    if text.starts_with('[') {
        return serde_json::from_str(text).map_err(|error| format!("not an array of option positions: {error}"));
    }
    let is_summary = text.lines().any(|line| line.starts_with("status:"));
    let list = match text.lines().find_map(|line| line.strip_prefix("assignment:")) {
        Some(list) => list,
        None if is_summary => return Err("the summary has no assignment".to_owned()),
        None => text,
    };
    list.split(|separator: char| separator.is_whitespace() || separator == ',')
        .filter(|position| !position.is_empty())
        .map(|position| {
            position
                .parse()
                .map_err(|_| format!("'{position}' is not a zero-based option position"))
        })
        .collect()
}

/// Returns the certificate of the solution in the JSON run record `text`.
fn certificate_of_record(text: &str) -> Result<Assignment, String> {
    let record: Value = serde_json::from_str(text).map_err(|error| format!("not a JSON run record: {error}"))?;
    let certificate = &record["solution"]["certificate"];
    if certificate.is_null() {
        return Err("the run record has no solution".to_owned());
    }
    serde_json::from_value(certificate.clone()).map_err(|error| format!("not an assignment: {error}"))
}
