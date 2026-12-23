//! Point-to-point routing on road networks of the 9th DIMACS Implementation Challenge:
//! Rome99 and USA-road-d.NY.
//!
//! For each network it times the build of a contraction hierarchy and reports its shortcuts
//! and bytes, and times the choice of landmarks and their distance tables. It then times
//! queries through the hierarchy, bidirectional Dijkstra, A* with the landmark heuristic, with
//! the coordinate heuristic where the network has coordinates and with the zero heuristic,
//! and Dijkstra stopped at the target, on local pairs, whose target is among the first
//! `LOCAL_RANK` nodes the source's search settles, and on long pairs, whose target is drawn
//! from all nodes. Beside the times it reports, for each contender that orders nodes by a key,
//! how many nodes it keys below the target, which does not depend on the machine's load.
//! Last, for batches of sources to one target, it times one Dijkstra solve on the reversed
//! network plus a lookup per source against a query per source, and A* with the heuristic
//! checked once per batch against A* that checks it per source.
//!
//! `just road-benchmark` fetches the files and runs this. To run it by hand, pass the
//! absolute path of the directory that holds `rome99.gr`, `USA-road-d.NY.gr` and
//! `USA-road-d.NY.co`, since Cargo runs the bench in the crate directory:
//!
//! ```sh
//! cargo bench -p campion-path-search --bench road_networks -- "$PWD/target/road-networks"
//! ```
//!
//! Without a directory it does nothing, so `cargo bench` with no arguments skips it. Every
//! answer is checked against the library's full Dijkstra solve before any timing, and each
//! timed answer is compared with the checked one after its timer stops. The contenders take
//! turns: the order rotates from one pair, or batch, to the next.

mod coordinates;
#[path = "../support/dijkstra_to_target.rs"]
mod dijkstra_to_target;
mod landmarks;
mod router;
mod workload;

use std::fs;
use std::hint::black_box;
use std::path::Path;
use std::time::{Duration, Instant};

use campion_graph::formats::sp;
use campion_graph::{Digraph, NodeId};
use campion_path_search::contraction_hierarchy::ContractionHierarchy;

use coordinates::CoordinateHeuristic;
use landmarks::LandmarkHeuristic;
use router::{Contender, Router, TargetHeuristic};
use workload::{Answers, BATCH_SOURCES, LOCAL_RANK, SearchSpaces, Workload};

/// A road network's files in the data directory, and how many times to time its build.
struct NetworkFiles {
    name: &'static str,
    graph: &'static str,
    coordinates: Option<&'static str>,
    builds: usize,
}

const NETWORKS: [NetworkFiles; 2] = [
    NetworkFiles {
        name: "Rome99",
        graph: "rome99.gr",
        coordinates: None,
        builds: 5,
    },
    NetworkFiles {
        name: "USA-road-d.NY",
        graph: "USA-road-d.NY.gr",
        coordinates: Some("USA-road-d.NY.co"),
        builds: 3,
    },
];

fn main() {
    let Some(directory) = std::env::args().skip(1).find(|argument| !argument.starts_with("--")) else {
        eprintln!("road_networks: no data directory given, so nothing to measure; see `just road-benchmark`");
        return;
    };
    for files in &NETWORKS {
        measure(&RoadNetwork::load(Path::new(&directory), files));
    }
}

/// A road network read from its files.
struct RoadNetwork {
    name: &'static str,
    graph: Digraph,
    /// The graph with every arc reversed, edge ids kept.
    reverse: Digraph,
    weights: Vec<i64>,
    coordinates: Option<Vec<[i64; 2]>>,
    builds: usize,
}

impl RoadNetwork {
    fn load(directory: &Path, files: &NetworkFiles) -> Self {
        let read = |file: &str| {
            let path = directory.join(file);
            fs::read(&path).unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
        };
        let read_graph = sp::read(&read(files.graph)).unwrap_or_else(|error| panic!("{}: {error}", files.graph));
        let index = |node: NodeId| node.index() as u32;
        let (tails, heads): (Vec<u32>, Vec<u32>) = read_graph
            .graph
            .edges()
            .iter()
            .map(|&[tail, head]| (index(tail), index(head)))
            .unzip();
        let reverse = Digraph::from_edges(read_graph.graph.node_count(), &heads, &tails).unwrap();
        Self {
            name: files.name,
            graph: read_graph.graph,
            reverse,
            weights: read_graph.weights,
            coordinates: files.coordinates.map(|file| coordinates::read(&read(file))),
            builds: files.builds,
        }
    }
}

