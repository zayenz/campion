//! The `campion-runner` adapter for this family, behind the `runner` feature.
//!
//! ```no_run
//! use std::path::Path;
//!
//! use campion_core::Limits;
//! use campion_pbqp::runner::BruteForce;
//!
//! let adapter = BruteForce::<i64>::default();
//! let record = campion_runner::run(&adapter, Path::new("instance.pbqp.gz"), Limits::default())?;
//! println!("{:?}", record.status);
//! # Ok::<(), campion_runner::RunError>(())
//! ```
//!
//! The heuristic and exact adapters record a [`Trace`](campion_runner::Trace)
//! in the run record. An exact solve reports each improving solution and each
//! rise of its lower bound as it happens, through an [`exact::Observer`]; a
//! proof-logging solve reports those of the search that its proof logs. The
//! heuristic and beam RN find one solution, which the trace records at the end
//! of the solve, with the lower bound of an optimal result. Local search, LNS
//! and fusion report each improving solution as it happens, through the same
//! observer.

use std::collections::BTreeMap;
#[cfg(feature = "proof")]
use std::fs::{self, File};
#[cfg(feature = "proof")]
use std::io::BufWriter;
use std::marker::PhantomData;
use std::num::NonZeroUsize;
use std::ops::ControlFlow;
#[cfg(feature = "proof")]
use std::path::{Path, PathBuf};

use campion_core::{Direction, Limits, Report};
use campion_runner::{Adapter, FamilyError, RecordedCost, SolverInfo, TracedReport, Tracer};

use crate::exact::{self, ExactCost, Inputs};
use crate::formats::{self, FileCost};
use crate::heuristic::{self, Config, beam};
use crate::{Assignment, Instance, brute_force, fusion, lns, local_search};

/// Every solver id that the adapters of this module report. Each one needs an
/// entry in `algorithms.toml`, which `crates/campion/tests/registry.rs` checks.
pub const SOLVER_IDS: &[&str] = &[
    "pbqp.brute_force",
    "pbqp.rn_llvm",
    "pbqp.rn_early_llvm",
    "pbqp.rn_early_ratio",
    beam::ID,
    "pbqp.dfs_bab",
    "pbqp.dfs_bab_rii",
    "pbqp.dfs_bab_wdeg",
    "pbqp.dfs_bab_fdac",
    "pbqp.dfs_bab_edac",
    "pbqp.dfs_bab_ratio",
    "pbqp.dfs_bab_max_degree",
    "pbqp.dfs_bab_wdeg_fdac",
    "pbqp.dfs_bab_wdeg_edac",
    "pbqp.dfs_bab_wdeg_fdac_rii",
    "pbqp.dfs_bab_wdeg_edac_rii",
    "pbqp.hbfs_wdeg_edac",
    "pbqp.dfs_bab_wdeg_edac_luby",
    "pbqp.dfs_bab_wdeg_fdac_alt",
    "pbqp.dfs_bab_wdeg_edac_alt",
    "pbqp.dfs_bab_wdeg_edac_dee",
    "pbqp.dfs_bab_wdeg_edac_dee_sns",
    "pbqp.phbfs_wdeg_edac",
    "pbqp.dhbfs_wdeg_edac",
    "pbqp.portfolio",
    "pbqp.dfs_bab_max_degree_edac",
    "pbqp.dfs_bab_edac_luby",
    "pbqp.dfs_bab_max_degree_edac_luby",
    "pbqp.hbfs_edac",
    "pbqp.hbfs_max_degree_edac",
    "pbqp.dfs_bab_wdeg_vac_root",
    "pbqp.dfs_bab_wdeg_vac",
    "pbqp.dfs_bab_wdeg_edac_ls",
    "pbqp.dfs_bab_wdeg_edac_lap",
    "pbqp.dfs_bab_wdeg_edac_subst",
    "pbqp.dfs_bab_wdeg_edac_be",
    "pbqp.portfolio_primal",
    local_search::Method::Descent.id(),
    local_search::Method::Tabu.id(),
    lns::ID,
    fusion::ID,
];

/// Runs [`brute_force::solve`] with cost type `C` on every format the crate
/// reads: `pbqp`, `pbqpgraph`, pbqp-papa `json`, `wcsp`, `cfn`, `uai` and
/// QAPLIB `dat`. Each reader keeps its default digits.
#[derive(Debug, Clone, Copy)]
pub struct BruteForce<C>(PhantomData<C>);

