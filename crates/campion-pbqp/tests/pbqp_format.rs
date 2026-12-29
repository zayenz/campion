//! The native format through its public API: written instances read back the
//! same, and malformed files name their line.

use campion_core::{Cost, HeapLex, Lex};
use campion_pbqp::formats::pbqp::{read, read_with_digits, write};
use campion_pbqp::formats::{FileCost, ReadError, ReadErrorKind};
use campion_pbqp::generators::{Uniform, uniform};
use campion_pbqp::{BuildError, Instance, InstanceBuilder, NodeId};
use proptest::prelude::*;

const INF: i64 = i64::MAX;

/// Checks that two instances mean the same. `assert_eq!` on instances is too
/// strict, because table ids depend on the order of interning.
fn assert_same<C: Cost + PartialEq>(left: &Instance<C>, right: &Instance<C>) {
    assert_eq!(left.node_count(), right.node_count());
    assert_eq!(left.edge_count(), right.edge_count());
    assert_eq!(left.offset(), right.offset());
    assert_eq!(left.digits(), right.digits());
    for (a, b) in left.nodes().iter().zip(right.nodes()) {
        assert_eq!(left.vector(a.original_costs()), right.vector(b.original_costs()));
        assert_eq!(a.label(), b.label());
        assert_eq!(a.option_labels(), b.option_labels());
    }
    for (a, b) in left.edges().iter().zip(right.edges()) {
        assert_eq!((a.first(), a.second()), (b.first(), b.second()));
        assert_eq!(left.matrix(a.original_matrix()), right.matrix(b.original_matrix()));
    }
}

fn written<C: FileCost>(instance: &Instance<C>) -> String {
    let mut file = Vec::new();
    write(instance, &mut file).unwrap();
    String::from_utf8(file).unwrap()
}

/// Checks a round trip through [`read`], which keeps only the digits 0 and 6.
fn assert_round_trip<C: FileCost + PartialEq>(instance: &Instance<C>) {
    let file = written(instance);
    let read_back = read::<C>(file.as_bytes()).unwrap_or_else(|error| panic!("{error}\n{file}"));
    assert_same(instance, &read_back);
}

/// Checks a round trip that asks for the digits of `instance`.
fn assert_round_trip_at_digits(instance: &Instance<i64>) {
    let file = written(instance);
    let read_back =
        read_with_digits::<i64>(file.as_bytes(), instance.digits()).unwrap_or_else(|error| panic!("{error}\n{file}"));
    assert_same(instance, &read_back);
}

/// Copies `source` into `builder` and labels what `labels` has text for.
fn labelled<C: Cost>(source: &Instance<C>, mut builder: InstanceBuilder<C>, labels: &[String]) -> Instance<C> {
    let mut labels = labels.iter().cycle();
    for node in source.nodes() {
        let costs = source.vector(node.original_costs()).to_vec();
        let options = costs.len();
        let id = builder.add_node(costs).unwrap();
        builder.label_node(id, labels.next().unwrap().clone()).unwrap();
        let option_labels = labels.by_ref().take(options).cloned().collect();
        builder.label_options(id, option_labels).unwrap();
    }
    for edge in source.edges() {
        let matrix = source.matrix(edge.original_matrix());
        let id = builder
            .add_matrix(matrix.rows(), matrix.cols(), matrix.costs().to_vec())
            .unwrap();
        builder.add_edge(edge.first(), edge.second(), id).unwrap();
    }
    builder.build().unwrap()
}

fn parameters() -> impl Strategy<Value = Uniform> {
    (0..=5_usize, 1..=3_usize, 0..=100_u32, 0..=40_u32, 1..=40_u32).prop_map(
        |(nodes, max_options, edge_percent, forbidden_percent, max_magnitude)| Uniform {
            nodes,
            max_options,
            edge_percent,
            forbidden_percent,
            max_magnitude,
        },
    )
}

/// Text that favours the characters a label must escape or could trip over.
fn label() -> impl Strategy<Value = String> {
    let awkward = prop::sample::select(vec![
        ' ', '\t', '\n', '\r', '\0', '\x0b', '\x0c', '\x7f', '"', '\\', ':', '#', 'é', '€', '😀', '\u{a0}', '\u{2028}',
    ]);
    prop::collection::vec(prop_oneof![awkward, any::<char>()], 0..6).prop_map(|characters| characters.iter().collect())
}

fn labels() -> impl Strategy<Value = Vec<String>> {
    prop::collection::vec(label(), 1..8)
}

