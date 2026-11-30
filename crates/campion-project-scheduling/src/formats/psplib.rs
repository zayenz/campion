//! Single-mode RCPSP instances in the PSPLIB `.sm` layout, such as the j30,
//! j60, j90 and j120 sets at <https://www.om-db.wi.tum.de/psplib/>. The reader
//! spec is `psplib` from the Iris format library, copied unchanged as
//! `formats/psplib.iris` in the crate.
//!
//! ```
//! use campion_project_scheduling::formats::psplib;
//! use campion_project_scheduling::{ActivityId, ResourceId};
//!
//! let project = psplib::read(include_bytes!("../../tests/fixtures/small.sm"))?;
//! assert_eq!(project.activity_count(), 6);
//! assert_eq!(project.duration(ActivityId::new(1)), 4);
//! assert_eq!(project.capacity(ResourceId::new(0)), 4);
//! // Job 2 precedes job 4, so activity 3 starts at least the duration of
//! // activity 1 after it.
//! assert!(project.precedences().iter().any(|precedence| {
//!     (precedence.from, precedence.to, precedence.lag) == (ActivityId::new(1), ActivityId::new(3), 4)
//! }));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Layout
//!
//! A file has a header block, the project information, one precedence row per
//! job listing its successors, one row per job with its mode, duration and one
//! request per resource, and the resource availabilities, each part ending in
//! a line of asterisks. Jobs are numbered from 1: job 1 is a dummy source and
//! the last job a dummy sink, both of duration 0. The project keeps them all,
//! so job j is activity j − 1.
//!
//! The model has only renewable resources, so a file with non-renewable or
//! doubly constrained resources is refused. The project information's due
//! date is a target for tardiness costs rather than a deadline, and the
//! horizon only an upper bound, so the project has no deadline.
//!
//! # Precedences
//!
//! A successor j of job i is a finish-start precedence, so it becomes the
//! [`Precedence`](crate::Precedence) (i, j, p_i): j starts at least the
//! duration of i after i starts.
//!
//! # Errors
//!
//! A [`ReadError`] has the line at fault. A file that breaks the layout is
//! reported by Iris. A value that the [`ProjectBuilder`](crate::ProjectBuilder)
//! refuses is reported at the row that holds it, assuming one row per line as
//! PSPLIB writes them. A refusal of the whole project, such as
//! [`BuildError::TimeRange`], has no line.

use gecode_iris::{Data, Params, iris};

use super::{ReadError, ReadErrorKind, first_tokens, layout_error, record_line};
use crate::{ActivityId, BuildError, Project};

/// The name Iris gives the input in its messages.
const ORIGIN: &str = "psplib";

/// Reads a PSPLIB single-mode instance, as the [module documentation](self)
/// describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read(input: &[u8]) -> Result<Project, ReadError> {
    let spec = iris!(file = "formats/psplib.iris");
    let data = spec.read(input, ORIGIN, &Params::new()).map_err(layout_error)?;
    let file = File { input, data: &data };
    file.refuse_nonrenewable_resources()?;
    file.build()
}

/// A file that Iris has accepted, with its data.
struct File<'a> {
    input: &'a [u8],
    data: &'a Data,
}

/// A row of a part of the file.
#[derive(Clone, Copy)]
enum Row {
    /// The successors of the job with this index, counted from zero.
    Precedences(usize),
    /// The duration and requests of the job with this index, counted from zero.
    Requests(usize),
    Capacities,
}

impl File<'_> {
    /// Returns an error at the header line of the first kind of resource other
    /// than renewable that the file declares.
    fn refuse_nonrenewable_resources(&self) -> Result<(), ReadError> {
        // The header lines of the resource counts start with "-", in the order
        // renewable, non-renewable, doubly constrained.
        let counts = [
            (1, "n_nonrenewable", "non-renewable"),
            (2, "n_doubly", "doubly constrained"),
        ];
        for (header_index, count, kind) in counts {
            if self.int(count) > 0 {
                return Err(ReadError {
                    line: record_line(self.input, "-", header_index),
                    kind: ReadErrorKind::Layout {
                        message: format!("{kind} resources are not supported: a project has only renewable ones"),
                    },
                });
            }
        }
        Ok(())
    }

    /// Hands the rows to a project builder: the resources, then the
    /// activities, then the precedences.
    fn build(&self) -> Result<Project, ReadError> {
        let mut builder = Project::builder();

        let mut resources = Vec::new();
        for &capacity in self.ints("capacity", &[]) {
            let refused = |error| self.refusal(error, Row::Capacities);
            resources.push(builder.add_resource(capacity).map_err(refused)?);
        }

        let durations = self.ints("duration", &[]);
        for (job, &duration) in durations.iter().enumerate() {
            let refused = |error| self.refusal(error, Row::Requests(job));
            let activity = builder.add_activity(duration).map_err(refused)?;
            for (&resource, &request) in resources.iter().zip(self.ints("request", &[job])) {
                builder.set_demand(activity, resource, request).map_err(refused)?;
            }
        }

        for (job, &duration) in durations.iter().enumerate() {
            let refused = |error| self.refusal(error, Row::Precedences(job));
            for &successor in self.ints("successor", &[job]) {
                builder
                    .add_precedence(ActivityId::new(job), activity_id(successor), duration)
                    .map_err(refused)?;
            }
        }

        builder.build().map_err(|error| ReadError {
            line: None,
            kind: ReadErrorKind::Build(error),
        })
    }

    /// Returns a builder refusal placed at the line of `row`.
    fn refusal(&self, error: BuildError, row: Row) -> ReadError {
        // Each part's rows follow its title and column headers.
        let (title, index) = match row {
            Row::Precedences(job) => ("PRECEDENCE", 2 + job),
            Row::Requests(job) => ("REQUESTS/DURATIONS:", 3 + job),
            Row::Capacities => ("RESOURCEAVAILABILITIES:", 2),
        };
        ReadError {
            line: line_after(self.input, title, index),
            kind: ReadErrorKind::Build(error),
        }
    }

    fn int(&self, name: &str) -> i64 {
        self.data.int(name).expect("the spec defines this count")
    }

    fn ints(&self, name: &str, index: &[usize]) -> &[i64] {
        self.data
            .ints(name, index)
            .expect("the spec defines this array for every row")
    }
}

/// Returns the line, counted from one, of the line with data `index` lines
/// with data after the one that starts with `title`, in a file that Iris has
/// accepted.
fn line_after(input: &[u8], title: &str, index: usize) -> Option<usize> {
    let data_lines = first_tokens(input).filter(|(_, token)| token.is_some());
    let mut part = data_lines.skip_while(|&(_, token)| token != Some(title));
    part.nth(index).map(|(line, _)| line)
}

/// Converts a job number, which the spec has checked, to an activity id.
fn activity_id(job: i64) -> ActivityId {
    ActivityId::new(job as usize - 1)
}
