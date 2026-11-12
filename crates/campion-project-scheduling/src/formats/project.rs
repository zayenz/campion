//! Campion's native project format, specified in `formats/project.md` in the
//! crate, with `formats/project.iris` as the reader spec for its layout.
//!
//! ```
//! use campion_project_scheduling::formats::project;
//! use campion_project_scheduling::{ActivityId, ResourceId};
//!
//! let file = b"# Two activities on one machine.
//! project 2 1 1
//! deadline none
//! resource 0 1
//! activity 0 3 1
//! activity 1 2 1
//! precedence 0 1 3
//! ";
//! let read = project::read(file)?;
//! assert_eq!(read.duration(ActivityId::new(0)), 3);
//! assert_eq!(read.demand(ActivityId::new(1), ResourceId::new(0)), 1);
//!
//! let mut written = Vec::new();
//! project::write(&read, &mut written)?;
//! assert_eq!(project::read(&written)?, read);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! A file has a header with the counts of activities, resources and
//! precedences, a deadline line, then one record per resource, per activity and
//! per precedence. Precedences carry signed lags in the model's sense, so a
//! maximum lag d from i to j is the line `precedence j i -d`.
//!
//! # Errors
//!
//! A [`ReadError`] has the line at fault. A file that breaks the layout is
//! reported by Iris. A value that the [`ProjectBuilder`](crate::ProjectBuilder)
//! refuses is reported at the record that holds it, and a refusal of the whole
//! project, such as [`BuildError::TimeRange`], has no line.

use std::io;

use gecode_iris::{Data, Params, iris};

use super::{ReadError, ReadErrorKind, layout_error, record_line};
use crate::{ActivityId, BuildError, Project, ResourceId};

/// The name Iris gives the input in its messages.
const ORIGIN: &str = "campion-project";

/// Reads a project, as the [module documentation](self) describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read(input: &[u8]) -> Result<Project, ReadError> {
    let spec = iris!(file = "formats/project.iris");
    let data = spec.read(input, ORIGIN, &Params::new()).map_err(layout_error)?;
    File { input, data: &data }.build()
}

/// Writes `project` with one record per line.
pub fn write(project: &Project, out: &mut impl io::Write) -> io::Result<()> {
    let activities = (0..project.activity_count()).map(ActivityId::new);
    let resources = (0..project.resource_count()).map(ResourceId::new);
    writeln!(
        out,
        "project {} {} {}",
        project.activity_count(),
        project.resource_count(),
        project.precedences().len()
    )?;
    match project.deadline() {
        Some(deadline) => writeln!(out, "deadline {deadline}")?,
        None => writeln!(out, "deadline none")?,
    }
    for resource in resources.clone() {
        writeln!(out, "resource {} {}", resource.index(), project.capacity(resource))?;
    }
    for activity in activities {
        write!(out, "activity {} {}", activity.index(), project.duration(activity))?;
        for resource in resources.clone() {
            write!(out, " {}", project.demand(activity, resource))?;
        }
        writeln!(out)?;
    }
    for precedence in project.precedences() {
        writeln!(
            out,
            "precedence {} {} {}",
            precedence.from.index(),
            precedence.to.index(),
            precedence.lag
        )?;
    }
    Ok(())
}

/// A file that Iris has accepted, with its data.
struct File<'a> {
    input: &'a [u8],
    data: &'a Data,
}

impl File<'_> {
    /// Hands the records to a project builder in file order.
    fn build(&self) -> Result<Project, ReadError> {
        let mut builder = Project::builder();
        // A `deadline none` line leaves the deadline undefined.
        if let Ok(deadline) = self.data.int("deadline") {
            let refused = |error| self.refusal(error, "deadline", 0);
            builder.set_deadline(deadline).map_err(refused)?;
        }

        let mut resources = Vec::new();
        for (index, &capacity) in self.column("capacity").iter().enumerate() {
            let refused = |error| self.refusal(error, "resource", index);
            let resource = builder.add_resource(capacity).map_err(refused)?;
            resources.push(resource);
        }

        for (index, &duration) in self.column("duration").iter().enumerate() {
            let refused = |error| self.refusal(error, "activity", index);
            let activity = builder.add_activity(duration).map_err(refused)?;
            for (&resource, &demand) in resources.iter().zip(self.row("demand", index)) {
                builder.set_demand(activity, resource, demand).map_err(refused)?;
            }
        }

        let columns = ["from", "to", "lag"].map(|name| self.column(name));
        let [froms, tos, lags] = columns;
        for (index, ((&from, &to), &lag)) in froms.iter().zip(tos).zip(lags).enumerate() {
            let refused = |error| self.refusal(error, "precedence", index);
            builder
                .add_precedence(activity_id(from), activity_id(to), lag)
                .map_err(refused)?;
        }

        builder.build().map_err(|error| ReadError {
            line: None,
            kind: ReadErrorKind::Build(error),
        })
    }

    /// Returns a builder refusal placed at the record at `index` among those
    /// that start with `keyword`.
    fn refusal(&self, error: BuildError, keyword: &str, index: usize) -> ReadError {
        ReadError {
            line: record_line(self.input, keyword, index),
            kind: ReadErrorKind::Build(error),
        }
    }

    fn column(&self, name: &str) -> &[i64] {
        self.data
            .ints(name, &[])
            .expect("the spec defines this integer for every record")
    }

    fn row(&self, name: &str, index: usize) -> &[i64] {
        self.data
            .ints(name, &[index])
            .expect("the spec defines this array for every record")
    }
}

/// Converts a file id, which the spec has checked, to an activity id.
fn activity_id(id: i64) -> ActivityId {
    ActivityId::new(id as usize)
}
