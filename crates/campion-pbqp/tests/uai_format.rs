//! The UAI format through its public API. The tests work out each expected cost
//! from the factors themselves, because a conversion must keep the cost of every
//! assignment and not only the optimum.

use campion_core::{Cost, Limits, Outcome, SolutionChecker};
use campion_pbqp::formats::uai::{read, read_with_digits};
use campion_pbqp::formats::{ReadError, ReadErrorKind};
use campion_pbqp::{Assignment, BuildError, Instance, NodeId, brute_force};
use proptest::prelude::*;

const FIXTURE: &[u8] = include_bytes!("fixtures/tiny.uai");

/// The most probable assignment of the fixture, at probability 0.03375. Next is
/// `0 0 0` at 0.01008.
const FIXTURE_MAP: [usize; 3] = [1, 1, 1];

const INF: i64 = i64::MAX;

/// `f64` costs add in a different order here than in the checker, and no order
/// is the right one. Sums of a few costs below 100 round far less than this, and
/// a wrong entry changes a cost by far more.
const TOLERANCE: f64 = 1e-12;

/// The default scale of an `i64` target, written out rather than shared.
const SCALE: f64 = 1e6;

#[derive(Debug, Clone)]
struct Factor {
    scope: Vec<usize>,
    table: Vec<f64>,
}

fn factor(scope: &[usize], table: &[f64]) -> Factor {
    Factor {
        scope: scope.to_vec(),
        table: table.to_vec(),
    }
}

const FIXTURE_DOMAINS: [usize; 3] = [2, 3, 2];

/// The factors of `fixtures/tiny.uai`, written out so that nothing here depends
/// on the reader.
fn fixture_factors() -> Vec<Factor> {
    vec![
        factor(&[], &[0.5]),
        factor(&[0], &[0.4, 0.6]),
        factor(&[1], &[0.2, 0.5, 0.3]),
        factor(&[0, 1], &[0.9, 0.1, 0.0, 0.3, 2.5, 0.2]),
        factor(&[2, 1], &[0.7, 0.1, 0.2, 0.4, 0.4, 0.0]),
        factor(&[0], &[0.5, 0.25]),
        factor(&[1, 0], &[0.8, 0.2, 0.6, 0.9, 1.0, 0.5]),
    ]
}

/// Returns the table entry of `factor` for `assignment`, with the last variable
/// of the scope changing fastest.
fn entry(factor: &Factor, domains: &[usize], assignment: &[usize]) -> f64 {
    let cell = factor
        .scope
        .iter()
        .fold(0, |cell, &variable| cell * domains[variable] + assignment[variable]);
    factor.table[cell]
}

/// Returns the entry of each factor for `assignment`, or `None` if one is zero.
fn entries(factors: &[Factor], domains: &[usize], assignment: &[usize]) -> Option<Vec<f64>> {
    let entries: Vec<f64> = factors
        .iter()
        .map(|factor| entry(factor, domains, assignment))
        .collect();
    entries.iter().all(|&probability| probability > 0.0).then_some(entries)
}

fn float_cost(entries: &[f64]) -> f64 {
    entries.iter().map(|probability| -probability.ln()).sum()
}

fn integer_cost(entries: &[f64]) -> i64 {
    let scaled = |probability: &f64| (-probability.ln() * SCALE).round() as i64;
    entries.iter().map(scaled).sum()
}

/// Returns every assignment, with the last node changing fastest.
fn assignments(domains: &[usize]) -> Vec<Assignment> {
    domains.iter().fold(vec![vec![]], |prefixes, &size| {
        let extended = prefixes
            .iter()
            .flat_map(|prefix: &Assignment| (0..size).map(|option| [prefix.as_slice(), &[option]].concat()));
        extended.collect()
    })
}

