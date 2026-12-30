//! The local cache of instance files.
//!
//! A file's name starts with its checksum, so entries with the same name cannot
//! collide, and ends with the entry's name, which keeps the suffixes that the
//! runner reads. An archive that an entry takes its file from is kept as its
//! checksum with `.tar.gz`, so the entries that share it fetch it once. A graph
//! that an entry takes its largest component from is kept as its checksum and
//! file name, as a `url` entry of that name is, so the two fetch it once. An
//! entry's ground-truth file is kept as its checksum, the entry's name and
//! `.truth`. Only verified files reach their final name.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{fs, io};

use campion_runner::sha256_hex;
use flate2::read::GzDecoder;

use crate::families::clustering::TruthFile;
use crate::families::network::LargestComponent;
use crate::manifest::{ArchiveMember, Entry, Source};
use crate::{BenchError, Pinned};

/// A directory of verified instance files.
pub struct Cache {
    directory: PathBuf,
}

impl Cache {
    pub fn new(directory: PathBuf) -> Self {
        Self { directory }
    }

    /// Returns the path of the entry's file, after fetching, extracting or
    /// generating it if the cache lacks it. Either way the file has been checked
    /// against the entry's checksum.
    pub fn instance(&self, entry: &Entry) -> Result<PathBuf, BenchError> {
        let file_name = format!("{}-{}", entry.sha256, entry.name);
        self.verified(
            &file_name,
            &entry.sha256,
            &entry.name,
            Pinned::Instance,
            |part| match &entry.source {
                Source::Url(url) => fetch(url, &entry.name, part),
                Source::Archive(archive) => self.extract(archive, &entry.name, part),
                Source::LargestComponent(component) => self.largest_component(component, &entry.name, part),
                Source::Uniform(generator) => materialise(generator.generate(), &entry.name, part),
                Source::Regalloc(generator) => materialise(generator.generate(), &entry.name, part),
                Source::Grid(generator) => materialise(generator.generate(), &entry.name, part),
                Source::Isel(generator) => materialise(generator.generate(), &entry.name, part),
                Source::Layout(generator) => materialise(generator.generate(), &entry.name, part),
                Source::Gnm(generator) => materialise(generator.generate(), &entry.name, part),
                Source::RandomBipartite(generator) => materialise(generator.generate(), &entry.name, part),
                Source::RandomAssignment(generator) => materialise(generator.generate(), &entry.name, part),
                Source::GeometricAssignment(generator) => materialise(generator.generate(), &entry.name, part),
                Source::ProductAssignment(generator) => materialise(generator.generate(), &entry.name, part),
                Source::GridNetwork(generator) => materialise(generator.generate(), &entry.name, part),
                Source::RingOfCliques(generator) => materialise(generator.generate(), &entry.name, part),
                Source::DirectedRingOfCliques(generator) => {
                    materialise(generator.generate_directed(), &entry.name, part)
                }
                Source::DirectedGnm(generator) => materialise(generator.generate(), &entry.name, part),
                Source::PlantedPartition(generator) => materialise(generator.generate(), &entry.name, part),
                Source::PlantedTwoSat(generator) => materialise(generator.generate(), &entry.name, part),
                Source::PlantedCirculation(generator) => materialise(generator.generate(), &entry.name, part),
                Source::RandomWalk(generator) => materialise(generator.generate(), &entry.name, part),
                Source::RootedGnm(generator) => materialise(generator.generate(), &entry.name, part),
                Source::TimedRootedGnm(generator) => materialise(generator.generate(), &entry.name, part),
                Source::RootedDag(generator) => materialise(generator.generate(), &entry.name, part),
                Source::GridDigraph(generator) => materialise(generator.generate(), &entry.name, part),
                Source::KTree(generator) => materialise(generator.generate(), &entry.name, part),
                Source::PartialKTree(generator) => materialise(generator.generate(), &entry.name, part),
                Source::RandomChordal(generator) => materialise(generator.generate(), &entry.name, part),
                Source::SeriesParallel(generator) => materialise(generator.generate(), &entry.name, part),
                Source::PlanarTriangulation(generator) => materialise(generator.generate(), &entry.name, part),
                Source::Netgen(generator) => materialise(generator.generate(), &entry.name, part),
                Source::Gridgen(generator) => materialise(generator.generate(), &entry.name, part),
                Source::Goto(generator) => materialise(generator.generate(), &entry.name, part),
                Source::PrecedenceOnly(generator) => materialise(generator.generate(), &entry.name, part),
                Source::MaximumLags(generator) => materialise(generator.generate(), &entry.name, part),
                Source::ResourceConstrained(generator) => materialise(generator.generate(), &entry.name, part),
                Source::SingleMachine(generator) => materialise(generator.generate(), &entry.name, part),
                Source::IdenticalMachines(generator) => materialise(generator.generate(), &entry.name, part),
                Source::UnrelatedMachines(generator) => materialise(generator.generate(), &entry.name, part),
                Source::Intervals(generator) => materialise(generator.generate(), &entry.name, part),
                Source::Shop(generator) => materialise(generator.generate(), &entry.name, part),
                Source::Taillard(generator) => materialise(generator.generate(), &entry.name, part),
                Source::UniformTwoSided(generator) => materialise(generator.generate(), &entry.name, part),
                Source::UniformRoommates(generator) => materialise(generator.generate(), &entry.name, part),
                Source::CultureTwoSided(generator) => materialise(generator.generate(), &entry.name, part),
                Source::CultureRoommates(generator) => materialise(generator.generate(), &entry.name, part),
                Source::IrvingLeather(generator) => materialise(generator.generate(), &entry.name, part),
                Source::GaussianMixture(generator) => materialise(generator.generate(), &entry.name, part),
                Source::LineClusters(generator) => materialise(generator.generate(), &entry.name, part),
                Source::RandomDissimilarity(generator) => materialise(generator.generate(), &entry.name, part),
            },
        )
    }