proptest! {
    #![proptest_config(campion_testkit::property_config())]

    #[test]
    fn integer_instances_round_trip(parameters in parameters(), seed: u64, labels in labels()) {
        let plain = uniform(&parameters, seed, |draw| draw).unwrap();
        assert_round_trip(&plain);
        assert_round_trip(&labelled(&plain, Instance::builder(), &labels));
    }

    #[test]
    fn signed_lex_instances_round_trip(parameters in parameters(), seed: u64, labels in labels()) {
        let plain = uniform(&parameters, seed, |draw| Lex::new([draw.signum(), -draw, draw % 7, 0])).unwrap();
        assert_round_trip(&plain);
        assert_round_trip(&labelled(&plain, Instance::builder(), &labels));
    }

    #[test]
    fn i128_instances_beyond_i64_round_trip(parameters in parameters(), seed: u64, labels in labels()) {
        let plain = uniform(&parameters, seed, |draw| i128::from(draw) * 10_i128.pow(20)).unwrap();
        assert_round_trip(&plain);
        assert_round_trip(&labelled(&plain, Instance::builder(), &labels));
    }

    #[test]
    fn decimal_instances_round_trip(parameters in parameters(), seed: u64, labels in labels(), digits in 1..=18_u32) {
        let plain = uniform(&parameters, seed, |draw| draw * 1_000_003).unwrap();
        let mut builder = Instance::<i64>::builder();
        builder.set_digits(digits).unwrap();
        assert_round_trip_at_digits(&labelled(&plain, builder, &labels));
    }

    #[test]
    fn float_instances_round_trip(parameters in parameters(), seed: u64, labels in labels()) {
        let plain = uniform(&parameters, seed, |draw| draw as f64 / 10.0).unwrap();
        assert_round_trip(&plain);
        assert_round_trip(&labelled(&plain, Instance::builder(), &labels));
    }
}

#[test]
fn writes_the_documented_layout() {
    let mut builder = Instance::<i64>::builder();
    builder.set_digits(2).unwrap();
    let first = builder.add_node(vec![150, INF]).unwrap();
    let second = builder.add_node(vec![-25, 5]).unwrap();
    let third = builder.add_node(vec![0]).unwrap();
    builder.label_node(first, "t 1".into()).unwrap();
    builder.label_options(first, vec!["a".into(), "\"".into()]).unwrap();
    let shared = builder.add_matrix(2, 2, vec![0, 100, INF, 0]).unwrap();
    let inline = builder.add_matrix(2, 1, vec![1, -100]).unwrap();
    builder.add_edge(first, second, shared).unwrap();
    builder.add_edge(first, second, shared).unwrap();
    builder.add_edge(second, third, inline).unwrap();

    assert_eq!(
        written(&builder.build().unwrap()),
        "pbqp 1\n\
         cost decimal 2\n\
         nodes 3\n\
         matrices 1\n\
         edges 3\n\
         node 0 \"t\\201\" 1.50 inf \"a\" \"\\22\"\n\
         node 1 -0.25 0.05\n\
         node 2 0.00\n\
         matrix m0 2 2\n\
         0.00 1.00\n\
         inf 0.00\n\
         edge 0 1 m0\n\
         edge 0 1 m0\n\
         edge 1 2 inline 0.01 -1.00\n"
    );
}

#[test]
fn reads_the_example_of_the_specification() {
    let spec = include_str!("../formats/pbqp.md");
    let example = spec.split("```text\n").nth(1).unwrap().split("```").next().unwrap();
    let instance = read::<i64>(example.as_bytes()).unwrap();

    let first = instance.node(NodeId::new(0));
    assert_eq!(first.label(), Some("t1"));
    assert_eq!(first.option_labels().unwrap(), ["a", "b"]);
    assert_eq!(instance.digits(), 6);
    assert_eq!(instance.vector(first.original_costs()), [1_000_000, INF]);
    assert_eq!(
        instance.vector(instance.node(NodeId::new(1)).original_costs()),
        [500_000, -250_000]
    );
    let matrix = instance.matrix(instance.edges()[0].original_matrix());
    assert_eq!(matrix.costs(), [0, 1_000_000, INF, 0]);
    assert_round_trip(&instance);
}