/// Times and prints everything for one network.
fn measure(network: &RoadNetwork) {
    println!(
        "\n## {}: {} nodes, {} arcs\n",
        network.name,
        network.graph.node_count(),
        network.graph.edge_count()
    );
    let (hierarchy, builds) = time_builds(network);
    print_build(&hierarchy, &builds);

    let heuristic = network
        .coordinates
        .as_ref()
        .map(|coordinates| CoordinateHeuristic::new(&network.graph, &network.weights, coordinates));
    if let Some(heuristic) = &heuristic {
        println!(
            "Coordinate heuristic: {:.6} weight units per projected unit.\n",
            heuristic.scale()
        );
    }
    let start = Instant::now();
    let landmarks = LandmarkHeuristic::new(&network.graph, &network.reverse, &network.weights);
    println!(
        "Landmark heuristic: {} landmarks, {:.2} s to choose them and solve from and to each, {} bytes.\n",
        landmarks.count(),
        start.elapsed().as_secs_f64(),
        landmarks.bytes()
    );
    let mut router = Router::new(
        &network.graph,
        &network.reverse,
        &network.weights,
        &hierarchy,
        heuristic.as_ref(),
        &landmarks,
    );
    let workload = Workload::draw(&network.graph, &network.weights);
    let answers = workload.checked_answers(&mut router);
    println!("Every answer below agreed with the library's Dijkstra solve before it was timed.\n");

    let build = median(&builds);
    let local = time_pairs(&mut router, &workload.local_pairs, &answers.local);
    print_pairs(
        &format!("Local pairs (target among the first {LOCAL_RANK} settled)"),
        &local,
        &answers.local_search_spaces,
        build,
    );
    let long = time_pairs(&mut router, &workload.long_pairs, &answers.long);
    let unreachable = answers.long.iter().filter(|answer| answer.is_none()).count();
    print_pairs(
        &format!("Long pairs (random target, {unreachable} unreachable)"),
        &long,
        &answers.long_search_spaces,
        build,
    );
    print_batches(&time_batches(&mut router, &workload, &answers));
}

/// Builds the hierarchy `network.builds` times and returns the last with each build's time.
fn time_builds(network: &RoadNetwork) -> (ContractionHierarchy, Vec<Duration>) {
    let mut times = Vec::with_capacity(network.builds);
    let mut hierarchy = None;
    for _ in 0..network.builds {
        drop(hierarchy.take());
        let start = Instant::now();
        let built = ContractionHierarchy::build(&network.graph, &network.weights).unwrap();
        times.push(start.elapsed());
        hierarchy = Some(built);
    }
    (hierarchy.expect("at least one build"), times)
}

/// The time of each query of one contender, in the order of the pairs.
struct PairTimes {
    contender: Contender,
    times: Vec<Duration>,
}

/// Times every contender on each pair in turn, rotating their order from pair to pair.
///
/// # Panics
///
/// If a timed answer differs from the checked one.
fn time_pairs(router: &mut Router<'_>, pairs: &[(NodeId, NodeId)], answers: &[Option<i64>]) -> Vec<PairTimes> {
    let contenders = router.contenders();
    let mut results: Vec<PairTimes> = contenders
        .iter()
        .map(|&contender| PairTimes {
            contender,
            times: Vec::with_capacity(pairs.len()),
        })
        .collect();
    for (index, (&(source, target), &answer)) in pairs.iter().zip(answers).enumerate() {
        for turn in 0..contenders.len() {
            let result = &mut results[(index + turn) % contenders.len()];
            let start = Instant::now();
            let found = black_box(router.distance(result.contender, source, target));
            result.times.push(start.elapsed());
            assert_eq!(
                found,
                answer,
                "{} from {source:?} to {target:?}",
                result.contender.label()
            );
        }
    }
    results
}

/// A way to answer a batch of sources to one target.
#[derive(Debug, Clone, Copy)]
enum BatchMethod {
    /// One Dijkstra solve on the reversed network from the target, then a lookup per source.
    ReverseSolve,
    /// One query per source.
    PerPair(Contender),
    /// The heuristic table filled and checked once, then a guided A* query per source.
    ValidatedAStar(TargetHeuristic),
    /// The heuristic table filled once, then an A* query per source that checks it.
    CheckedAStar(TargetHeuristic),
}

impl BatchMethod {
    fn label(self) -> String {
        match self {
            Self::ReverseSolve => "one reverse Dijkstra solve plus lookups".to_owned(),
            Self::PerPair(contender) => format!("{} per source", contender.label()),
            Self::ValidatedAStar(kind) => format!("A*, {}, validated once per batch", kind.label()),
            Self::CheckedAStar(kind) => format!("A*, {}, checked per source", kind.label()),
        }
    }
}

/// The time of each batch of one method, in the order of the batch targets.
struct BatchTimes {
    method: BatchMethod,
    times: Vec<Duration>,
}

