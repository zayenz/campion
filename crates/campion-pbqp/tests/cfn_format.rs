//! The `.cfn` format through its public API. The tests enumerate assignments,
//! because a conversion must keep the cost of each one and not only the optimum.

use campion_core::{Cost, SolutionChecker};
use campion_pbqp::formats::cfn::{WriteError, read, read_with_digits, write};
use campion_pbqp::formats::{FileCost, ReadError, ReadErrorKind};
use campion_pbqp::generators::{Uniform, uniform};
use campion_pbqp::{Assignment, BuildError, Instance, NodeId};
use proptest::prelude::*;

const FIXTURE: &[u8] = include_bytes!("fixtures/tiny.cfn");

const INF: i64 = i64::MAX;

/// Returns every assignment, with the last node changing fastest.
fn assignments<C: Cost + Copy>(instance: &Instance<C>) -> Vec<Assignment> {
    let domains = (0..instance.node_count()).map(|node| instance.domain_size(NodeId::new(node)));
    domains.fold(vec![vec![]], |prefixes, size| {
        let extended = prefixes
            .iter()
            .flat_map(|prefix: &Assignment| (0..size).map(|option| [prefix.as_slice(), &[option]].concat()));
        extended.collect()
    })
}

/// Returns each assignment with its cost, or with `None` if it is forbidden.
fn costs<C: Cost + Copy>(instance: &Instance<C>) -> Vec<(Assignment, Option<C>)> {
    let cost_of = |assignment: Assignment| {
        let cost = instance.recompute_cost(&assignment).ok();
        (assignment, cost)
    };
    assignments(instance).into_iter().map(cost_of).collect()
}

fn written<C: FileCost>(instance: &Instance<C>) -> Vec<u8> {
    let mut file = Vec::new();
    write(instance, &mut file).unwrap();
    file
}

/// Asserts that an instance keeps its digits and every assignment when written
/// and read back at its own scale.
fn assert_round_trip<C: FileCost + PartialEq>(instance: &Instance<C>) {
    let file = written(instance);
    let text = String::from_utf8_lossy(&file);
    let read_back = read_with_digits::<C>(&file, instance.digits()).unwrap_or_else(|error| panic!("{error}\n{text}"));
    assert_eq!(read_back.digits(), instance.digits());
    assert_eq!(costs(instance), costs(&read_back), "{text}");
}

fn write_error<C: FileCost>(instance: &Instance<C>) -> WriteError {
    let mut file = Vec::new();
    let error = write(instance, &mut file).unwrap_err();
    assert!(file.is_empty(), "a refused instance wrote {file:?}");
    error
}

fn nodes_only<C: Cost + Copy>(vectors: Vec<Vec<C>>) -> Instance<C> {
    let mut builder = Instance::builder();
    for costs in vectors {
        builder.add_node(costs).unwrap();
    }
    builder.build().unwrap()
}

fn node_costs<C: Cost + Copy>(instance: &Instance<C>, node: usize) -> &[C] {
    instance.vector(instance.node(NodeId::new(node)).original_costs())
}

/// Returns a file with the bound `mustbe`, the variables and the functions.
fn cfn(mustbe: &str, variables: &str, functions: &str) -> Vec<u8> {
    format!(
        r#"{{"problem": {{"name": "t", "mustbe": "{mustbe}"}}, "variables": {variables}, "functions": {functions}}}"#
    )
    .into_bytes()
}