impl<C> Default for BruteForce<C> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<C: FileCost + RecordedCost> Adapter for BruteForce<C> {
    type Instance = Instance<C>;
    type Cost = C;
    type Assignment = Assignment;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: "pbqp.brute_force".to_owned(),
            configuration: BTreeMap::new(),
            seed: None,
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Instance<C>, FamilyError> {
        read(format, bytes)
    }

    fn digits(&self, instance: &Instance<C>) -> u32 {
        instance.digits()
    }

    fn solve(&self, instance: &Instance<C>, limits: Limits) -> Result<Report<C, Assignment>, FamilyError> {
        Ok(brute_force::solve(instance, limits)?)
    }
}

/// Runs [`heuristic::solve`] with cost type `C` under one of the named
/// configurations, on the formats that [`BruteForce`] reads. The heuristic
/// takes no limits, so a run ignores them.
#[derive(Debug, Clone, Copy)]
pub struct Heuristic<C> {
    config: Config,
    cost: PhantomData<C>,
}

impl<C> Heuristic<C> {
    /// [`Config::RN_LLVM`], `pbqp.rn_llvm`.
    pub const RN_LLVM: Self = Self::named(Config::RN_LLVM);
    /// [`Config::RN_EARLY_LLVM`], `pbqp.rn_early_llvm`.
    pub const RN_EARLY_LLVM: Self = Self::named(Config::RN_EARLY_LLVM);
    /// [`Config::RN_EARLY_RATIO`], `pbqp.rn_early_ratio`.
    pub const RN_EARLY_RATIO: Self = Self::named(Config::RN_EARLY_RATIO);

    const fn named(config: Config) -> Self {
        Self {
            config,
            cost: PhantomData,
        }
    }
}

impl<C: FileCost + RecordedCost> Adapter for Heuristic<C> {
    type Instance = Instance<C>;
    type Cost = C;
    type Assignment = Assignment;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        let id = self
            .config
            .id()
            .expect("a heuristic adapter holds a named configuration");
        SolverInfo {
            id: id.to_owned(),
            configuration: BTreeMap::new(),
            seed: None,
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Instance<C>, FamilyError> {
        read(format, bytes)
    }

    fn digits(&self, instance: &Instance<C>) -> u32 {
        instance.digits()
    }

    fn solve(&self, instance: &Instance<C>, _limits: Limits) -> Result<Report<C, Assignment>, FamilyError> {
        Ok(heuristic::solve(instance, self.config))
    }

    fn solve_traced(
        &self,
        instance: &Instance<C>,
        _limits: Limits,
    ) -> Result<TracedReport<C, Assignment>, FamilyError> {
        Ok(traced_at_end(|| heuristic::solve(instance, self.config)))
    }
}

/// Runs [`beam::solve`] with cost type `C` and one width, as `pbqp.rn_beam`,
/// on the formats that [`BruteForce`] reads. Like [`Heuristic`], it takes no
/// limits, so a run ignores them. Its configuration records the width.
#[derive(Debug, Clone, Copy)]
pub struct Beam<C> {
    config: beam::Config,
    cost: PhantomData<C>,
}

impl<C> Beam<C> {
    /// Beam RN that keeps `width` entries.
    pub fn new(width: NonZeroUsize) -> Self {
        Self {
            config: beam::Config { width },
            cost: PhantomData,
        }
    }
}

impl<C: FileCost + RecordedCost> Adapter for Beam<C> {
    type Instance = Instance<C>;
    type Cost = C;
    type Assignment = Assignment;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: beam::ID.to_owned(),
            configuration: BTreeMap::from([("width".to_owned(), self.config.width.to_string())]),
            seed: None,
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Instance<C>, FamilyError> {
        read(format, bytes)
    }

    fn digits(&self, instance: &Instance<C>) -> u32 {
        instance.digits()
    }

    fn solve(&self, instance: &Instance<C>, _limits: Limits) -> Result<Report<C, Assignment>, FamilyError> {
        Ok(beam::solve(instance, self.config))
    }