/// Asserts that both targets agree with the factors on every assignment.
fn assert_costs_match(file: &[u8], domains: &[usize], factors: &[Factor]) {
    let integer = read::<i64>(file).unwrap();
    let float = read::<f64>(file).unwrap();

    for assignment in assignments(domains) {
        let integer_found = integer.recompute_cost(&assignment).ok();
        let float_found = float.recompute_cost(&assignment).ok();
        match entries(factors, domains, &assignment) {
            None => {
                assert_eq!(integer_found, None, "{assignment:?}");
                assert_eq!(float_found, None, "{assignment:?}");
            }
            Some(entries) => {
                assert_eq!(integer_found, Some(integer_cost(&entries)), "{assignment:?}");
                let difference = (float_found.unwrap() - float_cost(&entries)).abs();
                assert!(difference <= TOLERANCE, "{assignment:?} is off by {difference}");
            }
        }
    }
}

fn optimum<C: Cost + Copy>(instance: &Instance<C>) -> Assignment {
    match brute_force::solve(instance, Limits::default()).unwrap().outcome {
        Outcome::Optimal { solution, .. } => {
            instance.check(&solution).unwrap();
            solution.assignment().clone()
        }
        outcome => panic!("expected an optimum, not {:?}", outcome.status()),
    }
}

fn node_costs<C: Cost + Copy>(instance: &Instance<C>, node: usize) -> &[C] {
    instance.vector(instance.node(NodeId::new(node)).original_costs())
}

/// Returns a file with one variable and one unary factor with these entries.
fn unary_file(entries: &str) -> String {
    let count = entries.split_whitespace().count();
    format!("MARKOV\n1\n{count}\n1\n1 0\n\n{count}\n{entries}\n")
}

/// The line of the entries in a [`unary_file`].
const UNARY_ENTRIES_LINE: usize = 8;

#[test]
fn fixture_has_the_cost_of_its_factors_on_every_assignment() {
    assert_costs_match(FIXTURE, &FIXTURE_DOMAINS, &fixture_factors());

    assert_eq!(read::<i64>(FIXTURE).unwrap().digits(), 6);
    assert_eq!(read::<f64>(FIXTURE).unwrap().digits(), 0);
}

#[test]
fn the_optimum_of_the_fixture_is_its_most_probable_assignment() {
    let factors = fixture_factors();
    let probability = |assignment: &Assignment| {
        entries(&factors, &FIXTURE_DOMAINS, assignment).map_or(0.0, |entries| entries.iter().product())
    };
    let most_probable = assignments(&FIXTURE_DOMAINS)
        .into_iter()
        .max_by(|first, second| probability(first).total_cmp(&probability(second)))
        .unwrap();
    assert_eq!(most_probable, FIXTURE_MAP);

    assert_eq!(optimum(&read::<i64>(FIXTURE).unwrap()), FIXTURE_MAP);
    assert_eq!(optimum(&read::<f64>(FIXTURE).unwrap()), FIXTURE_MAP);
}

#[test]
fn line_breaks_mean_nothing() {
    let text = String::from_utf8(FIXTURE.to_vec()).unwrap();
    let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");

    assert_costs_match(one_line.as_bytes(), &FIXTURE_DOMAINS, &fixture_factors());
}

#[test]
fn a_bayesian_network_reads_like_a_markov_network() {
    let text = String::from_utf8(FIXTURE.to_vec()).unwrap().replace("MARKOV", "BAYES");

    assert_costs_match(text.as_bytes(), &FIXTURE_DOMAINS, &fixture_factors());
}

#[test]
fn zero_entries_are_infinite_however_they_are_written() {
    let file = unary_file("0 0.0 0e5 -0 1");

    assert_eq!(
        node_costs(&read::<i64>(file.as_bytes()).unwrap(), 0),
        [INF, INF, INF, INF, 0]
    );
    assert_eq!(
        node_costs(&read::<f64>(file.as_bytes()).unwrap(), 0),
        [f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::INFINITY, 0.0]
    );
}

#[test]
fn a_zero_in_a_pairwise_factor_forbids_its_pair() {
    let instance = read::<i64>(b"MARKOV\n2\n2 2\n1\n2 0 1\n4\n1 0\n1 1\n").unwrap();

    assert!(instance.recompute_cost(&vec![0, 1]).is_err());
    assert_eq!(instance.recompute_cost(&vec![1, 1]), Ok(0));
}