/// Returns a file with the bound `mustbe` and one variable per table in
/// `tables`, each with a unary function that holds that table.
fn unary_file(mustbe: &str, tables: &[&str]) -> Vec<u8> {
    let sizes: Vec<String> = tables
        .iter()
        .map(|table| (table.split(',').count()).to_string())
        .collect();
    let functions: Vec<String> = tables
        .iter()
        .enumerate()
        .map(|(index, table)| format!(r#""f{index}": {{"scope": [{index}], "costs": [{table}]}}"#))
        .collect();
    cfn(
        mustbe,
        &format!("[{}]", sizes.join(",")),
        &format!("{{{}}}", functions.join(",")),
    )
}

/// The cost of the fixture in hundredths, for `a b c`. The total is 1.25, plus
/// 0.5 or -1.5 for `a`, plus 2 or forbidden for `b`, plus the table `ab`, plus
/// the shared table for `a c` and for `c a`. The cost 120 of `ab` is above the
/// bound, and nothing brings it back, so it forbids `blue 1`.
const FIXTURE_COSTS: [(usize, usize, usize, Option<i64>); 12] = [
    (0, 0, 0, Some(75)),
    (0, 0, 1, Some(450)),
    (0, 1, 0, Some(450)),
    (0, 1, 1, Some(825)),
    (0, 2, 0, None),
    (0, 2, 1, None),
    (1, 0, 0, Some(625)),
    (1, 0, 1, Some(250)),
    (1, 1, 0, None),
    (1, 1, 1, None),
    (1, 2, 0, None),
    (1, 2, 1, None),
];

fn fixture_costs<C>(cost_of: impl Fn(i64) -> C) -> Vec<(Assignment, Option<C>)> {
    let entry = |&(a, b, c, cost): &(usize, usize, usize, Option<i64>)| (vec![a, b, c], cost.map(&cost_of));
    FIXTURE_COSTS.iter().map(entry).collect()
}

#[test]
fn fixture_has_the_cost_of_the_file_on_every_assignment() {
    let default = read::<i64>(FIXTURE).unwrap();
    assert_eq!(default.digits(), 6);
    assert_eq!(costs(&default), fixture_costs(|cost| cost * 10_000));

    let two_digits = read_with_digits::<i64>(FIXTURE, 2).unwrap();
    assert_eq!(two_digits.digits(), 2);
    assert_eq!(costs(&two_digits), fixture_costs(|cost| cost));

    let float = read::<f64>(FIXTURE).unwrap();
    assert_eq!(float.digits(), 0);
    assert_eq!(costs(&float), fixture_costs(|cost| cost as f64 / 100.0));
}

#[test]
fn fixture_keeps_every_assignment_when_written_and_read_back() {
    assert_round_trip(&read::<i64>(FIXTURE).unwrap());
    assert_round_trip(&read_with_digits::<i64>(FIXTURE, 2).unwrap());
    assert_round_trip(&read::<f64>(FIXTURE).unwrap());
}

#[test]
fn names_become_labels_and_survive_a_round_trip() {
    let instance = read::<i64>(FIXTURE).unwrap();
    let read_back = read::<i64>(&written(&instance)).unwrap();

    for instance in [instance, read_back] {
        let node = |index| instance.node(NodeId::new(index));
        assert_eq!(node(0).label(), Some("a"));
        assert_eq!(node(0).option_labels().unwrap(), ["red", "blue"]);
        assert_eq!(node(1).label(), Some("b"));
        assert_eq!(node(1).option_labels(), None);
    }
}

#[test]
fn a_written_file_is_json() {
    let file = written(&read_with_digits::<i64>(FIXTURE, 2).unwrap());

    let value: serde_json::Value = serde_json::from_slice(&file).unwrap();
    assert_eq!(value["problem"]["mustbe"], "<9.01");
}

#[test]
fn the_syntax_is_lenient() {
    let expected = [(vec![0, 0], Some(1_500_000)), (vec![0, 1], Some(2_000_000))];
    for file in [
        r#"{"problem": {"name": "t", "mustbe": "<9"}, "variables": [1, 2],
            "functions": {"f": {"scope": [0, 1], "costs": [1.5, 2]}}}"#,
        "{problem {name t mustbe <9} variables [1 2] functions [{scope [0 1] costs [1.5 2]}]}",
        "[problem [t <9] variables {1 2} functions [f [scope [0 1] costs [\"1.5\" \"2\"]]]]",
        "{{t <9} [1 2] {{[0 1] [1.5 2]}}}",
        "{{t <9} [1 2] {{[0 1] 2 [0 0 1.5]}}}",
        "# one\n  # two\n// three\n{{t <9},\n[1\t2]:\r\n{{[0 1] [1.5 2]}}}",
    ] {
        assert_eq!(costs(&read::<i64>(file.as_bytes()).unwrap()), expected, "{file}");
    }
}

#[test]
fn the_last_closing_bracket_can_be_missing() {
    let file = "{problem {t <9} variables [1] functions {f {scope [0] costs [2]}}";

    assert_eq!(
        costs(&read::<i64>(file.as_bytes()).unwrap()),
        [(vec![0], Some(2_000_000))]
    );
}

#[test]
fn function_names_can_repeat_unless_a_shared_table_uses_them() {
    let functions = r#"{"f": {"scope": [0], "costs": [1]}, "f": {"scope": [0], "costs": [2]}}"#;

    assert_eq!(
        costs(&read::<i64>(&cfn("<9", "[1]", functions)).unwrap()),
        [(vec![0], Some(3_000_000))]
    );
}

#[test]
fn tuples_take_names_or_indices_and_the_last_cost() {
    let file = cfn(
        "<9",
        r#"{"a": ["x", "y"], "b": 2}"#,
        r#"{"f": {"scope": ["b", "a"], "defaultcost": 1, "costs": [0, "y", 2, 1, 0, 3, 0, 1, 4]}}"#,
    );
    let expected = [
        (vec![0, 0], Some(1)),
        (vec![0, 1], Some(3)),
        (vec![1, 0], Some(4)),
        (vec![1, 1], Some(1)),
    ];

    assert_eq!(costs(&read_with_digits::<i64>(&file, 0).unwrap()), expected);
}

#[test]
fn the_digits_scale_and_nothing_is_rounded() {
    let file = unary_file("<9", &["1.2345678"]);
    let precision = ReadErrorKind::CostPrecision {
        token: "1.2345678".into(),
    };

    assert_eq!(read::<i64>(&file).unwrap_err().kind, precision);
    assert_eq!(read_with_digits::<i64>(&file, 6).unwrap_err().kind, precision);
    assert_eq!(node_costs(&read_with_digits::<i64>(&file, 7).unwrap(), 0), [12_345_678]);
    assert_eq!(node_costs(&read::<f64>(&file).unwrap(), 0), [1.2345678]);

    let trailing_zeros = unary_file("<9", &["1.5000000000"]);
    assert_eq!(node_costs(&read::<i64>(&trailing_zeros).unwrap(), 0), [1_500_000]);
}

#[test]
fn the_precision_of_the_bound_does_not_set_the_digits() {
    for bound in ["<9", "<9.0", "<9.00000000"] {
        let instance = read::<i64>(&unary_file(bound, &["1.25"])).unwrap();

        assert_eq!(instance.digits(), 6);
        assert_eq!(node_costs(&instance, 0), [1_250_000]);
    }
    let coarse = unary_file("<9.0", &["1.234567"]);
    assert_eq!(node_costs(&read::<i64>(&coarse).unwrap(), 0), [1_234_567]);
}

#[test]
fn digits_above_the_limit_are_refused() {
    let error = read_with_digits::<i64>(&unary_file("<9", &["1"]), 19).unwrap_err();

    assert_eq!(error.kind, ReadErrorKind::Build(BuildError::Digits(19)));
    assert!(read_with_digits::<f64>(&unary_file("<9", &["1"]), 19).is_ok());
}

#[test]
fn a_finite_cost_never_becomes_infinite() {
    let top = i64::MAX;
    let at_sentinel = unary_file(&format!("<{}", i128::from(top) + 1), &[&top.to_string()]);
    let kind = ReadErrorKind::CostOutOfRange { token: top.to_string() };
    assert_eq!(read_with_digits::<i64>(&at_sentinel, 0).unwrap_err().kind, kind);

    let scaled_to_sentinel = unary_file("<9999999999999", &["9223372036854.775807"]);
    let kind = ReadErrorKind::CostOutOfRange {
        token: "9223372036854.775807".into(),
    };
    assert_eq!(read::<i64>(&scaled_to_sentinel).unwrap_err().kind, kind);

    let just_below = unary_file("<9999999999999", &["9223372036854.775806"]);
    assert_eq!(node_costs(&read::<i64>(&just_below).unwrap(), 0), [INF - 1]);

    let sums = cfn(
        "<9223372036854775808",
        "[1]",
        r#"{"f": {"scope": [0], "costs": [9223372036854775806]},
            "g": {"scope": [0], "costs": [1]}}"#,
    );
    assert_eq!(
        read_with_digits::<i64>(&sums, 0).unwrap_err().kind,
        ReadErrorKind::Build(BuildError::CostRange)
    );
}