    fn solve_traced(
        &self,
        instance: &Instance<C>,
        _limits: Limits,
    ) -> Result<TracedReport<C, Assignment>, FamilyError> {
        Ok(traced_at_end(|| beam::solve(instance, self.config)))
    }
}

/// Runs a solve that finds at most one solution and returns its report with
/// a trace that records the solution and any bound at the end.
fn traced_at_end<C: RecordedCost>(solve: impl FnOnce() -> Report<C, Assignment>) -> TracedReport<C, Assignment> {
    let mut tracer = Tracer::start();
    let report = solve();
    if let Some(solution) = report.outcome.solution() {
        tracer.solution(solution.cost());
    }
    if let Some(bound) = report.outcome.bound() {
        tracer.bound(bound);
    }
    (report, Some(tracer.finish()))
}

/// Runs [`exact::solve`] with cost type `C` under a named configuration, on
/// the formats that [`BruteForce`] reads. A run passes its limits to the
/// search and gives no assumptions or warm start.
#[derive(Debug, Clone, Copy)]
pub struct Exact<C> {
    config: exact::Config,
    cost: PhantomData<C>,
}

impl<C> Exact<C> {
    /// [`exact::Config::DFS_BAB`], `pbqp.dfs_bab`.
    pub const DFS_BAB: Self = Self::named(exact::Config::DFS_BAB);
    /// [`exact::Config::DFS_BAB_RII`], `pbqp.dfs_bab_rii`.
    pub const DFS_BAB_RII: Self = Self::named(exact::Config::DFS_BAB_RII);
    /// [`exact::Config::DFS_BAB_WDEG`], `pbqp.dfs_bab_wdeg`.
    pub const DFS_BAB_WDEG: Self = Self::named(exact::Config::DFS_BAB_WDEG);
    /// [`exact::Config::DFS_BAB_FDAC`], `pbqp.dfs_bab_fdac`.
    pub const DFS_BAB_FDAC: Self = Self::named(exact::Config::DFS_BAB_FDAC);
    /// [`exact::Config::DFS_BAB_EDAC`], `pbqp.dfs_bab_edac`.
    pub const DFS_BAB_EDAC: Self = Self::named(exact::Config::DFS_BAB_EDAC);
    /// [`exact::Config::DFS_BAB_RATIO`], `pbqp.dfs_bab_ratio`.
    pub const DFS_BAB_RATIO: Self = Self::named(exact::Config::DFS_BAB_RATIO);
    /// [`exact::Config::DFS_BAB_MAX_DEGREE`], `pbqp.dfs_bab_max_degree`.
    pub const DFS_BAB_MAX_DEGREE: Self = Self::named(exact::Config::DFS_BAB_MAX_DEGREE);
    /// [`exact::Config::DFS_BAB_WDEG_FDAC`], `pbqp.dfs_bab_wdeg_fdac`.
    pub const DFS_BAB_WDEG_FDAC: Self = Self::named(exact::Config::DFS_BAB_WDEG_FDAC);
    /// [`exact::Config::DFS_BAB_WDEG_EDAC`], `pbqp.dfs_bab_wdeg_edac`.
    pub const DFS_BAB_WDEG_EDAC: Self = Self::named(exact::Config::DFS_BAB_WDEG_EDAC);
    /// [`exact::Config::DFS_BAB_WDEG_FDAC_RII`], `pbqp.dfs_bab_wdeg_fdac_rii`.
    pub const DFS_BAB_WDEG_FDAC_RII: Self = Self::named(exact::Config::DFS_BAB_WDEG_FDAC_RII);
    /// [`exact::Config::DFS_BAB_WDEG_EDAC_RII`], `pbqp.dfs_bab_wdeg_edac_rii`.
    pub const DFS_BAB_WDEG_EDAC_RII: Self = Self::named(exact::Config::DFS_BAB_WDEG_EDAC_RII);
    /// [`exact::Config::HBFS_WDEG_EDAC`], `pbqp.hbfs_wdeg_edac`.
    pub const HBFS_WDEG_EDAC: Self = Self::named(exact::Config::HBFS_WDEG_EDAC);
    /// [`exact::Config::DFS_BAB_WDEG_EDAC_LUBY`], `pbqp.dfs_bab_wdeg_edac_luby`.
    pub const DFS_BAB_WDEG_EDAC_LUBY: Self = Self::named(exact::Config::DFS_BAB_WDEG_EDAC_LUBY);
    /// [`exact::Config::DFS_BAB_WDEG_FDAC_ALT`], `pbqp.dfs_bab_wdeg_fdac_alt`.
    pub const DFS_BAB_WDEG_FDAC_ALT: Self = Self::named(exact::Config::DFS_BAB_WDEG_FDAC_ALT);
    /// [`exact::Config::DFS_BAB_WDEG_EDAC_ALT`], `pbqp.dfs_bab_wdeg_edac_alt`.
    pub const DFS_BAB_WDEG_EDAC_ALT: Self = Self::named(exact::Config::DFS_BAB_WDEG_EDAC_ALT);
    /// [`exact::Config::DFS_BAB_WDEG_EDAC_DEE`], `pbqp.dfs_bab_wdeg_edac_dee`.
    pub const DFS_BAB_WDEG_EDAC_DEE: Self = Self::named(exact::Config::DFS_BAB_WDEG_EDAC_DEE);
    /// [`exact::Config::DFS_BAB_WDEG_EDAC_DEE_SNS`], `pbqp.dfs_bab_wdeg_edac_dee_sns`.
    pub const DFS_BAB_WDEG_EDAC_DEE_SNS: Self = Self::named(exact::Config::DFS_BAB_WDEG_EDAC_DEE_SNS);
    /// [`exact::Config::DFS_BAB_MAX_DEGREE_EDAC`], `pbqp.dfs_bab_max_degree_edac`.
    pub const DFS_BAB_MAX_DEGREE_EDAC: Self = Self::named(exact::Config::DFS_BAB_MAX_DEGREE_EDAC);
    /// [`exact::Config::DFS_BAB_EDAC_LUBY`], `pbqp.dfs_bab_edac_luby`.
    pub const DFS_BAB_EDAC_LUBY: Self = Self::named(exact::Config::DFS_BAB_EDAC_LUBY);
    /// [`exact::Config::DFS_BAB_MAX_DEGREE_EDAC_LUBY`], `pbqp.dfs_bab_max_degree_edac_luby`.
    pub const DFS_BAB_MAX_DEGREE_EDAC_LUBY: Self = Self::named(exact::Config::DFS_BAB_MAX_DEGREE_EDAC_LUBY);
    /// [`exact::Config::HBFS_EDAC`], `pbqp.hbfs_edac`.
    pub const HBFS_EDAC: Self = Self::named(exact::Config::HBFS_EDAC);
    /// [`exact::Config::HBFS_MAX_DEGREE_EDAC`], `pbqp.hbfs_max_degree_edac`.
    pub const HBFS_MAX_DEGREE_EDAC: Self = Self::named(exact::Config::HBFS_MAX_DEGREE_EDAC);
    /// [`exact::Config::DFS_BAB_WDEG_VAC_ROOT`], `pbqp.dfs_bab_wdeg_vac_root`.
    pub const DFS_BAB_WDEG_VAC_ROOT: Self = Self::named(exact::Config::DFS_BAB_WDEG_VAC_ROOT);
    /// [`exact::Config::DFS_BAB_WDEG_VAC`], `pbqp.dfs_bab_wdeg_vac`.
    pub const DFS_BAB_WDEG_VAC: Self = Self::named(exact::Config::DFS_BAB_WDEG_VAC);
    /// [`exact::Config::DFS_BAB_WDEG_EDAC_LS`], `pbqp.dfs_bab_wdeg_edac_ls`.
    pub const DFS_BAB_WDEG_EDAC_LS: Self = Self::named(exact::Config::DFS_BAB_WDEG_EDAC_LS);
    /// [`exact::Config::DFS_BAB_WDEG_EDAC_LAP`], `pbqp.dfs_bab_wdeg_edac_lap`.
    pub const DFS_BAB_WDEG_EDAC_LAP: Self = Self::named(exact::Config::DFS_BAB_WDEG_EDAC_LAP);
    /// [`exact::Config::DFS_BAB_WDEG_EDAC_SUBST`], `pbqp.dfs_bab_wdeg_edac_subst`.
    pub const DFS_BAB_WDEG_EDAC_SUBST: Self = Self::named(exact::Config::DFS_BAB_WDEG_EDAC_SUBST);
    /// [`exact::Config::DFS_BAB_WDEG_EDAC_BE`], `pbqp.dfs_bab_wdeg_edac_be`.
    pub const DFS_BAB_WDEG_EDAC_BE: Self = Self::named(exact::Config::DFS_BAB_WDEG_EDAC_BE);

