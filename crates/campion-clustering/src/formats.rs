//! Files of points, of labels and of p-median problems, behind the `formats` feature,
//! which is on by default.
//!
//! A points file holds one point per line, its coordinates separated by spaces or tabs,
//! as Fränti's clustering benchmark files do (<https://cs.uef.fi/sipu/datasets/>).
//! `formats/points.iris` in the crate is the reader spec for its layout. Reading gives
//! `f64` points, and writing then reading gives back the same values:
//!
//! ```
//! use campion_clustering::Points;
//! use campion_clustering::formats::{read_labels, read_points, write_labels, write_points};
//!
//! let points = read_points(b"0 0\n0 1\n   10\t10\n10 11\n")?;
//! assert_eq!(points, Points::new(vec![0.0, 0.0, 0.0, 1.0, 10.0, 10.0, 10.0, 11.0], 4, 2)?);
//!
//! let mut written = Vec::new();
//! write_points(points.view(), &mut written)?;
//! assert_eq!(written, b"0 0\n0 1\n10 10\n10 11\n");
//!
//! let mut labels = Vec::new();
//! write_labels(&[0, 0, 1, 1], &mut labels)?;
//! assert_eq!(labels, b"0\n0\n1\n1\n");
//! assert_eq!(read_labels(&labels)?, [0, 0, 1, 1]);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Points
//!
//! Blank lines may appear anywhere and are skipped. A coordinate is an integer or a
//! decimal number, with an optional exponent, and must be finite. Every point has as
//! many coordinates as the first, and a file holds at least one point.
//!
//! The writer gives each coordinate as the shortest decimal text that reads back as
//! the same `f64`. An `f32` coordinate is written as its exact `f64` value, so it reads
//! back as that value.
//!
//! # Vector files
//!
//! [`read_fvecs`], [`read_bvecs`] and [`read_fbin`] read the binary vector files of
//! nearest-neighbour benchmarks as `f32` points, optionally only their first rows, and
//! [`write_fvecs`] writes `.fvecs`. Iris reads text only, so these are written by hand:
//!
//! - `.fvecs`, from TEXMEX (<http://corpus-texmex.irisa.fr/>): each vector is a
//!   little-endian `i32` dimension, then that many little-endian `f32` components.
//! - `.bvecs`, from TEXMEX: the same with `u8` components, which read as their `f32`
//!   values.
//! - `.fbin`, from big-ann-benchmarks (<https://big-ann-benchmarks.com/>): a
//!   little-endian `i32` vector count and `i32` dimension, then the vectors'
//!   little-endian `f32` components, row by row.
//!
//! Every vector has the first one's dimension, of at least one, every component is
//! finite, and a file holds at least one vector. A [`VectorsError`] has the vector at
//! fault, counted from zero.
//!
//! ```
//! use std::num::NonZeroUsize;
//!
//! use campion_clustering::Points;
//! use campion_clustering::formats::{read_fvecs, write_fvecs};
//!
//! let points = Points::new(vec![0.0_f32, 0.0, 0.0, 1.0, 10.0, 10.0], 3, 2)?;
//! let mut file = Vec::new();
//! write_fvecs(points.view(), &mut file)?;
//! assert_eq!(read_fvecs(&file, None)?, points);
//!
//! let first_two = read_fvecs(&file, NonZeroUsize::new(2))?;
//! assert_eq!(first_two, Points::new(vec![0.0, 0.0, 0.0, 1.0], 2, 2)?);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # p-median files
//!
//! [`read_pmed`] reads the p-median files of Beasley's OR-Library
//! (<http://people.brunel.ac.uk/~mastjjb/jeb/orlib/pmedinfo.html>), pmed1 to pmed40.
//! `formats/pmed.iris` in the crate is the reader spec for their layout. A file gives an
//! undirected graph: a line with the node count n, the edge count and p, the number of
//! medians, then one line per edge with its two ends, counted from one, and its weight,
//! an integer of at least zero. An edge that appears again, in either direction, takes
//! its last weight, as the library's description asks.
//!
//! The objects are the nodes, node 1 being object 0, and their dissimilarities are the
//! shortest distances in the graph, which `campion-path-search`'s Floyd-Warshall
//! computes. These are a metric, so the matrix is declared one. Every pair of nodes
//! must be joined by a path, and p must be at most n. [`write_pmed`] writes a matrix as
//! the complete graph whose edge weights are its entries.
//!
//! ```
//! use campion_clustering::formats::read_pmed;
//!
//! // A path 1 – 2 – 3, whose edge 1 – 2 is repeated with a new weight.
//! let pmed = read_pmed(b" 3 3 1\n 1 2 1\n 2 3 4\n 2 1 2\n")?;
//! assert_eq!(pmed.medians, 1);
//! assert_eq!(pmed.dissimilarity.dissimilarity(0, 2), 6);
//! assert!(pmed.dissimilarity.is_metric());
//! # Ok::<(), campion_clustering::formats::PmedError>(())
//! ```
//!
//! # Labels
//!
//! A clustering file holds one label per line, the cluster of each point in order,
//! counted from zero. `formats/labels.iris` in the crate is the reader spec for its
//! layout. Blank lines may appear anywhere and are skipped, and a file without labels
//! reads as none.
//!
//! # Errors
//!
//! A [`ReadError`] of a points or clustering file, and a [`PmedError::Layout`] of a
//! p-median file, has the line at fault, counted from one in the file, blank lines
//! included.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::io;