#[test]
fn costs_at_and_above_the_bound_are_forbidden() {
    let file = unary_file("<10.5", &["0, 10.4, 10.5, 11, inf"]);

    assert_eq!(
        node_costs(&read::<i64>(&file).unwrap(), 0),
        [0, 10_400_000, INF, INF, INF]
    );
    assert_eq!(
        node_costs(&read::<f64>(&file).unwrap(), 0),
        [0.0, 10.4, f64::INFINITY, f64::INFINITY, f64::INFINITY]
    );
}

/// Asserts that `file` is refused for both targets, because the costs can add
/// up to `total`, which reaches `bound`.
fn assert_total_refused(file: &[u8], bound: i128, total: i128) {
    let error = ReadError {
        line: None,
        kind: ReadErrorKind::TotalReachesBound { bound, total },
    };
    assert_eq!(read::<i64>(file).unwrap_err(), error);
    assert_eq!(read::<f64>(file).unwrap_err(), error);
}

#[test]
fn the_total_must_stay_below_the_bound() {
    assert!(read::<i64>(&unary_file("<10", &["4.5", "5.4"])).is_ok());

    assert_total_refused(&unary_file("<10", &["4.5", "5.5"]), 100, 100);
    assert_total_refused(&unary_file("<10.0", &["6", "6"]), 10, 12);
}

#[test]
fn unary_functions_on_a_node_add_up_towards_the_total() {
    let file = cfn(
        "<10",
        "[1]",
        r#"{"f": {"scope": [0], "costs": [6]}, "g": {"scope": [0], "costs": [6]}}"#,
    );

    assert_total_refused(&file, 10, 12);
}

#[test]
fn constants_count_towards_the_total() {
    let functions = r#"{"c": {"scope": [], "costs": [4]}, "f": {"scope": [0], "costs": [6]}}"#;

    assert_total_refused(&cfn("<10", "[1]", functions), 10, 10);
}