    const fn named(config: exact::Config) -> Self {
        Self {
            config,
            cost: PhantomData,
        }
    }
}

impl<C: FileCost + RecordedCost + ExactCost> Adapter for Exact<C> {
    type Instance = Instance<C>;
    type Cost = C;
    type Assignment = Assignment;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        let id = self.config.id().expect("an exact adapter holds a named configuration");
        SolverInfo {
            id: id.to_owned(),
            configuration: BTreeMap::new(),
            seed: None,
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Instance<C>, FamilyError> {
        read(format, bytes)
    }

    fn digits(&self, instance: &Instance<C>) -> u32 {
        instance.digits()
    }

    fn solve(&self, instance: &Instance<C>, limits: Limits) -> Result<Report<C, Assignment>, FamilyError> {
        Ok(self.solve_traced(instance, limits)?.0)
    }

    fn solve_traced(&self, instance: &Instance<C>, limits: Limits) -> Result<TracedReport<C, Assignment>, FamilyError> {
        let inputs = Inputs {
            limits,
            ..Inputs::default()
        };
        traced(|tracer| exact::solve_observed(instance, self.config, &inputs, tracer))
    }
}

/// Runs [`local_search::solve`] with cost type `C`, one method and one seed,
/// as `pbqp.ls_descent` or `pbqp.ls_tabu`, on the formats that [`BruteForce`]
/// reads. A run passes its limits to the search, and the record names the
/// seed.
#[derive(Debug, Clone, Copy)]
pub struct LocalSearch<C> {
    config: local_search::Config,
    cost: PhantomData<C>,
}

impl<C> LocalSearch<C> {
    /// Descent with restarts seeded by `seed`, `pbqp.ls_descent`.
    pub fn descent(seed: u64) -> Self {
        Self::with(local_search::Method::Descent, seed)
    }

