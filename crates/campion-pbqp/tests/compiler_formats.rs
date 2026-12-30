//! The compiler formats through their public API. Each fixture is synthetic and
//! has an optimum worked out by hand, in the comment of its test.

use campion_core::{Cost, Limits, Outcome, SolutionChecker};
use campion_pbqp::formats::{ReadError, ReadErrorKind, papa, pbqpgraph};
use campion_pbqp::{Assignment, BuildError, Instance, NodeId, brute_force};

const LLVM_FIXTURE: &[u8] = include_bytes!("fixtures/tiny.pbqpgraph");
const PAPA_FIXTURE: &[u8] = include_bytes!("fixtures/tiny-papa.json");

const INF: i64 = i64::MAX;

/// Returns the optimum of `instance`, after the checker has accepted it.
fn optimum<C: Cost + Copy>(instance: &Instance<C>) -> (C, Assignment) {
    match brute_force::solve(instance, Limits::default()).unwrap().outcome {
        Outcome::Optimal { solution, .. } => {
            instance.check(&solution).unwrap();
            (solution.cost(), solution.assignment().clone())
        }
        outcome => panic!("expected an optimum, not {:?}", outcome.status()),
    }
}

fn node_costs<C: Cost + Copy>(instance: &Instance<C>, node: usize) -> &[C] {
    instance.vector(instance.node(NodeId::new(node)).original_costs())
}

fn edge_costs<C: Cost + Copy>(instance: &Instance<C>, edge: usize) -> &[C] {
    instance.matrix(instance.edges()[edge].original_matrix()).costs()
}

/// The best choice is option 2, 1, 1 at 0 + 0 + 1 - 2 = -1. Node 1 cannot take
/// the same register as node 0, and only option 1 of nodes 1 and 2 earns the
/// coalescing benefit of -2. Every other choice costs at least 1.5.
#[test]
fn llvm_fixture_has_its_optimum_in_both_cost_types() {
    let scaled = pbqpgraph::read::<i64>(LLVM_FIXTURE).unwrap();
    assert_eq!(scaled.digits(), 6);
    assert_eq!(optimum(&scaled), (-1_000_000, vec![2, 1, 1]));

    let exact = pbqpgraph::read::<f64>(LLVM_FIXTURE).unwrap();
    assert_eq!(exact.digits(), 0);
    assert_eq!(optimum(&exact), (-1.0, vec![2, 1, 1]));
}

#[test]
fn llvm_reader_keeps_register_labels_and_costs() {
    let instance = pbqpgraph::read::<i64>(LLVM_FIXTURE).unwrap();

    assert_eq!(instance.node_count(), 3);
    assert_eq!(instance.edge_count(), 2);
    assert_eq!(instance.node(NodeId::new(2)).label(), Some("GR64:%2"));
    assert_eq!(node_costs(&instance, 1), [1_750_000, 0, 500_000]);
    assert_eq!(edge_costs(&instance, 0), [0, 0, 0, 0, INF, 0, 0, 0, INF]);
}

#[test]
fn llvm_edge_from_a_later_node_is_transposed() {
    let instance = pbqpgraph::read::<i64>(LLVM_FIXTURE).unwrap();
    let edge = &instance.edges()[1];

    assert_eq!((edge.first().index(), edge.second().index()), (1, 2));
    assert_eq!(edge_costs(&instance, 1), [0, 0, 0, -2_000_000, 0, 1_000_000]);
}

#[test]
fn llvm_infinity_is_infinite_in_both_cost_types() {
    let file = b"0 (R:%0): [ INF, 1.000000e+00 ]\n";

    assert!(node_costs(&pbqpgraph::read::<i64>(file).unwrap(), 0)[0].is_infinite());
    assert!(node_costs(&pbqpgraph::read::<f64>(file).unwrap(), 0)[0].is_infinite());
}

#[test]
fn llvm_digits_are_the_callers_choice() {
    let file = b"0 (R:%0): [ 1.250000e+00, 1.000000e-01 ]\n";

    let coarse = pbqpgraph::read_with_digits::<i64>(file, 1).unwrap();
    assert_eq!(coarse.digits(), 1);
    assert_eq!(node_costs(&coarse, 0), [13, 1]);

    let float = pbqpgraph::read_with_digits::<f64>(file, 1).unwrap();
    assert_eq!(float.digits(), 0);
    assert_eq!(node_costs(&float, 0), [1.25, 0.1]);

    let error = pbqpgraph::read_with_digits::<i64>(file, 19).unwrap_err();
    assert_eq!(error.kind, ReadErrorKind::Build(BuildError::Digits(19)));
}

