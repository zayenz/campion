//! Times successive shortest paths (SSP) and network simplex on the same networks: every
//! instance of `benchmarks/flow-ssp.toml` and `benchmarks/flow-network-simplex.toml`, each
//! once. It is ignored by default, because it only prints figures. Run it in release mode:
//!
//! ```sh
//! cargo test --release -p campion-bench --bin campion-bench flow::timing -- --ignored --nocapture --test-threads=1
//! ```
//!
//! The networks come from the manifests' generators, seeds and parameters. Each is first
//! solved once by both solvers, untimed, and both optima are checked from their
//! potentials and must have the same cost. Each line then gives the nodes, the arcs, the
//! cost and SSP's augmentations, and the median of [`ROUNDS`] timed solves by each solver
//! in microseconds, with the fastest and slowest in brackets. Each round times both
//! solvers, in an order that alternates between rounds, so that a change in the
//! machine's load reaches both. The last figure is the median of the rounds' ratios of
//! network simplex's time to SSP's, with the least and greatest: below 1, network simplex
//! was faster. Both solves allocate their buffers, as a one-off solve does. Network simplex
//! does not count its pivots.

use std::path::Path;
use std::time::{Duration, Instant};

use campion_flow::network_simplex;
use campion_flow::ssp::{self, SspWorkspace};
use campion_flow::{FlowOutcome, Network};

use super::generated_network;
use crate::manifest::{Entry, Manifest};

const ROUNDS: usize = 11;
const MANIFESTS: [&str; 2] = ["flow-ssp", "flow-network-simplex"];

#[test]
#[ignore = "prints timings; run in release mode with --ignored --nocapture"]
fn ssp_against_network_simplex_on_the_union() {
    println!("instance: nodes, arcs, cost, augmentations; SSP | network simplex [min, max] us; NS/SSP [min, max]");
    for entry in union_of_manifests() {
        report(&entry.name, &generated_network(&entry.name, &entry.source));
    }
}

/// Returns the entries of [`MANIFESTS`] in order, each network once by its checksum.
fn union_of_manifests() -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    for name in MANIFESTS {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
        for entry in Manifest::load(&path).unwrap().instances {
            if !entries.iter().any(|seen| seen.sha256 == entry.sha256) {
                entries.push(entry);
            }
        }
    }
    entries
}

/// Prints the counts and timings of one network, after checking both solvers' optima.
fn report(name: &str, network: &Network<i64>) {
    let (cost, augmentations) = checked_ssp(network);
    let FlowOutcome::Optimal(optimal) = network_simplex::solve(network) else {
        panic!("{name}: network simplex finds no optimum");
    };
    assert_eq!(network.check_optimal(&optimal), Ok(cost), "{name}");

    let (mut ssp_times, mut simplex_times, mut ratios) = (Vec::new(), Vec::new(), Vec::new());
    for round in 0..ROUNDS {
        let time_ssp = || time(|| drop(ssp::solve(network)));
        let time_simplex = || time(|| drop(network_simplex::solve(network)));
        let (ssp_time, simplex_time) = if round % 2 == 0 {
            let ssp_time = time_ssp();
            (ssp_time, time_simplex())
        } else {
            let simplex_time = time_simplex();
            (time_ssp(), simplex_time)
        };
        ssp_times.push(ssp_time);
        simplex_times.push(simplex_time);
        ratios.push(simplex_time.as_secs_f64() / ssp_time.as_secs_f64());
    }
    let graph = network.graph();
    println!(
        "{name}: {}, {}, {cost}, {augmentations}; {} | {}; {}",
        graph.node_count(),
        graph.edge_count(),
        micros(ssp_times),
        micros(simplex_times),
        ratio(ratios),
    );
}

/// Solves `network` by SSP and returns the checked cost and the number of augmentations.
fn checked_ssp(network: &Network<i64>) -> (i64, u64) {
    let mut workspace = SspWorkspace::new();
    let outcome = workspace.solve(network).unwrap().to_outcome();
    let FlowOutcome::Optimal(optimal) = outcome else {
        panic!("every manifest network is feasible and bounded");
    };
    (network.check_optimal(&optimal).unwrap(), workspace.augmentations())
}

fn time(run: impl FnOnce()) -> Duration {
    let start = Instant::now();
    run();
    start.elapsed()
}

/// Returns the median of `durations` in microseconds, with the fastest and slowest.
fn micros(mut durations: Vec<Duration>) -> String {
    durations.sort();
    let micros = |index: usize| durations[index].as_micros();
    format!("{} [{}, {}]", micros(ROUNDS / 2), micros(0), micros(ROUNDS - 1))
}

/// Returns the median of `ratios`, with the least and greatest.
fn ratio(mut ratios: Vec<f64>) -> String {
    ratios.sort_by(f64::total_cmp);
    format!(
        "{:.2} [{:.2}, {:.2}]",
        ratios[ROUNDS / 2],
        ratios[0],
        ratios[ROUNDS - 1]
    )
}
