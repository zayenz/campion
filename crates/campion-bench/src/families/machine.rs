//! The generator sources of the machine-scheduling family and the tests of its manifests.

use campion_machine_scheduling::formats::{intervals, machine};
use campion_machine_scheduling::generators::{
    self as machine_generators, Environment, IntervalParameters, Parameters as MachineParameters,
};
use campion_machine_scheduling::intervals::IntervalInstance;
use campion_machine_scheduling::{Instance as MachineInstance, Objective as MachineObjective};
use serde::Deserialize;

/// The seed and parameters of a single-machine instance from
/// [`machine_generators::generate`].
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedSingleMachine {
    seed: u64,
    jobs: usize,
    objective: SingleMachineObjective,
    max_processing_time: u32,
    /// The latest release date. Every job is released at 0 without it.
    #[serde(default)]
    max_release_date: Option<u32>,
    #[serde(default)]
    max_due_date: Option<u32>,
    #[serde(default)]
    max_weight: Option<u32>,
    /// The most breakpoints in each job's step table, for the `fmax` objective only.
    #[serde(default)]
    max_steps: Option<u32>,
    /// The chance, in percent, that a pair of jobs has a precedence.
    #[serde(default)]
    precedence_percent: u32,
    /// Whether jobs may be split into pieces.
    #[serde(default)]
    preemptive: bool,
}

/// The objective of a [`GeneratedSingleMachine`] instance, named as in the native
/// machine-scheduling format.
#[derive(Debug, Clone, Copy, Deserialize)]
pub enum SingleMachineObjective {
    #[serde(rename = "lmax")]
    MaxLateness,
    #[serde(rename = "sum-wc")]
    WeightedCompletion,
    #[serde(rename = "sum-u")]
    LateJobs,
    #[serde(rename = "sum-wu")]
    WeightedLateJobs,
    #[serde(rename = "sum-wt")]
    WeightedTardiness,
    #[serde(rename = "fmax")]
    MaxCost,
}

impl GeneratedSingleMachine {
    /// Generates the instance and returns its native file, or the reason the parameters
    /// give no instance.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let instance = self.instance()?;
        let mut file = Vec::new();
        machine::write(&instance, &mut file).expect("a vector cannot fail");
        Ok(file)
    }

    fn instance(&self) -> Result<MachineInstance, String> {
        let objective = match self.objective {
            SingleMachineObjective::MaxLateness => MachineObjective::MaxLateness,
            SingleMachineObjective::WeightedCompletion => MachineObjective::WeightedCompletion,
            SingleMachineObjective::LateJobs => MachineObjective::LateJobs,
            SingleMachineObjective::WeightedLateJobs => MachineObjective::WeightedLateJobs,
            SingleMachineObjective::WeightedTardiness => MachineObjective::WeightedTardiness,
            SingleMachineObjective::MaxCost => MachineObjective::MaxCost,
        };
        let parameters = MachineParameters {
            jobs: self.jobs,
            environment: Environment::Single,
            objective,
            max_processing_time: self.max_processing_time,
            max_release_date: self.max_release_date,
            max_due_date: self.max_due_date,
            max_weight: self.max_weight,
            max_steps: self.max_steps,
            precedence_percent: self.precedence_percent,
            preemptive: self.preemptive,
        };
        machine_generators::generate(&parameters, self.seed).map_err(|error| error.to_string())
    }
}

/// The seed and parameters of an instance on identical machines from
/// [`machine_generators::generate`], without release dates, due dates, weights or
/// precedences.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedIdenticalMachines {
    seed: u64,
    jobs: usize,
    machines: usize,
    objective: IdenticalMachinesObjective,
    max_processing_time: u32,
    /// Whether jobs may be split into pieces.
    #[serde(default)]
    preemptive: bool,
}