#[test]
fn llvm_node_ids_need_not_be_dense() {
    let file = b"4 (R:%4): [ 0.0, 1.0 ]\n9 (R:%9): [ 2.0 ]\n\n9 (R:%9) 1 rows / 4 (R:%4) 2 cols:\n[ 5.0, 6.0 ]\n\n";
    let instance = pbqpgraph::read::<f64>(file).unwrap();

    assert_eq!(instance.node_count(), 2);
    assert_eq!(edge_costs(&instance, 0), [5.0, 6.0]);
}

#[test]
fn llvm_dump_of_an_empty_graph_is_an_empty_instance() {
    let instance = pbqpgraph::read::<i64>(b"\n").unwrap();

    assert_eq!(instance.node_count(), 0);
}

#[test]
fn llvm_finite_costs_never_become_infinite() {
    for (file, digits) in [
        (&b"0 (R:%0): [ 9.300000e+18 ]\n"[..], 0),
        (b"0 (R:%0): [ 9.223372036854775807e18 ]\n", 0),
        (b"0 (R:%0): [ 1.000000e+13 ]\n", 6),
    ] {
        let error = pbqpgraph::read_with_digits::<i64>(file, digits).unwrap_err();
        assert!(matches!(error.kind, ReadErrorKind::CostOutOfRange { .. }), "{error}");
    }

    let error = pbqpgraph::read::<f64>(b"0 (R:%0): [ 1.0e999 ]\n").unwrap_err();
    assert!(matches!(error.kind, ReadErrorKind::CostOutOfRange { .. }), "{error}");
}

#[test]
fn llvm_errors_name_their_line() {
    let invalid = |token: &str| ReadErrorKind::InvalidCost { token: token.into() };
    let header = "1 (R:%1) 2 rows / 0 (R:%0) 2 cols:";
    let nodes = "0 (R:%0): [ 0.0, 0.0 ]\n1 (R:%1): [ 0.0, 0.0 ]\n\n";
    let cases: Vec<(String, usize, ReadErrorKind)> = vec![
        ("0 (R:%0): [ -INF ]\n".into(), 1, invalid("-INF")),
        ("\n\n0 (R:%0): [ nan ]\n".into(), 3, invalid("nan")),
        ("0 (R:%0): [ 0.0 ]\n1 (R:%1): [ inf ]\n".into(), 2, invalid("inf")),
        (
            "0 (R:%0): [ 0.0 ]\n0 (R:%0): [ 1.0 ]\n".into(),
            2,
            ReadErrorKind::DuplicateNode { id: 0 },
        ),
        (format!("{nodes}{header}\n[ 0.0, 1.0 ]\n[ 0.0, x ]\n"), 6, invalid("x")),
        (
            format!("{nodes}{header}\n[ 0.0 ]\n[ 0.0, 1.0, 2.0 ]\n"),
            5,
            ReadErrorKind::Layout {
                message: "a matrix row has 1 costs but the edge has 2 columns".into(),
            },
        ),
        (
            format!("{nodes}{header}\n[ 0.0, 1.0\n[ 0.0, 1.0 ]\n"),
            5,
            ReadErrorKind::Layout {
                message: "the cost list '0.0, 1.0' has no closing bracket".into(),
            },
        ),
        (
            format!("{nodes}7 (R:%7) 1 rows / 0 (R:%0) 2 cols:\n[ 0.0, 1.0 ]\n"),
            4,
            ReadErrorKind::UnknownNode { id: 7 },
        ),
        (
            format!("{nodes}0 (R:%0) 1 rows / 1 (R:%1) 2 cols:\n[ 0.0, 1.0 ]\n"),
            4,
            ReadErrorKind::Build(BuildError::MatrixShape {
                expected_rows: 2,
                expected_cols: 2,
                rows: 1,
                cols: 2,
            }),
        ),
        (
            format!("{nodes}1 (R:%1) 2 rows / 1 (R:%1) 2 cols:\n[ 0.0, 1.0 ]\n[ 0.0, 1.0 ]\n"),
            4,
            ReadErrorKind::Build(BuildError::SelfEdge(NodeId::new(1))),
        ),
    ];

    for (file, line, kind) in cases {
        let error = pbqpgraph::read::<i64>(file.as_bytes()).unwrap_err();
        assert_eq!(error, ReadError { line: Some(line), kind }, "{file}");
    }
}

#[test]
fn llvm_layout_errors_name_their_line() {
    for (file, line) in [
        ("0 (R:%0): [ 0.0 ]\nnot a record\n", 2),
        ("0 (R:%0): [ 0.0 ]\n\n0 (R:%0) 2 rows / 0 (R:%0) 1 cols:\n[ 0.0 ]\n", 5),
        ("0 (R:%0) 1 rows / 0 (R:%0) 1 cols:\n[ 0.0 ]\n[ 0.0 ]\n", 3),
    ] {
        let error = pbqpgraph::read::<i64>(file.as_bytes()).unwrap_err();
        assert!(matches!(error.kind, ReadErrorKind::Layout { .. }), "{error}");
        assert_eq!(error.line, Some(line), "{error}");
    }
}