    /// Tabu search seeded by `seed`, `pbqp.ls_tabu`.
    pub fn tabu(seed: u64) -> Self {
        Self::with(local_search::Method::Tabu, seed)
    }

    fn with(method: local_search::Method, seed: u64) -> Self {
        Self {
            config: local_search::Config { method, seed },
            cost: PhantomData,
        }
    }
}

impl<C: FileCost + RecordedCost + ExactCost> Adapter for LocalSearch<C> {
    type Instance = Instance<C>;
    type Cost = C;
    type Assignment = Assignment;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: self.config.method.id().to_owned(),
            configuration: BTreeMap::new(),
            seed: Some(self.config.seed),
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Instance<C>, FamilyError> {
        read(format, bytes)
    }

    fn digits(&self, instance: &Instance<C>) -> u32 {
        instance.digits()
    }

    fn solve(&self, instance: &Instance<C>, limits: Limits) -> Result<Report<C, Assignment>, FamilyError> {
        Ok(self.solve_traced(instance, limits)?.0)
    }

    fn solve_traced(&self, instance: &Instance<C>, limits: Limits) -> Result<TracedReport<C, Assignment>, FamilyError> {
        let mut tracer = Tracer::start();
        let report = local_search::solve_observed(instance, self.config, limits, &mut tracer);
        Ok((report, Some(tracer.finish())))
    }
}

/// Runs [`lns::solve`] with cost type `C` and one seed, as `pbqp.lns`, on the
/// formats that [`BruteForce`] reads. A run passes its limits to the search,
/// and the record names the seed.
#[derive(Debug, Clone, Copy)]
pub struct Lns<C> {
    config: lns::Config,
    cost: PhantomData<C>,
}

impl<C> Lns<C> {
    /// LNS seeded by `seed`.
    pub fn new(seed: u64) -> Self {
        Self {
            config: lns::Config { seed },
            cost: PhantomData,
        }
    }
}

impl<C: FileCost + RecordedCost + ExactCost> Adapter for Lns<C> {
    type Instance = Instance<C>;
    type Cost = C;
    type Assignment = Assignment;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: lns::ID.to_owned(),
            configuration: BTreeMap::new(),
            seed: Some(self.config.seed),
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Instance<C>, FamilyError> {
        read(format, bytes)
    }