#[test]
fn keeps_shared_and_inline_matrices_apart() {
    let file = "pbqp 1\ncost int\nnodes 3\nmatrices 1\nedges 3\n\
                node 0 0 0\nnode 1 0 0\nnode 2 0 0\n\
                matrix M 2 2\n1 2\n3 4\n\
                edge 0 1 M\nedge 1 2 M\nedge 0 2 inline 5 6 7 8\n";
    let instance = read::<i64>(file.as_bytes()).unwrap();

    let matrix_of = |edge: usize| instance.edges()[edge].original_matrix();
    assert_eq!(matrix_of(0), matrix_of(1));
    assert_eq!(instance.matrix(matrix_of(2)).costs(), [5, 6, 7, 8]);
    assert_eq!(
        written(&instance),
        file.replace("matrix M", "matrix m0").replace(" M\n", " m0\n")
    );
}

#[test]
fn transposes_a_reversed_edge() {
    let file = "pbqp 1\ncost int\nnodes 2\nmatrices 0\nedges 1\n\
                node 0 0 0 0\nnode 1 0 0\n\
                edge 1 0 inline 1 2 3 4 5 6\n";
    let instance = read::<i64>(file.as_bytes()).unwrap();

    let edge = &instance.edges()[0];
    assert_eq!((edge.first().index(), edge.second().index()), (0, 1));
    assert_eq!(instance.matrix(edge.original_matrix()).costs(), [1, 4, 2, 5, 3, 6]);
    assert_round_trip(&instance);
}

#[test]
fn keeps_parallel_edges() {
    let file = "pbqp 1\ncost int\nnodes 2\nmatrices 0\nedges 2\n\
                node 0 0\nnode 1 0\n\
                edge 0 1 inline 1\nedge 0 1 inline 2\n";
    let instance = read::<i64>(file.as_bytes()).unwrap();

    assert_eq!(instance.edge_count(), 2);
    assert_round_trip(&instance);
}

#[test]
fn round_trips_the_empty_instance() {
    let file = "pbqp 1\ncost int\nnodes 0\nmatrices 0\nedges 0\n";
    let instance = read::<i64>(file.as_bytes()).unwrap();

    assert_eq!(instance.node_count(), 0);
    assert_eq!(written(&instance), file);
}

#[test]
fn reads_crlf_line_endings() {
    let file = "pbqp 1\ncost int\nnodes 2\nmatrices 1\nedges 1\n\n# note\n\
                node 0 \"a\" 1 2\nnode 1 3\nmatrix M 2 1\n1\n2\nedge 0 1 M\n";
    let with_lf = read::<i64>(file.as_bytes()).unwrap();
    let with_crlf = read::<i64>(file.replace('\n', "\r\n").as_bytes()).unwrap();

    assert_same(&with_lf, &with_crlf);
}

#[test]
fn round_trips_extreme_costs() {
    let mut integers = Instance::<i64>::builder();
    integers.set_digits(18).unwrap();
    integers.add_node(vec![-(INF - 1)]).unwrap();
    assert_round_trip_at_digits(&integers.build().unwrap());

    let mut integers = Instance::<i64>::builder();
    integers.add_node(vec![INF - 1, 0]).unwrap();
    assert_round_trip(&integers.build().unwrap());

    let mut floats = Instance::<f64>::builder();
    floats
        .add_node(vec![1e-300, 1.5e300, 0.1 + 0.2, f64::INFINITY])
        .unwrap();
    assert_round_trip(&floats.build().unwrap());
}

/// Returns the costs of the only node of a file with this cost line.
fn node_costs<C: FileCost>(instance: &Instance<C>) -> Vec<C> {
    instance.vector(instance.node(NodeId::new(0)).original_costs()).to_vec()
}

fn one_node(cost_line: &str, costs: &str) -> String {
    format!("pbqp 1\n{cost_line}\nnodes 1\nmatrices 0\nedges 0\nnode 0 {costs}\n")
}

#[test]
fn scales_float_costs_to_six_digits_by_default() {
    let instance = read::<i64>(one_node("cost float", "1.5 2e-3 inf").as_bytes()).unwrap();

    assert_eq!(instance.digits(), 6);
    assert_eq!(node_costs(&instance), [1_500_000, 2_000, INF]);
}

#[test]
fn rounds_float_costs_to_the_requested_digits() {
    let instance = read_with_digits::<i64>(one_node("cost float", "1.26 -1.26").as_bytes(), 1).unwrap();

    assert_eq!(instance.digits(), 1);
    assert_eq!(node_costs(&instance), [13, -13]);
}