/// Times each method on each batch in turn, rotating their order from batch to batch.
///
/// # Panics
///
/// If a timed answer differs from the checked one.
fn time_batches(router: &mut Router<'_>, workload: &Workload, answers: &Answers) -> Vec<BatchTimes> {
    let mut methods = vec![
        BatchMethod::ReverseSolve,
        BatchMethod::PerPair(Contender::Hierarchy),
        BatchMethod::PerPair(Contender::Bidirectional),
        BatchMethod::PerPair(Contender::Dijkstra),
    ];
    for kind in router.heuristics() {
        methods.extend([BatchMethod::ValidatedAStar(kind), BatchMethod::CheckedAStar(kind)]);
    }
    let mut results: Vec<BatchTimes> = methods
        .iter()
        .map(|&method| BatchTimes {
            method,
            times: Vec::new(),
        })
        .collect();
    let sources = &workload.batch_sources;
    let mut found = Vec::with_capacity(sources.len());
    for (index, (&target, expected)) in workload.batch_targets.iter().zip(&answers.batches).enumerate() {
        for turn in 0..methods.len() {
            let result = &mut results[(index + turn) % methods.len()];
            let start = Instant::now();
            match result.method {
                BatchMethod::ReverseSolve => router.distances_by_reverse_solve(sources, target, &mut found),
                BatchMethod::PerPair(contender) => {
                    found.clear();
                    found.extend(sources.iter().map(|&source| router.distance(contender, source, target)));
                }
                BatchMethod::ValidatedAStar(kind) => {
                    router.distances_by_validated_astar(kind, sources, target, &mut found)
                }
                BatchMethod::CheckedAStar(kind) => router.distances_by_checked_astar(kind, sources, target, &mut found),
            }
            black_box(&found);
            result.times.push(start.elapsed());
            assert_eq!(&found, expected, "{} to {target:?}", result.method.label());
        }
    }
    results
}

fn print_build(hierarchy: &ContractionHierarchy, builds: &[Duration]) {
    let nodes = hierarchy.node_count() as usize;
    println!("| Build | Value |\n| --- | ---: |");
    println!(
        "| Build time, median of {} (range) | {:.2} s ({:.2}–{:.2} s) |",
        builds.len(),
        median(builds).as_secs_f64(),
        builds.iter().min().unwrap().as_secs_f64(),
        builds.iter().max().unwrap().as_secs_f64(),
    );
    println!("| Shortcuts | {} |", hierarchy.shortcut_count());
    println!(
        "| Heap bytes (per node) | {} ({:.0}) |\n",
        hierarchy.heap_bytes(),
        hierarchy.heap_bytes() as f64 / nodes as f64
    );
}

/// Prints each contender's query times, with how many queries pay for the hierarchy's
/// build: its median build time over the contender's median saving per query, and the
/// median of its search spaces. Medians rather than means, because a busy machine preempts
/// a few queries for far longer than any query takes.
fn print_pairs(title: &str, results: &[PairTimes], search_spaces: &[SearchSpaces], build: Duration) {
    let hierarchy = results
        .iter()
        .find(|result| result.contender == Contender::Hierarchy)
        .expect("the hierarchy is a contender");
    let hierarchy_median = median(&hierarchy.times);
    println!("{title}, {} pairs:\n", results[0].times.len());
    println!(
        "| Contender | Median µs | Mean µs | Min µs | Max µs | Queries to repay the build | Median nodes keyed below the target |"
    );
    println!("| --- | ---: | ---: | ---: | ---: | ---: | ---: |");
    for result in results {
        let saving = median(&result.times).saturating_sub(hierarchy_median);
        let break_even = match result.contender {
            Contender::Hierarchy => "".to_owned(),
            _ if saving.is_zero() => "never".to_owned(),
            _ => format!("{:.0}", build.as_secs_f64() / saving.as_secs_f64()),
        };
        let nodes = search_spaces
            .iter()
            .find(|space| space.contender == result.contender && !space.nodes.is_empty())
            .map_or("–".to_owned(), |space| median(&space.nodes).to_string());
        println!(
            "| {} | {} | {} | {} | {} | {break_even} | {nodes} |",
            result.contender.label(),
            micros(median(&result.times)),
            micros(mean(&result.times)),
            micros(*result.times.iter().min().unwrap()),
            micros(*result.times.iter().max().unwrap()),
        );
    }
    println!();
}

/// Prints each method's batch times, with the batch size from which the reverse solve
/// costs less than queries per source: its median time over the method's median per query.
fn print_batches(results: &[BatchTimes]) {
    let reverse = median(&results[0].times);
    println!(
        "Batches of {BATCH_SOURCES} sources to one target, {} targets:\n",
        results[0].times.len()
    );
    println!("| Method | Median µs per batch | Min µs | Max µs | Sources from which the reverse solve is cheaper |");
    println!("| --- | ---: | ---: | ---: | ---: |");
    for result in results {
        let per_query = median(&result.times) / BATCH_SOURCES as u32;
        let break_even = match result.method {
            BatchMethod::ReverseSolve => "".to_owned(),
            _ => format!("{:.0}", reverse.as_secs_f64() / per_query.as_secs_f64()),
        };
        println!(
            "| {} | {} | {} | {} | {break_even} |",
            result.method.label(),
            micros(median(&result.times)),
            micros(*result.times.iter().min().unwrap()),
            micros(*result.times.iter().max().unwrap()),
        );
    }
    println!();
}

fn median<T: Ord + Copy>(values: &[T]) -> T {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    sorted[sorted.len() / 2]
}

fn mean(times: &[Duration]) -> Duration {
    times.iter().sum::<Duration>() / times.len() as u32
}

fn micros(time: Duration) -> String {
    format!("{:.1}", time.as_secs_f64() * 1e6)
}
