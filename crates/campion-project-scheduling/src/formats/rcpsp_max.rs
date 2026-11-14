//! RCPSP/max instances in the ProGen/max `.sch` layout, with
//! `formats/rcpsp_max.iris` in the crate as the reader spec. The UBO, J10–J30
//! and C/D test sets on the TU Clausthal project-generator pages, which PSPLIB
//! links to, use this layout.
//!
//! ```
//! use campion_project_scheduling::formats::rcpsp_max;
//! use campion_project_scheduling::{ActivityId, ResourceId};
//!
//! // One real activity, 1, between the dummies 0 and 2. Activity 1 starts at
//! // most 4 after the source starts, so it must start at time 4.
//! let file = b"1\t1\t0\t0
//! 0\t1\t1\t1\t[4]
//! 1\t1\t2\t2\t0\t[3]\t[-4]
//! 2\t1\t0
//! 0\t1\t0\t0
//! 1\t1\t3\t2
//! 2\t1\t0\t0
//! 2
//! ";
//! let project = rcpsp_max::read(file)?;
//! assert_eq!(project.activity_count(), 3);
//! assert_eq!(project.duration(ActivityId::new(1)), 3);
//! assert_eq!(project.demand(ActivityId::new(1), ResourceId::new(0)), 2);
//! assert_eq!(project.precedences().len(), 3);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Layout
//!
//! The first line holds the number n of real activities and the numbers of
//! renewable, non-renewable and doubly constrained resources. The last two are
//! 0, since RCPSP/max has only renewable resources. The activities are 0 to
//! n + 1: a dummy source, the real activities and a dummy sink. The project
//! keeps them all, with the file's ids, so the dummies are activities of
//! duration 0.
//!
//! Next comes one precedence record per activity, in id order: the id, the
//! mode count 1, the number of successors, the successors, and then one lag in
//! brackets per successor, such as `[-5]`. Then comes one resource record per
//! activity: the id, the mode 1, the duration and one demand per resource. The
//! last line holds the resource capacities. Tokens are separated by tabs or
//! spaces, and lines end in LF or CR LF.
//!
//! # Time lags
//!
//! A successor j of activity i with lag l is the [`Precedence`](crate::Precedence)
//! (i, j, l): j starts at least l after i starts. ProGen/max writes a maximum
//! lag d from j to i as the negative lag −d from i to j, which is already the
//! model's own form, so every lag becomes a precedence as it stands.
//!
//! # Errors
//!
//! A [`ReadError`] has the line at fault. A file that breaks the layout is
//! reported by Iris. A value that the [`ProjectBuilder`](crate::ProjectBuilder)
//! refuses is reported at the record that holds it, assuming one record per
//! line as ProGen/max writes them. A refusal of the whole project, such as
//! [`BuildError::TimeRange`], has no line.

use gecode_iris::{Data, Params, iris};

use super::{ReadError, ReadErrorKind, data_line, layout_error};
use crate::{ActivityId, BuildError, Project};

/// The name Iris gives the input in its messages.
const ORIGIN: &str = "rcpsp-max";

/// Reads an RCPSP/max instance, as the [module documentation](self) describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read(input: &[u8]) -> Result<Project, ReadError> {
    let spec = iris!(file = "formats/rcpsp_max.iris");
    let data = spec.read(input, ORIGIN, &Params::new()).map_err(layout_error)?;
    File { input, data: &data }.build()
}

/// A file that Iris has accepted, with its data.
struct File<'a> {
    input: &'a [u8],
    data: &'a Data,
}

/// Where a record lies among the lines with data.
#[derive(Clone, Copy)]
enum Record {
    /// The successors and lags of an activity.
    Precedences(usize),
    /// The duration and demands of an activity.
    Resources(usize),
    Capacities,
}

impl File<'_> {
    /// Hands the records to a project builder: the resources, then the
    /// activities, then the precedences.
    fn build(&self) -> Result<Project, ReadError> {
        let mut builder = Project::builder();

        let mut resources = Vec::new();
        for &capacity in self.ints("capacity", &[]) {
            let refused = |error| self.refusal(error, Record::Capacities);
            resources.push(builder.add_resource(capacity).map_err(refused)?);
        }

        for (index, &duration) in self.ints("duration", &[]).iter().enumerate() {
            let refused = |error| self.refusal(error, Record::Resources(index));
            let activity = builder.add_activity(duration).map_err(refused)?;
            for (&resource, &demand) in resources.iter().zip(self.ints("demand", &[index])) {
                builder.set_demand(activity, resource, demand).map_err(refused)?;
            }
        }

        for from in 0..self.activity_count() {
            let refused = |error| self.refusal(error, Record::Precedences(from));
            let successors = self.ints("successor", &[from]);
            for (&to, &lag) in successors.iter().zip(self.ints("lag", &[from])) {
                builder
                    .add_precedence(ActivityId::new(from), activity_id(to), lag)
                    .map_err(refused)?;
            }
        }

        builder.build().map_err(|error| ReadError {
            line: None,
            kind: ReadErrorKind::Build(error),
        })
    }

    /// Returns a builder refusal placed at the line of `record`.
    fn refusal(&self, error: BuildError, record: Record) -> ReadError {
        let activities = self.activity_count();
        // The header is the line with data at index 0.
        let index = match record {
            Record::Precedences(activity) => 1 + activity,
            Record::Resources(activity) => 1 + activities + activity,
            Record::Capacities => 1 + 2 * activities,
        };
        ReadError {
            line: data_line(self.input, index),
            kind: ReadErrorKind::Build(error),
        }
    }

    fn activity_count(&self) -> usize {
        let count = self
            .data
            .int("activity_count")
            .expect("the spec defines the activity count");
        count as usize
    }

    fn ints(&self, name: &str, index: &[usize]) -> &[i64] {
        self.data
            .ints(name, index)
            .expect("the spec defines this array for every record")
    }
}

/// Converts a file id, which the spec has checked, to an activity id.
fn activity_id(id: i64) -> ActivityId {
    ActivityId::new(id as usize)
}