#[test]
fn scales_decimal_costs_to_six_digits_by_default() {
    let instance = read::<i64>(one_node("cost decimal 2", "1.5 -0.25 3").as_bytes()).unwrap();
    assert_eq!(instance.digits(), 6);
    assert_eq!(node_costs(&instance), [1_500_000, -250_000, 3_000_000]);

    let no_fraction = read::<i64>(one_node("cost decimal 0", "3").as_bytes()).unwrap();
    assert_eq!((no_fraction.digits(), node_costs(&no_fraction)), (6, vec![3_000_000]));
}

#[test]
fn keeps_integer_costs_unscaled_by_default() {
    let instance = read::<i64>(one_node("cost int", "3").as_bytes()).unwrap();

    assert_eq!((instance.digits(), node_costs(&instance)), (0, vec![3]));
}

#[test]
fn moves_a_written_instance_to_six_digits_with_its_values() {
    let mut builder = Instance::<i64>::builder();
    builder.set_digits(2).unwrap();
    builder.add_node(vec![150, -25, INF]).unwrap();
    let instance = read::<i64>(written(&builder.build().unwrap()).as_bytes()).unwrap();

    assert_eq!(instance.digits(), 6);
    assert_eq!(node_costs(&instance), [1_500_000, -250_000, INF]);
}

#[test]
fn needs_requested_digits_for_a_file_finer_than_the_default() {
    let file = one_node("cost decimal 8", "1.50000001");

    assert_eq!(
        read_error(file.as_bytes()),
        ReadError {
            line: Some(6),
            kind: ReadErrorKind::CostPrecision {
                token: token("1.50000001")
            }
        }
    );
    let exact = read_with_digits::<i64>(file.as_bytes(), 8).unwrap();
    assert_eq!((exact.digits(), node_costs(&exact)), (8, vec![150_000_001]));
}

#[test]
fn rescales_exact_costs_without_rounding() {
    let finer = read_with_digits::<i64>(one_node("cost decimal 2", "1.25").as_bytes(), 4).unwrap();
    assert_eq!((finer.digits(), node_costs(&finer)), (4, vec![12_500]));

    let coarser = read_with_digits::<i64>(one_node("cost decimal 2", "1.20").as_bytes(), 1).unwrap();
    assert_eq!((coarser.digits(), node_costs(&coarser)), (1, vec![12]));

    let integers = read_with_digits::<i64>(one_node("cost int", "3").as_bytes(), 2).unwrap();
    assert_eq!((integers.digits(), node_costs(&integers)), (2, vec![300]));
}

#[test]
fn keeps_the_values_for_an_f64_target() {
    let decimal = read::<f64>(one_node("cost decimal 2", "1.25 inf").as_bytes()).unwrap();
    assert_eq!((decimal.digits(), node_costs(&decimal)), (0, vec![1.25, f64::INFINITY]));

    let requested = read_with_digits::<f64>(one_node("cost float", "1.26").as_bytes(), 1).unwrap();
    assert_eq!((requested.digits(), node_costs(&requested)), (0, vec![1.26]));
}

/// A file whose records start on line 10, after blank lines and comments.
fn file(cost_line: &str, [nodes, matrices, edges]: [usize; 3], body: &str) -> Vec<u8> {
    format!(
        "# comment\n\npbqp 1\n{cost_line}\nnodes {nodes}\nmatrices {matrices}\nedges {edges}\n\n  # comment\n{body}"
    )
    .into_bytes()
}

fn read_error(input: &[u8]) -> ReadError {
    read::<i64>(input).unwrap_err()
}

fn token(text: &str) -> String {
    text.into()
}

