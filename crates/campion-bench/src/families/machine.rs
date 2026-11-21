//! The generator sources of the machine-scheduling family and the tests of its manifests.

use campion_machine_scheduling::formats::machine;
use campion_machine_scheduling::generators::{
    self as machine_generators, Environment, Parameters as MachineParameters,
};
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
            SingleMachineObjective::MaxCost => MachineObjective::MaxCost,
        };
        let parameters = MachineParameters {
            jobs: self.jobs,
            environment: Environment::Single,
            objective,
            max_processing_time: self.max_processing_time,
            max_release_date: None,
            max_due_date: self.max_due_date,
            max_weight: self.max_weight,
            max_steps: self.max_steps,
            precedence_percent: self.precedence_percent,
            preemptive: false,
        };
        machine_generators::generate(&parameters, self.seed).map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::fmt::Debug;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process;

    use campion_core::{Solution, SolutionChecker};
    use campion_machine_scheduling::runner::{Edd, Lawler, LawlerMoore, MooreHodgson, Placement, Smith};
    use campion_machine_scheduling::{Sequence, edd, lawler, lawler_moore, moore_hodgson, smith};
    use campion_runner::{Adapter, CostValue, run};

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
            assert_eq!(known.contradiction(&record, manifest.objective), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let Source::SingleMachine(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let instance = generator.instance().unwrap();
            let sequence = rule(&instance).unwrap();
            let checked = Solution::new(sequence.schedule.clone(), sequence.value).unwrap();
            assert_eq!(instance.check(&checked), Ok(()), "{}", entry.name);
            assert_eq!(solution.cost, CostValue::Integer(sequence.value), "{}", entry.name);
            let starts: Vec<i64> = solution.certificate.iter().map(|placement| placement.start).collect();
            let expected: Vec<i64> = sequence.schedule.iter().map(|piece| piece.start).collect();
            assert_eq!(starts, expected, "{}", entry.name);
        }
        fs::remove_dir_all(directory).unwrap();
    }
}
