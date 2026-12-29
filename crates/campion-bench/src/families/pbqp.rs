//! The solvers and generator sources of the PBQP family and the tests of its
//! manifests.

use std::num::NonZeroUsize;

use campion_pbqp::Instance;
use campion_pbqp::exact::{self, ExactCost, ParseConfigError};
use campion_pbqp::formats::{self, FileCost};
use campion_pbqp::generators::{
    Encoding, Grid, Isel, Layout, Pairwise, Priority, PriorityOrder, Regalloc, Uniform, grid, isel, layout, layout_lex,
    regalloc, uniform,
};
use campion_pbqp::heuristic::beam;
use campion_pbqp::runner::{Beam, BruteForce, Exact, Fusion, Heuristic, Lns, LocalSearch, ParallelExact, Portfolio};
use campion_runner::RecordedCost;
use serde::Deserialize;

use crate::manifest::Manifest;
use crate::options::Options;
use crate::{BenchError, EntryRunner, no_options, seeded_adapter};

/// Runs a PBQP solver's manifest with cost type `C` through `runner`, as
/// [`bench()`](crate::bench) does for the other solvers, or returns `None` if
/// `solver` is not a PBQP solver. An exact solver is any configuration in its
/// [text form](exact#configuration-text).
pub fn run_pbqp<C: FileCost + RecordedCost + ExactCost>(
    solver: &str,
    manifest: &Manifest,
    runner: &mut impl EntryRunner,
) -> Option<Result<usize, BenchError>> {
    if let Ok(config) = solver.parse::<exact::Config>() {
        return Some(if config.strategy.is_parallel() {
            runner.run(|options| parallel_exact_adapter::<C>(options, config), manifest)
        } else {
            runner.run(|options| exact_adapter::<C>(options, config), manifest)
        });
    }
    Some(match solver {
        "pbqp.brute_force" => runner.run(no_options(BruteForce::<C>::default()), manifest),
        "pbqp.rn_llvm" => runner.run(no_options(Heuristic::<C>::RN_LLVM), manifest),
        "pbqp.rn_early_llvm" => runner.run(no_options(Heuristic::<C>::RN_EARLY_LLVM), manifest),
        "pbqp.rn_early_ratio" => runner.run(no_options(Heuristic::<C>::RN_EARLY_RATIO), manifest),
        "pbqp.rn_beam" => runner.run(beam_adapter::<C>, manifest),
        "pbqp.portfolio" => runner.run(portfolio_adapter::<C>, manifest),
        "pbqp.portfolio_primal" => runner.run(
            |options| {
                let parsed = parallel_options(options)?;
                Ok(Portfolio::<C>::primal(parsed.threads).record_certificate(parsed.record_certificate))
            },
            manifest,
        ),
        "pbqp.ls_descent" => runner.run(|options| seeded_adapter(options, LocalSearch::<C>::descent), manifest),
        "pbqp.ls_tabu" => runner.run(|options| seeded_adapter(options, LocalSearch::<C>::tabu), manifest),
        "pbqp.lns" => runner.run(|options| seeded_adapter(options, Lns::<C>::new), manifest),
        "pbqp.fusion" => runner.run(|options| seeded_adapter(options, Fusion::<C>::new), manifest),
        _ => return None,
    })
}

/// Returns the text that runs of `solver` record as their solver id: for an
/// exact configuration its [canonical text](exact#configuration-text), and for
/// any other solver `solver` itself. Fails if `solver` starts with the id of
/// an exact configuration and is not the text of one.
pub fn canonical_solver(solver: &str) -> Result<String, String> {
    match solver.parse::<exact::Config>() {
        Ok(config) => Ok(config.to_string()),
        Err(ParseConfigError::UnknownId { .. }) => Ok(solver.to_owned()),
        Err(error) => Err(format!("the solver '{solver}' is not a configuration: {error}")),
    }
}

