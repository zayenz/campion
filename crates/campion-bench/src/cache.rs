//! The local cache of instance files.
//!
//! A file's name starts with its checksum, so entries with the same name cannot
//! collide, and ends with the entry's name, which keeps the suffixes that the
//! runner reads. Only verified files reach their final name.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{fs, io};

use campion_runner::sha256_hex;

use crate::BenchError;
use crate::manifest::{Entry, Source};

/// A directory of verified instance files.
pub struct Cache {
    directory: PathBuf,
}

impl Cache {
    pub fn new(directory: PathBuf) -> Self {
        Self { directory }
    }

    /// Returns the path of the entry's file, after fetching or generating it if
    /// the cache lacks it. Either way the file has been checked against the
    /// entry's checksum.
    pub fn instance(&self, entry: &Entry) -> Result<PathBuf, BenchError> {
        let file_name = format!("{}-{}", entry.sha256, entry.name);
        let path = self.directory.join(&file_name);
        if path.exists() {
            let actual = digest_of(&path)?;
            if actual != entry.sha256 {
                return Err(BenchError::CachedChecksum {
                    name: entry.name.clone(),
                    path,
                    expected: entry.sha256.clone(),
                    actual,
                });
            }
            return Ok(path);
        }

        fs::create_dir_all(&self.directory).map_err(|source| cache_error(&self.directory, source))?;
        let part = self.directory.join(format!("{file_name}.part"));
        match &entry.source {
            Source::Url(url) => fetch(url, &part).map_err(|reason| BenchError::Fetch {
                name: entry.name.clone(),
                reason,
            })?,
            Source::Uniform(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::Regalloc(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::Grid(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::Isel(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::Gnm(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::RandomBipartite(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::RandomAssignment(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::GridNetwork(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::RingOfCliques(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::DirectedGnm(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::PlantedTwoSat(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::PlantedCirculation(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::RandomWalk(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::RootedGnm(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::TimedRootedGnm(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::RootedDag(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::GridDigraph(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::KTree(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::PartialKTree(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::RandomChordal(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::SeriesParallel(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::Netgen(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::PrecedenceOnly(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::MaximumLags(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::ResourceConstrained(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::SingleMachine(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::IdenticalMachines(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::UnrelatedMachines(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::Intervals(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::UniformTwoSided(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::UniformRoommates(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::GaussianMixture(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::LineClusters(generator) => materialise(generator.generate(), &entry.name, &part)?,
            Source::RandomDissimilarity(generator) => materialise(generator.generate(), &entry.name, &part)?,
        }
        let actual = digest_of(&part)?;
        if actual != entry.sha256 {
            fs::remove_file(&part).map_err(|source| cache_error(&part, source))?;
            return Err(BenchError::Checksum {
                name: entry.name.clone(),
                expected: entry.sha256.clone(),
                actual,
            });
        }
        fs::rename(&part, &path).map_err(|source| cache_error(&path, source))?;
        Ok(path)
    }
}

fn digest_of(path: &Path) -> Result<String, BenchError> {
    let bytes = fs::read(path).map_err(|source| cache_error(path, source))?;
    Ok(sha256_hex(&bytes))
}

fn cache_error(path: &Path, source: io::Error) -> BenchError {
    BenchError::Cache {
        path: path.to_owned(),
        source,
    }
}

/// Fetches `url` into the file at `part`. On failure, returns curl's message.
fn fetch(url: &str, part: &Path) -> Result<(), String> {
    let output = Command::new("curl")
        .args(["--fail", "--location", "--silent", "--show-error"])
        .args(["--proto", "=http,https,file", "--proto-redir", "=http,https"])
        .arg("--output")
        .arg(part)
        .args(["--url", url])
        .output()
        .map_err(|error| format!("cannot run curl: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}

/// Writes a generator's file to `part`, or reports why it gave none.
fn materialise(generated: Result<Vec<u8>, String>, name: &str, part: &Path) -> Result<(), BenchError> {
    let file = generated.map_err(|reason| BenchError::Generate {
        name: name.to_owned(),
        reason,
    })?;
    fs::write(part, file).map_err(|source| cache_error(part, source))
}