#[test]
fn a_probability_of_one_costs_a_positive_zero() {
    let instance = read::<f64>(unary_file("1").as_bytes()).unwrap();

    assert!(node_costs(&instance, 0)[0].is_sign_positive());
}

#[test]
fn entries_above_one_have_negative_costs() {
    let file = unary_file("2.718281828459045 1");

    assert_eq!(node_costs(&read::<i64>(file.as_bytes()).unwrap(), 0), [-1_000_000, 0]);
    assert_eq!(node_costs(&read::<f64>(file.as_bytes()).unwrap(), 0), [-1.0, 0.0]);
}

#[test]
fn the_caller_chooses_the_digits_of_an_i64_target() {
    let file = unary_file("0.5");

    let instance = read_with_digits::<i64>(file.as_bytes(), 3).unwrap();
    assert_eq!(instance.digits(), 3);
    assert_eq!(node_costs(&instance, 0), [693]);

    let instance = read_with_digits::<f64>(file.as_bytes(), 3).unwrap();
    assert_eq!(instance.digits(), 0);
    assert_eq!(node_costs(&instance, 0), [-0.5_f64.ln()]);

    assert_eq!(
        read_with_digits::<i64>(file.as_bytes(), 19).unwrap_err(),
        ReadError {
            line: None,
            kind: ReadErrorKind::Build(BuildError::Digits(19))
        }
    );
}

#[test]
fn each_entry_rounds_on_its_own() {
    // Each factor costs 0.4 units, so together they would round to 1 unit.
    let file = b"MARKOV\n1\n1\n2\n1 0\n1 0\n1\n0.9999996\n1\n0.9999996\n";

    assert_eq!(node_costs(&read::<i64>(file).unwrap(), 0), [0]);
}

#[test]
fn entries_without_a_cost_are_refused() {
    let invalid = |token: &str| ReadErrorKind::InvalidCost { token: token.into() };
    let out_of_range = |token: &str| ReadErrorKind::CostOutOfRange { token: token.into() };
    for (token, kind) in [
        ("-0.5", invalid("-0.5")),
        ("nan", invalid("nan")),
        ("NaN", invalid("NaN")),
        ("inf", invalid("inf")),
        ("-inf", invalid("-inf")),
        ("x", invalid("x")),
        ("1e999", out_of_range("1e999")),
        ("1e-999", out_of_range("1e-999")),
        ("0.1E-999", out_of_range("0.1E-999")),
    ] {
        let file = unary_file(&format!("1 {token}"));
        let error = ReadError {
            line: Some(UNARY_ENTRIES_LINE),
            kind,
        };
        assert_eq!(read::<i64>(file.as_bytes()).unwrap_err(), error, "{token}");
        assert_eq!(read::<f64>(file.as_bytes()).unwrap_err(), error, "{token}");
    }
}

#[test]
fn a_cost_too_large_for_the_scale_is_refused() {
    for token in ["1e-9", "1e9"] {
        let file = unary_file(token);
        assert_eq!(
            read_with_digits::<i64>(file.as_bytes(), 18).unwrap_err(),
            ReadError {
                line: Some(UNARY_ENTRIES_LINE),
                kind: ReadErrorKind::CostOutOfRange { token: token.into() }
            }
        );
        assert!(read::<i64>(file.as_bytes()).is_ok());
    }
}

/// Each entry 0.001 costs about 6.9e18 at 18 digits, so two reach the sentinel.
const DIGITS_NEAR_LIMIT: u32 = 18;

#[test]
fn a_sum_too_large_for_the_cost_type_is_refused_even_if_later_factors_cancel_it() {
    let file = b"MARKOV\n1\n1\n3\n1 0\n1 0\n1 0\n1 0.001\n1 0.001\n1 1000\n";

    assert_eq!(
        read_with_digits::<i64>(file, DIGITS_NEAR_LIMIT).unwrap_err(),
        ReadError {
            line: Some(9),
            kind: ReadErrorKind::Build(BuildError::CostRange)
        }
    );
    let cost = node_costs(&read::<f64>(file).unwrap(), 0)[0];
    assert!((cost - 1000_f64.ln()).abs() <= TOLERANCE);
}

