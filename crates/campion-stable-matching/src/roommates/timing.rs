//! Times the steps of Irving's algorithm apart on the instances of
//! `benchmarks/stable-matching-roommates-cultures.toml`, to weigh the handling of
//! rotations in [`Table::forms_odd_party`] and [`Table::set_aside`] against the
//! whole solve. It is ignored by default, because it only prints figures. Run it in
//! release mode:
//!
//! ```sh
//! cargo test --release -p campion-stable-matching --lib roommates::timing -- --ignored --nocapture
//! ```
//!
//! The instances come from the manifest's generators, seeds and parameters. Each line
//! gives the counts of one solve: rotations, their x-agents in total, the odd-party
//! tests that reach the sort, and the odd parties set aside. Then come the median
//! of [`RUNS`] solves in microseconds of each step, with the fastest and slowest in
//! brackets: phase one, the rotation search, the odd-party tests, the eliminations
//! and the setting aside. Then come [`stable_matching`] without the step timers, and
//! the check of its certificate: the stability checker for a matching, and
//! [`Roommates::check_no_stable_matching`] for a stable partition.

use std::time::{Duration, Instant};

use campion_core::SolutionChecker;

use super::{RoommatesOutcome, RotationSearch, Table, stable_matching};
use crate::Roommates;
use crate::generators::{Culture, CultureRoommates, UniformRoommates};

const RUNS: usize = 11;

#[test]
#[ignore = "prints timings; run in release mode with --ignored --nocapture"]
fn rotation_handling_against_the_solve() {
    println!(
        "instance: rotations, x-agents, sorting tests, odd parties; phase one | search | odd-party tests | \
         eliminations | setting aside | whole solve | check [min, max] us"
    );
    for seed in [1, 2] {
        let impartial = UniformRoommates {
            agents: 1000,
            acceptance_percent: 100,
        };
        report(&format!("impartial-1000-{seed}"), &impartial.generate(seed).unwrap());
    }
    let cultures = [
        (
            "mallows-500-1000-1",
            Culture::Mallows {
                dispersion_per_mille: 500,
            },
        ),
        ("euclidean-1000-1", Culture::Euclidean),
        ("attributes-2-1000-1", Culture::Attributes { dimensions: 2 }),
    ];
    for (name, culture) in cultures {
        report(name, &CultureRoommates { agents: 1000, culture }.generate(1).unwrap());
    }
}

/// The counts of one solve.
#[derive(Debug, Default, PartialEq, Eq)]
struct Counts {
    rotations: usize,
    x_agents: usize,
    /// The odd-party tests whose x-agents all have exactly two entries, so that
    /// they sort the x-agents and y-agents.
    sorting_tests: usize,
    odd_parties: usize,
}

/// The time of each step of one solve.
#[derive(Default)]
struct Steps {
    phase_one: Duration,
    search: Duration,
    odd_party_tests: Duration,
    eliminations: Duration,
    setting_aside: Duration,
}

/// Prints the counts and timings of one instance.
fn report(name: &str, instance: &Roommates) {
    let (counts, _) = solve_in_steps(instance);
    let outcome = stable_matching(instance);
    let mut columns: [Vec<Duration>; 7] = Default::default();
    for _ in 0..RUNS {
        let (run_counts, steps) = solve_in_steps(instance);
        assert_eq!(run_counts, counts);
        let durations = [
            steps.phase_one,
            steps.search,
            steps.odd_party_tests,
            steps.eliminations,
            steps.setting_aside,
        ];
        for (column, duration) in columns.iter_mut().zip(durations) {
            column.push(duration);
        }
        columns[5].push(time(|| drop(stable_matching(instance))));
        columns[6].push(time(|| check(instance, &outcome)));
    }
    let summaries: Vec<String> = columns.into_iter().map(summary).collect();
    let Counts {
        rotations,
        x_agents,
        sorting_tests,
        odd_parties,
    } = counts;
    println!(
        "{name}: {rotations}, {x_agents}, {sorting_tests}, {odd_parties}; {}",
        summaries.join(" | ")
    );
}

/// Solves `instance` as [`stable_matching`] does, timing each step, and checks
/// that it reaches the same outcome.
fn solve_in_steps(instance: &Roommates) -> (Counts, Steps) {
    let mut counts = Counts::default();
    let mut steps = Steps::default();
    let mut table = Table::new(instance);
    steps.phase_one = time(|| table.propose());

    // The loop of `Table::eliminate_rotations`, with a timer around each step.
    let mut search = RotationSearch::new(instance.agent_count());
    let mut odd_parties = Vec::new();
    loop {
        let start = Instant::now();
        let rotation = search.next_rotation(&table);
        steps.search += start.elapsed();
        let Some(rotation) = rotation else {
            break;
        };
        counts.rotations += 1;
        counts.x_agents += rotation.len();
        if rotation.iter().all(|&agent| table.second(agent) == table.last(agent)) {
            counts.sorting_tests += 1;
        }

        let start = Instant::now();
        let forms_odd_party = table.forms_odd_party(&rotation);
        steps.odd_party_tests += start.elapsed();
        let start = Instant::now();
        if forms_odd_party {
            odd_parties.extend(table.set_aside(&rotation));
            steps.setting_aside += start.elapsed();
        } else {
            table.eliminate(&rotation);
            steps.eliminations += start.elapsed();
        }
    }
    counts.odd_parties = odd_parties.len();

    let outcome = stable_matching(instance);
    match outcome {
        RoommatesOutcome::Stable(pairs) => assert!(odd_parties.is_empty() && pairs == table.pairs()),
        RoommatesOutcome::Infeasible { parties } => {
            assert!(odd_parties.iter().all(|party| parties.contains(party)));
        }
    }
    (counts, steps)
}

/// Checks the certificate of `outcome`.
fn check(instance: &Roommates, outcome: &RoommatesOutcome) {
    match outcome {
        RoommatesOutcome::Stable(pairs) => assert!(instance.recompute_cost(pairs).is_ok()),
        RoommatesOutcome::Infeasible { parties } => assert_eq!(instance.check_no_stable_matching(parties), Ok(())),
    }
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
