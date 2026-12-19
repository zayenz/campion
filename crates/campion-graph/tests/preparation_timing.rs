//! Times building a [`SimpleGraph`] apart from the work of triangle counting, k-truss
//! and core decomposition that follows it. It is ignored by default, because it only
//! prints figures. Run it in release mode:
//!
//! ```sh
//! cargo test --release -p campion-graph --test preparation_timing -- --ignored --nocapture
//! ```
//!
//! It always measures the 50,000-node graph of `benchmarks/graph-triangles.toml`,
//! generated from the manifest's seed. `CAMPION_TIMING_FILES` adds files that
//! `formats::read_graph` reads, separated as in `PATH`, already decompressed. Each line
//! gives the median of [`RUNS`] runs in microseconds, with the fastest and slowest in
//! brackets, and the number of allocations of one `SimpleGraph::new`. This binary
//! installs the counting allocator, so it holds only what needs it.

use std::path::Path;
use std::time::{Duration, Instant};

use campion_graph::degeneracy::core_decomposition;
use campion_graph::generators::gnm;
use campion_graph::triangles::TriangleWorkspace;
use campion_graph::truss::TrussWorkspace;
use campion_graph::{Graph, SimpleGraph, formats};
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

const RUNS: usize = 11;

#[test]
#[ignore = "prints timings; run in release mode with --ignored --nocapture"]
fn preparation_against_work() {
    println!("instance: simple graph | triangles | k-truss | cores [min, max] us; allocations of SimpleGraph::new");
    report("gnm-50000-1", &gnm(50_000, 400_000, 1).unwrap());
    if let Some(files) = std::env::var_os("CAMPION_TIMING_FILES") {
        for path in std::env::split_paths(&files) {
            report(&path.display().to_string(), &read(&path));
        }
    }
}

fn read(path: &Path) -> Graph {
    let suffix = path.extension().and_then(|suffix| suffix.to_str()).unwrap_or("");
    formats::read_graph(suffix, &std::fs::read(path).unwrap()).unwrap()
}

/// Prints the timings of one graph. The triangle and truss workspaces run once before
/// timing, so that the figures leave out their first allocations. Each run times the
/// four steps in turn, so that a change in the machine's load reaches all of them.
fn report(name: &str, graph: &Graph) {
    let simple = SimpleGraph::new(graph);
    let allocations = allocations_in(|| drop(SimpleGraph::new(graph)));
    let mut triangles = TriangleWorkspace::new();
    triangles.solve(&simple);
    let mut truss = TrussWorkspace::new();
    truss.solve(&simple);

    let mut steps: [Vec<Duration>; 4] = Default::default();
    for _ in 0..RUNS {
        steps[0].push(time(|| drop(SimpleGraph::new(graph))));
        steps[1].push(time(|| triangles.solve(&simple)));
        steps[2].push(time(|| truss.solve(&simple)));
        steps[3].push(time(|| drop(core_decomposition(graph))));
    }
    let summaries: Vec<String> = steps.into_iter().map(summary).collect();
    println!("{name}: {}; {allocations}", summaries.join(" | "));
}

fn time(run: impl FnOnce()) -> Duration {
    let start = Instant::now();
    run();
    start.elapsed()
}

/// Returns the median of `durations` in microseconds, with the fastest and slowest.
fn summary(mut durations: Vec<Duration>) -> String {
    durations.sort();
    let micros = |index: usize| durations[index].as_micros();
    format!("{} [{}, {}]", micros(RUNS / 2), micros(0), micros(RUNS - 1))
}