/// Builds the `pbqp.rn_beam` adapter of an entry from its options: an
/// optional `width`, by default that of [`beam::Config::default`].
fn beam_adapter<C>(options: &Options) -> Result<Beam<C>, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct BeamOptions {
        width: Option<NonZeroUsize>,
    }

    let parsed: BeamOptions = options.parse()?;
    Ok(Beam::new(parsed.width.unwrap_or(beam::Config::default().width)))
}

/// Builds the adapter of an entry for an exact configuration that searches on
/// one thread, from the entry's options: an optional `record_certificate`, by
/// default false, which makes the records keep the root certificate; see
/// [`campion_pbqp::runner`].
fn exact_adapter<C>(options: &Options, config: exact::Config) -> Result<Exact<C>, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct ExactOptions {
        #[serde(default)]
        record_certificate: bool,
    }

    let parsed: ExactOptions = options.parse()?;
    Ok(Exact::new(config).record_certificate(parsed.record_certificate))
}

/// Builds the adapter of an entry for an exact configuration that searches in
/// parallel, from the entry's options, as [`parallel_options`] reads them.
fn parallel_exact_adapter<C>(options: &Options, config: exact::Config) -> Result<ParallelExact<C>, String> {
    let parsed = parallel_options(options)?;
    Ok(ParallelExact::new(config, parsed.threads).record_certificate(parsed.record_certificate))
}

/// The options of a parallel exact PBQP solver's entry.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ParallelOptions {
    /// The thread count, which every entry gives, so that no run uses one
    /// thread by omission.
    threads: NonZeroUsize,
    /// Whether the records keep the root certificate, by default false; see
    /// [`campion_pbqp::runner`].
    #[serde(default)]
    record_certificate: bool,
}

/// Reads the options of a parallel exact PBQP solver's entry.
fn parallel_options(options: &Options) -> Result<ParallelOptions, String> {
    options.parse()
}

/// Builds the `pbqp.portfolio` adapter of an entry from its options: `threads`
/// and `record_certificate`, as in [`ParallelOptions`], and optionally
/// `workers`, the portfolio in its text form, by default
/// [`exact::Portfolio::default`].
fn portfolio_adapter<C>(options: &Options) -> Result<Portfolio<C>, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct PortfolioOptions {
        threads: NonZeroUsize,
        workers: Option<String>,
        #[serde(default)]
        record_certificate: bool,
    }

    let parsed: PortfolioOptions = options.parse()?;
    let portfolio = match parsed.workers {
        Some(text) => text.parse::<exact::Portfolio>().map_err(|error| error.to_string())?,
        None => exact::Portfolio::default(),
    };
    Ok(Portfolio::new(portfolio, parsed.threads).record_certificate(parsed.record_certificate))
}

/// The seed and parameters of a [`uniform`] instance.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedUniform {
    seed: u64,
    nodes: usize,
    max_options: usize,
    edge_percent: u32,
    forbidden_percent: u32,
    max_magnitude: u32,
}

impl GeneratedUniform {
    /// Generates the instance and returns its `.pbqp` file, or the reason the
    /// parameters give no instance. Its costs are the draws themselves, and
    /// another scale would change the file and so the entry's checksum.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let parameters = Uniform {
            nodes: self.nodes,
            max_options: self.max_options,
            edge_percent: self.edge_percent,
            forbidden_percent: self.forbidden_percent,
            max_magnitude: self.max_magnitude,
        };
        let instance = uniform(&parameters, self.seed, |draw| draw).map_err(|error| error.to_string())?;
        Ok(pbqp_file(&instance))
    }
}

/// The seed and parameters of a [`regalloc`] instance.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedRegalloc {
    seed: u64,
    nodes: usize,
    program_points: u32,
    max_live_range: u32,
    registers: usize,
    single_percent: u32,
    remat_percent: u32,
    coalesce_percent: u32,
    max_cost: u32,
}

