//! The two OpenGM files in `tests/fixtures` against an instance built by hand, the
//! same files with some bytes changed, and small models with one thing wrong.

use super::{Arrays, FunctionArrays, instance, read, read_with_digits};
use crate::formats::{FileCost, ReadErrorKind};
use crate::{BuildError, Instance};
use campion_core::SolutionChecker;

const INF: f64 = f64::INFINITY;

/// The same model in the oldest and the newest HDF5 structures, which
/// `tests/fixtures/tiny_h5.py` writes.
const FIXTURE: &[u8] = include_bytes!("../../../tests/fixtures/tiny.h5");
const LATEST_FIXTURE: &[u8] = include_bytes!("../../../tests/fixtures/tiny-latest.h5");

/// Where a file with the oldest structures stores its own length, and where one
/// with the newest does.
const LENGTH_FIELDS: [(&[u8], usize); 2] = [(FIXTURE, 40), (LATEST_FIXTURE, 28)];

fn functions(id: u64, indices: &[u64], values: &[f64]) -> FunctionArrays {
    FunctionArrays {
        id,
        indices: indices.to_vec(),
        values: values.to_vec(),
    }
}

/// Returns the instance of both fixtures, built by hand from the energies that
/// `fixtures/tiny_h5.py` lists, with each closed form written out as a table.
fn expected_fixture() -> Instance<f64> {
    let mut builder = Instance::<f64>::builder();
    // The constant 0.5 joins the options of the first node.
    let first = builder.add_node(vec![0.75, -1.0]).unwrap();
    let second = builder.add_node(vec![1.0, 0.5, 0.75]).unwrap();
    let third = builder.add_node(vec![0.0, 1.25, 0.5, 2.0]).unwrap();

    let explicit = vec![3.0, 0.125, INF, 0.5, 2.5, 1.0];
    let half_of_distance = vec![0.0, 0.5, 1.0, 1.5, 0.5, 0.0, 0.5, 1.0];
    let truncated_distance = vec![0.0, 0.75, 1.5, 1.5, 0.75, 0.0, 0.75, 1.5, 1.5, 0.75, 0.0, 0.75];
    let quarter_of_square = vec![0.0, 0.25, 1.0, 2.25, 0.25, 0.0, 0.25, 1.0, 1.0, 0.25, 0.0, 0.25];
    let truncated_square = vec![0.0, 0.5, 1.5, 1.5, 0.5, 0.0, 0.5, 1.5, 1.5, 0.5, 0.0, 0.5];
    let potts = vec![-0.25, 0.625, 0.625, 0.625, -0.25, 0.625];
    for (left, right, rows, cols, costs) in [
        (first, second, 2, 3, explicit),
        (first, third, 2, 4, half_of_distance.clone()),
        (first, third, 2, 4, half_of_distance),
        (second, third, 3, 4, truncated_distance),
        (second, third, 3, 4, quarter_of_square),
        (second, third, 3, 4, truncated_square),
        (first, second, 2, 3, potts),
    ] {
        let matrix = builder.add_matrix(rows, cols, costs).unwrap();
        builder.add_edge(left, right, matrix).unwrap();
    }
    builder.build().unwrap()
}

/// Returns every assignment of the fixture.
fn fixture_assignments() -> impl Iterator<Item = Vec<usize>> {
    (0..2 * 3 * 4).map(|index| vec![index / 12, index / 4 % 3, index % 4])
}

/// Returns a model with a unary factor and one on two variables, whose energies
/// are all zero.
fn two_factors() -> Arrays {
    Arrays {
        header: vec![2, 0, 2, 2, 1, 16000, 2, 1],
        states: vec![2, 3],
        factors: vec![0, 0, 1, 0, 1, 0, 2, 0, 1],
        functions: vec![functions(16000, &[1, 2, 2, 2, 3], &[0.0; 8])],
    }
}

/// Returns a model of two variables with `states` options and one factor on
/// both, whose closed form `id` has the parameters `values`.
fn closed_form(id: u64, states: [u64; 2], values: &[f64]) -> Arrays {
    Arrays {
        header: vec![2, 0, 2, 1, 1, id, 1, 1],
        states: states.to_vec(),
        factors: vec![0, 0, 2, 0, 1],
        functions: vec![functions(id, &states, values)],
    }
}

