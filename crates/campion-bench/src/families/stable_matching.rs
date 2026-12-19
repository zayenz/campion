//! The generator sources of the stable matching family and the tests of its manifests.

use campion_stable_matching::formats::{write_roommates, write_two_sided};
use campion_stable_matching::generators::{
    Culture, CultureRoommates, CultureTwoSided, IrvingLeather, UniformRoommates, UniformTwoSided,
};
use campion_stable_matching::{Roommates, TwoSided};
use serde::Deserialize;

/// The seed and parameters of a [`UniformTwoSided`] instance.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedUniformTwoSided {
    seed: u64,
    proposers: u32,
    receivers: u32,
    acceptance_percent: u32,
    max_capacity: u32,
}

impl GeneratedUniformTwoSided {
    /// Generates the instance and returns its file in Campion's stable matching format,
    /// or the reason the parameters give no instance.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        Ok(two_sided_file(&self.instance()?))
    }

    fn instance(&self) -> Result<TwoSided, String> {
        let parameters = UniformTwoSided {
            proposers: self.proposers,
            receivers: self.receivers,
            acceptance_percent: self.acceptance_percent,
            max_capacity: self.max_capacity,
        };
        parameters.generate(self.seed).map_err(|error| error.to_string())
    }
}

/// The seed and parameters of a [`UniformRoommates`] instance.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedUniformRoommates {
    seed: u64,
    agents: u32,
    acceptance_percent: u32,
}

impl GeneratedUniformRoommates {
    /// Generates the instance and returns its file in Campion's stable matching format,
    /// or the reason the parameters give no instance.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        Ok(roommates_file(&self.instance()?))
    }

    fn instance(&self) -> Result<Roommates, String> {
        let parameters = UniformRoommates {
            agents: self.agents,
            acceptance_percent: self.acceptance_percent,
        };
        parameters.generate(self.seed).map_err(|error| error.to_string())
    }
}

/// A [`Culture`] as a manifest writes it: `"euclidean"`,
/// `{ mallows = { dispersion_per_mille = 500 } }` or
/// `{ attributes = { dimensions = 2 } }`.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum CultureParameters {
    Mallows { dispersion_per_mille: u32 },
    Euclidean,
    Attributes { dimensions: u32 },
}

impl From<CultureParameters> for Culture {
    fn from(parameters: CultureParameters) -> Self {
        match parameters {
            CultureParameters::Mallows { dispersion_per_mille } => Self::Mallows { dispersion_per_mille },
            CultureParameters::Euclidean => Self::Euclidean,
            CultureParameters::Attributes { dimensions } => Self::Attributes { dimensions },
        }
    }
}

/// The seed and parameters of a [`CultureTwoSided`] instance.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedCultureTwoSided {
    seed: u64,
    size: u32,
    culture: CultureParameters,
}

impl GeneratedCultureTwoSided {
    /// Generates the instance and returns its file in Campion's stable matching format,
    /// or the reason the parameters give no instance.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        Ok(two_sided_file(&self.instance()?))
    }

    fn instance(&self) -> Result<TwoSided, String> {
        let parameters = CultureTwoSided {
            size: self.size,
            culture: self.culture.into(),
        };
        parameters.generate(self.seed).map_err(|error| error.to_string())
    }
}

/// The seed and parameters of a [`CultureRoommates`] instance.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedCultureRoommates {
    seed: u64,
    agents: u32,
    culture: CultureParameters,
}

impl GeneratedCultureRoommates {
    /// Generates the instance and returns its file in Campion's stable matching format,
    /// or the reason the parameters give no instance.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        Ok(roommates_file(&self.instance()?))
    }

    fn instance(&self) -> Result<Roommates, String> {
        let parameters = CultureRoommates {
            agents: self.agents,
            culture: self.culture.into(),
        };
        parameters.generate(self.seed).map_err(|error| error.to_string())
    }
}

/// The seed and parameters of an [`IrvingLeather`] instance.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedIrvingLeather {
    seed: u64,
    size: u32,
    swap_percent: u32,
}

impl GeneratedIrvingLeather {
    /// Generates the instance and returns its file in Campion's stable matching format,
    /// or the reason the parameters give no instance.
    pub fn generate(&self) -> Result<Vec<u8>, String> {
        Ok(two_sided_file(&self.instance()?))
    }

