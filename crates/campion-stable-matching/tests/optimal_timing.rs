//! Counts the rotations and precedence arcs of the instances of
//! `benchmarks/stable-matching-optimal-cultures.toml`, and times the rotation poset,
//! the whole egalitarian solve and the replay of `TwoSided::check_optimal` apart. It
//! is ignored by default, because it only prints figures. Run it in release mode:
//!
//! ```sh
//! cargo test --release -p campion-stable-matching --test optimal_timing -- --ignored --nocapture
//! ```
//!
//! The instances come from the manifest's generators, seeds and parameters. Each line
//! gives the number of rotations and of sparse precedence arcs, then the median of
//! [`RUNS`] runs in microseconds of each step, with the fastest and slowest in
//! brackets. Each run times the three steps in turn, so that a change in the
//! machine's load reaches all of them.

use std::time::{Duration, Instant};

use campion_stable_matching::TwoSided;
use campion_stable_matching::generators::{Culture, CultureTwoSided, IrvingLeather, UniformTwoSided};
use campion_stable_matching::optimal::{self, Objective};
use campion_stable_matching::rotations::{RotationId, rotation_poset};

const RUNS: usize = 11;

#[test]
#[ignore = "prints timings; run in release mode with --ignored --nocapture"]
fn rotations_solve_and_replay() {
    println!("instance: rotations, arcs; rotation poset | solve | check_optimal [min, max] us");
    let impartial = UniformTwoSided {
        proposers: 1000,
        receivers: 1000,
        acceptance_percent: 100,
        max_capacity: 1,
    };
    report("impartial-1000-1", &impartial.generate(1).unwrap());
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
        report(name, &CultureTwoSided { size: 1000, culture }.generate(1).unwrap());
    }
    for (name, size, swap_percent) in [
        ("irving-leather-256-0-1", 256, 0),
        ("irving-leather-256-10-1", 256, 10),
        ("irving-leather-256-30-1", 256, 30),
        ("irving-leather-1024-10-1", 1024, 10),
    ] {
        report(name, &IrvingLeather { size, swap_percent }.generate(1).unwrap());
    }
}

/// Prints the counts and timings of one instance, after checking the result once.
fn report(name: &str, instance: &TwoSided) {
    let poset = rotation_poset(instance).unwrap();
    let rotation_count = poset.rotations().len();
    let arcs: usize = (0..rotation_count as u32)
        .map(|rotation| poset.predecessors(RotationId::new(rotation)).len())
        .sum();
    let result = optimal::stable_matching(instance, Objective::Egalitarian).unwrap();
    assert_eq!(instance.check_optimal(Objective::Egalitarian, &result), Ok(()));

    let mut steps: [Vec<Duration>; 3] = Default::default();
    for _ in 0..RUNS {
        steps[0].push(time(|| drop(rotation_poset(instance))));
        steps[1].push(time(|| {
            drop(optimal::stable_matching(instance, Objective::Egalitarian))
        }));
        steps[2].push(time(|| drop(instance.check_optimal(Objective::Egalitarian, &result))));
    }
    let summaries: Vec<String> = steps.into_iter().map(summary).collect();
    println!("{name}: {rotation_count}, {arcs}; {}", summaries.join(" | "));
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