/// The objective of a [`GeneratedIdenticalMachines`] instance, named as in the native
/// machine-scheduling format.
#[derive(Debug, Clone, Copy, Deserialize)]
pub enum IdenticalMachinesObjective {
    #[serde(rename = "cmax")]
    Makespan,
    #[serde(rename = "sum-wc")]
    WeightedCompletion,
}

impl GeneratedIdenticalMachines {
    /// Generates the instance and returns its native file, or the reason the parameters
    /// give no instance.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let instance = self.instance()?;
        let mut file = Vec::new();
        machine::write(&instance, &mut file).expect("a vector cannot fail");
        Ok(file)
    }

    fn instance(&self) -> Result<MachineInstance, String> {
        let objective = match self.objective {
            IdenticalMachinesObjective::Makespan => MachineObjective::Makespan,
            IdenticalMachinesObjective::WeightedCompletion => MachineObjective::WeightedCompletion,
        };
        let parameters = MachineParameters {
            jobs: self.jobs,
            environment: Environment::Identical {
                machines: self.machines,
            },
            objective,
            max_processing_time: self.max_processing_time,
            max_release_date: None,
            max_due_date: None,
            max_weight: None,
            max_steps: None,
            precedence_percent: 0,
            preemptive: self.preemptive,
        };
        machine_generators::generate(&parameters, self.seed).map_err(|error| error.to_string())
    }
}

/// The seed and parameters of an R||sum Cj instance from [`machine_generators::generate`],
/// without release dates, due dates, weights or precedences.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedUnrelatedMachines {
    seed: u64,
    jobs: usize,
    machines: usize,
    max_processing_time: u32,
}

impl GeneratedUnrelatedMachines {
    /// Generates the instance and returns its native file, or the reason the parameters
    /// give no instance.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let instance = self.instance()?;
        let mut file = Vec::new();
        machine::write(&instance, &mut file).expect("a vector cannot fail");
        Ok(file)
    }

    fn instance(&self) -> Result<MachineInstance, String> {
        let parameters = MachineParameters {
            jobs: self.jobs,
            environment: Environment::Unrelated {
                machines: self.machines,
            },
            objective: MachineObjective::WeightedCompletion,
            max_processing_time: self.max_processing_time,
            max_release_date: None,
            max_due_date: None,
            max_weight: None,
            max_steps: None,
            precedence_percent: 0,
            preemptive: false,
        };
        machine_generators::generate(&parameters, self.seed).map_err(|error| error.to_string())
    }
}

/// The seed and parameters of a fixed-interval instance from
/// [`machine_generators::generate_intervals`].
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedIntervals {
    seed: u64,
    intervals: usize,
    max_start: u32,
    max_length: u32,
    /// The largest weight. Every weight is 1 without it.
    #[serde(default)]
    max_weight: Option<u32>,
}