#[test]
fn each_use_of_a_shared_table_counts_towards_the_total() {
    let table = r#""t": {"scope": [0, 1], "costs": [0, 5, 0, 0]}"#;
    let once = cfn("<10", "[2, 2, 2]", &format!("{{{table}}}"));
    assert!(read::<i64>(&once).is_ok());

    let twice = cfn(
        "<10",
        "[2, 2, 2]",
        &format!(r#"{{{table}, "u": {{"scope": [1, 2], "costs": "t"}}}}"#),
    );
    assert_total_refused(&twice, 10, 10);
}

#[test]
fn the_total_uses_exact_values() {
    // An `f64` rounds the sum 2^53 + 1 down to 2^53, which is below the bound.
    let file = unary_file("<9007199254740993", &["9007199254740992", "1"]);

    assert_eq!(
        read::<f64>(&file).unwrap_err().kind,
        ReadErrorKind::TotalReachesBound {
            bound: 9_007_199_254_740_993,
            total: 9_007_199_254_740_993
        }
    );
}

#[test]
fn the_bound_check_comes_before_sums_too_large_for_the_cost_type() {
    let file = cfn(
        "<9223372036854775807",
        "[1]",
        r#"{"f": {"scope": [0], "costs": [9223372036854775806]},
            "g": {"scope": [0], "costs": [1]}}"#,
    );

    assert_eq!(
        read_with_digits::<i64>(&file, 0).unwrap_err().kind,
        ReadErrorKind::TotalReachesBound {
            bound: i64::MAX.into(),
            total: i64::MAX.into()
        }
    );
}

#[test]
fn negative_costs_keep_their_values() {
    let instance = read::<i64>(&unary_file("<9", &["-1.5, 2", "-0.25"])).unwrap();

    assert_eq!(
        costs(&instance),
        [(vec![0, 0], Some(-1_750_000)), (vec![1, 0], Some(1_750_000))]
    );
    assert_round_trip(&instance);
}

#[test]
fn a_cost_above_the_bound_stays_finite_if_negative_costs_bring_it_back() {
    // The bound limits the total, so 12 - 5 is allowed.
    let instance = read::<i64>(&unary_file("<10", &["12", "-5"])).unwrap();

    assert_eq!(costs(&instance), [(vec![0, 0], Some(7_000_000))]);
    assert_round_trip(&instance);
}

#[test]
fn a_cost_above_the_bound_that_only_some_assignments_bring_back_is_refused() {
    assert_total_refused(&unary_file("<10", &["12", "-5, 0"]), 10, 12);
}

#[test]
fn a_cost_that_nothing_brings_back_is_forbidden_despite_negative_costs() {
    let instance = read::<i64>(&unary_file("<10", &["20, 0", "-5, 0"])).unwrap();

    assert_eq!(node_costs(&instance, 0), [INF, 0]);
}

#[test]
fn a_negative_bound_limits_the_total() {
    let instance = read::<i64>(&unary_file("<-12.100", &["-20, 0"])).unwrap();
    assert_eq!(node_costs(&instance, 0), [-20_000_000, INF]);

    // -4 + -10 is below the bound, but -4 + 1 is not.
    assert_total_refused(&unary_file("<-5", &["-10, -4", "-10, 1"]), -5, -3);
}

