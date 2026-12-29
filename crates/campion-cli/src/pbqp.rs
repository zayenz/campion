//! The `campion pbqp` subcommands.

mod check;

use std::fs;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use campion_core::{Lex, Limits};
use campion_pbqp::exact::{Config, ExactCost};
use campion_pbqp::formats::{FileCost, cfn, pbqp, wcsp};
use campion_pbqp::proof::{ProofCost, write_opb};
use campion_pbqp::runner::{BruteForce, Exact, Fusion, Heuristic, LocalSearch, ParallelExact, ProvedExact};
use campion_pbqp::{Instance, lex};
use campion_runner::{RecordedCost, read};
use clap::error::ErrorKind;
use clap::{Args, CommandFactory, Subcommand, ValueEnum};

use crate::{Cli, ERROR_EXIT, parse_seconds, solve_or_record_refusal};

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Solve an instance with the chosen algorithm
    #[command(after_help = SOLVE_EXIT_CODES)]
    Solve(SolveArgs),
    /// Write an instance in another format, so that other solvers can read it
    Convert(ConvertArgs),
    /// Check an assignment against an instance and print its exact cost
    #[command(after_help = check::EXIT_CODES)]
    Check(check::CheckArgs),
}

const SOLVE_EXIT_CODES: &str = "\
Exit codes:
  0  A solution was found
  1  The instance could not be read or solved. Under --json, a run that the
     runner refused prints a refusal record
  2  The command line is invalid, and nothing ran, so there is no record
  3  The instance is infeasible
  4  The solver stopped without a solution or a proof";

/// Runs `command` and returns the exit code of its result.
pub(crate) fn run(command: Command) -> ExitCode {
    match command {
        Command::Solve(args) => solve_pbqp(&args),
        Command::Check(args) => check::check(&args),
        Command::Convert(args) => match convert_with(&args) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::from(ERROR_EXIT)
            }
        },
    }
}

#[derive(Args)]
pub(crate) struct SolveArgs {
    /// The instance file (`.pbqp`, `.pbqpgraph`, pbqp-papa `.json`, `.wcsp`,
    /// `.cfn`, `.uai` or QAPLIB `.dat`), which may be compressed as `.gz`, `.xz` or `.zst`
    instance: PathBuf,

    /// The algorithm to run, by default `dfs-bab-wdeg-edac`: depth-first
    /// branch and bound with dom/wdeg ordering and EDAC. The branch-and-bound
    /// solvers, of which `dfs-bab-wdeg-edac-alt` also propagates the root in
    /// the reverse DAC order, the `-rii` ones also run RII during search,
    /// `dfs-bab-wdeg-edac-rii-root` runs it in the root's first propagation
    /// only,
    /// `dfs-bab-wdeg-edac-dee` adds restricted dead-end elimination and
    /// `dfs-bab-wdeg-edac-dee-sns` soft neighbourhood substitutability at
    /// the root, `dfs-bab-wdeg-vac-root` VACε at the root and
    /// `dfs-bab-wdeg-vac` VACε at the root and down to depth 2, both on costs
    /// scaled by 1000,
    /// `hbfs-wdeg-edac` searches hybrid best-first,
    /// `phbfs-wdeg-edac` does so on `--threads` threads that share its open
    /// nodes, and
    /// `dfs-bab-wdeg-edac-luby` restarts on the Luby schedule,
    /// `dfs-bab-wdeg-edac-ls` improves its RN seed by local search first,
    /// `dfs-bab-wdeg-edac-lap` adds the LAP clique bound,
    /// `dfs-bab-wdeg-edac-subst` prunes options by improving
    /// substitutions at the root, which writes no proof,
    /// `dfs-bab-wdeg-edac-be` solves a narrow residual problem at the root
    /// by bucket elimination, which writes no proof either,
    /// `dfs-bab-wdeg-edac-dds` also splits independent components at search
    /// nodes below the root, and
    /// brute force
    /// prove optimality, and the RN heuristics find a solution fast without
    /// proving it optimal, as do `ls-descent`, which improves RN's solution
    /// by descent with seeded restarts, and `fusion`, which improves on them
    /// by fusing pairs of solutions from a pool
    #[arg(long, value_enum, default_value_t = PbqpAlgorithm::DfsBabWdegEdac)]
    algorithm: PbqpAlgorithm,