#[test]
fn reports_cost_and_label_errors_with_their_line() {
    let invalid = |text: &str| ReadErrorKind::InvalidCost { token: token(text) };
    let out_of_range = |text: &str| ReadErrorKind::CostOutOfRange { token: token(text) };
    let bad_label = |text: &str| ReadErrorKind::InvalidLabel { token: token(text) };

    let cases = [
        ("cost int", "node 0 abc\n", invalid("abc")),
        ("cost int", "node 0 1.5\n", invalid("1.5")),
        ("cost int", "node 0 1.\n", invalid("1.")),
        ("cost int", "node 0 --1\n", invalid("--1")),
        ("cost int", "node 0 -inf\n", invalid("-inf")),
        ("cost int", "node 0 nan\n", invalid("nan")),
        ("cost decimal 1", "node 0 1.25\n", invalid("1.25")),
        ("cost decimal 1", "node 0 1e3\n", invalid("1e3")),
        ("cost float", "node 0 -inf\n", invalid("-inf")),
        ("cost float", "node 0 nan\n", invalid("nan")),
        ("cost float", "node 0 infinity\n", invalid("infinity")),
        ("cost float", "node 0 1e\n", invalid("1e")),
        ("cost float", "node 0 1e999\n", out_of_range("1e999")),
        ("cost float", "node 0 1e30\n", out_of_range("1e30")),
        (
            "cost int",
            "node 0 9223372036854775807\n",
            out_of_range("9223372036854775807"),
        ),
        (
            "cost int",
            "node 0 9223372036854775808\n",
            out_of_range("9223372036854775808"),
        ),
        (
            "cost decimal 1",
            "node 0 922337203685477580.7\n",
            out_of_range("922337203685477580.7"),
        ),
        ("cost int", "node 0 \"a\\zz\" 1\n", bad_label("\"a\\zz\"")),
        ("cost int", "node 0 \"a\\2\" 1\n", bad_label("\"a\\2\"")),
        ("cost int", "node 0 \"\\80\" 1\n", bad_label("\"\\80\"")),
        ("cost int", "node 0 \"a 1\n", bad_label("\"a")),
        ("cost int", "node 0 \"a\"b\" 1\n", bad_label("\"a\"b\"")),
        ("cost int", "node 0 1 \"a\" 2\n", bad_label("2")),
    ];
    for (cost_line, body, kind) in cases {
        let error = read_error(&file(cost_line, [1, 0, 0], body));
        assert_eq!(error, ReadError { line: Some(10), kind }, "{cost_line}: {body}");
    }
}

#[test]
fn reports_cost_errors_in_matrices_and_inline_edges() {
    let body = "node 0 0 0\nnode 1 0\n# comment\nmatrix M 2 1\n1\n\nx\n";
    let error = read_error(&file("cost int", [2, 1, 0], body));
    assert_eq!(
        error,
        ReadError {
            line: Some(16),
            kind: ReadErrorKind::InvalidCost { token: token("x") }
        }
    );

    let body = "node 0 0\nnode 1 0\nmatrix M 1 1\n1\n\nedge 0 1 M\n# comment\nedge 0 1 inline x\n";
    let error = read_error(&file("cost int", [2, 1, 2], body));
    assert_eq!(
        error,
        ReadError {
            line: Some(17),
            kind: ReadErrorKind::InvalidCost { token: token("x") }
        }
    );
}

#[test]
fn reports_structure_errors_with_their_line() {
    let two_nodes = "node 0 0 0\nnode 1 0\n";
    let cases = [
        (
            [2, 0, 0],
            "node 0 0\n\nnode 0 0\n".to_string(),
            12,
            ReadErrorKind::NodeOrder { expected: 1, found: 0 },
        ),
        (
            [2, 2, 0],
            format!("{two_nodes}matrix M 1 1\n0\nmatrix M 1 1\n0\n"),
            14,
            ReadErrorKind::DuplicateMatrix { name: token("M") },
        ),
        (
            [2, 0, 1],
            format!("{two_nodes}edge 0 1 M\n"),
            12,
            ReadErrorKind::UnknownMatrix { name: token("M") },
        ),
        (
            [2, 1, 1],
            format!("{two_nodes}matrix M 2 2\n0 0\n0 0\nedge 0 1 M\n"),
            15,
            ReadErrorKind::Build(BuildError::MatrixShape {
                expected_rows: 2,
                expected_cols: 1,
                rows: 2,
                cols: 2,
            }),
        ),
        (
            [2, 0, 1],
            format!("{two_nodes}edge 1 1 inline 0\n"),
            12,
            ReadErrorKind::Build(BuildError::SelfEdge(NodeId::new(1))),
        ),
        (
            [2, 0, 1],
            format!("{two_nodes}edge 0 1 inline 0\n"),
            12,
            ReadErrorKind::Build(BuildError::MatrixSize {
                rows: 2,
                cols: 1,
                len: 1,
            }),
        ),
        (
            [1, 0, 0],
            "node 0 0 0 \"a\"\n".to_string(),
            10,
            ReadErrorKind::Build(BuildError::OptionLabelCount {
                node: NodeId::new(0),
                expected: 2,
                found: 1,
            }),
        ),
        (
            [1, 0, 0],
            "node 0 \"a\"\n".to_string(),
            10,
            ReadErrorKind::Build(BuildError::EmptyDomain),
        ),
    ];
    for (counts, body, line, kind) in cases {
        let error = read_error(&file("cost int", counts, &body));
        assert_eq!(error, ReadError { line: Some(line), kind }, "{body}");
    }
}

