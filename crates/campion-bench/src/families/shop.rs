//! The generator sources of the shop-scheduling family and the tests of its manifests.

use std::num::NonZeroU32;

use campion_shop_scheduling::formats::shop;
use campion_shop_scheduling::generators::{self, Parameters};
use campion_shop_scheduling::{Instance, Shop};
use serde::Deserialize;

pub mod taillard;

/// The seed and parameters of a [`generators::generate`] instance, in which every job
/// visits every machine once.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedShop {
    seed: u64,
    shop: ShopType,
    jobs: usize,
    machines: usize,
    max_processing_time: NonZeroU32,
}

/// The shop type of a [`GeneratedShop`] instance, named as in the native shop format.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShopType {
    Flow,
    Job,
    Open,
}

impl GeneratedShop {
    /// Generates the instance and returns its native file, or the reason the parameters
    /// give no instance.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let instance = self.instance()?;
        let mut file = Vec::new();
        shop::write(&instance, &mut file).expect("a vector cannot fail");
        Ok(file)
    }

    fn instance(&self) -> Result<Instance, String> {
        let shop = match self.shop {
            ShopType::Flow => Shop::Flow,
            ShopType::Job => Shop::Job,
            ShopType::Open => Shop::Open,
        };
        let parameters = Parameters {
            shop,
            jobs: self.jobs,
            machines: self.machines,
            max_processing_time: self.max_processing_time,
        };
        generators::generate(&parameters, self.seed).map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process;

    use campion_core::{Solution, SolutionChecker, Status};
    use campion_runner::{Adapter, CostValue, run};
    use campion_shop_scheduling::giffler_thompson::{self, Rule};
    use campion_shop_scheduling::runner::{GifflerThompson, Johnson, Neh, SelectionCertificate};
    use campion_shop_scheduling::{johnson, makespan_lower_bound, neh};

    use crate::cache::Cache;
    use crate::manifest::{Manifest, Source};

    #[test]
    fn the_johnson_manifest_holds_checked_results() {
        let name = "shop-johnson";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, Johnson.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());

        assert!(manifest.instances.len() >= 3);
        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&Johnson, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);
            assert_eq!(record.status, Status::Optimal, "{}", entry.name);

            let Source::Shop(generator) = &entry.source else {
                panic!("{} is not a generated shop", entry.name);
            };
            let instance = generator.instance().unwrap();
            let schedule = johnson::solve(&instance).unwrap();
            let certificate = SelectionCertificate::from(&schedule.selection);
            let checked = Solution::new(schedule.selection, schedule.makespan).unwrap();
            assert_eq!(instance.check(&checked), Ok(()), "{}", entry.name);

            let solution = record.solution.unwrap();
            assert_eq!(
                solution.cost,
                CostValue::Integer(schedule.makespan.into()),
                "{}",
                entry.name
            );
            assert_eq!(solution.certificate, certificate, "{}", entry.name);
        }
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_giffler_thompson_manifest_holds_checked_schedules() {
        let name = "shop-giffler-thompson";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        let adapter = GifflerThompson::default();
        assert_eq!(manifest.solver, adapter.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());

        assert!(manifest.instances.len() >= 3);
        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            let Source::Shop(generator) = &entry.source else {
                panic!("{} is not a generated shop", entry.name);
            };
            let instance = generator.instance().unwrap();
            let schedule = giffler_thompson::solve(&instance, Rule::default()).unwrap();
            assert_eq!(
                record.bound,
                Some(CostValue::Integer(schedule.lower_bound.into())),
                "{}",
                entry.name
            );
            let certificate = SelectionCertificate::from(&schedule.selection);
            let checked = Solution::new(schedule.selection, schedule.makespan).unwrap();
            assert_eq!(instance.check(&checked), Ok(()), "{}", entry.name);

            let solution = record.solution.unwrap();
            assert_eq!(
                solution.cost,
                CostValue::Integer(schedule.makespan.into()),
                "{}",
                entry.name
            );
            assert_eq!(solution.certificate, certificate, "{}", entry.name);
        }
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_neh_manifest_holds_checked_results() {
        let name = "shop-neh";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, Neh.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());

        assert!(manifest.instances.len() >= 3);
        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&Neh, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            let Source::Shop(generator) = &entry.source else {
                panic!("{} is not a generated shop", entry.name);
            };
            let instance = generator.instance().unwrap();
            let schedule = neh::solve(&instance).unwrap();
            let certificate = SelectionCertificate::from(&schedule.selection);
            let checked = Solution::new(schedule.selection, schedule.makespan).unwrap();
            assert_eq!(instance.check(&checked), Ok(()), "{}", entry.name);

            let bound = CostValue::Integer(makespan_lower_bound(&instance).into());
            assert_eq!(record.bound, Some(bound), "{}", entry.name);
            let solution = record.solution.unwrap();
            assert_eq!(
                solution.cost,
                CostValue::Integer(schedule.makespan.into()),
                "{}",
                entry.name
            );
            assert_eq!(solution.certificate, certificate, "{}", entry.name);
        }
        fs::remove_dir_all(directory).unwrap();
    }
}
