//! The generator sources of the project-scheduling family and the tests of its manifests.

use campion_project_scheduling::Project;
use campion_project_scheduling::formats::project;
use campion_project_scheduling::generators::{self, MaximumLags, Network as ProjectNetwork, ResourceConstrained};
use serde::Deserialize;

/// The seed and parameters of a [`generators::precedence_only`] project.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedPrecedenceOnly {
    seed: u64,
    activities: usize,
    max_duration: u32,
    arc_percent: u32,
    max_lag_offset: u32,
}

impl GeneratedPrecedenceOnly {
    /// Generates the project and returns its native file, or the reason the parameters
    /// give no project.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let project = self.project()?;
        let mut file = Vec::new();
        project::write(&project, &mut file).expect("a vector cannot fail");
        Ok(file)
    }

    fn project(&self) -> Result<Project, String> {
        let network = ProjectNetwork {
            activities: self.activities,
            max_duration: self.max_duration,
            arc_percent: self.arc_percent,
            max_lag_offset: self.max_lag_offset,
        };
        generators::precedence_only(&network, self.seed).map_err(|error| error.to_string())
    }
}

/// The seed and parameters of a [`generators::maximum_lags`] project.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedMaximumLags {
    seed: u64,
    activities: usize,
    max_duration: u32,
    arc_percent: u32,
    max_lag_offset: u32,
    maximum_lag_percent: u32,
    max_slack: u32,
}

impl GeneratedMaximumLags {
    /// Generates the project and returns its native file, or the reason the parameters
    /// give no project.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let project = self.project()?;
        let mut file = Vec::new();
        project::write(&project, &mut file).expect("a vector cannot fail");
        Ok(file)
    }

    fn project(&self) -> Result<Project, String> {
        let parameters = MaximumLags {
            network: ProjectNetwork {
                activities: self.activities,
                max_duration: self.max_duration,
                arc_percent: self.arc_percent,
                max_lag_offset: self.max_lag_offset,
            },
            maximum_lag_percent: self.maximum_lag_percent,
            max_slack: self.max_slack,
        };
        generators::maximum_lags(&parameters, self.seed).map_err(|error| error.to_string())
    }
}

/// The seed and parameters of a [`generators::resource_constrained`] project.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedResourceConstrained {
    seed: u64,
    activities: usize,
    max_duration: u32,
    arc_percent: u32,
    max_extra_lag: u32,
    resources: usize,
    max_capacity: u32,
    demand_percent: u32,
}

impl GeneratedResourceConstrained {
    /// Generates the project and returns its native file, or the reason the parameters
    /// give no project.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let project = self.project()?;
        let mut file = Vec::new();
        project::write(&project, &mut file).expect("a vector cannot fail");
        Ok(file)
    }

    fn project(&self) -> Result<Project, String> {
        let parameters = ResourceConstrained {
            activities: self.activities,
            max_duration: self.max_duration,
            arc_percent: self.arc_percent,
            max_extra_lag: self.max_extra_lag,
            resources: self.resources,
            max_capacity: self.max_capacity,
            demand_percent: self.demand_percent,
        };
        generators::resource_constrained(&parameters, self.seed).map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process;

    use campion_core::{Solution, SolutionChecker};
    use campion_project_scheduling::runner::{Cpm, Multipass, ParallelSgs, SerialSgs, Stn};
    use campion_project_scheduling::serial_sgs::{self, Rule, SgsSchedule};
    use campion_project_scheduling::stn::{self, Consistency, Options as StnOptions};
    use campion_project_scheduling::{Project, cpm, multipass, parallel_sgs};
    use campion_runner::{Adapter, CostValue, run};

    use crate::cache::Cache;
    use crate::manifest::{Manifest, Source};

    #[test]
    fn the_cpm_manifest_holds_checked_results() {
        let name = "project-cpm";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, Cpm.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&Cpm, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let Source::PrecedenceOnly(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let project = generator.project().unwrap();
            let analysis = cpm::solve(&project).unwrap();
            assert_eq!(cpm::check(&project, &analysis), Ok(()), "{}", entry.name);
            assert_eq!(
                solution.cost,
                CostValue::Integer(analysis.duration.into()),
                "{}",
                entry.name
            );
            assert_eq!(solution.certificate, analysis.earliest_starts, "{}", entry.name);
        }
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_stn_manifest_holds_checked_results() {
        let name = "project-stn";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, Stn::default().solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&Stn::default(), &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record), None, "{}", entry.name);

            let solution = record.solution.unwrap();
            let Source::MaximumLags(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let project = generator.project().unwrap();
            let consistency = stn::solve(&project, StnOptions::default()).unwrap();
            assert_eq!(stn::check(&project, &consistency), Ok(()), "{}", entry.name);
            let Consistency::Consistent(analysis) = consistency else {
                panic!("{} is inconsistent", entry.name);
            };
            assert_eq!(
                solution.cost,
                CostValue::Integer(analysis.start_sum.into()),
                "{}",
                entry.name
            );
            assert_eq!(
                solution.certificate.earliest_starts, analysis.earliest_starts,
                "{}",
                entry.name
            );
        }
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_serial_sgs_manifest_holds_checked_schedules() {
        check_heuristic_manifest("project-serial-sgs", &SerialSgs::default(), |project| {
            serial_sgs::solve(project, Rule::Lft).unwrap()
        });
    }

    #[test]
    fn the_parallel_sgs_manifest_holds_checked_schedules() {
        check_heuristic_manifest("project-parallel-sgs", &ParallelSgs::default(), |project| {
            parallel_sgs::solve(project, Rule::Lft).unwrap()
        });
    }

    #[test]
    fn the_multipass_manifest_holds_checked_schedules() {
        check_heuristic_manifest("project-multipass", &Multipass, |project| {
            multipass::solve(project).unwrap().schedule
        });
    }

    /// Runs `adapter` on every entry of the manifest `name`, of at least three generated
    /// projects, and checks the run against the entry's known value and against the
    /// schedule that `solve` builds, which must pass the project's checker.
    fn check_heuristic_manifest<A>(name: &str, adapter: &A, solve: fn(&Project) -> SgsSchedule)
    where
        A: Adapter<Instance = Project, Cost = i64, Assignment = Vec<i64>, Witness = ()>,
    {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, adapter.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());

        assert!(manifest.instances.len() >= 3);
        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.contradiction(&record), None, "{}", entry.name);

            let recorded = record.solution.unwrap();
            let Source::ResourceConstrained(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let project = generator.project().unwrap();
            let schedule = solve(&project);
            let solution = Solution::new(schedule.starts.clone(), schedule.makespan).unwrap();
            assert_eq!(project.check(&solution), Ok(()), "{}", entry.name);
            assert_eq!(
                recorded.cost,
                CostValue::Integer(schedule.makespan.into()),
                "{}",
                entry.name
            );
            assert_eq!(recorded.certificate, schedule.starts, "{}", entry.name);
        }
        fs::remove_dir_all(directory).unwrap();
    }
}