    /// The seed of the random draws of `fusion` and `ls-descent`, by default
    /// 0. The record names it. The other algorithms are deterministic and
    /// refuse it as an invalid command line
    #[arg(long)]
    seed: Option<u64>,

    /// The number of search threads of `phbfs-wdeg-edac`, which needs it
    #[arg(long, value_name = "COUNT")]
    threads: Option<NonZeroUsize>,

    /// Stop the solve after this many seconds, with the best solution found.
    /// The RN heuristics make one pass and never reach it
    #[arg(long, value_name = "SECONDS", value_parser = parse_seconds)]
    time_limit: Option<Duration>,

    /// Stop the solve after this many search nodes, with the best solution
    /// found; a solve that proves its result on its last node completes.
    /// Brute force counts the assignments it tries, the branch-and-bound
    /// algorithms their search nodes, `phbfs-wdeg-edac` those of all its
    /// threads, which can pass the limit by fewer nodes than threads, and
    /// `fusion` its fusions' search nodes and its local searches' moves.
    /// Under `ls-descent` each move counts as one node, so this is its move
    /// limit; without this or a time limit, it stops after one descent. The
    /// RN heuristics count no nodes, so the runner refuses a node limit for
    /// them, with a refusal record under `--json`
    #[arg(long, value_name = "COUNT")]
    node_limit: Option<u64>,

    /// Write the OPB model that the proof refers to, with `--proof`
    #[arg(long, value_name = "PATH", requires = "proof")]
    opb: Option<PathBuf>,

    /// Write a VeriPB proof of the result's bounds, with `--opb`. The proof
    /// logs every solution found and the search. A finished solve proves its
    /// result; a stopped one proves the root's lower bound, or under
    /// `hbfs-wdeg-edac` the lower bound it reports. Only the sequential
    /// branch-and-bound algorithms write proofs. With `--cost-type lex`, the
    /// model folds each cost into one integer with weights of the proof's
    /// own, which can differ from `convert --fold`'s, a stopped solve proves
    /// the root's bound under every algorithm, and a step whose order the
    /// fold does not keep stops the solve with an error.
    /// A failed solve leaves existing files untouched
    #[arg(long, value_name = "PATH", requires = "opb")]
    proof: Option<PathBuf>,

    /// Keep the root's Δ-certificate in the run record's witness, beside the
    /// root bound it proves, for the branch-and-bound algorithms. The record
    /// is then as large as the instance; without the flag it keeps only the
    /// bound
    #[arg(long)]
    record_certificate: bool,

    /// Cost type: `i64` (default); `i128`, which holds instances whose
    /// summed costs exceed i64, up to about 1.7e38, exactly but more slowly;
    /// or `lex`, which compares the costs of a `.pbqp` file with a
    /// `cost lex W` line lexicographically, for W up to 8. Only `i64` has a
    /// root certificate, and the VAC algorithms need `i64` or `i128`
    #[arg(long, value_enum, default_value_t = CostType::I64)]
    cost_type: CostType,

    /// Print the JSON run record instead of a summary. Its `stop` says why
    /// the solve ended: `completed`, `time_limit`, `node_limit`,
    /// `external_stop`, or `refused` with the kind and message of a refusal
    /// by the runner. A refusal before the instance was read has no checksum
    /// or cost scale
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
pub(crate) struct ConvertArgs {
    /// The instance file, in any format that `solve` reads
    instance: PathBuf,

    /// The file to write. Its extension chooses the format: `.cfn`, `.wcsp`,
    /// `.pbqp`, or `.opb` for the local-polytope encoding that VeriPB reads.
    /// Nothing is written if the format cannot hold the instance: `.wcsp`
    /// holds only non-negative integer costs, with no decimal scale
    output: PathBuf,

    /// Cost type to read the instance with: `i64` (default); `i128`, which
    /// holds instances whose summed costs exceed i64; or `lex`, for a
    /// `.pbqp` file with lexicographic costs, which only `.pbqp` holds
    /// without `--fold`. `.wcsp` needs an upper bound that fits i64
    #[arg(long, value_enum, default_value_t = CostType::I64)]
    cost_type: CostType,

