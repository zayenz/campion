//! The hand-written readers of `.fvecs`, `.bvecs` and `.fbin` files and the writer of
//! `.fvecs`, whose layouts the [parent module](super#vector-files) describes.

use std::cmp::Ordering;
use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::io;
use std::num::NonZeroUsize;

use crate::points::{Points, PointsView};

/// The bytes of an `i32` or an `f32`.
const WORD: usize = 4;

/// Reads an `.fvecs` file, or at most its first `rows` vectors.
///
/// `input` holds the file's bytes, already decompressed. With `rows`, the reader stops
/// after that many vectors and does not look at the rest of the file.
pub fn read_fvecs(input: &[u8], rows: Option<NonZeroUsize>) -> Result<Points<f32>, VectorsError> {
    read_vecs(input, rows, WORD, |bytes| {
        f32::from_le_bytes(bytes.try_into().expect("a component has four bytes"))
    })
}

/// Reads a `.bvecs` file, or at most its first `rows` vectors, as [`read_fvecs`] does.
pub fn read_bvecs(input: &[u8], rows: Option<NonZeroUsize>) -> Result<Points<f32>, VectorsError> {
    read_vecs(input, rows, 1, |bytes| f32::from(bytes[0]))
}

/// Reads an `.fbin` file, or at most its first `rows` vectors.
///
/// `input` holds the file's bytes, already decompressed. Its length must be what the
/// header gives, even when `rows` asks for fewer vectors than the file holds.
pub fn read_fbin(input: &[u8], rows: Option<NonZeroUsize>) -> Result<Points<f32>, VectorsError> {
    let file_error = |kind| VectorsError { vector: None, kind };
    let (count, rest) = read_i32(input).ok_or(file_error(VectorsErrorKind::Truncated))?;
    let (declared, body) = read_i32(rest).ok_or(file_error(VectorsErrorKind::Truncated))?;
    let count = usize::try_from(count).map_err(|_| file_error(VectorsErrorKind::NegativeCount { count }))?;
    if count == 0 {
        return Err(file_error(VectorsErrorKind::Empty));
    }
    let dimension = positive_dimension(declared).map_err(file_error)?;
    // A size beyond `usize` cannot be in memory, so such a file ends early.
    let body_bytes = dimension.checked_mul(WORD).and_then(|row| count.checked_mul(row));
    let Some(body_bytes) = body_bytes else {
        return Err(file_error(VectorsErrorKind::Truncated));
    };
    let row_bytes = dimension * WORD;
    match body.len().cmp(&body_bytes) {
        Ordering::Less => {
            return Err(VectorsError {
                vector: Some(body.len() / row_bytes),
                kind: VectorsErrorKind::Truncated,
            });
        }
        Ordering::Greater => return Err(file_error(VectorsErrorKind::TrailingBytes)),
        Ordering::Equal => {}
    }
    let read_count = rows.map_or(count, |rows| rows.get().min(count));
    let mut coordinates = Vec::with_capacity(read_count * dimension);
    for (vector, row) in body.chunks_exact(row_bytes).take(read_count).enumerate() {
        push_components(&mut coordinates, vector, row, WORD, |bytes| {
            f32::from_le_bytes(bytes.try_into().expect("a component has four bytes"))
        })?;
    }
    Ok(Points::new(coordinates, read_count, dimension).expect("every vector has the header's finite components"))
}

/// Writes the points as an `.fvecs` file.
pub fn write_fvecs(points: PointsView<'_, f32>, out: &mut impl io::Write) -> io::Result<()> {
    let dimension = i32::try_from(points.dimension())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "the dimension does not fit an i32"))?;
    for index in 0..points.point_count() {
        out.write_all(&dimension.to_le_bytes())?;
        for component in points.point(index) {
            out.write_all(&component.to_le_bytes())?;
        }
    }
    Ok(())
}

/// The reason a vector file could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VectorsError {
    /// The vector at fault, counted from zero. It is `None` for a problem with the file
    /// as a whole, such as its header.
    pub vector: Option<usize>,
    /// What went wrong.
    pub kind: VectorsErrorKind,
}

/// What went wrong while reading a vector file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VectorsErrorKind {
    /// The file ends inside a header or a vector.
    Truncated,
    /// An `.fbin` file has bytes after the vectors that its header counts.
    TrailingBytes,
    /// The file holds no vector.
    Empty,
    /// An `.fbin` header counts fewer than zero vectors.
    NegativeCount { count: i32 },
    /// The first vector, or an `.fbin` header, gives a dimension below one.
    InvalidDimension { dimension: i32 },
    /// A vector has dimension `actual` rather than the first vector's `expected`.
    DimensionChanged { expected: usize, actual: i32 },
    /// The component on `axis` is NaN or infinite.
    NonFinite { axis: usize },
}