impl GeneratedIntervals {
    /// Generates the instance and returns its native file, or the reason the parameters
    /// give no instance.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let instance = self.instance()?;
        let mut file = Vec::new();
        intervals::write(&instance, &mut file).expect("a vector cannot fail");
        Ok(file)
    }

    fn instance(&self) -> Result<IntervalInstance, String> {
        let parameters = IntervalParameters {
            intervals: self.intervals,
            max_start: self.max_start,
            max_length: self.max_length,
            max_weight: self.max_weight,
        };
        machine_generators::generate_intervals(&parameters, self.seed).map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::fmt::Debug;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process;

    use campion_core::{Limits, Solution, SolutionChecker, Status};
    use campion_graph::assignment::DenseInstance;
    use campion_machine_scheduling::intervals::IntervalId;
    use campion_machine_scheduling::runner::{
        ActivitySelection, Assignment, Carlier, Edd, IntervalPartitioning, Jps, Lawler, LawlerMoore, List, Lpt,
        McNaughton, MooreHodgson, Placement, Smith, Spt, Stretch, SubsetDp, WeightedIntervals,
    };
    use campion_machine_scheduling::{
        JobId, MachineId, Piece, Schedule, Sequence, activity_selection, assignment, brute_force, carlier, edd,
        interval_partitioning, jps, lawler, lawler_moore, list, lpt, mcnaughton, moore_hodgson, smith, spt,
        weighted_intervals,
    };
    use campion_runner::{Adapter, CostValue, RunRecord, run};

    use super::*;
    use crate::cache::Cache;
    use crate::manifest::{Manifest, Source};

    #[test]
    fn the_smith_manifest_holds_checked_results() {
        assert_machine_manifest_checks("machine-smith", Smith, smith::solve);
    }

    #[test]
    fn the_edd_manifest_holds_checked_results() {
        assert_machine_manifest_checks("machine-edd", Edd, edd::solve);
    }

    #[test]
    fn the_moore_hodgson_manifest_holds_checked_results() {
        assert_machine_manifest_checks("machine-moore-hodgson", MooreHodgson, moore_hodgson::solve);
    }

    #[test]
    fn the_lawler_moore_manifest_holds_checked_results() {
        assert_machine_manifest_checks("machine-lawler-moore", LawlerMoore, lawler_moore::solve);
    }

    #[test]
    fn the_lawler_manifest_holds_checked_results() {
        assert_machine_manifest_checks("machine-lawler", Lawler, lawler::solve);
    }

    #[test]
    fn the_mcnaughton_manifest_holds_checked_results() {
        let solve = |instance: &MachineInstance| {
            let result = mcnaughton::solve(instance).unwrap();
            (result.schedule, result.value)
        };
        assert_identical_manifest_checks("machine-mcnaughton", McNaughton, solve, stretches);
    }

    #[test]
    fn the_list_manifest_holds_checked_results() {
        let solve = |instance: &MachineInstance| {
            let approximation = list::solve(instance).unwrap();
            (approximation.schedule, approximation.value)
        };
        assert_identical_manifest_checks("machine-list", List, solve, placements);
    }

    #[test]
    fn the_lpt_manifest_holds_checked_results() {
        let solve = |instance: &MachineInstance| {
            let approximation = lpt::solve(instance).unwrap();
            (approximation.schedule, approximation.value)
        };
        assert_identical_manifest_checks("machine-lpt", Lpt, solve, placements);
    }

    #[test]
    fn the_spt_manifest_holds_checked_results() {
        let solve = |instance: &MachineInstance| {
            let result = spt::solve(instance).unwrap();
            (result.schedule, result.value)
        };
        assert_identical_manifest_checks("machine-spt", Spt, solve, placements);
    }

    /// Runs Jackson's preemptive schedule on each entry of its manifest, solves each
    /// instance again, checks the schedule and that the bound of the witness, computed
    /// from the instance, equals the maximum lateness, and compares them with the run
    /// record.
    #[test]
    fn the_jps_manifest_holds_checked_results() {
        let name = "machine-jps";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, Jps.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&Jps, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record), None, "{}", entry.name);

            let Source::SingleMachine(generator) = &entry.source else {
                panic!("{} is not generated on one machine", entry.name);
            };
            let instance = generator.instance().unwrap();
            let result = jps::solve(&instance).unwrap();
            let checked = Solution::new(result.schedule.clone(), result.value).unwrap();
            assert_eq!(instance.check(&checked), Ok(()), "{}", entry.name);
            assert_eq!(
                witness_bound(&instance, &result.witness),
                result.value,
                "{}",
                entry.name
            );

            let solution = record.solution.unwrap();
            assert_eq!(solution.cost, CostValue::Integer(result.value.into()), "{}", entry.name);
            assert_eq!(solution.certificate, stretches(&result.schedule), "{}", entry.name);
            let witness: Vec<usize> = result.witness.iter().map(|job| job.index()).collect();
            assert_eq!(record.witness, Some(witness), "{}", entry.name);
        }
        fs::remove_dir_all(directory).unwrap();
    }

    /// The most jobs of an entry that the manifest test also solves with the brute-force
    /// oracle.
    const ORACLE_JOBS: usize = 8;

    /// Runs Carlier's branch and bound on each entry of its manifest, solves each instance
    /// again, checks the schedule, confirms the optimum of small entries with the
    /// brute-force oracle and compares the result with the run record.
    #[test]
    fn the_carlier_manifest_holds_checked_results() {
        let name = "machine-carlier";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, Carlier.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&Carlier, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record), None, "{}", entry.name);
            assert_eq!(record.status, Status::Optimal, "{}", entry.name);

            let Source::SingleMachine(generator) = &entry.source else {
                panic!("{} is not generated on one machine", entry.name);
            };
            let instance = generator.instance().unwrap();
            let report = carlier::solve(&instance, manifest.limits()).unwrap();
            let result = report.outcome.solution().unwrap();
            let checked = Solution::new(result.assignment().clone(), result.cost()).unwrap();
            assert_eq!(instance.check(&checked), Ok(()), "{}", entry.name);
            if instance.job_count() <= ORACLE_JOBS {
                let oracle = brute_force::solve(&instance, Limits::default()).unwrap();
                assert_eq!(oracle.outcome.status(), Status::Optimal, "{}", entry.name);
                assert_eq!(
                    oracle.outcome.solution().unwrap().cost(),
                    result.cost(),
                    "{}",
                    entry.name
                );
            }

            let solution = record.solution.unwrap();
            assert_eq!(
                solution.cost,
                CostValue::Integer(result.cost().into()),
                "{}",
                entry.name
            );
            assert_eq!(solution.certificate, placements(result.assignment()), "{}", entry.name);
        }
        fs::remove_dir_all(directory).unwrap();
    }

    /// Runs the subset dynamic program on each entry of its manifest, checks the schedule
    /// of its run record with the instance's checker and confirms the optimum of small
    /// entries with the brute-force oracle. The program is not run twice, since its largest
    /// entry takes seconds in a debug build.
    #[test]
    fn the_subset_dp_manifest_holds_checked_results() {
        let name = "machine-subset-dp";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, SubsetDp.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&SubsetDp, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record), None, "{}", entry.name);
            assert_eq!(record.status, Status::Optimal, "{}", entry.name);

            let Source::SingleMachine(generator) = &entry.source else {
                panic!("{} is not generated on one machine", entry.name);
            };
            let instance = generator.instance().unwrap();
            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has a cost that is not an integer", entry.name);
            };
            let cost = i64::try_from(cost).unwrap();
            let schedule: Schedule = solution
                .certificate
                .iter()
                .enumerate()
                .map(|(job, placement)| {
                    let job = JobId::new(job);
                    Piece {
                        machine: MachineId::new(placement.machine),
                        job,
                        start: placement.start,
                        end: placement.start + instance.processing_time(job).unwrap(),
                    }
                })
                .collect();
            let checked = Solution::new(schedule, cost).unwrap();
            assert_eq!(instance.check(&checked), Ok(()), "{}", entry.name);
            if instance.job_count() <= ORACLE_JOBS {
                let oracle = brute_force::solve(&instance, Limits::default()).unwrap();
                assert_eq!(oracle.outcome.status(), Status::Optimal, "{}", entry.name);
                assert_eq!(oracle.outcome.solution().unwrap().cost(), cost, "{}", entry.name);
            }
        }
        fs::remove_dir_all(directory).unwrap();
    }

    /// Returns min r(Ω) + p(Ω) − max d(Ω) for the non-empty set Ω of `jobs`.
    fn witness_bound(instance: &MachineInstance, jobs: &[JobId]) -> i64 {
        let earliest_release = jobs.iter().map(|&job| instance.release_date(job)).min().unwrap();
        let work: i64 = jobs.iter().map(|&job| instance.processing_time(job).unwrap()).sum();
        let latest_due_date = jobs.iter().map(|&job| instance.due_date(job).unwrap()).max().unwrap();
        earliest_release + work - latest_due_date
    }

    /// Runs the assignment on each entry of its manifest, solves each instance again,
    /// checks the schedule and its potentials and compares them with the run record.
    #[test]
    fn the_assignment_manifest_holds_checked_results() {
        let name = "machine-assignment";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, Assignment.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&Assignment, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record), None, "{}", entry.name);

            let Source::UnrelatedMachines(generator) = &entry.source else {
                panic!("{} is not generated on unrelated machines", entry.name);
            };
            let instance = generator.instance().unwrap();
            let result = assignment::solve(&instance).unwrap();
            let checked = Solution::new(result.schedule.clone(), result.value).unwrap();
            assert_eq!(instance.check(&checked), Ok(()), "{}", entry.name);
            let costs = assignment::slot_costs(&instance).unwrap();
            let jobs = u32::try_from(instance.job_count()).unwrap();
            let matrix = DenseInstance::new(jobs, assignment::slot_count(&instance), &costs).unwrap();
            let certificate = &result.certificate;
            let proof = matrix.check_potentials(
                &certificate.columns,
                &certificate.row_potentials,
                &certificate.column_potentials,
            );
            assert_eq!(proof, Ok(()), "{}", entry.name);

            let solution = record.solution.unwrap();
            assert_eq!(solution.cost, CostValue::Integer(result.value.into()), "{}", entry.name);
            assert_eq!(solution.certificate, placements(&result.schedule), "{}", entry.name);
            let witness = record.witness.unwrap();
            assert_eq!(witness.jobs, certificate.row_potentials, "{}", entry.name);
            assert_eq!(witness.slots, certificate.column_potentials, "{}", entry.name);
        }
        fs::remove_dir_all(directory).unwrap();
    }

    /// Runs activity selection on each entry of its manifest, solves each instance again,
    /// checks the selection with its stabbing points and compares them with the run record.
    #[test]
    fn the_activity_selection_manifest_holds_checked_results() {
        for_each_interval_entry("machine-activity-selection", ActivitySelection, |instance, record| {
            let selection = activity_selection::solve(instance).unwrap();
            let proof = instance.check_maximum_selection(&selection.intervals, &selection.points);
            assert_eq!(proof, Ok(()));
            let solution = record.solution.as_ref().unwrap();
            assert_eq!(solution.cost, CostValue::Integer(selection.intervals.len() as i128));
            assert_eq!(solution.certificate, indices(&selection.intervals));
            assert_eq!(record.witness.as_ref(), Some(&selection.points));
        });
    }

    /// Runs weighted interval scheduling on each entry of its manifest, solves each
    /// instance again, checks the selection with its weighted points and compares
    /// them with the run record.
    #[test]
    fn the_weighted_intervals_manifest_holds_checked_results() {
        for_each_interval_entry("machine-weighted-intervals", WeightedIntervals, |instance, record| {
            let selection = weighted_intervals::solve(instance);
            let proof = instance.check_weighted_points(&selection.intervals, &selection.points);
            assert_eq!(proof, Ok(()));
            let solution = record.solution.as_ref().unwrap();
            assert_eq!(solution.cost, CostValue::Integer(selection.value.into()));
            assert_eq!(solution.certificate, indices(&selection.intervals));
            assert_eq!(record.witness.as_ref(), Some(&selection.points));
        });
    }

    /// Runs interval partitioning on each entry of its manifest, solves each instance
    /// again, checks the partition with its point and compares them with the run record.
    #[test]
    fn the_interval_partitioning_manifest_holds_checked_results() {
        for_each_interval_entry(
            "machine-interval-partitioning",
            IntervalPartitioning,
            |instance, record| {
                let partition = interval_partitioning::solve(instance);
                let proof = instance.check_minimum_partition(&partition.machines, partition.point);
                assert_eq!(proof, Ok(partition.machine_count));
                let solution = record.solution.as_ref().unwrap();
                assert_eq!(solution.cost, CostValue::Integer(partition.machine_count as i128));
                let machines: Vec<usize> = partition.machines.iter().map(|machine| machine.index()).collect();
                assert_eq!(solution.certificate, machines);
                assert_eq!(record.witness.as_ref(), Some(&partition.point));
            },
        );
    }

    /// Runs `adapter` on each entry of the fixed-interval manifest `name`, checks the
    /// record against the known value and hands the generated instance and the record to
    /// `compare`.
    fn for_each_interval_entry<A>(
        name: &str,
        adapter: A,
        compare: impl Fn(&IntervalInstance, &RunRecord<A::Assignment, A::Witness>),
    ) where
        A: Adapter<Instance = IntervalInstance>,
    {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, adapter.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record), None, "{}", entry.name);

            let Source::Intervals(generator) = &entry.source else {
                panic!("{} is not a generated fixed-interval instance", entry.name);
            };
            compare(&generator.instance().unwrap(), &record);
        }
        fs::remove_dir_all(directory).unwrap();
    }

    fn indices(intervals: &[IntervalId]) -> Vec<usize> {
        intervals.iter().map(|interval| interval.index()).collect()
    }

    /// Runs `adapter` on each entry of the identical-machines manifest `name`, solves
    /// each instance again with `solve`, checks the schedule and compares its value and
    /// its `certificate` with the run record.
    fn assert_identical_manifest_checks<A>(
        name: &str,
        adapter: A,
        solve: fn(&MachineInstance) -> (Schedule, i64),
        certificate: fn(&Schedule) -> A::Assignment,
    ) where
        A: Adapter,
        A::Assignment: PartialEq + Debug,
    {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, adapter.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let Source::IdenticalMachines(generator) = &entry.source else {
                panic!("{} is not generated on identical machines", entry.name);
            };
            let instance = generator.instance().unwrap();
            let (schedule, value) = solve(&instance);
            let checked = Solution::new(schedule.clone(), value).unwrap();
            assert_eq!(instance.check(&checked), Ok(()), "{}", entry.name);
            assert_eq!(solution.cost, CostValue::Integer(value.into()), "{}", entry.name);
            assert_eq!(solution.certificate, certificate(&schedule), "{}", entry.name);
        }
        fs::remove_dir_all(directory).unwrap();
    }

    fn placements(schedule: &Schedule) -> Vec<Placement> {
        let placement = |piece: &Piece| Placement {
            machine: piece.machine.index(),
            start: piece.start,
        };
        schedule.iter().map(placement).collect()
    }

    fn stretches(schedule: &Schedule) -> Vec<Stretch> {
        let stretch = |piece: &Piece| Stretch {
            job: piece.job.index(),
            machine: piece.machine.index(),
            start: piece.start,
            end: piece.end,
        };
        schedule.iter().map(stretch).collect()
    }

    /// Runs `adapter` on each entry of the machine-scheduling manifest `name`, solves
    /// each instance again with `rule`, checks the schedule and compares it with the run
    /// record.
    fn assert_machine_manifest_checks<A, E: Debug>(
        name: &str,
        adapter: A,
        rule: fn(&MachineInstance) -> Result<Sequence, E>,
    ) where
        A: Adapter<Assignment = Vec<Placement>>,
    {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, adapter.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let Source::SingleMachine(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let instance = generator.instance().unwrap();
            let sequence = rule(&instance).unwrap();
            let checked = Solution::new(sequence.schedule.clone(), sequence.value).unwrap();
            assert_eq!(instance.check(&checked), Ok(()), "{}", entry.name);
            assert_eq!(
                solution.cost,
                CostValue::Integer(sequence.value.into()),
                "{}",
                entry.name
            );
            let starts: Vec<i64> = solution.certificate.iter().map(|placement| placement.start).collect();
            let expected: Vec<i64> = sequence.schedule.iter().map(|piece| piece.start).collect();
            assert_eq!(starts, expected, "{}", entry.name);
        }
        fs::remove_dir_all(directory).unwrap();
    }
}