    fn digits(&self, instance: &Instance<C>) -> u32 {
        instance.digits()
    }

    fn solve(&self, instance: &Instance<C>, limits: Limits) -> Result<Report<C, Assignment>, FamilyError> {
        Ok(self.solve_traced(instance, limits)?.0)
    }

    fn solve_traced(&self, instance: &Instance<C>, limits: Limits) -> Result<TracedReport<C, Assignment>, FamilyError> {
        let mut tracer = Tracer::start();
        let solved = lns::solve_observed(instance, self.config, limits, &mut tracer);
        Ok((solved.report, Some(tracer.finish())))
    }
}

/// Runs [`fusion::solve`] with cost type `C` and one seed, as `pbqp.fusion`,
/// on the formats that [`BruteForce`] reads. A run passes its limits to the
/// search, and the record names the seed.
#[derive(Debug, Clone, Copy)]
pub struct Fusion<C> {
    config: fusion::Config,
    cost: PhantomData<C>,
}

impl<C> Fusion<C> {
    /// Fusion seeded by `seed`.
    pub fn new(seed: u64) -> Self {
        Self {
            config: fusion::Config { seed },
            cost: PhantomData,
        }
    }
}

impl<C: FileCost + RecordedCost + ExactCost> Adapter for Fusion<C> {
    type Instance = Instance<C>;
    type Cost = C;
    type Assignment = Assignment;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: fusion::ID.to_owned(),
            configuration: BTreeMap::new(),
            seed: Some(self.config.seed),
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Instance<C>, FamilyError> {
        read(format, bytes)
    }

    fn digits(&self, instance: &Instance<C>) -> u32 {
        instance.digits()
    }

    fn solve(&self, instance: &Instance<C>, limits: Limits) -> Result<Report<C, Assignment>, FamilyError> {
        Ok(self.solve_traced(instance, limits)?.0)
    }

    fn solve_traced(&self, instance: &Instance<C>, limits: Limits) -> Result<TracedReport<C, Assignment>, FamilyError> {
        let mut tracer = Tracer::start();
        let solved = fusion::solve_observed(instance, self.config, limits, &mut tracer);
        Ok((solved.report, Some(tracer.finish())))
    }
}

/// Runs [`exact::solve`] with cost type `C` under a named configuration that
/// searches in parallel, on the formats that [`BruteForce`] reads. A run
/// passes its limits, summed over the threads, and the thread count to the
/// solve, and gives no assumptions or warm start. Its configuration records
/// the thread count.
#[derive(Debug, Clone, Copy)]
pub struct ParallelExact<C> {
    config: exact::Config,
    threads: NonZeroUsize,
    cost: PhantomData<C>,
}

impl<C> ParallelExact<C> {
    /// [`exact::Config::PHBFS_WDEG_EDAC`], `pbqp.phbfs_wdeg_edac`, on
    /// `threads` threads.
    pub fn phbfs_wdeg_edac(threads: NonZeroUsize) -> Self {
        Self {
            config: exact::Config::PHBFS_WDEG_EDAC,
            threads,
            cost: PhantomData,
        }
    }