/// Returns a file with one single-option node and a unary function per cost.
fn stacked_file(mustbe: &str, costs: &[&str]) -> Vec<u8> {
    let functions: Vec<String> = costs
        .iter()
        .enumerate()
        .map(|(index, cost)| format!(r#""f{index}": {{"scope": [0], "costs": [{cost}]}}"#))
        .collect();
    cfn(mustbe, "[1]", &format!("{{{}}}", functions.join(",")))
}

#[test]
fn a_sum_below_the_range_of_i64_is_refused_even_if_later_costs_bring_it_back() {
    let (low, high) = ("-9000000000000000000", "9000000000000000000");
    let mustbe = "<10000000000000000000";

    let file = stacked_file(mustbe, &[low, low, high]);
    let error = read_with_digits::<i64>(&file, 0).unwrap_err();
    assert_eq!(error.kind, ReadErrorKind::Build(BuildError::CostRange));

    let file = stacked_file(mustbe, &[low, high, low]);
    let instance = read_with_digits::<i64>(&file, 0).unwrap();
    assert_eq!(costs(&instance), [(vec![0], Some(-9_000_000_000_000_000_000))]);
}

#[test]
fn a_lowest_total_beyond_i128_is_refused_rather_than_forbidding_a_cost() {
    let (low, high) = (format!("-1{}", "0".repeat(38)), format!("1{}", "0".repeat(38)));

    let file = unary_file(&format!("<-8{}", "0".repeat(37)), &[&high, &low, &low]);
    let error = read::<f64>(&file).unwrap_err();
    assert_eq!(error.kind, ReadErrorKind::Build(BuildError::CostRange));

    // The highest total stays in range here, so only the lowest total can tell.
    let mixed = format!("{low}, -8{}", "0".repeat(37));
    let file = unary_file(&format!("<-75{}", "0".repeat(36)), &[&high, &mixed, &mixed]);
    let error = read::<f64>(&file).unwrap_err();
    assert_eq!(error.kind, ReadErrorKind::Build(BuildError::CostRange));

    let instance = read::<f64>(&unary_file("<1", &[&high, &low])).unwrap();
    assert_eq!(costs(&instance), [(vec![0, 0], Some(0.0))]);
}

#[test]
fn a_highest_total_beyond_i128_is_refused_even_if_later_costs_bring_it_back() {
    let high = format!("0, 9{}", "0".repeat(37));
    let negative = format!("-2{}", "0".repeat(37));

    let file = unary_file(&format!("<155{}", "0".repeat(36)), &[&high, &high, &negative]);
    let error = read::<f64>(&file).unwrap_err();
    assert_eq!(error.kind, ReadErrorKind::Build(BuildError::CostRange));

    // The same costs, with the negative one first, add up exactly.
    let total = 160 * 10_i128.pow(36);
    let bound = 155 * 10_i128.pow(36);
    let file = unary_file(&format!("<{bound}"), &[&negative, &high, &high]);
    let error = read::<f64>(&file).unwrap_err();
    assert_eq!(error.kind, ReadErrorKind::TotalReachesBound { bound, total });
    let file = unary_file(&format!("<{}", total + 1), &[&negative, &high, &high]);
    assert_eq!(read::<f64>(&file).unwrap().node_count(), 3);
}

#[test]
fn maximisation_is_refused() {
    let error =
        read::<i64>(b"{\"problem\": {\"name\": \"t\",\n\"mustbe\": \">0\"}, \"variables\": [], \"functions\": {}}");

    assert_eq!(
        error.unwrap_err(),
        ReadError {
            line: Some(2),
            kind: ReadErrorKind::Maximisation
        }
    );
}

#[test]
fn a_constant_joins_every_option_of_the_first_node() {
    let functions = r#"{"c": {"scope": [], "costs": [-7]}, "f": {"scope": [0], "costs": [1, "inf"]}}"#;
    let instance = read_with_digits::<i64>(&cfn("<50", "[2, 2]", functions), 0).unwrap();

    assert_eq!(node_costs(&instance, 0), [-6, INF]);
    assert_eq!(node_costs(&instance, 1), [0, 0]);
    assert_round_trip(&instance);
}

#[test]
fn a_constant_can_be_a_default_cost() {
    let file = cfn("<50", "[]", r#"{"c": {"scope": [], "defaultcost": 7, "costs": []}}"#);

    assert_eq!(costs(&read_with_digits::<i64>(&file, 0).unwrap()), [(vec![0], Some(7))]);
}

#[test]
fn a_constant_without_variables_is_a_node_with_one_option() {
    let functions = r#"{"c": {"scope": [], "costs": [7]}, "d": {"scope": [], "costs": [2.5]}}"#;
    let instance = read::<i64>(&cfn("<50", "[]", functions)).unwrap();

    assert_eq!(costs(&instance), [(vec![0], Some(9_500_000))]);
    assert_round_trip(&instance);
}

#[test]
fn a_forbidden_constant_forbids_every_assignment() {
    let constant = r#"{"c": {"scope": [], "costs": ["inf"]}}"#;

    let with_nodes = read::<i64>(&cfn("<50", "[2]", constant)).unwrap();
    assert_eq!(costs(&with_nodes), [(vec![0], None), (vec![1], None)]);
    assert_round_trip(&with_nodes);

    let without_nodes = read::<i64>(&cfn("<50", "[]", constant)).unwrap();
    assert_eq!(costs(&without_nodes), [(vec![0], None)]);
    assert_round_trip(&without_nodes);
}

#[test]
fn a_file_without_variables_or_costs_is_an_empty_instance() {
    let instance = read::<i64>(&cfn("<50", "[]", "{}")).unwrap();

    assert_eq!(instance.node_count(), 0);
    assert_eq!(costs(&instance), [(vec![], Some(0))]);
    assert_round_trip(&instance);
}

#[test]
fn parallel_edges_and_reversed_scopes_keep_their_costs() {
    let functions = r#"{"f": {"scope": [1, 0], "costs": [1, 2, 3, 4]},
                        "g": {"scope": [0, 1], "costs": [10, 20, 30, 40]}}"#;
    let instance = read_with_digits::<i64>(&cfn("<99", "[2, 2]", functions), 0).unwrap();

    assert_eq!(
        costs(&instance),
        [
            (vec![0, 0], Some(11)),
            (vec![0, 1], Some(23)),
            (vec![1, 0], Some(32)),
            (vec![1, 1], Some(44)),
        ]
    );
    assert_round_trip(&instance);
}

#[test]
fn non_pairwise_input_is_refused() {
    let variables = "[2, 2, 2]";
    let cases = [
        (
            r#"{"f": {"scope": [0, 1, 2], "costs": [0, 0, 0, 0, 0, 0, 0, 0]}}"#,
            ReadErrorKind::NonPairwise { arity: 3 },
        ),
        (
            r#"{"f": {"scope": [0, 1, 2], "defaultcost": 0, "costs": []}}"#,
            ReadErrorKind::NonPairwise { arity: 3 },
        ),
        (
            r#"{"f": {"scope": [0, 1, 2], "type": "salldiff", "params": {"metric": "var", "cost": 1}}}"#,
            ReadErrorKind::NonPairwise { arity: 3 },
        ),
        (
            r#"{"f": {"scope": [0, 1], "type": ">=", "params": [1, 3]}}"#,
            ReadErrorKind::IntensionalFunction { keyword: ">=".into() },
        ),
        (
            r#"{"f": {"scope": [0, 1], "type": "wregular", "params": {"nb_states": 1, "starts": [[0, 0]]}}}"#,
            ReadErrorKind::IntensionalFunction {
                keyword: "wregular".into(),
            },
        ),
        (
            "{f {[0 1] clique [1]}}",
            ReadErrorKind::IntensionalFunction {
                keyword: "clique".into(),
            },
        ),
    ];

    for (functions, kind) in cases {
        let error = read::<i64>(&cfn("<9", variables, functions)).unwrap_err();
        assert_eq!(error, ReadError { line: Some(1), kind }, "{functions}");
    }
}

#[test]
fn errors_name_their_line() {
    let layout = |message: &str| ReadErrorKind::Layout {
        message: message.into(),
    };
    let invalid = |token: &str| ReadErrorKind::InvalidCost { token: token.into() };
    let head = "{problem {t <50}\nvariables {a 2 b [x y]}\nfunctions {\n";
    let cases: Vec<(String, usize, ReadErrorKind)> = vec![
        ("{problem {t <1e3} variables [] functions []}".into(), 1, invalid("1e3")),
        (
            "{problem {t 5} variables [] functions []}".into(),
            1,
            layout("the bound '5' has no comparator"),
        ),
        (
            "{problem {} variables [] functions []}".into(),
            1,
            layout("the problem has no bound"),
        ),
        (
            "{problem {t\n<50}\nvariables [\n-3] functions []}".into(),
            4,
            layout("interval variables are not supported"),
        ),
        (
            "{problem {t <50} variables [\n0] functions []}".into(),
            2,
            ReadErrorKind::Build(BuildError::EmptyDomain),
        ),
        (
            "{problem {t <50} variables [\n[]] functions []}".into(),
            2,
            ReadErrorKind::Build(BuildError::EmptyDomain),
        ),
        (
            "{problem {t <50} variables {a\n2 a\n3} functions []}".into(),
            2,
            layout("the variable 'a' is defined twice"),
        ),
        (
            "{problem {t <50} variables {a\n[x\nx]} functions []}".into(),
            3,
            layout("the value 'x' is defined twice"),
        ),
        (
            "{problem {t <50} variables {a\n[x\n1]} functions []}".into(),
            3,
            ReadErrorKind::InvalidLabel { token: "1".into() },
        ),
        (format!("{head}\nf {{scope [a] costs [1 x]}}}}}}"), 4 + 1, invalid("x")),
        (
            format!("{head}f {{scope [a] costs [1.5e1 2]}}}}}}"),
            4,
            invalid("1.5e1"),
        ),
        (format!("{head}f {{scope [a] costs [.5 2]}}}}}}"), 4, invalid(".5")),
        (
            format!("{head}f {{scope [a]\ncosts [1]}}}}}}"),
            5,
            layout("this table needs 2 costs but has 1"),
        ),
        (
            format!("{head}f {{scope [c] costs []}}}}}}"),
            4,
            layout("there is no variable 'c'"),
        ),
        (
            format!("{head}f {{scope [7] costs []}}}}}}"),
            4,
            ReadErrorKind::UnknownNode { id: 7 },
        ),
        (
            format!("{head}f {{scope [b] defaultcost 0 costs [z 1]}}}}}}"),
            4,
            layout("there is no value 'z'"),
        ),
        (
            format!("{head}f {{scope [b] defaultcost 0 costs [2 1]}}}}}}"),
            4,
            layout("the value 2 is outside a domain of size 2"),
        ),
        (
            format!("{head}f {{scope [b] defaultcost 0 costs [1 1\n0]}}}}}}"),
            5,
            layout("the last tuple of this table has no cost"),
        ),
        (
            format!("{head}f {{scope [a a] costs [0 0 0 0]}}}}}}"),
            4,
            ReadErrorKind::Build(BuildError::SelfEdge(NodeId::new(0))),
        ),
        (
            format!("{head}f {{scope [a]\ncosts g}}\ng {{scope [a] costs [0 0]}}\ng {{scope [a] costs [1 1]}}}}}}"),
            5,
            ReadErrorKind::DuplicateMatrix { name: "g".into() },
        ),
        (
            format!("{head}f {{scope [a]\ncosts g}}}}}}"),
            5,
            ReadErrorKind::UnknownMatrix { name: "g".into() },
        ),
        (
            format!("{head}f {{scope [a]\ncosts g}}\ng {{scope [b] costs f}}}}}}"),
            5,
            layout("the function 'g' has no table of its own"),
        ),
        (
            format!("{head}f {{scope [a]\ncosts g}}\ng {{scope [a b] costs [0 0 0 0]}}}}}}"),
            5,
            layout("the table of 'g' does not fit this scope"),
        ),
        (
            format!("{head}f {{scope [a] defaultcost 0\ncosts g}}\ng {{scope [a] costs [0 0]}}}}}}"),
            5,
            layout("a function that shares a table has no default cost"),
        ),
        (
            format!("{head}f {{scope [a [b]] costs []}}}}}}"),
            4,
            layout("a list here cannot hold another list"),
        ),
        (
            format!("{head}}}}}\nextra"),
            5,
            layout("expected the end of the file but found 'extra'"),
        ),
        (
            format!("{head}f {{scope [a] costs [0 0]"),
            4,
            layout("the file ends too early"),
        ),
    ];

    for (file, line, kind) in cases {
        assert_eq!(
            read::<i64>(file.as_bytes()).unwrap_err(),
            ReadError { line: Some(line), kind },
            "{file}"
        );
    }
}

#[test]
fn input_that_is_not_utf8_is_a_layout_error() {
    let error = read::<i64>(b"{problem {t <1} variables [\xff] functions []}").unwrap_err();

    assert!(matches!(error.kind, ReadErrorKind::Layout { .. }), "{error}");
}

#[test]
fn an_impossibly_large_table_is_an_error() {
    let functions = r#"{"f": {"scope": [0, 1], "defaultcost": 0, "costs": []}}"#;
    let file = cfn("<9", "[4294967296, 4294967296]", functions);

    let error = read::<i64>(&file).unwrap_err();
    assert!(matches!(error.kind, ReadErrorKind::Layout { .. }), "{error}");
}

#[test]
fn costs_too_wide_for_exact_values_are_refused() {
    let wide = format!("1{}", "0".repeat(40));
    let error = read::<f64>(&unary_file(&format!("<{wide}0"), &[&wide])).unwrap_err();
    assert_eq!(
        error.kind,
        ReadErrorKind::CostOutOfRange {
            token: format!("{wide}0")
        }
    );

    let fine = format!("0.{}1", "0".repeat(40));
    let error = read::<f64>(&unary_file("<9", &[&fine])).unwrap_err();
    assert_eq!(error.kind, ReadErrorKind::CostOutOfRange { token: fine });
}

#[test]
fn the_written_bound_is_above_every_total_and_every_single_cost() {
    let instance = nodes_only(vec![vec![100_i64, 3], vec![-200, -300]]);

    let file = written(&instance);
    let value: serde_json::Value = serde_json::from_slice(&file).unwrap();
    assert_eq!(value["problem"]["mustbe"], "<101");
    assert_round_trip(&instance);
}

#[test]
fn a_written_bound_has_the_precision_of_the_costs() {
    let mut builder = Instance::<i64>::builder();
    builder.set_digits(3).unwrap();
    builder.add_node(vec![1_500, INF]).unwrap();
    builder.add_node(vec![-250, 1]).unwrap();
    let instance = builder.build().unwrap();

    let value: serde_json::Value = serde_json::from_slice(&written(&instance)).unwrap();
    assert_eq!(value["problem"]["mustbe"], "<1.502");
    assert_eq!(value["functions"]["f0"]["costs"][1], "inf");
    assert_round_trip(&instance);
}

#[test]
fn an_instance_with_another_scale_needs_its_digits_to_read_back() {
    let mut builder = Instance::<i64>::builder();
    builder.set_digits(8).unwrap();
    builder.add_node(vec![12_345_678]).unwrap();
    let instance = builder.build().unwrap();

    assert_eq!(
        read::<i64>(&written(&instance)).unwrap_err().kind,
        ReadErrorKind::CostPrecision {
            token: "0.12345678".into()
        }
    );
    assert_round_trip(&instance);
}

#[test]
fn the_highest_finite_costs_survive_a_round_trip() {
    let mut builder = Instance::<i64>::builder();
    builder.set_digits(18).unwrap();
    builder.add_node(vec![INF - 1, INF]).unwrap();
    builder.add_node(vec![0]).unwrap();
    assert_round_trip(&builder.build().unwrap());

    assert_round_trip(&nodes_only(vec![vec![INF - 1, INF], vec![0]]));
}

#[test]
fn i128_costs_beyond_i64_survive_a_round_trip() {
    let large = 10_i128.pow(25);
    assert_round_trip(&nodes_only(vec![vec![large, -large, i128::MAX], vec![3, large + 1]]));
    assert_round_trip(&nodes_only(vec![vec![i128::MAX - 1, i128::MAX], vec![0]]));
}

#[test]
fn float_costs_keep_their_values() {
    assert_round_trip(&nodes_only(vec![
        vec![0.1, -2.5e-7, 1e15, f64::INFINITY],
        vec![-0.0, 1.0 / 3.0],
    ]));
}

#[test]
fn floats_too_wide_for_exact_values_are_refused() {
    assert!(matches!(
        write_error(&nodes_only(vec![vec![1e300]])),
        WriteError::CostRange
    ));
    assert!(matches!(
        write_error(&nodes_only(vec![vec![1e-300]])),
        WriteError::CostRange
    ));
}

fn labelled(node_labels: &[Option<&str>], option_labels: Vec<Option<Vec<&str>>>) -> Instance<i64> {
    let mut builder = Instance::builder();
    for (label, options) in node_labels.iter().zip(option_labels) {
        let size = options.as_ref().map_or(2, Vec::len);
        let node = builder.add_node(vec![0; size]).unwrap();
        if let Some(label) = label {
            builder.label_node(node, (*label).into()).unwrap();
        }
        if let Some(options) = options {
            let options = options.into_iter().map(str::to_owned).collect();
            builder.label_options(node, options).unwrap();
        }
    }
    builder.build().unwrap()
}

#[test]
fn labels_the_format_cannot_hold_are_refused() {
    for label in [
        "", "1a", "-a", ".a", "+a", "a b", "a\tb", "a/b", "a#b", "a[", "a]", "a{", "a}", "a:b", "a,b", "a\"b",
    ] {
        assert!(
            matches!(
                write_error(&labelled(&[Some(label)], vec![None])),
                WriteError::Label { .. }
            ),
            "{label}"
        );
        assert!(
            matches!(
                write_error(&labelled(&[None], vec![Some(vec![label])])),
                WriteError::Label { .. }
            ),
            "{label}"
        );
    }
}

#[test]
fn duplicate_labels_are_refused() {
    let nodes = labelled(&[Some("a"), Some("a")], vec![None, None]);
    assert!(matches!(write_error(&nodes), WriteError::DuplicateLabel { .. }));

    let options = labelled(&[None], vec![Some(vec!["x", "x"])]);
    assert!(matches!(write_error(&options), WriteError::DuplicateLabel { .. }));

    let clash = labelled(&[Some("x1"), None], vec![None, None]);
    assert!(matches!(write_error(&clash), WriteError::DuplicateLabel { .. }));
}

#[test]
fn the_same_option_label_can_serve_two_nodes() {
    let instance = labelled(&[None, None], vec![Some(vec!["x", "y"]), Some(vec!["x"])]);

    let read_back = read::<i64>(&written(&instance)).unwrap();
    assert_eq!(read_back.node(NodeId::new(1)).option_labels().unwrap(), ["x"]);
    assert_eq!(read_back.node(NodeId::new(1)).label(), None);
}

#[test]
fn nodes_without_labels_get_a_name_beside_labelled_ones() {
    let instance = labelled(&[Some("a"), None], vec![None, None]);

    let read_back = read::<i64>(&written(&instance)).unwrap();
    assert_eq!(read_back.node(NodeId::new(0)).label(), Some("a"));
    assert_eq!(read_back.node(NodeId::new(1)).label(), Some("x1"));
}

#[test]
fn a_failing_output_is_an_io_error() {
    struct Full;
    impl std::io::Write for Full {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::WriteZero.into())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    let error = write(&nodes_only(vec![vec![1_i64]]), &mut Full).unwrap_err();
    assert!(matches!(error, WriteError::Io(_)));
}

fn parameters() -> impl Strategy<Value = Uniform> {
    (0..=4_usize, 1..=3_usize, 0..=100_u32, 0..=40_u32, 1..=40_u32).prop_map(
        |(nodes, max_options, edge_percent, forbidden_percent, max_magnitude)| Uniform {
            nodes,
            max_options,
            edge_percent,
            forbidden_percent,
            max_magnitude,
        },
    )
}

proptest! {
    #![proptest_config(campion_testkit::property_config())]

    #[test]
    fn any_text_reads_or_gives_an_error(file in r##"[{}\[\]:,"#/ \t\r\n\x0b<ab1.-]{0,60}"##) {
        let _ = read::<i64>(file.as_bytes());
        let tokens = format!("{{problem {{t <9}} variables [2 2] functions {{{file}}}}}");
        let _ = read::<f64>(tokens.as_bytes());
    }

    #[test]
    fn integer_instances_keep_every_assignment(parameters in parameters(), seed: u64) {
        assert_round_trip(&uniform(&parameters, seed, |draw| draw).unwrap());
    }

    #[test]
    fn float_instances_keep_every_assignment(parameters in parameters(), seed: u64) {
        assert_round_trip(&uniform(&parameters, seed, |draw| draw as f64 / 8.0).unwrap());
    }

    #[test]
    fn scaled_instances_keep_every_assignment(parameters in parameters(), seed: u64, digits in 0..=15_u32) {
        let instance = uniform(&parameters, seed, |draw| draw).unwrap();
        let file = written(&instance);
        let read_back = read_with_digits::<i64>(&file, digits).unwrap();
        let scaled: Vec<_> = costs(&instance)
            .into_iter()
            .map(|(assignment, cost)| (assignment, cost.map(|cost| cost * 10_i64.pow(digits))))
            .collect();
        prop_assert_eq!(costs(&read_back), scaled);
    }
}