#[test]
fn reports_layout_errors_with_their_line() {
    let header = "pbqp 1\ncost int\nnodes 0\nmatrices 0\nedges 0\n";
    let cases: [(&[u8], usize); 15] = [
        (b"", 1),
        (b"\n# only a comment\n", 3),
        (b"pbqp 2\n", 1),
        (b"\n\nnot a file\n", 3),
        (b"pbqp 1\n", 2),
        (b"pbqp 1\ncost money\n", 2),
        (b"pbqp 1\ncost decimal 19\n", 2),
        (b"pbqp 1\ncost int\nnodes 2147483648\n", 3),
        (b"pbqp 1\ncost int\nnodes 2147483647\nmatrices 0\nedges 0\n", 6),
        (b"pbqp 1\ncost int\nnodes 1\nmatrices 0\nedges 0\nnode 1 0\n", 6),
        (b"pbqp 1\ncost int\nnodes 1\nmatrices 0\nedges 0\nnode 0\n", 6),
        (
            b"pbqp 1\ncost int\nnodes 0\nmatrices 1\nedges 0\nmatrix inline 1 1\n0\n",
            6,
        ),
        (
            b"pbqp 1\ncost int\nnodes 0\nmatrices 1\nedges 0\nmatrix M 2 2\n0 0\n0\n",
            8,
        ),
        (
            b"pbqp 1\ncost int\nnodes 2\nmatrices 0\nedges 1\nnode 0 0\nnode 1 0\nedge 0 2 inline 0\n",
            8,
        ),
        (b"pbqp 1\xff\n", 1),
    ];
    for (input, line) in cases {
        let error = read_error(input);
        assert!(
            matches!(error.kind, ReadErrorKind::Layout { .. }),
            "{}: {error}",
            String::from_utf8_lossy(input)
        );
        assert_eq!(error.line, Some(line), "{}: {error}", String::from_utf8_lossy(input));
    }

    let trailing = read_error(format!("{header}\nextra\n").as_bytes());
    assert!(matches!(trailing.kind, ReadErrorKind::Layout { .. }));
    assert_eq!(trailing.line, Some(7));
}

#[test]
fn stops_at_the_end_of_input_for_an_oversized_matrix() {
    let input = b"pbqp 1\ncost int\nnodes 0\nmatrices 1\nedges 0\nmatrix M 2147483647 1\n0\n";
    let error = read_error(input);

    assert!(matches!(error.kind, ReadErrorKind::Layout { .. }));
    assert_eq!(error.line, Some(8));
}

#[test]
fn reports_whole_file_errors_without_a_line() {
    let costs = "node 0 4611686018427387904\nnode 1 4611686018427387904\n";
    assert_eq!(
        read_error(&file("cost int", [2, 0, 0], costs)),
        ReadError {
            line: None,
            kind: ReadErrorKind::Build(BuildError::CostRange)
        }
    );

    let error = read_with_digits::<i64>(one_node("cost int", "1").as_bytes(), 19).unwrap_err();
    assert_eq!(
        error,
        ReadError {
            line: None,
            kind: ReadErrorKind::Build(BuildError::Digits(19))
        }
    );
}

#[test]
fn refuses_requested_digits_that_would_round_an_exact_cost() {
    let error = read_with_digits::<i64>(&file("cost decimal 2", [1, 0, 0], "node 0 1.25\n"), 1).unwrap_err();

    assert_eq!(
        error,
        ReadError {
            line: Some(10),
            kind: ReadErrorKind::CostPrecision { token: token("1.25") }
        }
    );
}

#[test]
fn checks_exact_grammar_for_an_f64_target() {
    let error = read::<f64>(&file("cost decimal 2", [1, 0, 0], "node 0 1e3\n")).unwrap_err();

    assert_eq!(
        error,
        ReadError {
            line: Some(10),
            kind: ReadErrorKind::InvalidCost { token: token("1e3") }
        }
    );
}

/// A file whose costs exceed i64 reads as i128 only.
#[test]
fn costs_beyond_i64_read_as_i128_only() {
    let file = include_bytes!("fixtures/beyond-i64.pbqp");
    let error = read::<i64>(file).unwrap_err();
    assert!(
        matches!(&error.kind, ReadErrorKind::CostOutOfRange { token } if token == "10000000000000000000"),
        "{error}"
    );
    let instance = read::<i128>(file).unwrap();
    assert_eq!(node_costs_of(&instance, 0), [10_i128.pow(19), 2 * 10_i128.pow(19) + 1]);
    assert_round_trip(&instance);
}