impl GeneratedRegalloc {
    /// Generates the instance and returns its `.pbqp` file, as
    /// [`GeneratedUniform::generate`] does.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let parameters = Regalloc {
            nodes: self.nodes,
            program_points: self.program_points,
            max_live_range: self.max_live_range,
            registers: self.registers,
            single_percent: self.single_percent,
            remat_percent: self.remat_percent,
            coalesce_percent: self.coalesce_percent,
            max_cost: self.max_cost,
        };
        let instance = regalloc(&parameters, self.seed, |draw| draw).map_err(|error| error.to_string())?;
        Ok(pbqp_file(&instance))
    }
}

/// The seed and parameters of a [`grid`] instance. The pairwise term is
/// `pairwise = "potts"`, `pairwise = "random"` or
/// `pairwise = { truncated_linear = { truncation = 2 } }`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedGrid {
    seed: u64,
    width: usize,
    height: usize,
    labels: usize,
    max_cost: u32,
    pairwise: GridPairwise,
}

/// The manifest spelling of [`Pairwise`].
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum GridPairwise {
    Potts,
    TruncatedLinear { truncation: usize },
    Random,
}

impl GeneratedGrid {
    /// Generates the instance and returns its `.pbqp` file, as
    /// [`GeneratedUniform::generate`] does.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let pairwise = match self.pairwise {
            GridPairwise::Potts => Pairwise::Potts,
            GridPairwise::TruncatedLinear { truncation } => Pairwise::TruncatedLinear { truncation },
            GridPairwise::Random => Pairwise::Random,
        };
        let parameters = Grid {
            width: self.width,
            height: self.height,
            labels: self.labels,
            max_cost: self.max_cost,
            pairwise,
        };
        let instance = grid(&parameters, self.seed, |draw| draw).map_err(|error| error.to_string())?;
        Ok(pbqp_file(&instance))
    }
}

/// The seed and parameters of an [`isel`] instance.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedIsel {
    seed: u64,
    nodes: usize,
    kinds: usize,
    max_patterns: usize,
    max_operands: usize,
    convertible_percent: u32,
    max_cost: u32,
}

impl GeneratedIsel {
    /// Generates the instance and returns its `.pbqp` file, as
    /// [`GeneratedUniform::generate`] does.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let parameters = Isel {
            nodes: self.nodes,
            kinds: self.kinds,
            max_patterns: self.max_patterns,
            max_operands: self.max_operands,
            convertible_percent: self.convertible_percent,
            max_cost: self.max_cost,
        };
        let instance = isel(&parameters, self.seed, |draw| draw).map_err(|error| error.to_string())?;
        Ok(pbqp_file(&instance))
    }
}

/// The seed, parameters and encoding of a [`layout`] instance. Each priority
/// after violations is `{ max = 1, percent = 6 }`, the order is
/// `order = "listed"` or `order = "reversed"`, and the encoding is
/// `encoding = "full"`, `encoding = "feasible"` or `encoding = "lex"`, which
/// keeps the priorities as lexicographic costs, as [`layout_lex`] does.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedLayout {
    seed: u64,
    layers: usize,
    block: usize,
    skip_percent: u32,
    singleton_percent: u32,
    min_options: usize,
    median_options: usize,
    max_options: usize,
    hubs: usize,
    hub_degree: usize,
    tables: usize,
    violation_percent: u32,
    priorities: Vec<LayoutPriority>,
    order: LayoutOrder,
    encoding: LayoutEncoding,
}

/// The manifest spelling of [`Priority`].
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct LayoutPriority {
    max: u64,
    percent: u32,
}

/// The manifest spelling of [`PriorityOrder`].
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum LayoutOrder {
    Listed,
    Reversed,
}

/// The manifest spelling of [`Encoding`], and of the unfolded lexicographic
/// costs of [`layout_lex`].
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum LayoutEncoding {
    Full,
    Feasible,
    Lex,
}