/// Returns a model of one variable with these energies.
fn unary(energies: &[f64]) -> Arrays {
    let states = energies.len() as u64;
    Arrays {
        header: vec![2, 0, 1, 1, 1, 16000, 1, 1],
        states: vec![states],
        factors: vec![0, 0, 1, 0],
        functions: vec![functions(16000, &[1, states], energies)],
    }
}

fn converted<C: FileCost>(arrays: &Arrays) -> Instance<C> {
    instance(arrays, None).unwrap()
}

fn error<C: FileCost>(arrays: &Arrays) -> ReadErrorKind {
    let error = instance::<C>(arrays, None).unwrap_err();
    assert_eq!(error.line, None);
    error.kind
}

/// Asserts that the counts, indices or shapes of a model are refused, for a
/// reason that mentions `reason`.
fn assert_layout_error(arrays: &Arrays, reason: &str) {
    match error::<i64>(arrays) {
        ReadErrorKind::Layout { message } => assert!(message.contains(reason), "{message}"),
        kind => panic!("{reason}: {kind:?}"),
    }
}

fn first_node<C: FileCost>(instance: &Instance<C>) -> &[C] {
    instance.vector(instance.nodes()[0].original_costs())
}

#[test]
fn both_fixtures_equal_the_instance_built_by_hand() {
    let edges = |instance: &Instance<f64>| -> Vec<_> {
        (instance.edges().iter())
            .map(|edge| {
                (
                    edge.first(),
                    edge.second(),
                    instance.matrix(edge.original_matrix()).clone(),
                )
            })
            .collect()
    };
    let expected = expected_fixture();
    for file in [FIXTURE, LATEST_FIXTURE] {
        let float = read::<f64>(file).unwrap();
        let integer = read::<i64>(file).unwrap();
        assert_eq!((float.digits(), integer.digits()), (0, 6));
        assert_eq!(read_with_digits::<i64>(file, 3).unwrap().digits(), 3);
        assert_eq!(edges(&float), edges(&expected));
        for assignment in fixture_assignments() {
            // Every energy is a multiple of 1/8, so all these sums are exact.
            let cost = expected.recompute_cost(&assignment).ok();
            assert_eq!(float.recompute_cost(&assignment).ok(), cost, "{assignment:?}");
            assert_eq!(
                integer.recompute_cost(&assignment).ok(),
                cost.map(|cost| (cost * 1e6) as i64),
                "{assignment:?}"
            );
        }
    }
}

/// Returns a file with every `from` replaced by `to`, of the same length.
fn patched(file: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    assert_eq!(from.len(), to.len());
    let mut patched = file.to_vec();
    let places: Vec<usize> = (0..=file.len() - from.len())
        .filter(|&place| file[place..].starts_with(from))
        .collect();
    assert!(!places.is_empty(), "the file does not have {from:x?}");
    for place in places {
        patched[place..place + to.len()].copy_from_slice(to);
    }
    patched
}

fn position(file: &[u8], bytes: &[u8]) -> usize {
    (file.windows(bytes.len()).position(|window| window == bytes)).expect("the file has these bytes")
}

/// The datatype messages of a double, up to the used bits, and of integers.
const F64_TYPE: &[u8] = b"\x11\x20\x3f\0\x08\0\0\0\0\0\x40\0";
const U64_TYPE: &[u8] = b"\x10\x00\x00\0\x08\0\0\0\0\0\x40\0";
const I64_TYPE: &[u8] = b"\x10\x08\x00\0\x08\0\0\0\0\0\x40\0";

#[test]
fn integer_values_are_read_as_numbers() {
    let values = |file: &[u8]| -> Vec<f64> {
        let functions = Arrays::read(file).unwrap().functions;
        functions.into_iter().flat_map(|functions| functions.values).collect()
    };
    let floats = values(FIXTURE);
    let as_i64 = values(&patched(FIXTURE, F64_TYPE, I64_TYPE));
    let as_u64 = values(&patched(FIXTURE, F64_TYPE, U64_TYPE));
    for ((float, signed), unsigned) in floats.into_iter().zip(as_i64).zip(as_u64) {
        assert_eq!(signed, float.to_bits() as i64 as f64);
        assert_eq!(unsigned, float.to_bits() as f64);
    }
}