/// The options of each node in [`large_dump`].
const LARGE_DOMAIN: usize = 256;

/// Returns the lines of a dump of four nodes on a path. The reader takes a file
/// in pieces of whole records, and each edge here fills a piece of its own.
fn large_dump() -> Vec<String> {
    let costs = |cost: &str| format!("[ {} ]", vec![cost; LARGE_DOMAIN].join(", "));
    let mut lines: Vec<String> = (0..4).map(|id| format!("{id} (R:%{id}): {}", costs("0.0"))).collect();
    lines.push(String::new());
    for source in 0..3 {
        let target = source + 1;
        lines.push(format!(
            "{source} (R:%{source}) {LARGE_DOMAIN} rows / {target} (R:%{target}) {LARGE_DOMAIN} cols:"
        ));
        lines.extend((0..LARGE_DOMAIN).map(|row| costs(&format!("{row}.0"))));
        lines.push(String::new());
    }
    lines
}

/// Returns where the header of `edge` is in [`large_dump`], counted from zero.
/// Its rows follow it.
fn large_dump_header(edge: usize) -> usize {
    5 + edge * (LARGE_DOMAIN + 2)
}

#[test]
fn llvm_large_dump_keeps_every_edge() {
    let instance = pbqpgraph::read_with_digits::<i64>(large_dump().join("\n").as_bytes(), 0).unwrap();

    let ends: Vec<_> = (instance.edges().iter())
        .map(|edge| (edge.first().index(), edge.second().index()))
        .collect();
    assert_eq!(ends, [(0, 1), (1, 2), (2, 3)]);
    let expected: Vec<i64> = (0..LARGE_DOMAIN as i64).flat_map(|row| [row; LARGE_DOMAIN]).collect();
    for edge in 0..3 {
        assert_eq!(edge_costs(&instance, edge), expected);
    }
}

#[test]
fn llvm_errors_in_a_large_dump_name_their_line() {
    let [first, second, third] = [0, 1, 2].map(large_dump_header);
    let error = |edit: &dyn Fn(&mut Vec<String>)| {
        let mut lines = large_dump();
        edit(&mut lines);
        pbqpgraph::read::<i64>(lines.join("\n").as_bytes()).unwrap_err()
    };
    let at_index = |index: usize, kind| ReadError {
        line: Some(index + 1),
        kind,
    };
    let layout = |message: &str| ReadErrorKind::Layout {
        message: message.into(),
    };
    let no_row = "expected a line matching \"[ {edge_row:rest}\"";
    let invalid_cost = |lines: &mut Vec<String>, index: usize| lines[index] = lines[index].replacen("0.0", "nan", 1);

    let short_edge = error(&|lines| drop(lines.remove(second - 2)));
    assert_eq!(short_edge, at_index(second - 1, layout(no_row)));

    let short_file = error(&|lines| lines.truncate(third + LARGE_DOMAIN));
    let end_of_file = layout(&format!("{no_row}, found end of input"));
    assert_eq!(short_file.kind, end_of_file);

    let long_edge = error(&|lines| lines.insert(second - 1, "[ 0.0 ]".into()));
    assert!(matches!(long_edge.kind, ReadErrorKind::Layout { .. }), "{long_edge}");
    assert_eq!(long_edge.line, Some(second));

    let nan = ReadErrorKind::InvalidCost { token: "nan".into() };
    let two_costs = error(&|lines| {
        invalid_cost(lines, second + 1);
        invalid_cost(lines, third + 1);
    });
    assert_eq!(two_costs, at_index(second + 1, nan));

    let layout_after_cost = error(&|lines| {
        invalid_cost(lines, first + 1);
        lines[third] = "not a record".into();
    });
    assert!(
        matches!(layout_after_cost.kind, ReadErrorKind::Layout { .. }),
        "{layout_after_cost}"
    );
    assert_eq!(layout_after_cost.line, Some(third + 1));

    let unknown_node = error(&|lines| lines[third] = lines[third].replace("3 (R", "7 (R"));
    assert_eq!(unknown_node, at_index(third, ReadErrorKind::UnknownNode { id: 7 }));
}

#[test]
fn llvm_file_that_is_not_utf8_names_its_line_before_other_errors() {
    let mut file = large_dump().join("\n").into_bytes();
    file.splice(0..0, *b"not a record\n");
    let last_line = file.iter().filter(|&&byte| byte == b'\n').count() + 1;
    file.push(0xff);

    let error = pbqpgraph::read::<i64>(&file).unwrap_err();
    assert!(matches!(error.kind, ReadErrorKind::Layout { .. }), "{error}");
    assert_eq!(error.line, Some(last_line));
}