fn node_costs_of<C: FileCost>(instance: &Instance<C>, node: usize) -> Vec<C> {
    instance.vector(instance.nodes()[node].original_costs()).to_vec()
}

/// The lexicographic fixture, of width 3.
const LEX: &[u8] = include_bytes!("fixtures/lex.pbqp");

#[test]
fn a_lex_file_pads_into_every_wider_cost() {
    let four: Instance<Lex<4>> = read(LEX).unwrap();
    let eight: Instance<Lex<8>> = read(LEX).unwrap();
    assert_eq!(
        four.vector(four.nodes()[1].original_costs()),
        [Lex::new([0, 0, 0, 0]), Lex::new([1, -4, 0, 0])]
    );
    assert_eq!(
        eight.vector(eight.nodes()[2].original_costs()),
        [Lex::new([0, 0, 1, 0, 0, 0, 0, 0]), Lex::new([0, 0, -1, 0, 0, 0, 0, 0])]
    );
    assert_eq!(four.matrix(four.edges()[0].original_matrix()).costs()[3], Lex::INFINITY);
}

#[test]
fn a_lex_file_holds_only_the_width_its_costs_use() {
    let mut builder = Instance::<Lex<8>>::builder();
    builder
        .add_node(vec![Lex::new([0, -3, 0, 0, 0, 0, 0, 0]), Lex::INFINITY])
        .unwrap();
    builder.add_node(vec![Lex::new([2, 0, 0, 0, 0, 0, 0, 0])]).unwrap();
    let instance = builder.build().unwrap();
    let file = written(&instance);
    assert!(file.starts_with("pbqp 1\ncost lex 2\n"), "{file}");
    assert!(file.contains("node 0 0,-3 inf\nnode 1 2,0\n"), "{file}");
    assert_same(&instance, &read(file.as_bytes()).unwrap());

    let mut builder = Instance::<Lex<4>>::builder();
    builder.add_node(vec![Lex::new([0; 4])]).unwrap();
    let file = written(&builder.build().unwrap());
    assert!(
        file.starts_with("pbqp 1\ncost lex 1\n") && file.contains("node 0 0\n"),
        "{file}"
    );
}

/// Returns the kind of error that reading `file` into `C` gives.
fn lex_read_error<C: FileCost>(file: &str) -> ReadErrorKind {
    read::<C>(file.as_bytes()).unwrap_err().kind
}

#[test]
fn lex_and_scalar_files_refuse_each_other_with_typed_errors() {
    let lex = str::from_utf8(LEX).unwrap();
    assert_eq!(lex_read_error::<i64>(lex), ReadErrorKind::LexCosts { width: 3 });
    assert_eq!(lex_read_error::<i128>(lex), ReadErrorKind::LexCosts { width: 3 });
    assert_eq!(
        lex_read_error::<Lex<2>>(lex),
        ReadErrorKind::LexWidth { width: 3, capacity: 2 }
    );

    let scalar = "pbqp 1\ncost int\nnodes 1\nmatrices 0\nedges 0\nnode 0 1 2\n";
    assert_eq!(lex_read_error::<Lex<4>>(scalar), ReadErrorKind::ScalarCosts);
    let wcsp = include_bytes!("fixtures/tiny.wcsp");
    let error = campion_pbqp::formats::wcsp::read::<Lex<4>>(wcsp).unwrap_err();
    assert_eq!(error.kind, ReadErrorKind::ScalarCosts);
}

#[test]
fn the_cost_line_decides_the_refusal_without_a_finite_cost() {
    let infinite_lex = "pbqp 1\ncost lex 3\nnodes 1\nmatrices 0\nedges 0\nnode 0 inf\n";
    assert_eq!(
        lex_read_error::<i64>(infinite_lex),
        ReadErrorKind::LexCosts { width: 3 }
    );
    assert_eq!(
        lex_read_error::<Lex<2>>(infinite_lex),
        ReadErrorKind::LexWidth { width: 3, capacity: 2 }
    );
    let infinite_scalar = "pbqp 1\ncost int\nnodes 1\nmatrices 0\nedges 0\nnode 0 inf\n";
    assert_eq!(lex_read_error::<Lex<2>>(infinite_scalar), ReadErrorKind::ScalarCosts);
    let empty_lex = "pbqp 1\ncost lex 3\nnodes 0\nmatrices 0\nedges 0\n";
    assert_eq!(lex_read_error::<i128>(empty_lex), ReadErrorKind::LexCosts { width: 3 });
}

