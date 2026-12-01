//! The `campion pbqp` subcommands.

use std::fs;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use campion_core::Limits;
use campion_pbqp::Instance;
use campion_pbqp::exact::ExactCost;
use campion_pbqp::formats::{FileCost, cfn, pbqp, wcsp};
use campion_pbqp::proof::{ProofCost, write_opb};
use campion_pbqp::runner::{BruteForce, Exact, Fusion, Heuristic, ParallelExact, ProvedExact};
use campion_runner::{RecordedCost, read};
use clap::error::ErrorKind;
use clap::{Args, CommandFactory, Subcommand, ValueEnum};

use crate::{Cli, ERROR_EXIT, EXIT_CODES, parse_seconds, solve_with_limits};

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Solve an instance with the chosen algorithm
    #[command(after_help = EXIT_CODES)]
    Solve(SolveArgs),
    /// Write an instance in another format, so that other solvers can read it
    Convert(ConvertArgs),
}

/// Runs `command` and returns the exit code of its result.
pub(crate) fn run(command: Command) -> ExitCode {
    match command {
        Command::Solve(args) => solve_pbqp(&args),
        Command::Convert(args) => match convert_with(args.cost_type, &args.instance, &args.output) {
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
    /// `dfs-bab-wdeg-edac-lap` adds the LAP clique bound, which writes no
    /// proof, `dfs-bab-wdeg-edac-subst` prunes options by improving
    /// substitutions at the root, which writes no proof either,
    /// `dfs-bab-wdeg-edac-be` solves a narrow residual problem at the root
    /// by bucket elimination, which writes no proof either, and
    /// brute force
    /// prove optimality, and the RN heuristics find a solution fast without
    /// proving it optimal, as does `fusion`, which improves on them by fusing
    /// pairs of solutions from a pool
    #[arg(long, value_enum, default_value_t = PbqpAlgorithm::DfsBabWdegEdac)]
    algorithm: PbqpAlgorithm,

    /// The seed of fusion's random draws, by default 0
    #[arg(long)]
    seed: Option<u64>,

    /// The number of search threads of `phbfs-wdeg-edac`, which needs it
    #[arg(long, value_name = "COUNT")]
    threads: Option<NonZeroUsize>,

    /// Stop the solve after this many seconds, with the best solution found
    #[arg(long, value_name = "SECONDS", value_parser = parse_seconds)]
    time_limit: Option<Duration>,

    /// Write the OPB model that the proof refers to, with `--proof`
    #[arg(long, value_name = "PATH", requires = "proof")]
    opb: Option<PathBuf>,

    /// Write a VeriPB proof of the result's bounds, with `--opb`. The proof
    /// logs every solution found and the search. A finished solve proves its
    /// result; a stopped one proves the root's lower bound, or under
    /// `hbfs-wdeg-edac` the lower bound it reports. Only the sequential
    /// branch-and-bound algorithms write proofs.
    /// Both files are removed if the solve fails
    #[arg(long, value_name = "PATH", requires = "opb")]
    proof: Option<PathBuf>,

    /// Keep the root's Δ-certificate in the run record's witness, beside the
    /// root bound it proves, for the branch-and-bound algorithms. The record
    /// is then as large as the instance; without the flag it keeps only the
    /// bound
    #[arg(long)]
    record_certificate: bool,

    /// Cost type: `i64` (default) or `i128`, which holds instances whose
    /// summed costs exceed i64, up to about 1.7e38, exactly but more slowly.
    /// Both write proofs; only `i64` has a root certificate
    #[arg(long, value_enum, default_value_t = CostType::I64)]
    cost_type: CostType,

    /// Print the JSON run record instead of a summary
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

    /// Cost type to read the instance with: `i64` (default) or `i128`, which
    /// holds instances whose summed costs exceed i64. `.wcsp` needs an upper
    /// bound that fits i64
    #[arg(long, value_enum, default_value_t = CostType::I64)]
    cost_type: CostType,
}

/// The exact integer cost type of a run (D2).
#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum CostType {
    #[value(name = "i64")]
    I64,
    #[value(name = "i128")]
    I128,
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
    Fusion,
}

fn solve_pbqp(args: &SolveArgs) -> ExitCode {
    if args.seed.is_some() && !matches!(args.algorithm, PbqpAlgorithm::Fusion) {
        Cli::command()
            .error(ErrorKind::ArgumentConflict, "--seed applies only to fusion")
            .exit();
    }
    let is_parallel = matches!(args.algorithm, PbqpAlgorithm::PhbfsWdegEdac);
    if args.threads.is_some() && !is_parallel {
        Cli::command()
            .error(ErrorKind::ArgumentConflict, "--threads applies only to phbfs-wdeg-edac")
            .exit();
    }
    let is_sequential = sequential_exact::<i64>(args.algorithm).is_some();
    if args.record_certificate && !is_sequential && !is_parallel {
        Cli::command()
            .error(
                ErrorKind::ArgumentConflict,
                "--record-certificate applies only to the branch-and-bound algorithms",
            )
            .exit();
    }
    if let (Some(opb), Some(proof)) = (&args.opb, &args.proof) {
        if sequential_exact::<i64>(args.algorithm).is_none() {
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
    }
}

/// Solves with a proof, with costs of type `C`, once the arguments are
/// checked.
fn solve_proved<C: FileCost + RecordedCost + ProofCost>(args: &SolveArgs, opb: &Path, proof: &Path) -> ExitCode {
    let exact = sequential_exact::<C>(args.algorithm).expect("solve_pbqp checked that the algorithm writes proofs");
    let adapter = ProvedExact::new(exact.record_certificate(args.record_certificate), opb, proof);
    solve_with_limits(&adapter, &args.instance, limits(args), args.json)
}

fn limits(args: &SolveArgs) -> Limits {
    Limits {
        time: args.time_limit,
        ..Limits::default()
    }
}

/// Solves without a proof, with costs of type `C`, once the arguments are
/// checked.
fn solve_typed<C: FileCost + RecordedCost + ExactCost>(args: &SolveArgs) -> ExitCode {
    let (instance, limits, json) = (&args.instance, limits(args), args.json);
    let sequential =
        sequential_exact::<C>(args.algorithm).map(|exact| exact.record_certificate(args.record_certificate));
    if let Some(exact) = sequential {
        return solve_with_limits(&exact, instance, limits, json);
    }
    match args.algorithm {
        PbqpAlgorithm::BruteForce => solve_with_limits(&BruteForce::<C>::default(), instance, limits, json),
        PbqpAlgorithm::RnLlvm => solve_with_limits(&Heuristic::<C>::RN_LLVM, instance, limits, json),
        PbqpAlgorithm::RnEarlyLlvm => solve_with_limits(&Heuristic::<C>::RN_EARLY_LLVM, instance, limits, json),
        PbqpAlgorithm::RnEarlyRatio => solve_with_limits(&Heuristic::<C>::RN_EARLY_RATIO, instance, limits, json),
        PbqpAlgorithm::PhbfsWdegEdac => {
            let threads = args
                .threads
                .expect("solve_pbqp checked that phbfs-wdeg-edac has --threads");
            let adapter = ParallelExact::<C>::phbfs_wdeg_edac(threads).record_certificate(args.record_certificate);
            solve_with_limits(&adapter, instance, limits, json)
        }
        PbqpAlgorithm::Fusion => {
            let fusion = Fusion::<C>::new(args.seed.unwrap_or_default());
            solve_with_limits(&fusion, instance, limits, json)
        }
        _ => unreachable!("every sequential branch-and-bound algorithm has an adapter"),
    }
}

/// Returns the adapter of a sequential branch-and-bound `algorithm`, or
/// `None` for the others.
fn sequential_exact<C>(algorithm: PbqpAlgorithm) -> Option<Exact<C>> {
    Some(match algorithm {
        PbqpAlgorithm::DfsBab => Exact::DFS_BAB,
        PbqpAlgorithm::DfsBabWdegEdac => Exact::DFS_BAB_WDEG_EDAC,
        PbqpAlgorithm::DfsBabRii => Exact::DFS_BAB_RII,
        PbqpAlgorithm::DfsBabWdegEdacRii => Exact::DFS_BAB_WDEG_EDAC_RII,
        PbqpAlgorithm::HbfsWdegEdac => Exact::HBFS_WDEG_EDAC,
        PbqpAlgorithm::DfsBabWdegEdacLuby => Exact::DFS_BAB_WDEG_EDAC_LUBY,
        PbqpAlgorithm::DfsBabWdegEdacAlt => Exact::DFS_BAB_WDEG_EDAC_ALT,
        PbqpAlgorithm::DfsBabWdegEdacDee => Exact::DFS_BAB_WDEG_EDAC_DEE,
        PbqpAlgorithm::DfsBabWdegEdacDeeSns => Exact::DFS_BAB_WDEG_EDAC_DEE_SNS,
        PbqpAlgorithm::DfsBabWdegVacRoot => Exact::DFS_BAB_WDEG_VAC_ROOT,
        PbqpAlgorithm::DfsBabWdegVac => Exact::DFS_BAB_WDEG_VAC,
        PbqpAlgorithm::DfsBabWdegEdacLs => Exact::DFS_BAB_WDEG_EDAC_LS,
        PbqpAlgorithm::DfsBabWdegEdacLap => Exact::DFS_BAB_WDEG_EDAC_LAP,
        PbqpAlgorithm::DfsBabWdegEdacSubst => Exact::DFS_BAB_WDEG_EDAC_SUBST,
        PbqpAlgorithm::DfsBabWdegEdacBe => Exact::DFS_BAB_WDEG_EDAC_BE,
        PbqpAlgorithm::BruteForce
        | PbqpAlgorithm::RnLlvm
        | PbqpAlgorithm::RnEarlyLlvm
        | PbqpAlgorithm::RnEarlyRatio
        | PbqpAlgorithm::PhbfsWdegEdac
        | PbqpAlgorithm::Fusion => return None,
    })
}

/// Reads `instance` with costs of `cost_type` and writes it to `output` in
/// the format of its extension.
fn convert_with(cost_type: CostType, instance: &Path, output: &Path) -> Result<(), String> {
    match cost_type {
        CostType::I64 => convert::<i64>(instance, output),
        CostType::I128 => convert::<i128>(instance, output),
    }
}

/// Reads `instance` with `C` costs, as `solve` does, and writes it to
/// `output` in the format of its extension.
fn convert<C: FileCost + RecordedCost + ProofCost>(instance: &Path, output: &Path) -> Result<(), String> {
    // Every adapter of the family reads the same formats.
    let instance: Instance<C> = read(&BruteForce::<C>::default(), instance).map_err(|error| error.to_string())?;
    let mut bytes = Vec::new();
    let written = match output.extension().and_then(|extension| extension.to_str()) {
        Some("cfn") => cfn::write(&instance, &mut bytes).map_err(|error| error.to_string()),
        Some("wcsp") => wcsp::write(&instance, &mut bytes).map_err(|error| error.to_string()),
        Some("pbqp") => pbqp::write(&instance, &mut bytes).map_err(|error| error.to_string()),
        Some("opb") => write_opb(&instance, &mut bytes).map_err(|error| error.to_string()),
        _ => Err("the output must end in .cfn, .wcsp, .pbqp or .opb".to_owned()),
    };
    let cannot_write = |reason: String| format!("cannot write {}: {reason}", output.display());
    written.map_err(cannot_write)?;
    fs::write(output, bytes).map_err(|error| cannot_write(error.to_string()))
}