/// The best choice is option 2, 1, 0 at 0 + 2 + 0 + 1 + 0 = 3. Option 1 of the
/// first node is forbidden, and the edge to the last node forces it to differ
/// from the middle node. The other three choices cost 8, 8 and 9.
#[test]
fn papa_fixture_has_its_optimum_in_both_cost_types() {
    let integer = papa::read::<i64>(PAPA_FIXTURE).unwrap();
    assert_eq!(integer.digits(), 0);
    assert_eq!(optimum(&integer), (3, vec![2, 1, 0]));

    let float = papa::read::<f64>(PAPA_FIXTURE).unwrap();
    assert_eq!(optimum(&float), (3.0, vec![2, 1, 0]));
}

#[test]
fn papa_reader_keeps_costs_and_orientation() {
    let instance = papa::read::<i64>(PAPA_FIXTURE).unwrap();

    assert_eq!(instance.node_count(), 3);
    assert_eq!(node_costs(&instance, 0), [4, INF, 0]);
    assert_eq!(edge_costs(&instance, 0), [0, 2, INF, 0, 5, 1]);
    let reversed = &instance.edges()[1];
    assert_eq!((reversed.first().index(), reversed.second().index()), (1, 2));
    assert_eq!(edge_costs(&instance, 1), [INF, 0, 0, INF]);
}

#[test]
fn papa_infinity_is_infinite_in_both_spellings_and_cost_types() {
    let file = r#"{"nodes": [{"index": 0, "cost": ["∞", "INF", "1"]}], "edges": []}"#.as_bytes();

    assert_eq!(node_costs(&papa::read::<i64>(file).unwrap(), 0), [INF, INF, 1]);
    assert_eq!(
        node_costs(&papa::read::<f64>(file).unwrap(), 0)[..2],
        [f64::INFINITY; 2]
    );
}

#[test]
fn papa_finite_costs_never_become_infinite() {
    for cost in ["9223372036854775807", "9223372036854775808"] {
        let file = format!(r#"{{"nodes": [{{"index": 0, "cost": ["{cost}"]}}], "edges": []}}"#);
        let error = papa::read::<i64>(file.as_bytes()).unwrap_err();
        let kind = ReadErrorKind::CostOutOfRange { token: cost.into() };
        assert_eq!(error, ReadError { line: None, kind });
    }
}

#[test]
fn papa_problems_with_the_model_are_typed_errors() {
    let nodes = r#""nodes": [{"index": 1, "cost": ["0", "1"]}, {"index": 2, "cost": ["0"]}]"#;
    let edge = |fields: &str| format!(r#"{{{nodes}, "edges": [{{{fields}}}]}}"#);
    let cases = [
        (
            r#"{"nodes": [{"index": 1, "cost": ["1.5"]}], "edges": []}"#.to_owned(),
            ReadErrorKind::InvalidCost { token: "1.5".into() },
        ),
        (
            r#"{"nodes": [{"index": 1, "cost": ["0"]}, {"index": 1, "cost": ["0"]}], "edges": []}"#.to_owned(),
            ReadErrorKind::DuplicateNode { id: 1 },
        ),
        (
            r#"{"nodes": [{"index": 1, "cost": []}], "edges": []}"#.to_owned(),
            ReadErrorKind::Build(BuildError::EmptyDomain),
        ),
        (
            edge(r#""source": 3, "target": 2, "rows": 2, "columns": 1, "cost": ["0", "0"]"#),
            ReadErrorKind::UnknownNode { id: 3 },
        ),
        (
            edge(r#""source": 1, "target": 2, "rows": 2, "columns": 1, "cost": ["0"]"#),
            ReadErrorKind::Build(BuildError::MatrixSize {
                rows: 2,
                cols: 1,
                len: 1,
            }),
        ),
        (
            edge(r#""source": 2, "target": 1, "rows": 2, "columns": 1, "cost": ["0", "0"]"#),
            ReadErrorKind::Build(BuildError::MatrixShape {
                expected_rows: 1,
                expected_cols: 2,
                rows: 2,
                cols: 1,
            }),
        ),
    ];

    for (file, kind) in cases {
        assert_eq!(
            papa::read::<i64>(file.as_bytes()).unwrap_err(),
            ReadError { line: None, kind },
            "{file}"
        );
    }
}

#[test]
fn papa_syntax_errors_name_their_line() {
    for (file, line) in [
        ("{\n  \"nodes\": [\n  oops\n", 3),
        ("{\"nodes\": []}", 1),
        ("{\n\"nodes\": [{\"index\": 0, \"cost\": [0]}],\n\"edges\": []}", 2),
    ] {
        let error = papa::read::<i64>(file.as_bytes()).unwrap_err();
        assert!(matches!(error.kind, ReadErrorKind::Layout { .. }), "{error}");
        assert_eq!(error.line, Some(line), "{error}");
    }
}