#[test]
fn unsupported_parts_of_hdf5_are_named() {
    let old: [(&str, &[u8], &[u8]); 13] = [
        ("superblock version 1", b"\x89HDF\r\n\x1a\n\0", b"\x89HDF\r\n\x1a\n\x01"),
        ("not 8 bytes long", b"\0\x08\x08\0\x04", b"\0\x04\x08\0\x04"),
        (
            "compact data",
            b"\x08\0\x18\0\0\0\0\0\x03\x01",
            b"\x08\0\x18\0\0\0\0\0\x03\0",
        ),
        (
            "chunked data",
            b"\x08\0\x18\0\0\0\0\0\x03\x01",
            b"\x08\0\x18\0\0\0\0\0\x03\x02",
        ),
        (
            "virtual datasets",
            b"\x08\0\x18\0\0\0\0\0\x03\x01",
            b"\x08\0\x18\0\0\0\0\0\x03\x03",
        ),
        (
            "data layout version 2",
            b"\x08\0\x18\0\0\0\0\0\x03\x01",
            b"\x08\0\x18\0\0\0\0\0\x02\x01",
        ),
        // The fill value becomes another message.
        ("filtered data", b"\x05\0\x08\0\x01", b"\x0b\0\x08\0\x01"),
        ("external files", b"\x05\0\x08\0\x01", b"\x07\0\x08\0\x01"),
        ("shared header messages", b"\x05\0\x08\0\x01", b"\x05\0\x08\0\x03"),
        // The lowest bit is the byte order.
        ("little-endian", F64_TYPE, b"\x11\x21\x3f\0\x08\0\0\0\0\0\x40\0"),
        ("little-endian", U64_TYPE, b"\x10\x01\0\0\x08\0\0\0\0\0\x40\0"),
        ("not unsigned", U64_TYPE, I64_TYPE),
        ("not numbers", F64_TYPE, b"\x13\x20\x3f\0\x08\0\0\0\0\0\x40\0"),
    ];
    let latest: [(&str, &[u8], &[u8]); 2] = [
        (
            "dense link storage",
            b"\0\0\xff\xff\xff\xff\xff\xff\xff\xff",
            b"\0\0\x30\0\0\0\0\0\0\0",
        ),
        // The name's length becomes the type of the link.
        ("soft or external links", b"\x01\0\x02gm", b"\x01\x08\x01gm"),
    ];
    let old = old.map(|(feature, from, to)| (feature, patched(FIXTURE, from, to)));
    let latest = latest.map(|(feature, from, to)| (feature, patched(LATEST_FIXTURE, from, to)));

    let mut user_block = FIXTURE.to_vec();
    user_block[24] = 1;
    // Each entry of a symbol node has two addresses, then the type of its cache.
    let mut soft_link = FIXTURE.to_vec();
    soft_link[position(FIXTURE, b"SNOD") + 24] = 2;
    let others = [
        ("a user block", user_block),
        ("a user block", [&[0; 1024], FIXTURE].concat()),
        ("soft links", soft_link),
    ];

    for (expected, file) in old.into_iter().chain(latest).chain(others) {
        match read::<f64>(&file).unwrap_err().kind {
            ReadErrorKind::UnsupportedHdf5Feature { feature } => assert!(feature.contains(expected), "{feature}"),
            kind => panic!("{expected}: {kind:?}"),
        }
    }
}

fn assert_damaged(file: &[u8], reason: &str) {
    match read::<f64>(file).unwrap_err().kind {
        ReadErrorKind::Layout { message } => assert!(message.contains(reason), "{message}"),
        kind => panic!("{reason}: {kind:?}"),
    }
}

#[test]
fn a_file_that_is_not_hdf5_is_refused() {
    assert_damaged(b"", "not HDF5");
    assert_damaged(b"MARKOV\n1\n2\n", "not HDF5");
}

#[test]
fn a_file_cut_short_is_refused() {
    for (file, length_field) in LENGTH_FIELDS {
        for length in 0..file.len() {
            assert!(read::<i64>(&file[..length]).is_err(), "{length} bytes");
        }
        // The file can also claim that nothing is missing.
        for length in length_field + 8..file.len() {
            let mut cut = file[..length].to_vec();
            cut[length_field..length_field + 8].copy_from_slice(&(length as u64).to_le_bytes());
            let _ = read::<i64>(&cut);
        }
    }
}