    /// With `--cost-type lex`, write the instance with each lexicographic
    /// cost folded into one exact i128 cost that orders and ties complete
    /// assignments in the same way, so that any format can hold it. The
    /// output then reads with `--cost-type i128`, or `i64` if it fits
    #[arg(long)]
    fold: bool,
}

/// The exact cost type of a run.
#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum CostType {
    #[value(name = "i64")]
    I64,
    #[value(name = "i128")]
    I128,
    // `Lex<K>`, with K the smallest shipped size that holds the file's width.
    #[value(name = "lex")]
    Lex,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum PbqpAlgorithm {
    BruteForce,
    RnLlvm,
    RnEarlyLlvm,
    RnEarlyRatio,
    DfsBab,
    DfsBabWdegEdac,
    DfsBabRii,
    DfsBabWdegEdacRii,
    DfsBabWdegEdacRiiRoot,
    HbfsWdegEdac,
    PhbfsWdegEdac,
    DfsBabWdegEdacLuby,
    DfsBabWdegEdacAlt,
    DfsBabWdegEdacDee,
    DfsBabWdegEdacDeeSns,
    DfsBabWdegVacRoot,
    DfsBabWdegVac,
    DfsBabWdegEdacLs,
    DfsBabWdegEdacLap,
    DfsBabWdegEdacSubst,
    DfsBabWdegEdacBe,
    DfsBabWdegEdacDds,
    LsDescent,
    Fusion,
}

fn solve_pbqp(args: &SolveArgs) -> ExitCode {
    let is_seeded = matches!(args.algorithm, PbqpAlgorithm::Fusion | PbqpAlgorithm::LsDescent);
    if args.seed.is_some() && !is_seeded {
        Cli::command()
            .error(
                ErrorKind::ArgumentConflict,
                "--seed applies only to fusion and ls-descent",
            )
            .exit();
    }
    let is_parallel = matches!(args.algorithm, PbqpAlgorithm::PhbfsWdegEdac);
    if args.threads.is_some() && !is_parallel {
        Cli::command()
            .error(ErrorKind::ArgumentConflict, "--threads applies only to phbfs-wdeg-edac")
            .exit();
    }
    let is_sequential = sequential_exact(args.algorithm).is_some();
    if args.record_certificate && !is_sequential && !is_parallel {
        Cli::command()
            .error(
                ErrorKind::ArgumentConflict,
                "--record-certificate applies only to the branch-and-bound algorithms",
            )
            .exit();
    }
    if let (Some(opb), Some(proof)) = (&args.opb, &args.proof) {
        if crate::overwrites_input(&args.instance, opb, proof) {
            eprintln!("error: the model and proof must differ from the input file");
            return ExitCode::from(crate::ERROR_EXIT);
        }
        if sequential_exact(args.algorithm).is_none() {
            Cli::command()
                .error(
                    ErrorKind::ArgumentConflict,
                    "only the sequential branch-and-bound algorithms write proofs",
                )
                .exit();
        }
        return match args.cost_type {
            CostType::I64 => solve_proved::<i64>(args, opb, proof),
            CostType::I128 => solve_proved::<i128>(args, opb, proof),
            // The adapter refuses a lexicographic instance whose proof fold
            // leaves i128 before it creates either file.
            CostType::Lex => match lex_size(&args.instance) {
                Ok(2) => solve_proved::<Lex<2>>(args, opb, proof),
                Ok(4) => solve_proved::<Lex<4>>(args, opb, proof),
                Ok(_) => solve_proved::<Lex<8>>(args, opb, proof),
                Err(error) => error_exit(&error),
            },
        };
    }
    if is_parallel && args.threads.is_none() {
        Cli::command()
            .error(ErrorKind::MissingRequiredArgument, "phbfs-wdeg-edac needs --threads")
            .exit();
    }
    match args.cost_type {
        CostType::I64 => solve_typed::<i64>(args),
        CostType::I128 => solve_typed::<i128>(args),
        CostType::Lex => match lex_size(&args.instance) {
            Ok(2) => solve_typed::<Lex<2>>(args),
            Ok(4) => solve_typed::<Lex<4>>(args),
            Ok(_) => solve_typed::<Lex<8>>(args),
            Err(error) => error_exit(&error),
        },
    }
}

/// Returns the K of the `Lex<K>` that reads `instance`: the smallest shipped
/// size, 2, 4 or 8, that holds the width of its `cost lex` line. A file that
/// has no such line, or cannot be opened, gives 2, and reading it then
/// reports the problem. campion-bench chooses K by the same rule.
fn lex_size(instance: &Path) -> Result<usize, String> {
    let width = campion_runner::open(instance)
        .ok()
        .filter(|file| file.format == "pbqp")
        .and_then(|file| pbqp::cost_width(&file.bytes));
    match width.unwrap_or(1) {
        1..=2 => Ok(2),
        3..=4 => Ok(4),
        5..=8 => Ok(8),
        width => Err(format!(
            "the lexicographic width {width} of {} exceeds the largest shipped size, 8",
            instance.display()
        )),
    }
}

/// Prints `error` and returns the error exit code.
fn error_exit(error: &str) -> ExitCode {
    eprintln!("error: {error}");
    ExitCode::from(ERROR_EXIT)
}

/// Solves with a proof, with costs of type `C`, once the arguments are
/// checked.
fn solve_proved<C: FileCost + RecordedCost + ProofCost>(args: &SolveArgs, opb: &Path, proof: &Path) -> ExitCode {
    let config = sequential_exact(args.algorithm).expect("solve_pbqp checked that the algorithm writes proofs");
    let exact = Exact::<C>::new(config).record_certificate(args.record_certificate);
    let adapter = ProvedExact::new(exact, opb, proof);
    solve_or_record_refusal(&adapter, &args.instance, limits(args), args.json)
}

fn limits(args: &SolveArgs) -> Limits {
    Limits {
        time: args.time_limit,
        nodes: args.node_limit,
    }
}

/// Solves without a proof, with costs of type `C`, once the arguments are
/// checked.
fn solve_typed<C: FileCost + RecordedCost + ExactCost>(args: &SolveArgs) -> ExitCode {
    let (instance, limits, json) = (&args.instance, limits(args), args.json);
    if let Some(config) = sequential_exact(args.algorithm) {
        let exact = Exact::<C>::new(config).record_certificate(args.record_certificate);
        return solve_or_record_refusal(&exact, instance, limits, json);
    }
    match args.algorithm {
        PbqpAlgorithm::BruteForce => solve_or_record_refusal(&BruteForce::<C>::default(), instance, limits, json),
        PbqpAlgorithm::RnLlvm => solve_or_record_refusal(&Heuristic::<C>::RN_LLVM, instance, limits, json),
        PbqpAlgorithm::RnEarlyLlvm => solve_or_record_refusal(&Heuristic::<C>::RN_EARLY_LLVM, instance, limits, json),
        PbqpAlgorithm::RnEarlyRatio => solve_or_record_refusal(&Heuristic::<C>::RN_EARLY_RATIO, instance, limits, json),
        PbqpAlgorithm::PhbfsWdegEdac => {
            let threads = args
                .threads
                .expect("solve_pbqp checked that phbfs-wdeg-edac has --threads");
            let adapter =
                ParallelExact::<C>::new(Config::PHBFS_WDEG_EDAC, threads).record_certificate(args.record_certificate);
            solve_or_record_refusal(&adapter, instance, limits, json)
        }
        PbqpAlgorithm::LsDescent => {
            let descent = LocalSearch::<C>::descent(args.seed.unwrap_or_default());
            solve_or_record_refusal(&descent, instance, limits, json)
        }
        PbqpAlgorithm::Fusion => {
            let fusion = Fusion::<C>::new(args.seed.unwrap_or_default());
            solve_or_record_refusal(&fusion, instance, limits, json)
        }
        _ => unreachable!("every sequential branch-and-bound algorithm has an adapter"),
    }
}

/// Returns the configuration of a sequential branch-and-bound `algorithm`, or
/// `None` for the others.
fn sequential_exact(algorithm: PbqpAlgorithm) -> Option<Config> {
    Some(match algorithm {
        PbqpAlgorithm::DfsBab => Config::DFS_BAB,
        PbqpAlgorithm::DfsBabWdegEdac => Config::DFS_BAB_WDEG_EDAC,
        PbqpAlgorithm::DfsBabRii => Config::DFS_BAB_RII,
        PbqpAlgorithm::DfsBabWdegEdacRii => Config::DFS_BAB_WDEG_EDAC_RII,
        PbqpAlgorithm::DfsBabWdegEdacRiiRoot => Config::DFS_BAB_WDEG_EDAC_RII_ROOT,
        PbqpAlgorithm::HbfsWdegEdac => Config::HBFS_WDEG_EDAC,
        PbqpAlgorithm::DfsBabWdegEdacLuby => Config::DFS_BAB_WDEG_EDAC_LUBY,
        PbqpAlgorithm::DfsBabWdegEdacAlt => Config::DFS_BAB_WDEG_EDAC_ALT,
        PbqpAlgorithm::DfsBabWdegEdacDee => Config::DFS_BAB_WDEG_EDAC_DEE,
        PbqpAlgorithm::DfsBabWdegEdacDeeSns => Config::DFS_BAB_WDEG_EDAC_DEE_SNS,
        PbqpAlgorithm::DfsBabWdegVacRoot => Config::DFS_BAB_WDEG_VAC_ROOT,
        PbqpAlgorithm::DfsBabWdegVac => Config::DFS_BAB_WDEG_VAC,
        PbqpAlgorithm::DfsBabWdegEdacLs => Config::DFS_BAB_WDEG_EDAC_LS,
        PbqpAlgorithm::DfsBabWdegEdacLap => Config::DFS_BAB_WDEG_EDAC_LAP,
        PbqpAlgorithm::DfsBabWdegEdacSubst => Config::DFS_BAB_WDEG_EDAC_SUBST,
        PbqpAlgorithm::DfsBabWdegEdacBe => Config::DFS_BAB_WDEG_EDAC_BE,
        PbqpAlgorithm::DfsBabWdegEdacDds => Config::DFS_BAB_WDEG_EDAC_DDS,
        PbqpAlgorithm::BruteForce
        | PbqpAlgorithm::RnLlvm
        | PbqpAlgorithm::RnEarlyLlvm
        | PbqpAlgorithm::RnEarlyRatio
        | PbqpAlgorithm::PhbfsWdegEdac
        | PbqpAlgorithm::LsDescent
        | PbqpAlgorithm::Fusion => return None,
    })
}

/// Reads the instance with costs of the chosen type and writes it to the
/// output in the format of its extension.
fn convert_with(args: &ConvertArgs) -> Result<(), String> {
    let (instance, output) = (args.instance.as_path(), args.output.as_path());
    if args.fold && args.cost_type != CostType::Lex {
        Cli::command()
            .error(ErrorKind::ArgumentConflict, "--fold applies only to --cost-type lex")
            .exit();
    }
    match args.cost_type {
        CostType::I64 => write(&read_as::<i64>(instance)?, output),
        CostType::I128 => write(&read_as::<i128>(instance)?, output),
        CostType::Lex => match lex_size(instance)? {
            2 => convert_lex(&read_as::<Lex<2>>(instance)?, output, args.fold),
            4 => convert_lex(&read_as::<Lex<4>>(instance)?, output, args.fold),
            _ => convert_lex(&read_as::<Lex<8>>(instance)?, output, args.fold),
        },
    }
}

/// Reads `instance` with `C` costs, as `solve` does.
fn read_as<C: FileCost + RecordedCost>(instance: &Path) -> Result<Instance<C>, String> {
    // Every adapter of the family reads the same formats.
    read(&BruteForce::<C>::default(), instance).map_err(|error| error.to_string())
}

/// Writes a lexicographic `instance` to `output`, folded into `i128` costs
/// if `fold` is set. Only `.pbqp` holds it unfolded.
fn convert_lex<const K: usize>(instance: &Instance<Lex<K>>, output: &Path, fold: bool) -> Result<(), String> {
    if fold {
        let folded = lex::fold(instance).map_err(|error| format!("cannot fold the costs: {error}"))?;
        return write(&folded, output);
    }
    match output.extension().and_then(|extension| extension.to_str()) {
        Some(extension @ ("cfn" | "wcsp" | "opb")) => {
            Err(format!("lexicographic costs need --fold to be written as .{extension}"))
        }
        _ => write(instance, output),
    }
}

/// Writes `instance` to `output` in the format of its extension.
fn write<C: FileCost + ProofCost>(instance: &Instance<C>, output: &Path) -> Result<(), String> {
    let mut bytes = Vec::new();
    let written = match output.extension().and_then(|extension| extension.to_str()) {
        Some("cfn") => cfn::write(instance, &mut bytes).map_err(|error| error.to_string()),
        Some("wcsp") => wcsp::write(instance, &mut bytes).map_err(|error| error.to_string()),
        Some("pbqp") => pbqp::write(instance, &mut bytes).map_err(|error| error.to_string()),
        Some("opb") => write_opb(instance, &mut bytes).map_err(|error| error.to_string()),
        _ => Err("the output must end in .cfn, .wcsp, .pbqp or .opb".to_owned()),
    };
    let cannot_write = |reason: String| format!("cannot write {}: {reason}", output.display());
    written.map_err(cannot_write)?;
    fs::write(output, bytes).map_err(|error| cannot_write(error.to_string()))
}