    /// [`exact::Config::DHBFS_WDEG_EDAC`], `pbqp.dhbfs_wdeg_edac`, on up to
    /// `threads` threads.
    pub fn dhbfs_wdeg_edac(threads: NonZeroUsize) -> Self {
        Self {
            config: exact::Config::DHBFS_WDEG_EDAC,
            threads,
            cost: PhantomData,
        }
    }
}

impl<C: FileCost + RecordedCost + ExactCost> Adapter for ParallelExact<C> {
    type Instance = Instance<C>;
    type Cost = C;
    type Assignment = Assignment;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        let id = self
            .config
            .id()
            .expect("a parallel exact adapter holds a named configuration");
        let mut configuration = BTreeMap::from([("threads".to_owned(), self.threads.to_string())]);
        if let exact::Strategy::DeterministicHbfs { tasks } = self.config.strategy {
            configuration.insert("tasks".to_owned(), tasks.to_string());
        }
        SolverInfo {
            id: id.to_owned(),
            configuration,
            seed: None,
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Instance<C>, FamilyError> {
        read(format, bytes)
    }

    fn digits(&self, instance: &Instance<C>) -> u32 {
        instance.digits()
    }

    fn solve(&self, instance: &Instance<C>, limits: Limits) -> Result<Report<C, Assignment>, FamilyError> {
        Ok(self.solve_traced(instance, limits)?.0)
    }

    fn solve_traced(&self, instance: &Instance<C>, limits: Limits) -> Result<TracedReport<C, Assignment>, FamilyError> {
        let inputs = Inputs {
            limits,
            threads: self.threads,
            ..Inputs::default()
        };
        traced(|tracer| exact::solve_observed(instance, self.config, &inputs, tracer))
    }
}

/// Runs [`exact::solve_portfolio`] with cost type `C`, as `pbqp.portfolio`,
/// or as `pbqp.portfolio_primal` for [`exact::Portfolio::primal`], on the
/// formats that [`BruteForce`] reads. A run passes its limits, summed over
/// the workers, and the thread count to the solve, and gives no assumptions
/// or warm start.
///
/// Its configuration records the thread count and the printed worker list,
/// so a record keeps its meaning if the default list changes.
#[derive(Debug, Clone)]
pub struct Portfolio<C> {
    id: &'static str,
    portfolio: exact::Portfolio,
    threads: NonZeroUsize,
    cost: PhantomData<C>,
}

impl<C> Portfolio<C> {
    /// Runs the workers of `portfolio` that `threads` selects, as
    /// `pbqp.portfolio`.
    pub fn new(portfolio: exact::Portfolio, threads: NonZeroUsize) -> Self {
        Self {
            id: "pbqp.portfolio",
            portfolio,
            threads,
            cost: PhantomData,
        }
    }

    /// Runs the workers of [`exact::Portfolio::primal`] that `threads`
    /// selects, as `pbqp.portfolio_primal`.
    pub fn primal(threads: NonZeroUsize) -> Self {
        Self {
            id: "pbqp.portfolio_primal",
            ..Self::new(exact::Portfolio::primal(), threads)
        }
    }
}

impl<C: FileCost + RecordedCost + ExactCost> Adapter for Portfolio<C> {
    type Instance = Instance<C>;
    type Cost = C;
    type Assignment = Assignment;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: self.id.to_owned(),
            configuration: BTreeMap::from([
                ("threads".to_owned(), self.threads.to_string()),
                ("workers".to_owned(), self.portfolio.to_string()),
            ]),
            seed: None,
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Instance<C>, FamilyError> {
        read(format, bytes)
    }

    fn digits(&self, instance: &Instance<C>) -> u32 {
        instance.digits()
    }

    fn solve(&self, instance: &Instance<C>, limits: Limits) -> Result<Report<C, Assignment>, FamilyError> {
        Ok(self.solve_traced(instance, limits)?.0)
    }

    fn solve_traced(&self, instance: &Instance<C>, limits: Limits) -> Result<TracedReport<C, Assignment>, FamilyError> {
        let inputs = Inputs {
            limits,
            threads: self.threads,
            ..Inputs::default()
        };
        traced(|tracer| exact::solve_portfolio_observed(instance, &self.portfolio, &inputs, tracer))
    }
}

/// Runs [`proof::solve_exact_observed`](crate::proof::solve_exact_observed)
/// with `i64` costs under a named exact configuration, and writes the OPB
/// model and the VeriPB proof to two files. It reads the formats that
/// [`BruteForce`] reads, a run passes its limits to the search and gives no
/// assumptions or warm start, and the run record traces the progress of the
/// search that the proof logs, as for [`Exact`].
///
/// The two paths must name different files. They are created only after the
/// instance has been read, and if the solve then fails, the adapter removes
/// the files it created, since they hold no proof. Destinations it never
/// created are left untouched, so the caller removes nothing.
#[cfg(feature = "proof")]
#[derive(Debug, Clone)]
pub struct ProvedExact {
    exact: Exact<i64>,
    opb: PathBuf,
    proof: PathBuf,
}

#[cfg(feature = "proof")]
impl ProvedExact {
    /// Runs `exact`'s configuration, writing the model to `opb` and the proof
    /// to `proof`.
    pub fn new(exact: Exact<i64>, opb: impl Into<PathBuf>, proof: impl Into<PathBuf>) -> Self {
        Self {
            exact,
            opb: opb.into(),
            proof: proof.into(),
        }
    }
}

#[cfg(feature = "proof")]
impl Adapter for ProvedExact {
    type Instance = Instance<i64>;
    type Cost = i64;
    type Assignment = Assignment;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        self.exact.solver()
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Instance<i64>, FamilyError> {
        read(format, bytes)
    }

