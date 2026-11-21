//! The generator sources of the PBQP family and the tests of its manifests.

use campion_pbqp::Instance;
use campion_pbqp::formats;
use campion_pbqp::generators::{Grid, Isel, Pairwise, Regalloc, Uniform, grid, isel, regalloc, uniform};
use serde::Deserialize;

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

fn pbqp_file(instance: &Instance<i64>) -> Vec<u8> {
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

    /// Node limit zero stops every solve before its first assignment, but after
    /// the refusal of an oversized instance, so this proves the checksums and
    /// the size of the first manifest without solving it.
    #[test]
    fn the_first_manifest_materialises_within_the_size_limit() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../benchmarks/pbqp-generated.toml");
        let manifest = Manifest::load(&path).unwrap();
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
}