#[test]
fn a_lex_cost_needs_exactly_the_width_and_a_finite_leading_component() {
    let file = |cost: &str| format!("pbqp 1\ncost lex 3\nnodes 1\nmatrices 0\nedges 0\nnode 0 {cost}\n");
    for cost in ["0,1", "0,1,2,3", "0,,1", "0,1,x", "1.5,0,0"] {
        let token = cost.to_owned();
        assert_eq!(
            lex_read_error::<Lex<4>>(&file(cost)),
            ReadErrorKind::InvalidCost { token },
            "{cost}"
        );
    }
    for cost in ["9223372036854775807,0,0", "0,9223372036854775808,0"] {
        let error = lex_read_error::<Lex<4>>(&file(cost));
        assert!(
            matches!(error, ReadErrorKind::CostOutOfRange { .. }),
            "{cost}: {error:?}"
        );
    }
    let extreme = lex_read_error::<Lex<4>>(&file("-9223372036854775808,9223372036854775807,0"));
    assert!(
        matches!(
            extreme,
            ReadErrorKind::Build(BuildError::ComponentRange { component: 0 })
        ),
        "{extreme:?}"
    );
    assert!(read::<Lex<4>>(file("-5,7,0").as_bytes()).is_ok());
}

#[test]
fn a_heap_lex_instance_keeps_the_width_of_its_file() {
    let file = "pbqp 1\ncost lex 12\nnodes 2\nmatrices 0\nedges 1\n\
                node 0 0,-3,0,0,0,0,0,0,0,0,0,7 inf\n\
                node 1 1,0,0,0,0,0,0,0,0,0,0,0\n\
                edge 0 1 inline 0,0,0,0,0,0,0,0,0,0,0,0 0,0,0,0,0,0,0,0,0,0,2,0\n";
    let instance = read::<HeapLex>(file.as_bytes()).unwrap();
    assert_eq!(
        node_costs_of(&instance, 0),
        [
            HeapLex::new(vec![0, -3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 7]),
            HeapLex::INFINITY
        ]
    );
    assert_eq!(written(&instance), file);
    assert_round_trip(&instance);
}

/// A widthless zero is written with the components of the finite costs, whose
/// width alone counts.
#[test]
fn widthless_heap_lex_costs_are_written_at_the_width_of_the_others() {
    let mut builder = Instance::<HeapLex>::builder();
    builder
        .add_node(vec![
            HeapLex::ZERO,
            HeapLex::new(vec![i64::MAX, 1]),
            HeapLex::new(vec![0, 4, 0]),
        ])
        .unwrap();
    let instance = builder.build().unwrap();
    let file = written(&instance);
    assert!(
        file.starts_with("pbqp 1\ncost lex 3\n") && file.contains("node 0 0,0,0 inf 0,4,0\n"),
        "{file}"
    );
    assert_round_trip(&instance);
}

#[test]
fn heap_lex_refuses_scalar_files_and_costs_of_another_width() {
    let scalar = "pbqp 1\ncost int\nnodes 1\nmatrices 0\nedges 0\nnode 0 1 2\n";
    assert_eq!(lex_read_error::<HeapLex>(scalar), ReadErrorKind::ScalarCosts);
    let wcsp = include_bytes!("fixtures/tiny.wcsp");
    let error = campion_pbqp::formats::wcsp::read::<HeapLex>(wcsp).unwrap_err();
    assert_eq!(error.kind, ReadErrorKind::ScalarCosts);

    let file = |cost: &str| format!("pbqp 1\ncost lex 9\nnodes 1\nmatrices 0\nedges 0\nnode 0 {cost}\n");
    for cost in ["0,0,0,0,0,0,0,0", "0,0,0,0,0,0,0,0,0,0", "0"] {
        let token = cost.to_owned();
        assert_eq!(
            lex_read_error::<HeapLex>(&file(cost)),
            ReadErrorKind::InvalidCost { token },
            "{cost}"
        );
    }
    let infinite = lex_read_error::<HeapLex>(&file("9223372036854775807,0,0,0,0,0,0,0,0"));
    assert!(matches!(infinite, ReadErrorKind::CostOutOfRange { .. }), "{infinite:?}");
}

#[test]
fn a_heap_lex_instance_wider_than_the_format_is_not_written() {
    let mut builder = Instance::<HeapLex>::builder();
    builder.add_node(vec![HeapLex::new(vec![1; 65])]).unwrap();
    let mut file = Vec::new();
    let error = write(&builder.build().unwrap(), &mut file).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    assert!(file.is_empty());
}