impl Display for VectorsError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        if let Some(vector) = self.vector {
            write!(formatter, "vector {vector}: ")?;
        }
        write!(formatter, "{}", self.kind)
    }
}

impl Display for VectorsErrorKind {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => write!(formatter, "the file ends early"),
            Self::TrailingBytes => write!(formatter, "the file goes on after the vectors its header counts"),
            Self::Empty => write!(formatter, "the file holds no vector"),
            Self::NegativeCount { count } => write!(formatter, "the header counts {count} vectors"),
            Self::InvalidDimension { dimension } => write!(formatter, "the dimension {dimension} is below one"),
            Self::DimensionChanged { expected, actual } => write!(
                formatter,
                "the vector has dimension {actual}, but the first vector has {expected}"
            ),
            Self::NonFinite { axis } => write!(formatter, "the component on axis {axis} is not finite"),
        }
    }
}

impl Error for VectorsError {}

/// Reads vectors that each start with their `i32` dimension, then hold that many
/// components of `component_bytes` bytes, which `component` converts.
fn read_vecs(
    input: &[u8],
    rows: Option<NonZeroUsize>,
    component_bytes: usize,
    component: impl Fn(&[u8]) -> f32,
) -> Result<Points<f32>, VectorsError> {
    let mut coordinates = Vec::new();
    let mut dimension = None;
    let mut vector = 0;
    let mut rest = input;
    while !rest.is_empty() && rows.is_none_or(|rows| vector < rows.get()) {
        let error = |kind| VectorsError {
            vector: Some(vector),
            kind,
        };
        let (declared, tail) = read_i32(rest).ok_or(error(VectorsErrorKind::Truncated))?;
        let expected = match dimension {
            None => {
                let first = positive_dimension(declared).map_err(error)?;
                // Reserve for the vectors that the file can hold.
                let vector_bytes = first.saturating_mul(component_bytes).saturating_add(WORD);
                let capacity = rows
                    .map_or(usize::MAX, NonZeroUsize::get)
                    .min(input.len() / vector_bytes);
                coordinates.reserve(capacity * first);
                dimension = Some(first);
                first
            }
            Some(expected) if usize::try_from(declared) == Ok(expected) => expected,
            Some(expected) => {
                return Err(error(VectorsErrorKind::DimensionChanged {
                    expected,
                    actual: declared,
                }));
            }
        };
        // A size beyond `usize` cannot be in memory, so such a file ends early.
        let body = expected.checked_mul(component_bytes);
        let (body, tail) = body
            .and_then(|bytes| tail.split_at_checked(bytes))
            .ok_or(error(VectorsErrorKind::Truncated))?;
        push_components(&mut coordinates, vector, body, component_bytes, &component)?;
        vector += 1;
        rest = tail;
    }
    let Some(dimension) = dimension else {
        return Err(VectorsError {
            vector: None,
            kind: VectorsErrorKind::Empty,
        });
    };
    Ok(Points::new(coordinates, vector, dimension).expect("every vector has the first one's finite components"))
}

/// Converts the components of `vector` in `body` and appends them to `coordinates`.
fn push_components(
    coordinates: &mut Vec<f32>,
    vector: usize,
    body: &[u8],
    component_bytes: usize,
    component: impl Fn(&[u8]) -> f32,
) -> Result<(), VectorsError> {
    for (axis, bytes) in body.chunks_exact(component_bytes).enumerate() {
        let value = component(bytes);
        if !value.is_finite() {
            return Err(VectorsError {
                vector: Some(vector),
                kind: VectorsErrorKind::NonFinite { axis },
            });
        }
        coordinates.push(value);
    }
    Ok(())
}

/// Splits a little-endian `i32` off the front of `input`, or returns `None` if it is too
/// short.
fn read_i32(input: &[u8]) -> Option<(i32, &[u8])> {
    let (word, rest) = input.split_first_chunk::<WORD>()?;
    Some((i32::from_le_bytes(*word), rest))
}

/// Returns `declared` as a dimension if it is at least one.
fn positive_dimension(declared: i32) -> Result<usize, VectorsErrorKind> {
    match usize::try_from(declared) {
        Ok(dimension) if dimension > 0 => Ok(dimension),
        _ => Err(VectorsErrorKind::InvalidDimension { dimension: declared }),
    }
}