#[test]
fn a_constant_too_large_to_join_the_first_node_is_refused() {
    let file = b"MARKOV\n1\n1\n2\n0\n1 0\n1 0.001\n1 0.001\n";

    assert_eq!(
        read_with_digits::<i64>(file, DIGITS_NEAR_LIMIT).unwrap_err(),
        ReadError {
            line: None,
            kind: ReadErrorKind::Build(BuildError::CostRange)
        }
    );
}

#[test]
fn parallel_edges_too_large_for_the_cost_type_are_refused() {
    let file = b"MARKOV\n2\n1 1\n2\n2 0 1\n2 1 0\n1 0.001\n1 0.001\n";

    assert_eq!(
        read_with_digits::<i64>(file, DIGITS_NEAR_LIMIT).unwrap_err(),
        ReadError {
            line: None,
            kind: ReadErrorKind::Build(BuildError::CostRange)
        }
    );
}

#[test]
fn a_negative_cost_does_not_undo_a_zero_entry() {
    let file = b"MARKOV\n1\n2\n2\n1 0\n1 0\n2\n0 1\n2\n1000 1\n";

    assert_eq!(node_costs(&read::<i64>(file).unwrap(), 0), [INF, 0]);
}

#[test]
fn a_reversed_scope_keeps_its_table_order() {
    let domains = [2, 3];
    let factors = [factor(&[1, 0], &[0.1, 0.2, 0.3, 0.4, 0.5, 0.0])];
    let file = b"MARKOV\n2\n2 3\n1\n2 1 0\n6\n0.1 0.2\n0.3 0.4\n0.5 0\n";

    assert_costs_match(file, &domains, &factors);
}

#[test]
fn a_constant_joins_every_option_of_the_first_node() {
    let instance = read::<i64>(b"MARKOV\n2\n2 2\n1\n0\n1\n0.5\n").unwrap();

    assert_eq!(node_costs(&instance, 0), [693_147, 693_147]);
    assert_eq!(node_costs(&instance, 1), [0, 0]);
}

#[test]
fn a_zero_constant_forbids_every_assignment() {
    let instance = read::<i64>(b"MARKOV\n1\n2\n1\n0\n1\n0\n").unwrap();

    assert_eq!(node_costs(&instance, 0), [INF, INF]);
}

#[test]
fn a_constant_without_variables_is_a_node_with_one_option() {
    let instance = read::<i64>(b"MARKOV\n0\n2\n0\n0\n1\n0.5\n1\n0.5\n").unwrap();

    assert_eq!(instance.node_count(), 1);
    assert_eq!(node_costs(&instance, 0), [2 * 693_147]);
}

#[test]
fn a_file_without_factors_has_zero_costs() {
    let instance = read::<i64>(b"MARKOV\n2\n2 1\n0\n").unwrap();

    assert_eq!(node_costs(&instance, 0), [0, 0]);
    assert_eq!(node_costs(&instance, 1), [0]);
}

#[test]
fn non_pairwise_input_is_refused() {
    for (file, arity, line) in [
        ("MARKOV\n3\n2 2 2\n1\n3 0 1 2\n8\n1 1 1 1 1 1 1 1\n", 3, 5),
        ("BAYES\n3\n2 2 2\n2\n1 0\n3 2 1 0\n2\n1 1\n8\n1 1 1 1 1 1 1 1\n", 3, 6),
        (
            "MARKOV\n2\n2 2\n1\n4 0 1 0 1\n16\n1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1\n",
            4,
            5,
        ),
    ] {
        let kind = ReadErrorKind::NonPairwise { arity };
        let error = ReadError { line: Some(line), kind };
        assert_eq!(read::<i64>(file.as_bytes()).unwrap_err(), error, "{file}");
        assert_eq!(read::<f64>(file.as_bytes()).unwrap_err(), error, "{file}");
    }
}