#[test]
fn addresses_that_lead_astray_are_refused() {
    // The first child of a B-tree node follows its header and a key.
    let tree = position(FIXTURE, b"TREE");
    let with_child = |address: usize| {
        let mut file = FIXTURE.to_vec();
        file[tree + 32..tree + 40].copy_from_slice(&(address as u64).to_le_bytes());
        file
    };
    assert_damaged(&with_child(tree), "form a loop");
    assert_damaged(&with_child(FIXTURE.len()), "points outside");
    assert_damaged(&with_child(usize::MAX), "points outside");
    assert_damaged(&with_child(0), "no SNOD");

    // Two header blocks that continue in each other's place.
    let message = position(LATEST_FIXTURE, b"\x10\x10\0\0");
    let mut looped = LATEST_FIXTURE.to_vec();
    let target = u64::from_le_bytes(looped[message + 4..message + 12].try_into().unwrap()) as usize;
    let inner = target + position(&LATEST_FIXTURE[target..], b"\x10\x10\0\0");
    looped.copy_within(message + 4..message + 20, inner + 4);
    assert_damaged(&looped, "form a loop");
}

#[test]
fn integer_targets_round_to_the_scale() {
    let model = unary(&[0.1234567, -2.5, INF]);
    assert_eq!(first_node(&converted::<f64>(&model)), [0.1234567, -2.5, INF]);
    assert_eq!(first_node(&converted::<i64>(&model)), [123_457, -2_500_000, i64::MAX]);
    assert_eq!(first_node(&converted::<i128>(&model)), [123_457, -2_500_000, i128::MAX]);

    let coarse = instance::<i64>(&model, Some(1)).unwrap();
    assert_eq!(coarse.digits(), 1);
    assert_eq!(first_node(&coarse), [1, -25, i64::MAX]);
    assert_eq!(
        instance::<i64>(&model, Some(19)).unwrap_err().kind,
        ReadErrorKind::Build(BuildError::Digits(19))
    );
}

#[test]
fn a_header_may_leave_out_the_value_type() {
    let mut model = two_factors();
    model.header.pop();
    assert_eq!(converted::<i64>(&model).nodes().len(), 2);
}

#[test]
fn a_model_without_factors_costs_nothing() {
    let model = Arrays {
        header: vec![2, 0, 1, 0, 1, 16000, 0, 1],
        states: vec![2],
        factors: vec![],
        functions: vec![],
    };
    assert_eq!(first_node(&converted::<i64>(&model)), [0, 0]);
}

#[test]
fn a_factor_of_three_variables_is_not_pairwise() {
    let model = Arrays {
        header: vec![2, 0, 3, 1, 1, 16000, 1, 1],
        states: vec![2, 2, 2],
        factors: vec![0, 0, 3, 0, 1, 2],
        functions: vec![functions(16000, &[3, 2, 2, 2], &[0.0; 8])],
    };
    assert_eq!(error::<i64>(&model), ReadErrorKind::NonPairwise { arity: 3 });
}

#[test]
fn an_unsupported_function_type_is_named() {
    // A Potts function on any number of variables.
    let model = closed_form(16007, [2, 3], &[0.0, 1.0]);
    assert_eq!(
        error::<i64>(&model),
        ReadErrorKind::UnsupportedFunctionType { id: 16007 }
    );
}

#[test]
fn an_energy_without_a_cost_is_refused() {
    let invalid = |token: &str| ReadErrorKind::InvalidCost { token: token.into() };
    assert_eq!(error::<i64>(&unary(&[0.0, f64::NAN])), invalid("NaN"));
    assert_eq!(error::<i64>(&unary(&[0.0, -INF])), invalid("-inf"));

    let out_of_range = ReadErrorKind::CostOutOfRange {
        token: "10000000000000".into(),
    };
    let large = unary(&[1e13]);
    assert_eq!(error::<i64>(&large), out_of_range);
    assert_eq!(first_node(&converted::<i128>(&large)), [10_i128.pow(19)]);

    // The parameters are finite, so the file does not forbid any pair.
    let overflow = closed_form(16004, [2, 4], &[1e308]);
    assert!(matches!(error::<f64>(&overflow), ReadErrorKind::CostOutOfRange { .. }));
}