    fn digits(&self, instance: &Instance<i64>) -> u32 {
        instance.digits()
    }

    fn solve(&self, instance: &Instance<i64>, limits: Limits) -> Result<Report<i64, Assignment>, FamilyError> {
        Ok(self.solve_traced(instance, limits)?.0)
    }

    /// Creates the two files only once the instance has been read, and
    /// removes them if the solve fails, since what they hold is then no proof.
    /// Files that were never created are left alone.
    fn solve_traced(
        &self,
        instance: &Instance<i64>,
        limits: Limits,
    ) -> Result<TracedReport<i64, Assignment>, FamilyError> {
        if same_destination(&self.opb, &self.proof) {
            return Err(format!(
                "the model and the proof need different files, not {}",
                self.opb.display()
            )
            .into());
        }
        let opb = create(&self.opb)?;
        let proof = create(&self.proof).inspect_err(|_| remove(&[&self.opb]))?;
        let inputs = Inputs {
            limits,
            ..Inputs::default()
        };
        traced(|tracer| {
            crate::proof::solve_exact_observed(instance, self.exact.config, &inputs, opb, proof, tracer)
                .inspect_err(|_| remove(&[&self.opb, &self.proof]))
        })
    }
}

#[cfg(feature = "proof")]
fn create(path: &Path) -> Result<BufWriter<File>, String> {
    File::create(path)
        .map(BufWriter::new)
        .map_err(|error| format!("cannot create {}: {error}", path.display()))
}

#[cfg(feature = "proof")]
fn remove(paths: &[&Path]) {
    for path in paths {
        let _ = fs::remove_file(path);
    }
}

/// Returns whether two paths name the same file: equal as written, or, when
/// both exist, after resolving links and relative parts.
#[cfg(feature = "proof")]
fn same_destination(first: &Path, second: &Path) -> bool {
    first == second
        || matches!(
            (fs::canonicalize(first), fs::canonicalize(second)),
            (Ok(first), Ok(second)) if first == second
        )
}

/// Runs an exact solve that reports its progress to a fresh tracer, and
/// returns its report with the trace.
fn traced<C: RecordedCost, E: Into<FamilyError>>(
    solve: impl FnOnce(&mut Tracer<C>) -> Result<exact::Solved<C>, E>,
) -> Result<TracedReport<C, Assignment>, FamilyError> {
    let mut tracer = Tracer::start();
    let solved = solve(&mut tracer).map_err(Into::into)?;
    Ok((solved.report, Some(tracer.finish())))
}

/// Records the progress of an exact, local search or LNS solve in the run
/// record, and never stops it.
impl<C: RecordedCost> exact::Observer<C> for Tracer<C> {
    fn on_solution(&mut self, cost: C, _assignment: &[usize]) -> ControlFlow<()> {
        self.solution(cost);
        ControlFlow::Continue(())
    }

    fn on_bound(&mut self, bound: C) -> ControlFlow<()> {
        self.bound(bound);
        ControlFlow::Continue(())
    }
}

/// Reads an instance in any format the crate reads, each reader keeping its
/// default digits.
fn read<C: FileCost>(format: &str, bytes: &[u8]) -> Result<Instance<C>, FamilyError> {
    match format {
        "pbqp" => Ok(formats::pbqp::read(bytes)?),
        "pbqpgraph" => Ok(formats::pbqpgraph::read(bytes)?),
        "json" => Ok(formats::papa::read(bytes)?),
        "wcsp" => Ok(formats::wcsp::read(bytes)?),
        "cfn" => Ok(formats::cfn::read(bytes)?),
        "uai" => Ok(formats::uai::read(bytes)?),
        "dat" => Ok(formats::qaplib::read(bytes)?),
        other => Err(format!("the PBQP adapter cannot read the format '{other}'").into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solver_ids_hold_every_named_exact_configuration() {
        let missing: Vec<_> = exact::Config::NAMED
            .iter()
            .map(|&(_, id)| id)
            .filter(|id| !SOLVER_IDS.contains(id))
            .collect();
        assert_eq!(missing, Vec::<&str>::new());
    }
}
