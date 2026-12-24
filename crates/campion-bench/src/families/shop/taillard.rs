//! The source of Taillard's shop benchmarks, generated from his seeds, and the tests of
//! the manifests of NEH on his flow shops and of tabu search on his job shops.

use campion_shop_scheduling::Instance;
use campion_shop_scheduling::formats::shop;
use campion_shop_scheduling::generators::taillard::{FLOW_SHOPS, FlowShop, JOB_SHOPS, JobShop};
use serde::Deserialize;

/// One of Taillard's benchmark instances, by its shop type and its number in his list,
/// which [`FLOW_SHOPS`] or [`JOB_SHOPS`] generate from his seeds.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedTaillard {
    shop: TaillardShop,
    /// The number in Taillard's list, from 1: 1 for ta001 or ta01.
    number: usize,
}

/// The shop types of Taillard's benchmarks.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TaillardShop {
    Flow,
    Job,
}

impl GeneratedTaillard {
    /// Generates the instance and returns its native file, or the reason there is none.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        let instance = self.instance()?;
        let mut file = Vec::new();
        shop::write(&instance, &mut file).expect("a vector cannot fail");
        Ok(file)
    }

    fn instance(&self) -> Result<Instance, String> {
        let index = self.number.checked_sub(1);
        let (count, generated) = match self.shop {
            TaillardShop::Flow => (
                FLOW_SHOPS.len(),
                index.and_then(|index| FLOW_SHOPS.get(index)).map(FlowShop::generate),
            ),
            TaillardShop::Job => (
                JOB_SHOPS.len(),
                index.and_then(|index| JOB_SHOPS.get(index)).map(JobShop::generate),
            ),
        };
        let generated = generated.ok_or_else(|| {
            format!(
                "Taillard's {count} {} shops are numbered from 1, and {} is none of them",
                self.shop.name(),
                self.number
            )
        })?;
        generated.map_err(|error| error.to_string())
    }
}

impl TaillardShop {
    fn name(self) -> &'static str {
        match self {
            Self::Flow => "flow",
            Self::Job => "job",
        }
    }
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process;

    use campion_core::{Solution, SolutionChecker};
    use campion_runner::{Adapter, CostValue, run};
    use campion_shop_scheduling::runner::{Neh, SelectionCertificate, TabuSearch};
    use campion_shop_scheduling::{makespan_lower_bound, neh};

    use crate::cache::Cache;
    use crate::manifest::{Manifest, Source};

    #[test]
    fn the_neh_taillard_manifest_holds_checked_results() {
        let name = "shop-neh-taillard";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, Neh.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());

        assert_eq!(manifest.instances.len(), 120);
        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&Neh, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            let Source::Taillard(generator) = &entry.source else {
                panic!("{} is not one of Taillard's shops", entry.name);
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

    /// Runs no search, since 10,000 iterations on each of 80 instances would make a slow
    /// test, and checks that every entry generates the job shop that its checksum pins.
    #[test]
    fn the_tabu_search_taillard_manifest_pins_his_job_shops() {
        let name = "shop-tabu-search-taillard";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, TabuSearch::default().solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());

        assert_eq!(manifest.instances.len(), 80);
        for entry in &manifest.instances {
            assert!(matches!(entry.source, Source::Taillard(_)), "{}", entry.name);
            cache.instance(entry).unwrap();
        }
        fs::remove_dir_all(directory).unwrap();
    }
}
