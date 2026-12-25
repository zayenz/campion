//! The `.wcsp` format through its public API. The tests enumerate assignments,
//! because a conversion must keep the cost of each one and not only the optimum.

use campion_core::{Cost, SolutionChecker};
use campion_pbqp::formats::wcsp::{WriteError, read, write};
use campion_pbqp::formats::{FileCost, ReadError, ReadErrorKind};
use campion_pbqp::generators::{Uniform, uniform};
use campion_pbqp::{Assignment, BuildError, Instance, NodeId};
use proptest::prelude::*;

const FIXTURE: &[u8] = include_bytes!("fixtures/tiny.wcsp");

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

fn assert_round_trip<C: FileCost + PartialEq>(instance: &Instance<C>) {
    let file = written(instance);
    let read_back = read::<C>(&file).unwrap_or_else(|error| panic!("{error}\n{}", String::from_utf8_lossy(&file)));
    assert_eq!(costs(instance), costs(&read_back), "{}", String::from_utf8_lossy(&file));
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

/// The fixture's cost of `a b c` is the constant 3, plus 1 or 5 for `a`, plus 4,
/// 8 or forbidden for `b`, plus 3 for `a = 0, c = 1` and 3 for `a = 1, c = 0`
/// from the shared table. `a = 1, b = 0` is forbidden by a cost above the bound.
const FIXTURE_COSTS: [(usize, usize, usize, Option<i64>); 12] = [
    (0, 0, 0, Some(8)),
    (0, 0, 1, Some(11)),
    (0, 1, 0, Some(12)),
    (0, 1, 1, Some(15)),
    (0, 2, 0, None),
    (0, 2, 1, None),
    (1, 0, 0, None),
    (1, 0, 1, None),
    (1, 1, 0, Some(19)),
    (1, 1, 1, Some(16)),
    (1, 2, 0, None),
    (1, 2, 1, None),
];

#[test]
fn fixture_has_the_cost_of_the_file_on_every_assignment() {
    let expected: Vec<_> = FIXTURE_COSTS
        .iter()
        .map(|&(a, b, c, cost)| (vec![a, b, c], cost))
        .collect();

    let integer = read::<i64>(FIXTURE).unwrap();
    assert_eq!(integer.digits(), 0);
    assert_eq!(costs(&integer), expected);

    let float = costs(&read::<f64>(FIXTURE).unwrap());
    let in_float: Vec<_> = expected
        .iter()
        .map(|(assignment, cost)| (assignment.clone(), cost.map(|cost| cost as f64)))
        .collect();
    assert_eq!(float, in_float);
}

#[test]
fn fixture_keeps_every_assignment_when_written_and_read_back() {
    assert_round_trip(&read::<i64>(FIXTURE).unwrap());
    assert_round_trip(&read::<f64>(FIXTURE).unwrap());
}

#[test]
fn line_breaks_mean_nothing() {
    let text = String::from_utf8(FIXTURE.to_vec()).unwrap();
    let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let spread = text.split_whitespace().collect::<Vec<_>>().join("\n");

    let expected = costs(&read::<i64>(FIXTURE).unwrap());
    assert_eq!(costs(&read::<i64>(one_line.as_bytes()).unwrap()), expected);
    assert_eq!(costs(&read::<i64>(spread.as_bytes()).unwrap()), expected);
}

#[test]
fn the_upper_bound_forbids_costs_at_and_above_it() {
    let file = b"bound 1 4 1 10\n4\n1 0 10 3\n0 0\n1 9\n2 11\n";

    assert_eq!(node_costs(&read::<i64>(file).unwrap(), 0), [0, 9, INF, INF]);
    assert_eq!(
        node_costs(&read::<f64>(file).unwrap(), 0),
        [0.0, 9.0, f64::INFINITY, f64::INFINITY]
    );
}

#[test]
fn a_domain_or_default_table_larger_than_memory_allows_is_refused() {
    let domain = b"big 1 2147483647 0 10\n2147483647\n";
    let table = b"big 2 8192 1 10\n4096 8192\n2 0 1 0 0\n";

    for file in [&domain[..], &table[..]] {
        let error = read::<i64>(file).unwrap_err();
        assert!(matches!(error.kind, ReadErrorKind::Layout { .. }), "{error}");
    }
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
fn a_sum_that_reaches_the_upper_bound_is_refused() {
    assert_total_refused(b"sum 1 1 2 10\n1\n1 0 6 0\n1 0 6 0\n", 10, 12);
}

#[test]
fn the_total_must_stay_below_the_upper_bound() {
    let below = b"sum 2 1 2 10\n1 1\n1 0 4 0\n1 1 5 0\n";
    assert_eq!(costs(&read::<i64>(below).unwrap()), [(vec![0, 0], Some(9))]);

    assert_total_refused(b"sum 2 1 2 10\n1 1\n1 0 5 0\n1 1 5 0\n", 10, 10);
}

#[test]
fn the_total_is_conservative() {
    // Only 0 0 at cost 2 and 1 1 at cost 8 are allowed, but the highest costs
    // of the nodes add up to 10.
    let file = b"c 2 2 3 10\n2 2\n1 0 0 1\n1 8\n1 1 0 1\n0 2\n2 0 1 0 2\n0 1 10\n1 0 10\n";

    assert_total_refused(file, 10, 10);
}

#[test]
fn each_use_of_a_shared_table_counts_towards_the_total() {
    let table = "-2 0 1 0 1\n0 1 5\n";
    let once = format!("s 3 2 1 10\n2 2 2\n{table}");
    assert!(read::<i64>(once.as_bytes()).is_ok());

    let twice = format!("s 3 2 2 10\n2 2 2\n{table}2 1 2 0 -1\n");
    assert_total_refused(twice.as_bytes(), 10, 10);
}

#[test]
fn forbidden_costs_do_not_count_towards_the_total() {
    let instance = read::<i64>(b"f 2 2 3 10\n2 2\n1 0 9 1\n1 10\n0 10 0\n2 0 1 10 0\n").unwrap();

    assert_eq!(costs(&instance).iter().filter(|(_, cost)| cost.is_some()).count(), 0);
}

#[test]
fn a_cost_that_a_merge_forbids_does_not_count_towards_the_total() {
    let file = b"m 1 2 2 10\n2\n1 0 0 1\n0 9\n1 0 1 1\n0 10\n";

    assert_eq!(node_costs(&read::<i64>(file).unwrap(), 0), [INF, 1]);
}

#[test]
fn only_the_last_cost_of_a_repeated_tuple_counts_towards_the_total() {
    let file = b"t 1 2 2 10\n2\n1 0 0 2\n1 9\n1 1\n0 1 0\n";

    assert_eq!(node_costs(&read::<i64>(file).unwrap(), 0), [1, 2]);
}

#[test]
fn constants_count_towards_the_total() {
    assert_total_refused(b"c 1 1 2 10\n1\n0 4 0\n1 0 6 0\n", 10, 10);
    assert_total_refused(b"c 0 0 2 10\n0 4 0\n0 6 0\n", 10, 10);
}

#[test]
fn the_total_uses_exact_integers() {
    // An `f64` rounds the sum 2^53 + 1 down to 2^53, which is below the bound.
    let file = b"f 1 1 2 9007199254740993\n1\n1 0 9007199254740992 0\n1 0 1 0\n";

    assert_total_refused(file, 9_007_199_254_740_993, 9_007_199_254_740_993);
}

#[test]
fn a_total_beyond_i128_is_still_refused() {
    let top = i128::MAX;
    let file = format!("f 1 1 2 {top}\n1\n1 0 {} 0\n1 0 {} 0\n", top - 1, top - 1);
    let kind = ReadErrorKind::TotalReachesBound { bound: top, total: top };

    assert_eq!(read::<f64>(file.as_bytes()).unwrap_err().kind, kind);
}

#[test]
fn the_bound_check_comes_before_sums_too_large_for_the_cost_type() {
    let file = b"sum 1 1 2 9223372036854775807\n1\n1 0 9223372036854775806 0\n1 0 1 0\n";

    assert_total_refused(file, i64::MAX.into(), i64::MAX.into());
}

#[test]
fn an_upper_bound_beyond_the_cost_type_still_forbids() {
    let at_sentinel = b"top 1 2 1 9223372036854775807\n2\n1 0 0 2\n0 9223372036854775806\n1 9223372036854775807\n";
    assert_eq!(node_costs(&read::<i64>(at_sentinel).unwrap(), 0), [INF - 1, INF]);

    let above = b"top 1 1 1 9223372036854775809\n1\n1 0 9223372036854775808 0\n";
    let error = read::<i64>(above).unwrap_err();
    assert!(matches!(error.kind, ReadErrorKind::CostOutOfRange { .. }), "{error}");
}

#[test]
fn a_finite_cost_never_becomes_infinite() {
    let file = b"top 1 1 2 9223372036854775808\n1\n1 0 9223372036854775807 0\n";
    let kind = ReadErrorKind::CostOutOfRange {
        token: "9223372036854775807".into(),
    };
    assert_eq!(read::<i64>(file).unwrap_err().kind, kind);

    let sums = b"sum 1 1 2 9223372036854775808\n1\n1 0 9223372036854775806 0\n1 0 1 0\n";
    assert_eq!(
        read::<i64>(sums).unwrap_err(),
        ReadError {
            line: Some(4),
            kind: ReadErrorKind::Build(BuildError::CostRange)
        }
    );

    let constant = b"sum 1 1 2 9223372036854775808\n1\n1 0 9223372036854775806 0\n0 1 0\n";
    assert_eq!(
        read::<i64>(constant).unwrap_err(),
        ReadError {
            line: None,
            kind: ReadErrorKind::Build(BuildError::CostRange)
        }
    );
}

#[test]
fn a_constant_joins_every_option_of_the_first_node() {
    let instance = read::<i64>(b"c 2 2 2 50\n2 2\n0 7 0\n1 0 0 1\n1 50\n").unwrap();

    assert_eq!(node_costs(&instance, 0), [7, INF]);
    assert_eq!(node_costs(&instance, 1), [0, 0]);
}

#[test]
fn a_constant_without_variables_is_a_node_with_one_option() {
    let instance = read::<i64>(b"c 0 0 2 50\n0 7 0\n0 2 0\n").unwrap();

    assert_eq!(costs(&instance), [(vec![0], Some(9))]);
    assert_round_trip(&instance);
}

#[test]
fn a_forbidden_constant_forbids_every_assignment() {
    let with_nodes = read::<i64>(b"c 1 2 1 50\n2\n0 50 0\n").unwrap();
    assert_eq!(costs(&with_nodes), [(vec![0], None), (vec![1], None)]);
    assert_round_trip(&with_nodes);

    let without_nodes = read::<i64>(b"c 0 0 1 50\n0 50 0\n").unwrap();
    assert_eq!(costs(&without_nodes), [(vec![0], None)]);
    assert_round_trip(&without_nodes);
}

#[test]
fn a_file_without_variables_or_costs_is_an_empty_instance() {
    let instance = read::<i64>(b"e 0 0 1 50\n0 0 0\n").unwrap();

    assert_eq!(instance.node_count(), 0);
    assert_eq!(costs(&instance), [(vec![], Some(0))]);
    assert_round_trip(&instance);
}

#[test]
fn a_repeated_tuple_takes_its_last_cost() {
    let instance = read::<i64>(b"t 1 2 1 50\n2\n1 0 0 2\n1 3\n1 4\n").unwrap();

    assert_eq!(node_costs(&instance, 0), [0, 4]);
}

#[test]
fn shared_unary_tables_add_to_each_use() {
    let instance = read::<i64>(b"s 2 2 3 50\n2 2\n-1 0 1 1\n1 2\n1 1 1 -1\n1 0 0 -1\n").unwrap();

    assert_eq!(node_costs(&instance, 0), [2, 4]);
    assert_eq!(node_costs(&instance, 1), [1, 2]);
}

#[test]
fn non_pairwise_input_is_refused() {
    let domains = "w 3 2 1 50\n2 2 2\n";
    let cases = [
        (
            format!("{domains}3 0 1 2 0 1\n0 0 0 1\n"),
            ReadErrorKind::NonPairwise { arity: 3 },
        ),
        (
            format!("{domains}-3 0 1 2 0 0\n"),
            ReadErrorKind::NonPairwise { arity: 3 },
        ),
        (
            format!("{domains}3 0 1 2 -1 salldiff var 5\n"),
            ReadErrorKind::NonPairwise { arity: 3 },
        ),
        (
            format!("{domains}2 0 1 -1 < 0 0\n"),
            ReadErrorKind::IntensionalFunction { keyword: "<".into() },
        ),
        (
            format!("{domains}1 0 -1 wregular 1 0 0\n"),
            ReadErrorKind::IntensionalFunction {
                keyword: "wregular".into(),
            },
        ),
    ];

    for (file, kind) in cases {
        assert_eq!(
            read::<i64>(file.as_bytes()).unwrap_err(),
            ReadError { line: Some(3), kind },
            "{file}"
        );
    }
}

#[test]
fn errors_name_their_line() {
    let invalid = |token: &str| ReadErrorKind::InvalidCost { token: token.into() };
    let outside = ReadErrorKind::Layout {
        message: "the value 2 is outside a domain of size 2".into(),
    };
    let misfit = ReadErrorKind::Layout {
        message: "the shared table 1 does not fit this scope".into(),
    };
    let head = "w 2 3 2 50\n2 3\n";
    let cases: Vec<(String, usize, ReadErrorKind)> = vec![
        ("w 0 0 0 1.5\n".into(), 1, invalid("1.5")),
        ("w 0 0\n0\n-3\n".into(), 3, invalid("-3")),
        (format!("{head}1 0 0.5 0\n1 0 0 0\n"), 3, invalid("0.5")),
        (format!("{head}1 0 -2 0\n1 0 0 0\n"), 3, invalid("-2")),
        (format!("{head}1 0 0 1\n0 -2\n1 0 0 0\n"), 4, invalid("-2")),
        (format!("{head}1 0 0 0\n2 0 1\n0 1\n0 1 x\n"), 6, invalid("x")),
        (format!("{head}1 0 0 1\n2 1\n1 0 0 0\n"), 4, outside),
        (
            format!("{head}1 0 0 0\n2 0 0 0 0\n"),
            4,
            ReadErrorKind::Build(BuildError::SelfEdge(NodeId::new(0))),
        ),
        (
            format!("{head}1 0 0 0\n1 1 0 -1\n"),
            4,
            ReadErrorKind::UnknownMatrix { name: "1".into() },
        ),
        (format!("{head}-1 0 0 0\n1 1 0 -1\n"), 4, misfit.clone()),
        (format!("{head}-1 0 0 0\n2 0 1 0 -1\n"), 4, misfit),
        (
            format!("{head}-2 0 1 0 0\n2 1 0 0 -1\n"),
            4,
            ReadErrorKind::Build(BuildError::MatrixShape {
                expected_rows: 3,
                expected_cols: 2,
                rows: 2,
                cols: 3,
            }),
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
fn layout_errors_name_their_line() {
    for (file, line) in [
        ("w 1 2 1\n", 2),
        ("w 1 2 1 50\n0\n1 0 0 0\n", 2),
        ("w 1 2 1 50\n-2\n1 0 0 0\n", 2),
        ("w 1 2 1 50\n2\n1 1 0 0\n", 3),
        ("w 1 2 1 50\n2\n1 0 0 x\n", 3),
        ("w 1 2 1 50\n2\n0 1 2\n3\n4\n", 3),
    ] {
        let error = read::<i64>(file.as_bytes()).unwrap_err();
        assert!(matches!(error.kind, ReadErrorKind::Layout { .. }), "{error}");
        assert_eq!(error.line, Some(line), "{error}");
    }
}

#[test]
fn the_header_must_count_the_functions() {
    for (file, declared, found) in [
        ("w 1 2 2 50\n2\n1 0 0 0\n", 2, 1),
        ("w 1 2 1 50\n2\n1 0 0 0\n1 0 0 0\n", 1, 2),
    ] {
        let kind = ReadErrorKind::Layout {
            message: format!("the header declares {declared} cost functions but the file has {found}"),
        };
        assert_eq!(
            read::<i64>(file.as_bytes()).unwrap_err(),
            ReadError { line: None, kind }
        );
    }
}

#[test]
fn an_impossibly_large_table_is_an_error() {
    let file = b"w 2 16777216 1 50\n16777216 16777216\n2 0 1 0 0\n";

    let error = read::<i64>(file).unwrap_err();
    assert!(matches!(error.kind, ReadErrorKind::Layout { .. }), "{error}");
}

#[test]
fn writing_infinity_uses_a_bound_above_every_finite_assignment() {
    let mut builder = Instance::<i64>::builder();
    let first = builder.add_node(vec![3, INF]).unwrap();
    let second = builder.add_node(vec![0, 4]).unwrap();
    let matrix = builder.add_matrix(2, 2, vec![0, 5, INF, 0]).unwrap();
    builder.add_edge(first, second, matrix).unwrap();
    let instance = builder.build().unwrap();

    let file = String::from_utf8(written(&instance)).unwrap();
    assert_eq!(
        file,
        "campion 2 2 3 13\n2 2\n1 0 0 2\n0 3\n1 13\n1 1 0 1\n1 4\n2 0 1 0 2\n0 1 5\n1 0 13\n"
    );
    assert_round_trip(&instance);
}

#[test]
fn the_highest_finite_costs_survive_a_round_trip() {
    assert_round_trip(&nodes_only(vec![vec![INF - 1, INF], vec![0]]));
}

/// The format's costs and upper bound are i64, so an i128 instance writes
/// only when its upper bound fits.
#[test]
fn i128_costs_write_only_within_i64() {
    assert_round_trip(&nodes_only(vec![vec![i128::from(INF) - 4, i128::MAX], vec![0, 3]]));
    assert!(matches!(
        write_error(&nodes_only(vec![vec![10_i128.pow(19), 0]])),
        WriteError::CostRange
    ));
    let half = 1_i128 << 62;
    assert!(matches!(
        write_error(&nodes_only(vec![vec![half], vec![half]])),
        WriteError::CostRange
    ));
}

#[test]
fn whole_f64_costs_keep_their_values() {
    let instance = nodes_only(vec![vec![1.0, 2_f64.powi(60), f64::INFINITY], vec![-0.0]]);

    assert_round_trip(&instance);
}

#[test]
fn costs_the_format_cannot_hold_are_refused() {
    assert!(matches!(
        write_error(&nodes_only(vec![vec![1_i64, -1]])),
        WriteError::NegativeCost
    ));
    assert!(matches!(
        write_error(&nodes_only(vec![vec![1.0, -1.0]])),
        WriteError::NegativeCost
    ));
    assert!(matches!(
        write_error(&nodes_only(vec![vec![0.5]])),
        WriteError::NotAnInteger
    ));
    assert!(matches!(
        write_error(&nodes_only(vec![vec![2_f64.powi(63)]])),
        WriteError::NotAnInteger
    ));
    assert!(matches!(
        write_error(&nodes_only(vec![vec![2_f64.powi(62)], vec![2_f64.powi(62)]])),
        WriteError::CostRange
    ));

    let mut builder = Instance::<i64>::builder();
    let node = builder.add_node(vec![0, 0]).unwrap();
    let other = builder.add_node(vec![0]).unwrap();
    let matrix = builder.add_matrix(2, 1, vec![0, -1]).unwrap();
    builder.add_edge(node, other, matrix).unwrap();
    assert!(matches!(
        write_error(&builder.build().unwrap()),
        WriteError::NegativeCost
    ));
}

#[test]
fn a_scale_is_refused() {
    let mut builder = Instance::<i64>::builder();
    builder.set_digits(6).unwrap();
    builder.add_node(vec![1_500_000]).unwrap();

    assert!(matches!(
        write_error(&builder.build().unwrap()),
        WriteError::Scaled { digits: 6 }
    ));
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
    fn integer_instances_keep_every_assignment(parameters in parameters(), seed: u64) {
        assert_round_trip(&uniform(&parameters, seed, i64::abs).unwrap());
    }

    #[test]
    fn float_instances_keep_every_assignment(parameters in parameters(), seed: u64) {
        assert_round_trip(&uniform(&parameters, seed, |draw| draw.abs() as f64).unwrap());
    }
}
