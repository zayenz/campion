//! The commit and hardware that a benchmark run records.
//!
//! The hostname stays out, because results are committed.

use std::num::NonZero;
use std::process::Command;
use std::{env, fs, thread};

use serde::Serialize;

/// The commit that the current directory has checked out.
#[derive(Debug, Serialize)]
pub struct Commit {
    id: String,
    /// Whether tracked files have uncommitted changes. Untracked files do not
    /// count.
    pub dirty: bool,
}

impl Commit {
    /// Reads the commit from Git. Returns `None` outside a checkout, without
    /// Git, or before the first commit.
    pub fn capture() -> Option<Self> {
        let id = output_of("git", &["rev-parse", "--verify", "HEAD"])?;
        let changes = output_of("git", &["status", "--porcelain", "--untracked-files=no"])?;
        Some(Self {
            id,
            dirty: !changes.is_empty(),
        })
    }
}

/// The machine a run used. A field the system does not report is `None`.
#[derive(Debug, Serialize)]
pub struct Hardware {
    os: &'static str,
    arch: &'static str,
    cpu: Option<String>,
    logical_cores: Option<usize>,
    memory_bytes: Option<u64>,
}

impl Hardware {
    /// Describes the machine that this process runs on.
    pub fn capture() -> Self {
        Self {
            os: env::consts::OS,
            arch: env::consts::ARCH,
            cpu: cpu_model(),
            logical_cores: thread::available_parallelism().ok().map(NonZero::get),
            memory_bytes: memory_bytes(),
        }
    }
}

fn cpu_model() -> Option<String> {
    match env::consts::OS {
        "macos" => output_of("sysctl", &["-n", "machdep.cpu.brand_string"]),
        "linux" => field(&fs::read_to_string("/proc/cpuinfo").ok()?, "model name"),
        _ => None,
    }
}

fn memory_bytes() -> Option<u64> {
    match env::consts::OS {
        "macos" => output_of("sysctl", &["-n", "hw.memsize"])?.parse().ok(),
        "linux" => bytes_of_kilobytes(&field(&fs::read_to_string("/proc/meminfo").ok()?, "MemTotal")?),
        _ => None,
    }
}

/// Returns the value of the first `key: value` line of a `/proc` file.
fn field(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        (name.trim() == key).then(|| value.trim().to_owned())
    })
}

/// Reads a size such as `16384 kB`, in which `/proc/meminfo` means kibibytes.
fn bytes_of_kilobytes(size: &str) -> Option<u64> {
    let kilobytes: u64 = size.strip_suffix(" kB")?.parse().ok()?;
    kilobytes.checked_mul(1024)
}

/// Returns what a command printed, without surrounding white space, if it
/// could run and succeeded.
fn output_of(program: &str, arguments: &[&str]) -> Option<String> {
    let output = Command::new(program).args(arguments).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proc_fields_give_the_first_match() {
        let cpuinfo = "processor\t: 0\nmodel name\t: Some CPU @ 3.00GHz\nprocessor\t: 1\nmodel name\t: Other\n";
        assert_eq!(field(cpuinfo, "model name").as_deref(), Some("Some CPU @ 3.00GHz"));
        assert_eq!(field(cpuinfo, "cache size"), None);
    }

    #[test]
    fn meminfo_sizes_are_kibibytes() {
        let meminfo = "MemTotal:       16384 kB\nMemFree:        1 kB\n";
        let total = field(meminfo, "MemTotal").unwrap();
        assert_eq!(bytes_of_kilobytes(&total), Some(16_777_216));
        assert_eq!(bytes_of_kilobytes("16384"), None);
    }
}
