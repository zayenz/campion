//! Campion's native fixed-interval format, specified in `formats/intervals.md`
//! in the crate, with `formats/intervals.iris` as the reader spec for its
//! layout.
//!
//! ```
//! use campion_machine_scheduling::formats::intervals;
//! use campion_machine_scheduling::intervals::{Interval, IntervalId};
//!
//! let file = b"# Two intervals that share the time 3, and one after them.
//! intervals 3
//! interval 0 0 4 1
//! interval 1 3 6 2
//! interval 2 6 8 1
//! ";
//! let read = intervals::read(file)?;
//! assert_eq!(read.interval(IntervalId::new(1)), Interval { start: 3, end: 6, weight: 2 });
//!
//! let mut written = Vec::new();
//! intervals::write(&read, &mut written)?;
//! assert_eq!(intervals::read(&written)?, read);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Errors
//!
//! A [`ReadError`] has the line at fault. A file that breaks the layout is
//! reported by Iris. An interval that
//! [`IntervalInstance::new`] refuses is reported at its record, and weights
//! too large to add up without a line.

use std::io;

use gecode_iris::{Params, iris};

use super::{ReadError, ReadErrorKind, layout_error, record_line};
use crate::intervals::{Interval, IntervalInstance};

/// The name Iris gives the input in its messages.
const ORIGIN: &str = "campion-intervals";

/// The keyword that starts each interval's record.
const RECORD: &str = "interval";

/// Reads an instance, as the [module documentation](self) describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read(input: &[u8]) -> Result<IntervalInstance, ReadError> {
    let spec = iris!(file = "formats/intervals.iris");
    let data = spec.read(input, ORIGIN, &Params::new()).map_err(layout_error)?;
    let [starts, ends, weights] = ["start", "end", "weight"].map(|name| {
        data.ints(name, &[])
            .expect("the spec defines this integer for every record")
    });
    let intervals = starts
        .iter()
        .zip(ends)
        .zip(weights)
        .map(|((&start, &end), &weight)| Interval { start, end, weight })
        .collect();
    IntervalInstance::new(intervals).map_err(|error| ReadError {
        line: error
            .interval()
            .and_then(|interval| record_line(input, RECORD, interval.index())),
        kind: ReadErrorKind::Intervals(error),
    })
}

/// Writes `instance` with one record per line.
pub fn write(instance: &IntervalInstance, out: &mut impl io::Write) -> io::Result<()> {
    writeln!(out, "intervals {}", instance.interval_count())?;
    for (index, Interval { start, end, weight }) in instance.intervals().iter().enumerate() {
        writeln!(out, "{RECORD} {index} {start} {end} {weight}")?;
    }
    Ok(())
}