#[test]
fn counts_and_indices_must_agree() {
    let cases: [(&str, Arrays); 13] = [
        (
            "version 1.0",
            Arrays {
                header: vec![1, 0, 2, 2, 1, 16000, 2, 1],
                ..two_factors()
            },
        ),
        (
            "'header' ends too early",
            Arrays {
                header: vec![2, 0, 2, 2, u64::MAX, 16000, 2, 1],
                ..two_factors()
            },
        ),
        (
            "type 16000 twice",
            Arrays {
                header: vec![2, 0, 2, 2, 2, 16000, 2, 16000, 2, 1],
                ..two_factors()
            },
        ),
        (
            "numbers after its function types",
            Arrays {
                header: vec![2, 0, 2, 2, 1, 16000, 2, 1, 1],
                ..two_factors()
            },
        ),
        (
            "counts 3 variables",
            Arrays {
                header: vec![2, 0, 3, 2, 1, 16000, 2, 1],
                ..two_factors()
            },
        ),
        (
            "'factors' ends too early",
            Arrays {
                header: vec![2, 0, 2, u64::MAX, 1, 16000, 2, 1],
                ..two_factors()
            },
        ),
        (
            "more than the 1 factors",
            Arrays {
                header: vec![2, 0, 2, 1, 1, 16000, 2, 1],
                ..two_factors()
            },
        ),
        (
            "'indices' ends too early",
            Arrays {
                header: vec![2, 0, 2, 2, 1, 16000, u64::MAX, 1],
                ..two_factors()
            },
        ),
        (
            "more than its 1 functions",
            Arrays {
                header: vec![2, 0, 2, 2, 1, 16000, 1, 1],
                ..two_factors()
            },
        ),
        (
            "'values' ends too early",
            Arrays {
                functions: vec![functions(16000, &[1, 2, 2, u64::MAX, u64::MAX], &[0.0; 8])],
                ..two_factors()
            },
        ),
        (
            "uses function 2 of type 0",
            Arrays {
                factors: vec![0, 0, 1, 0, 2, 0, 2, 0, 1],
                ..two_factors()
            },
        ),
        (
            "a variable that the file does not have",
            Arrays {
                factors: vec![0, 0, 1, 0, 1, 0, 2, 0, 2],
                ..two_factors()
            },
        ),
        (
            "sizes [3, 2] but its function has [2, 3]",
            Arrays {
                factors: vec![0, 0, 1, 0, 1, 0, 2, 1, 0],
                ..two_factors()
            },
        ),
    ];
    for (reason, model) in cases {
        assert_layout_error(&model, reason);
    }
}

#[test]
fn a_factor_on_the_same_variable_twice_is_refused() {
    let mut model = closed_form(16006, [2, 2], &[0.0, 1.0]);
    model.factors = vec![0, 0, 2, 1, 1];
    assert!(matches!(
        error::<i64>(&model),
        ReadErrorKind::Build(BuildError::SelfEdge(_))
    ));
}

#[test]
fn a_declared_size_beyond_the_limit_is_refused() {
    let domain = Arrays {
        header: vec![2, 0, 1, 0, 0, 1],
        states: vec![(1 << 24) + 1],
        factors: vec![],
        functions: vec![],
    };
    assert_layout_error(&domain, "costs are more than");
    let table = closed_form(16006, [4096, 4097], &[0.0, 1.0]);
    assert_layout_error(&table, "costs are more than");
}

#[test]
fn declared_sizes_beyond_the_limit_together_are_refused() {
    let domains = |states: Vec<u64>| Arrays {
        header: vec![2, 0, states.len() as u64, 0, 0, 1],
        states,
        factors: vec![],
        functions: vec![],
    };
    assert_layout_error(&domains(vec![1 << 24; 17]), "costs together");
    assert_layout_error(&domains(vec![u64::MAX, u64::MAX]), "costs together");

    // Each table is within the limit for one.
    let mut tables = closed_form(16006, [4096, 4096], &[]);
    tables.header[6] = 16;
    tables.functions = vec![functions(16006, &[4096; 32], &[1.0; 32])];
    assert_layout_error(&tables, "costs together");
}

#[test]
fn a_missing_function_group_is_refused() {
    let model = Arrays {
        functions: vec![],
        ..two_factors()
    };
    assert_layout_error(&model, "no group 'function-id-16000'");
}