    /// Returns the path of the entry's ground-truth `file`, after fetching it if
    /// the cache lacks it. Either way the file has been checked against its
    /// checksum.
    pub fn ground_truth(&self, entry: &Entry, file: &TruthFile) -> Result<PathBuf, BenchError> {
        let file_name = format!("{}-{}.truth", file.sha256, entry.name);
        let pinned = Pinned::GroundTruth;
        self.verified(&file_name, &file.sha256, &entry.name, pinned, |part| {
            fetch(&file.url, &pinned.file_of(&entry.name), part)
        })
    }

    /// Writes the archive's member to `part`, after fetching the archive into
    /// the cache if it lacks it. The archive is checked before it is read.
    fn extract(&self, archive: &ArchiveMember, name: &str, part: &Path) -> Result<(), BenchError> {
        let file_name = format!("{}.tar.gz", archive.sha256);
        let path = self.verified(&file_name, &archive.sha256, name, Pinned::Archive, |part| {
            fetch(&archive.url, name, part)
        })?;
        let member = read_member(&path, &archive.member).map_err(|reason| BenchError::Extract {
            name: name.to_owned(),
            reason,
        })?;
        fs::write(part, member).map_err(|source| cache_error(part, source))
    }

    /// Writes the largest component of the original graph to `part`, after fetching the
    /// graph into the cache if it lacks it. The graph is checked before it is read.
    fn largest_component(&self, component: &LargestComponent, name: &str, part: &Path) -> Result<(), BenchError> {
        let file_name = format!("{}-{}", component.sha256, component.file);
        let path = self.verified(&file_name, &component.sha256, name, Pinned::Original, |part| {
            fetch(&component.url, name, part)
        })?;
        let file = campion_runner::open(&path).map_err(|error| BenchError::Extract {
            name: name.to_owned(),
            reason: error.to_string(),
        })?;
        materialise(component.extract(&file.format, &file.bytes), name, part)
    }

    /// Returns the path of `file_name` in the cache, after checking it against
    /// `sha256`. If the cache lacks the file, `write` writes it to a part file
    /// first, which reaches its final name only once it passes the check.
    /// `name` and `pinned` say whose file a failed check concerns.
    fn verified(
        &self,
        file_name: &str,
        sha256: &str,
        name: &str,
        pinned: Pinned,
        write: impl FnOnce(&Path) -> Result<(), BenchError>,
    ) -> Result<PathBuf, BenchError> {
        let path = self.directory.join(file_name);
        if path.exists() {
            let actual = digest_of(&path)?;
            if actual != sha256 {
                return Err(BenchError::CachedChecksum {
                    name: name.to_owned(),
                    pinned,
                    path,
                    expected: sha256.to_owned(),
                    actual,
                });
            }
            return Ok(path);
        }

        fs::create_dir_all(&self.directory).map_err(|source| cache_error(&self.directory, source))?;
        let part = self.directory.join(format!("{file_name}.part"));
        write(&part)?;
        let actual = digest_of(&part)?;
        if actual != sha256 {
            fs::remove_file(&part).map_err(|source| cache_error(&part, source))?;
            return Err(BenchError::Checksum {
                name: name.to_owned(),
                pinned,
                expected: sha256.to_owned(),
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

/// Fetches `url` into the file at `part`, or reports curl's message as a
/// failure to fetch the entry `name`.
fn fetch(url: &str, name: &str, part: &Path) -> Result<(), BenchError> {
    let failed = |reason: String| BenchError::Fetch {
        name: name.to_owned(),
        reason,
    };
    let output = Command::new("curl")
        .args(["--fail", "--location", "--silent", "--show-error"])
        .args(["--proto", "=http,https,file", "--proto-redir", "=http,https"])
        .arg("--output")
        .arg(part)
        .args(["--url", url])
        .output()
        .map_err(|error| failed(format!("cannot run curl: {error}")))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(failed(String::from_utf8_lossy(&output.stderr).trim().to_owned()))
    }
}

/// Returns the bytes of `member` in the `.tar.gz` archive at `path`.
fn read_member(path: &Path, member: &str) -> Result<Vec<u8>, String> {
    let file = fs::File::open(path).map_err(|error| format!("cannot open {}: {error}", path.display()))?;
    let mut archive = tar::Archive::new(GzDecoder::new(file));
    let unreadable = |error: io::Error| format!("cannot read the archive {}: {error}", path.display());
    for item in archive.entries().map_err(unreadable)? {
        let mut item = item.map_err(unreadable)?;
        if item.path().map_err(unreadable)? == Path::new(member) {
            let mut bytes = Vec::new();
            item.read_to_end(&mut bytes).map_err(unreadable)?;
            return Ok(bytes);
        }
    }
    Err(format!("the archive has no member '{member}'"))
}

/// Writes a generator's file to `part`, or reports why it gave none.
fn materialise(generated: Result<Vec<u8>, String>, name: &str, part: &Path) -> Result<(), BenchError> {
    let file = generated.map_err(|reason| BenchError::Generate {
        name: name.to_owned(),
        reason,
    })?;
    fs::write(part, file).map_err(|source| cache_error(part, source))
}