#[test]
fn a_variable_twice_in_a_scope_is_refused() {
    assert_eq!(
        read::<i64>(b"MARKOV\n1\n2\n1\n2 0 0\n4\n1 1 1 1\n").unwrap_err(),
        ReadError {
            line: Some(5),
            kind: ReadErrorKind::Build(BuildError::SelfEdge(NodeId::new(0)))
        }
    );
}

#[test]
fn a_table_must_fit_its_scope() {
    for (file, expected, found) in [
        ("MARKOV\n2\n2 3\n1\n2 0 1\n\n5\n1 1 1 1 1\n", 6, 5),
        ("MARKOV\n2\n2 3\n1\n1 1\n\n2\n1 1\n", 3, 2),
        ("MARKOV\n2\n2 3\n1\n0\n\n2\n1 1\n", 1, 2),
    ] {
        let kind = ReadErrorKind::Layout {
            message: format!("a table needs {expected} entries for its scope but has {found}"),
        };
        assert_eq!(
            read::<i64>(file.as_bytes()).unwrap_err(),
            ReadError { line: Some(7), kind },
            "{file}"
        );
    }
}

#[test]
fn layout_errors_name_their_line() {
    for (file, line) in [
        ("NETWORK\n0\n0\n", 1),
        ("MARKOV\nx\n", 2),
        ("MARKOV\n1\n0\n0\n", 3),
        ("MARKOV\n1\n2\n1\n1 1\n2\n1 1\n", 5),
        ("MARKOV\n1\n2\n0\n7\n", 5),
    ] {
        let error = read::<i64>(file.as_bytes()).unwrap_err();
        assert!(matches!(error.kind, ReadErrorKind::Layout { .. }), "{error}");
        assert_eq!(error.line, Some(line), "{error}");
    }
}

#[test]
fn a_file_that_stops_early_is_a_layout_error() {
    for file in ["", "MARKOV\n", "MARKOV\n1\n2\n1\n1 0\n", "MARKOV\n1\n2\n1\n1 0\n2\n1\n"] {
        let error = read::<i64>(file.as_bytes()).unwrap_err();
        assert!(matches!(error.kind, ReadErrorKind::Layout { .. }), "{file:?}: {error}");
    }
}

/// Domains and factors of unary, binary and constant scopes, with the zero
/// entries that make assignments forbidden.
fn network() -> impl Strategy<Value = (Vec<usize>, Vec<Factor>)> {
    prop::collection::vec(1..=3_usize, 2..=4).prop_flat_map(|domains| {
        let count = domains.len();
        let scope = prop_oneof![
            Just(vec![]),
            (0..count).prop_map(|variable| vec![variable]),
            (0..count, 1..count).prop_map(move |(first, gap)| vec![first, (first + gap) % count]),
        ];
        let sizes = domains.clone();
        let factor = scope.prop_flat_map(move |scope| {
            let cells = scope.iter().map(|&variable| sizes[variable]).product::<usize>();
            let entry = prop_oneof![1 => Just(0.0), 4 => 0.001..3.0_f64];
            prop::collection::vec(entry, cells).prop_map(move |table| Factor {
                scope: scope.clone(),
                table,
            })
        });
        (Just(domains), prop::collection::vec(factor, 0..=6))
    })
}

fn file_of(domains: &[usize], factors: &[Factor]) -> String {
    let joined = |items: Vec<String>| items.join(" ");
    let numbers = |values: &[usize]| joined(values.iter().map(usize::to_string).collect());
    let mut file = format!("MARKOV\n{}\n{}\n{}\n", domains.len(), numbers(domains), factors.len());
    for factor in factors {
        file += &format!("{} {}\n", factor.scope.len(), numbers(&factor.scope));
    }
    for factor in factors {
        let table = joined(factor.table.iter().map(f64::to_string).collect());
        file += &format!("{} {table}\n", factor.table.len());
    }
    file
}

proptest! {
    #![proptest_config(campion_testkit::property_config())]

    #[test]
    fn generated_networks_keep_the_cost_of_every_assignment((domains, factors) in network()) {
        assert_costs_match(file_of(&domains, &factors).as_bytes(), &domains, &factors);
    }
}
