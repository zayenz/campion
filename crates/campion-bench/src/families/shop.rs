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

    use campion_core::{Limits, Solution, SolutionChecker, Status, StopReason};
    use campion_runner::{Adapter, CostValue, run};
    use campion_shop_scheduling::giffler_thompson::{self, Rule};
    use campion_shop_scheduling::runner::{
        GifflerThompson, Johnson, Neh, SelectionCertificate, ShiftingBottleneck, TabuSearch,
    };
    use campion_shop_scheduling::{OperationId, Selection, johnson, makespan_lower_bound, neh};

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

    /// Without the time limit, the node limit alone stops each run, so a slow debug build
    /// does the same work as a release one.
    #[test]
    fn the_tabu_search_manifest_holds_checked_schedules() {
        let name = "shop-tabu-search";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        let adapter = TabuSearch::default();
        assert_eq!(manifest.solver, adapter.solver().id);
        let limits = Limits {
            time: None,
            ..manifest.limits()
        };
        let node_limit = limits.nodes.unwrap();
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());

        assert!(manifest.instances.len() >= 3);
        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, limits).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);
            assert_eq!(record.statistics.nodes, node_limit, "{}", entry.name);

            let Source::Shop(generator) = &entry.source else {
                panic!("{} is not a generated shop", entry.name);
            };
            let instance = generator.instance().unwrap();
            let start = giffler_thompson::solve(&instance, Rule::default()).unwrap();
            assert_eq!(
                record.bound,
                Some(CostValue::Integer(start.lower_bound.into())),
                "{}",
                entry.name
            );
            let solution = record.solution.unwrap();
            let CostValue::Integer(makespan) = solution.cost else {
                panic!("{} has a makespan that is not an integer", entry.name);
            };
            assert!(makespan <= start.makespan.into(), "{}", entry.name);
            let selection = Selection {
                machine_orders: solution
                    .certificate
                    .machine_orders
                    .iter()
                    .map(|order| order.iter().copied().map(OperationId::new).collect())
                    .collect(),
                job_orders: None,
            };
            let checked = Solution::new(selection, makespan.try_into().unwrap()).unwrap();
            assert_eq!(instance.check(&checked), Ok(()), "{}", entry.name);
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

    /// Checks the recorded selection itself, rather than solving each instance again, which
    /// would double the test's time.
    #[test]
    fn the_shifting_bottleneck_manifest_holds_checked_schedules() {
        let name = "shop-shifting-bottleneck";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, ShiftingBottleneck.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());

        assert!(manifest.instances.len() >= 3);
        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&ShiftingBottleneck, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);
            // A run that ends before its limit does not depend on the machine's speed.
            assert_eq!(record.stop, Some(StopReason::Completed), "{}", entry.name);

            let Source::Shop(generator) = &entry.source else {
                panic!("{} is not a generated shop", entry.name);
            };
            let instance = generator.instance().unwrap();
            let solution = record.solution.unwrap();
            let CostValue::Integer(cost) = solution.cost else {
                panic!("{} has a makespan that is not an integer", entry.name);
            };
            let makespan = i64::try_from(cost).unwrap();
            let selection = Selection {
                machine_orders: solution
                    .certificate
                    .machine_orders
                    .iter()
                    .map(|order| order.iter().copied().map(OperationId::new).collect())
                    .collect(),
                job_orders: None,
            };
            let checked = Solution::new(selection, makespan).unwrap();
            assert_eq!(instance.check(&checked), Ok(()), "{}", entry.name);

            let incumbent = giffler_thompson::solve(&instance, Rule::default()).unwrap();
            assert!(makespan <= incumbent.makespan, "{}", entry.name);
            let bound = match record.bound {
                Some(CostValue::Integer(bound)) => i64::try_from(bound).unwrap(),
                _ => panic!("{} has no integer bound", entry.name),
            };
            assert!(incumbent.lower_bound <= bound && bound <= makespan, "{}", entry.name);
        }
        fs::remove_dir_all(directory).unwrap();
    }

    /// Keeps the two solvers' results on each public set comparable: everything after the
    /// solver line, the limits and every entry with its comments, must match byte for byte.
    #[test]
    fn the_public_shifting_bottleneck_manifests_match_the_tabu_search_ones() {
        let benchmarks = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../benchmarks");
        for set in ["jsplib", "dmu", "taillard"] {
            let path = |solver: &str| benchmarks.join(format!("shop-{solver}-{set}.toml"));
            let after_solver_line = |solver: &str| {
                let text = fs::read_to_string(path(solver)).unwrap();
                let (_, rest) = text.split_once("\nsolver = ").unwrap();
                rest.split_once('\n').unwrap().1.to_owned()
            };
            let manifest = Manifest::load(&path("shifting-bottleneck")).unwrap();
            assert_eq!(manifest.solver, ShiftingBottleneck.solver().id, "{set}");
            assert_eq!(
                after_solver_line("shifting-bottleneck"),
                after_solver_line("tabu-search"),
                "{set}"
            );
        }
    }
}