use gecode_iris::{Failure, Params, iris};

use crate::points::{Coordinate, Points, PointsView};

mod pmed;
mod vectors;

pub use pmed::{Pmed, PmedError, read_pmed, write_pmed};
pub use vectors::{VectorsError, VectorsErrorKind, read_bvecs, read_fbin, read_fvecs, write_fvecs};

/// The name Iris gives a points file in its messages.
const POINTS_ORIGIN: &str = "campion-points";

/// The name Iris gives a clustering file in its messages.
const LABELS_ORIGIN: &str = "campion-labels";

/// The bytes that separate tokens in Iris.
const SEPARATORS: [char; 6] = [' ', '\t', '\n', '\r', '\x0b', '\x0c'];

/// Reads a points file, as the [module documentation](self) describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read_points(input: &[u8]) -> Result<Points<f64>, ReadError> {
    let spec = iris!(file = "formats/points.iris");
    let data = spec.read(input, POINTS_ORIGIN, &Params::new()).map_err(layout_error)?;
    let rows = data
        .value("coordinates", &[])
        .expect("the spec defines a row of coordinates per point");
    let Some(first) = rows.rows().next() else {
        return Err(ReadError {
            line: None,
            kind: ReadErrorKind::Empty,
        });
    };
    let dimension = first.len();
    let mut coordinates = Vec::with_capacity(rows.len() * dimension);
    for (point, row) in rows.rows().enumerate() {
        let row = row.as_floats().expect("the spec reads coordinates as floats");
        if row.len() != dimension {
            return Err(ReadError {
                line: point_line(input, point),
                kind: ReadErrorKind::RaggedRow {
                    expected: dimension,
                    actual: row.len(),
                },
            });
        }
        coordinates.extend_from_slice(row);
    }
    let points = Points::new(coordinates, rows.len(), dimension);
    Ok(points.expect("Iris reads only finite floats, and every row has the first row's length of at least one"))
}

/// Writes one line per point, with its coordinates separated by single spaces.
pub fn write_points<T: Coordinate>(points: PointsView<'_, T>, out: &mut impl io::Write) -> io::Result<()> {
    for index in 0..points.point_count() {
        let (first, rest) = points
            .point(index)
            .split_first()
            .expect("a point has at least one coordinate");
        write!(out, "{}", first.to_f64())?;
        for coordinate in rest {
            write!(out, " {}", coordinate.to_f64())?;
        }
        writeln!(out)?;
    }
    Ok(())
}

/// Writes one label per line.
pub fn write_labels(labels: &[usize], out: &mut impl io::Write) -> io::Result<()> {
    for label in labels {
        writeln!(out, "{label}")?;
    }
    Ok(())
}

/// Reads a clustering file, as the [module documentation](self#labels) describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read_labels(input: &[u8]) -> Result<Vec<usize>, ReadError> {
    let spec = iris!(file = "formats/labels.iris");
    let data = spec.read(input, LABELS_ORIGIN, &Params::new()).map_err(layout_error)?;
    // A file without labels may leave the spec's array undefined.
    let labels = data.ints("label", &[]).unwrap_or_default();
    Ok(labels.iter().map(|&label| label as usize).collect())
}

/// The reason a points or clustering file could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadError {
    /// The line of the file, counted from one. It is `None` for a problem with the file
    /// as a whole.
    pub line: Option<usize>,
    /// What went wrong.
    pub kind: ReadErrorKind,
}

/// What went wrong while reading a points or clustering file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadErrorKind {
    /// The file does not have the layout of the format, for example because a field is
    /// not a finite number.
    Layout { message: String },
    /// The file holds no point.
    Empty,
    /// A point has `actual` coordinates rather than the first point's `expected`.
    RaggedRow { expected: usize, actual: usize },
}

impl Display for ReadError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        if let Some(line) = self.line {
            write!(formatter, "line {line}: ")?;
        }
        write!(formatter, "{}", self.kind)
    }
}

impl Display for ReadErrorKind {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Layout { message } => write!(formatter, "{message}"),
            Self::Empty => write!(formatter, "the file holds no point"),
            Self::RaggedRow { expected, actual } => write!(
                formatter,
                "the point has {actual} coordinates, but the first point has {expected}"
            ),
        }
    }
}

impl Error for ReadError {}

/// Maps an Iris failure to an error of a points file.
fn layout_error(failure: Failure) -> ReadError {
    let (line, message) = layout_failure(&failure);
    ReadError {
        line,
        kind: ReadErrorKind::Layout { message },
    }
}

/// Returns the line of an Iris failure, counted from one, and its message. Only language
/// errors have a line.
fn layout_failure(failure: &Failure) -> (Option<usize>, String) {
    match failure {
        Failure::Language(error) => (
            error.input_location().and_then(|location| location.line),
            error.message().to_owned(),
        ),
        other => (None, other.to_string()),
    }
}

/// Returns the line, counted from one, of the point at index `point`. Iris data has no
/// positions, and it skips blank lines, so this counts the other lines of a file that
/// Iris has accepted.
fn point_line(input: &[u8], point: usize) -> Option<usize> {
    let text = str::from_utf8(input).expect("Iris accepted the input, so it is UTF-8");
    let numbered = text.split('\n').enumerate();
    let point_lines = numbered.filter(|(_, line)| line.split(SEPARATORS).any(|token| !token.is_empty()));
    point_lines.map(|(line, _)| line + 1).nth(point)
}
