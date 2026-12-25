//! Pins the RN heuristic's results on generated instances.
//!
//! Each line is one solve: the instance family and seed, the configuration,
//! and the status, RN steps, cost and assignment it reported. The
//! configurations are both timings under each selection rule, and beam RN at
//! the widths of `BEAM_WIDTHS`. The instances
//! are large enough that RN steps, the reductions RII and RM, and emptied
//! domains all occur. An intended change to the heuristic regenerates
//! `fixtures/heuristic-results.txt`; any other difference is a regression.

use std::fmt::Write;

use campion_core::Cost;
use campion_core::Report;
use campion_pbqp::generators::{Grid, Isel, Pairwise, Regalloc, Uniform, grid, isel, regalloc, uniform};
use campion_pbqp::heuristic::{self, Config, Selection, Timing, beam};
use campion_pbqp::{Assignment, Instance};

const SEEDS: [u64; 4] = [1, 2, 3, 4];

/// Width 1, which must agree with early decision under LLVM's rule, and the
/// default width.
const BEAM_WIDTHS: [usize; 2] = [1, 16];

/// Dense enough that RN steps occur, and with enough ∞ costs that some RN
/// steps empty a domain.
const UNIFORM: Uniform = Uniform {
    nodes: 30,
    max_options: 4,
    edge_percent: 20,
    forbidden_percent: 6,
    max_magnitude: 20,
};

/// Sparse enough that the reductions alone often solve it.
const SPARSE: Uniform = Uniform {
    nodes: 30,
    max_options: 4,
    edge_percent: 6,
    forbidden_percent: 3,
    max_magnitude: 20,
};

const REGALLOC: Regalloc = Regalloc {
    nodes: 40,
    program_points: 60,
    max_live_range: 12,
    registers: 3,
    single_percent: 30,
    remat_percent: 20,
    coalesce_percent: 10,
    max_cost: 20,
};

const GRID: Grid = Grid {
    width: 5,
    height: 5,
    labels: 3,
    max_cost: 10,
    pairwise: Pairwise::Random,
};

const ISEL: Isel = Isel {
    nodes: 40,
    kinds: 3,
    max_patterns: 3,
    max_operands: 3,
    convertible_percent: 30,
    max_cost: 10,
};

#[test]
fn heuristic_results_match_the_fixture() {
    assert_eq!(render(), include_str!("fixtures/heuristic-results.txt"));
}

#[test]
fn beam_of_width_one_agrees_with_early_llvm() {
    let rendered = render();
    let results = |configuration: &str| -> Vec<(&str, &str)> {
        rendered
            .lines()
            .filter_map(|line| {
                let (solve, result) = line.split_once(": ")?;
                let instance = solve.strip_suffix(configuration)?;
                Some((instance, result))
            })
            .collect()
    };
    let early = results(" Early Llvm");
    assert_eq!(early.len(), 6 * SEEDS.len());
    assert_eq!(results(" Beam 1"), early);
}

/// Solves every instance under every configuration, one line per solve.
fn render() -> String {
    let mut lines = String::new();
    for seed in SEEDS {
        let instance = uniform(&UNIFORM, seed, |draw| draw).unwrap();
        render_solves(&mut lines, "uniform-i64", seed, &instance);
        let instance = uniform(&UNIFORM, seed, |draw| draw as f64 / 8.0).unwrap();
        render_solves(&mut lines, "uniform-f64", seed, &instance);
        let instance = uniform(&SPARSE, seed, |draw| draw).unwrap();
        render_solves(&mut lines, "sparse", seed, &instance);
        let instance = regalloc(&REGALLOC, seed, |draw| draw).unwrap();
        render_solves(&mut lines, "regalloc", seed, &instance);
        let instance = grid(&GRID, seed, |draw| draw).unwrap();
        render_solves(&mut lines, "grid", seed, &instance);
        let instance = isel(&ISEL, seed, |draw| draw).unwrap();
        render_solves(&mut lines, "isel", seed, &instance);
    }
    lines
}

fn render_solves<C: Cost + Copy>(lines: &mut String, family: &str, seed: u64, instance: &Instance<C>) {
    for timing in [Timing::Late, Timing::Early] {
        for selection in [Selection::Llvm, Selection::Ratio, Selection::MaxDegree] {
            let report = heuristic::solve(instance, Config { timing, selection });
            render_solve(lines, &format!("{family} {seed} {timing:?} {selection:?}"), &report);
        }
    }
    for width in BEAM_WIDTHS {
        let config = beam::Config {
            width: width.try_into().unwrap(),
        };
        let report = beam::solve(instance, config);
        render_solve(lines, &format!("{family} {seed} Beam {width}"), &report);
    }
}

fn render_solve<C: Cost + Copy>(lines: &mut String, solve: &str, report: &Report<C, Assignment>) {
    let outcome = &report.outcome;
    write!(
        lines,
        "{solve}: {:?}, {} RN steps",
        outcome.status(),
        report.statistics.nodes
    )
    .unwrap();
    if let Some(solution) = outcome.solution() {
        write!(lines, ", cost {:?}, {:?}", solution.cost(), solution.assignment()).unwrap();
    }
    lines.push('\n');
}
