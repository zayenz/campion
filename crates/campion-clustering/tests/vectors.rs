//! The `.fvecs`, `.bvecs` and `.fbin` readers and the `.fvecs` writer, on the two-pairs
//! fixtures: two pairs of points, one around (0, 0.5) and one around (10, 10.5).

use std::num::NonZeroUsize;

use campion_clustering::Points;
use campion_clustering::formats::{VectorsError, VectorsErrorKind, read_bvecs, read_fbin, read_fvecs, write_fvecs};
use campion_clustering::generators::{GaussianMixture, gaussian_mixture};

const TWO_PAIRS_FVECS: &[u8] = include_bytes!("fixtures/two-pairs.fvecs");
const TWO_PAIRS_BVECS: &[u8] = include_bytes!("fixtures/two-pairs.bvecs");
const TWO_PAIRS_FBIN: &[u8] = include_bytes!("fixtures/two-pairs.fbin");

type Reader = fn(&[u8], Option<NonZeroUsize>) -> Result<Points<f32>, VectorsError>;

const READERS: [(&str, Reader, &[u8]); 3] = [
    ("fvecs", read_fvecs, TWO_PAIRS_FVECS),
    ("bvecs", read_bvecs, TWO_PAIRS_BVECS),
    ("fbin", read_fbin, TWO_PAIRS_FBIN),
];

fn two_pairs() -> Points<f32> {
    Points::new(vec![0.0, 0.0, 0.0, 1.0, 10.0, 10.0, 10.0, 11.0], 4, 2).unwrap()
}

fn rows(count: usize) -> Option<NonZeroUsize> {
    NonZeroUsize::new(count)
}

fn error(vector: Option<usize>, kind: VectorsErrorKind) -> VectorsError {
    VectorsError { vector, kind }
}

/// An `.fvecs` file of `vectors`, each written with its own length as its dimension.
fn fvecs(vectors: &[&[f32]]) -> Vec<u8> {
    let mut file = Vec::new();
    for vector in vectors {
        file.extend_from_slice(&i32::try_from(vector.len()).unwrap().to_le_bytes());
        for component in *vector {
            file.extend_from_slice(&component.to_le_bytes());
        }
    }
    file
}

/// An `.fbin` file with header `count` and `dimension`, then `components`.
fn fbin(count: i32, dimension: i32, components: &[f32]) -> Vec<u8> {
    let mut file = [count.to_le_bytes(), dimension.to_le_bytes()].concat();
    for component in components {
        file.extend_from_slice(&component.to_le_bytes());
    }
    file
}

#[test]
fn each_fixture_reads_to_the_two_pairs() {
    for (name, read, file) in READERS {
        assert_eq!(read(file, None), Ok(two_pairs()), "{name}");
    }
}

#[test]
fn rows_reads_only_the_first_vectors() {
    let first_three = Points::new(vec![0.0, 0.0, 0.0, 1.0, 10.0, 10.0], 3, 2).unwrap();
    for (name, read, file) in READERS {
        assert_eq!(read(file, rows(3)), Ok(first_three.clone()), "{name}");
        assert_eq!(read(file, rows(9)), Ok(two_pairs()), "{name}");
    }
}

#[test]
fn rows_stops_before_a_damaged_tail() {
    let file = fvecs(&[&[1.0, 2.0], &[3.0]]);
    assert_eq!(
        read_fvecs(&file, rows(1)),
        Ok(Points::new(vec![1.0, 2.0], 1, 2).unwrap())
    );
}

#[test]
fn a_truncated_file_is_refused_at_its_last_vector() {
    for (name, read, file) in READERS {
        let truncated = &file[..file.len() - 1];
        assert_eq!(
            read(truncated, None),
            Err(error(Some(3), VectorsErrorKind::Truncated)),
            "{name}"
        );
    }
    assert_eq!(
        read_fvecs(&[2, 0], None),
        Err(error(Some(0), VectorsErrorKind::Truncated))
    );
    assert_eq!(
        read_fbin(&[4, 0, 0, 0], None),
        Err(error(None, VectorsErrorKind::Truncated))
    );
}

#[test]
fn a_dimension_that_changes_between_vectors_is_refused() {
    let file = fvecs(&[&[1.0, 2.0], &[3.0, 4.0], &[5.0, 6.0, 7.0]]);
    assert_eq!(
        read_fvecs(&file, None),
        Err(error(
            Some(2),
            VectorsErrorKind::DimensionChanged { expected: 2, actual: 3 }
        ))
    );

    let mut file = TWO_PAIRS_BVECS.to_vec();
    file[6..10].copy_from_slice(&(-1_i32).to_le_bytes());
    assert_eq!(
        read_bvecs(&file, None),
        Err(error(
            Some(1),
            VectorsErrorKind::DimensionChanged {
                expected: 2,
                actual: -1
            }
        ))
    );
}

#[test]
fn an_fbin_file_longer_than_its_header_says_is_refused() {
    // One dimension for every vector, so the analogue of a changed dimension is a body
    // that does not match the header.
    let file = fbin(2, 2, &[1.0, 2.0, 3.0, 4.0, 5.0]);
    assert_eq!(
        read_fbin(&file, None),
        Err(error(None, VectorsErrorKind::TrailingBytes))
    );
    assert_eq!(
        read_fbin(&file, rows(1)),
        Err(error(None, VectorsErrorKind::TrailingBytes))
    );
}

#[test]
fn a_non_finite_component_is_refused() {
    for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let file = fvecs(&[&[1.0, 2.0], &[3.0, value]]);
        assert_eq!(
            read_fvecs(&file, None),
            Err(error(Some(1), VectorsErrorKind::NonFinite { axis: 1 })),
            "{value}"
        );
        let file = fbin(2, 2, &[1.0, value, 3.0, 4.0]);
        assert_eq!(
            read_fbin(&file, None),
            Err(error(Some(0), VectorsErrorKind::NonFinite { axis: 1 })),
            "{value}"
        );
    }
}

#[test]
fn headers_without_a_vector_or_a_dimension_are_refused() {
    assert_eq!(read_fvecs(&[], None), Err(error(None, VectorsErrorKind::Empty)));
    assert_eq!(read_bvecs(&[], None), Err(error(None, VectorsErrorKind::Empty)));
    assert_eq!(
        read_fbin(&fbin(0, 2, &[]), None),
        Err(error(None, VectorsErrorKind::Empty))
    );
    assert_eq!(
        read_fbin(&fbin(-1, 2, &[]), None),
        Err(error(None, VectorsErrorKind::NegativeCount { count: -1 }))
    );
    assert_eq!(
        read_fbin(&fbin(1, 0, &[]), None),
        Err(error(None, VectorsErrorKind::InvalidDimension { dimension: 0 }))
    );
    assert_eq!(
        read_fvecs(&fvecs(&[&[]]), None),
        Err(error(Some(0), VectorsErrorKind::InvalidDimension { dimension: 0 }))
    );
}

#[test]
fn fvecs_round_trips_through_the_writer() {
    let mut written = Vec::new();
    write_fvecs(two_pairs().view(), &mut written).unwrap();
    assert_eq!(written, TWO_PAIRS_FVECS);

    let mixture = GaussianMixture {
        points: 200,
        dimension: 3,
        clusters: 4,
        centre_range: 1000.0,
        deviation: 3.5,
        seed: 11,
    };
    let points = gaussian_mixture::<f32>(&mixture).unwrap();
    let mut written = Vec::new();
    write_fvecs(points.view(), &mut written).unwrap();
    assert_eq!(read_fvecs(&written, None), Ok(points));
}