    fn instance(&self) -> Result<TwoSided, String> {
        let parameters = IrvingLeather {
            size: self.size,
            swap_percent: self.swap_percent,
        };
        parameters.generate(self.seed).map_err(|error| error.to_string())
    }
}

/// Returns `instance` in Campion's stable matching format.
fn two_sided_file(instance: &TwoSided) -> Vec<u8> {
    let mut file = Vec::new();
    write_two_sided(instance, &mut file).expect("a vector cannot fail");
    file
}

/// Returns `instance` in Campion's stable matching format.
fn roommates_file(instance: &Roommates) -> Vec<u8> {
    let mut file = Vec::new();
    write_roommates(instance, &mut file).expect("a vector cannot fail");
    file
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process;

    use campion_core::SolutionChecker;
    use campion_core::Status;
    use campion_runner::{Adapter, CostValue, run};
    use campion_stable_matching::brute_force::{
        BruteForceError::TooManyCandidates, roommates_stable_matchings, two_sided_stable_matchings,
    };
    use campion_stable_matching::check::Pair;
    use campion_stable_matching::optimal::{self, Objective};
    use campion_stable_matching::roommates::RoommatesOutcome;
    use campion_stable_matching::runner::{GaleShapley, Irving, Optimal};
    use campion_stable_matching::{AgentId, gale_shapley, roommates};

    use super::*;
    use crate::cache::Cache;
    use crate::manifest::{Manifest, Source};

    #[test]
    fn the_gale_shapley_manifest_holds_checked_results() {
        let name = "stable-matching-gale-shapley";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, GaleShapley.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&GaleShapley, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            let CostValue::Integer(cost) = record.solution.unwrap().cost else {
                panic!("{} has no integer cost", entry.name);
            };
            let cost = i64::try_from(cost).expect("an i64 run records i64 costs");
            // The checksum ties this instance to the file.
            let Source::UniformTwoSided(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let instance = generator.instance().unwrap();
            let matching = gale_shapley::stable_matching(&instance);
            assert_eq!(instance.recompute_cost(&matching), Ok(cost), "{}", entry.name);

            match two_sided_stable_matchings(&instance) {
                Ok(oracle) => {
                    assert_eq!(oracle[0], matching, "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(TooManyCandidates) => {}
            }
        }
        assert!(oracle_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_roommates_manifests_hold_checked_results() {
        // The instance with complete lists is too large for the oracle, so only the
        // incomplete-lists manifest reaches it.
        let mut oracle_checks = 0;
        for name in ["stable-matching-roommates", "stable-matching-roommates-incomplete"] {
            oracle_checks += check_roommates_manifest(name);
        }
        assert!(oracle_checks > 0);
    }

    /// Solves every instance of the named roommates manifest again, checks it, and
    /// returns how many instances the oracle also checked.
    fn check_roommates_manifest(name: &str) -> usize {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, Irving.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&Irving, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            let CostValue::Integer(cost) = record.solution.unwrap().cost else {
                panic!("{} has no integer cost", entry.name);
            };
            let cost = i64::try_from(cost).expect("an i64 run records i64 costs");
            // The checksum ties this instance to the file.
            let Source::UniformRoommates(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let instance = generator.instance().unwrap();
            let RoommatesOutcome::Stable(matching) = roommates::stable_matching(&instance) else {
                panic!("{} has no stable matching", entry.name);
            };
            assert_eq!(instance.recompute_cost(&matching), Ok(cost), "{}", entry.name);

            match roommates_stable_matchings(&instance) {
                Ok(oracle) => {
                    assert!(oracle.contains(&matching), "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(TooManyCandidates) => {}
            }
        }
        fs::remove_dir_all(directory).unwrap();
        oracle_checks
    }

    #[test]
    fn the_optimal_manifest_holds_checked_results() {
        let name = "stable-matching-optimal";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        let adapter = Optimal::default();
        assert_eq!(manifest.solver, adapter.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());
        let mut oracle_checks = 0;

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            let CostValue::Integer(cost) = record.solution.unwrap().cost else {
                panic!("{} has no integer cost", entry.name);
            };
            let cost = i64::try_from(cost).expect("an i64 run records i64 costs");
            // The checksum ties this instance to the file.
            let Source::UniformTwoSided(generator) = &entry.source else {
                panic!("{} is not generated", entry.name);
            };
            let instance = generator.instance().unwrap();
            let result = optimal::stable_matching(&instance, Objective::Egalitarian).unwrap();
            assert_eq!(
                instance.check_optimal(Objective::Egalitarian, &result),
                Ok(()),
                "{}",
                entry.name
            );
            assert_eq!(result.cost, cost, "{}", entry.name);

            match two_sided_stable_matchings(&instance) {
                Ok(oracle) => {
                    let cheapest = oracle.iter().map(|matching| rank_sum(&instance, matching)).min();
                    assert_eq!(cheapest, Some(cost), "{}", entry.name);
                    oracle_checks += 1;
                }
                Err(TooManyCandidates) => {}
            }
        }
        assert!(oracle_checks > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_optimal_cultures_manifest_holds_checked_results() {
        let name = "stable-matching-optimal-cultures";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        let adapter = Optimal::default();
        assert_eq!(manifest.solver, adapter.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&adapter, &file, manifest.limits()).unwrap();
            let known = entry.known.as_ref().unwrap();
            assert_eq!(known.disagreement(&record), None, "{}", entry.name);

            // The checksum ties this instance to the file.
            let instance = match &entry.source {
                Source::UniformTwoSided(generator) => generator.instance(),
                Source::CultureTwoSided(generator) => generator.instance(),
                Source::IrvingLeather(generator) => generator.instance(),
                _ => panic!("{} is not a generated marriage instance", entry.name),
            }
            .unwrap();
            let result = optimal::stable_matching(&instance, Objective::Egalitarian).unwrap();
            assert_eq!(
                instance.check_optimal(Objective::Egalitarian, &result),
                Ok(()),
                "{}",
                entry.name
            );
            assert_eq!(
                Some(CostValue::Integer(result.cost.into())),
                record.solution.map(|solution| solution.cost)
            );
        }
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_roommates_cultures_manifest_holds_checked_results() {
        let name = "stable-matching-roommates-cultures";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        let manifest = Manifest::load(&path).unwrap();
        assert_eq!(manifest.solver, Irving.solver().id);
        let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
        let cache = Cache::new(directory.clone());

        for entry in &manifest.instances {
            let file = cache.instance(entry).unwrap();
            let record = run(&Irving, &file, manifest.limits()).unwrap();
            // The checksum ties this instance to the file.
            let instance = match &entry.source {
                Source::UniformRoommates(generator) => generator.instance(),
                Source::CultureRoommates(generator) => generator.instance(),
                _ => panic!("{} is not a generated roommates instance", entry.name),
            }
            .unwrap();

            match (roommates::stable_matching(&instance), &entry.known) {
                (RoommatesOutcome::Stable(matching), Some(known)) => {
                    assert_eq!(known.disagreement(&record), None, "{}", entry.name);
                    let cost = instance.recompute_cost(&matching).unwrap();
                    let recorded = record.solution.map(|solution| solution.cost);
                    assert_eq!(recorded, Some(CostValue::Integer(cost.into())), "{}", entry.name);
                }
                (RoommatesOutcome::Infeasible { parties }, None) => {
                    assert_eq!(record.status, Status::Infeasible, "{}", entry.name);
                    assert_eq!(instance.check_no_stable_matching(&parties), Ok(()), "{}", entry.name);
                }
                (outcome, known) => panic!("{} has {outcome:?} and the known value {known:?}", entry.name),
            }
        }
        fs::remove_dir_all(directory).unwrap();
    }

    /// Returns the sum of every matched agent's rank of its partner, counting from
    /// one, read from the lists.
    fn rank_sum(instance: &TwoSided, matching: &[Pair]) -> i64 {
        let rank = |list: &[AgentId], agent: AgentId| list.iter().position(|&listed| listed == agent).unwrap() + 1;
        let ranks = matching.iter().map(|pair| {
            rank(instance.proposer_list(pair.proposer), pair.receiver)
                + rank(instance.receiver_list(pair.receiver), pair.proposer)
        });
        ranks.sum::<usize>() as i64
    }
}