impl GeneratedLayout {
    /// Generates the instance and returns its `.pbqp` file, as
    /// [`GeneratedUniform::generate`] does. It generates with `i128` costs,
    /// since the file is the instance and a run chooses its cost type when it
    /// reads it; the file of an instance that `i64` holds is the same either
    /// way. An encoding that `i128` cannot hold gives the builder's range
    /// error as the reason. The lexicographic encoding generates `Lex<8>`
    /// costs, and the file holds the priorities' own width, whatever K is.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let parameters = Layout {
            layers: self.layers,
            block: self.block,
            skip_percent: self.skip_percent,
            singleton_percent: self.singleton_percent,
            min_options: self.min_options,
            median_options: self.median_options,
            max_options: self.max_options,
            hubs: self.hubs,
            hub_degree: self.hub_degree,
            tables: self.tables,
            violation_percent: self.violation_percent,
            priorities: self
                .priorities
                .iter()
                .map(|priority| Priority {
                    max: priority.max,
                    percent: priority.percent,
                })
                .collect(),
            order: match self.order {
                LayoutOrder::Listed => PriorityOrder::Listed,
                LayoutOrder::Reversed => PriorityOrder::Reversed,
            },
        };
        let encoding = match self.encoding {
            LayoutEncoding::Full => Encoding::Full,
            LayoutEncoding::Feasible => Encoding::Feasible,
            LayoutEncoding::Lex => {
                if parameters.priorities.len() >= 8 {
                    return Err("the lexicographic encoding holds at most 7 priorities after violations".to_owned());
                }
                let instance = layout_lex::<8>(&parameters, self.seed).map_err(|error| error.to_string())?;
                return Ok(pbqp_file(&instance));
            }
        };
        let instance = layout::<i128>(&parameters, encoding, self.seed).map_err(|error| error.to_string())?;
        Ok(pbqp_file(&instance))
    }
}

fn pbqp_file<C: FileCost>(instance: &Instance<C>) -> Vec<u8> {
    let mut file = Vec::new();
    formats::pbqp::write(instance, &mut file).expect("writing to a vector cannot fail");
    file
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process;

    use campion_core::Limits;
    use campion_core::Status;
    use campion_pbqp::runner::BruteForce;
    use campion_runner::run;

    use crate::cache::Cache;
    use crate::manifest::Manifest;

    fn benchmarks() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../benchmarks")
    }

    /// Node limit zero stops every solve before its first assignment, but after
    /// the refusal of an oversized instance, so this proves the checksums and
    /// the size of the first manifest without solving it.
    #[test]
    fn the_first_manifest_materialises_within_the_size_limit() {
        let manifest = Manifest::load(&benchmarks().join("pbqp-generated.toml")).unwrap();
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let limits = Limits {
            nodes: Some(0),
            ..Limits::default()
        };

        for entry in &manifest.instances {
            let instance = cache.instance(entry).unwrap();
            let record = run(&BruteForce::<i64>::default(), &instance, limits).unwrap();
            assert_eq!(record.status, Status::Unknown);
            assert_eq!(record.instance.sha256, entry.sha256);
            assert!(entry.known.is_some(), "{}", entry.name);
        }
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_layout_manifest_materialises_its_checksums() {
        let manifest = Manifest::load(&benchmarks().join("pbqp-layout.toml")).unwrap();
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-layout-{}", process::id()));
        let cache = Cache::new(directory.clone());
        for entry in &manifest.instances {
            cache.instance(entry).unwrap();
        }
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_lex_layout_manifest_materialises_its_checksums() {
        let manifest = Manifest::load(&benchmarks().join("pbqp-layout-lex.toml")).unwrap();
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-layout-lex-{}", process::id()));
        let cache = Cache::new(directory.clone());
        for entry in &manifest.instances {
            cache.instance(entry).unwrap();
        }
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_i128_layout_manifest_materialises_its_checksums() {
        let manifest = Manifest::load(&benchmarks().join("pbqp-layout-i128.toml")).unwrap();
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-layout-i128-{}", process::id()));
        let cache = Cache::new(directory.clone());
        for entry in &manifest.instances {
            cache.instance(entry).unwrap();
        }
        fs::remove_dir_all(directory).unwrap();
    }
}
