//! Multipass for the classical resource-constrained project scheduling problem
//! (RCPSP), PS|prec|Cmax: the best schedule of the serial and parallel
//! schedule-generation schemes under every priority rule.
//!
//! [`solve`] runs each [`Scheme`] under each [`Rule`] and keeps the schedule of
//! least makespan, so it is never worse than any single pass. It is
//! deterministic: among passes of equal makespan it keeps the first, in the
//! order of [`Scheme::ALL`] and then [`Rule::ALL`], that is the serial scheme
//! under LFT, LST, MTS and GRPW, then the parallel scheme under the same rules.
//!
//! ```
//! use campion_project_scheduling::Project;
//! use campion_project_scheduling::multipass::{self, Scheme};
//! use campion_project_scheduling::serial_sgs::Rule;
//!
//! let mut builder = Project::builder();
//! let crane = builder.add_resource(2)?;
//! let lift = builder.add_activity(1)?;
//! let place = builder.add_activity(1)?;
//! let weld = builder.add_activity(3)?;
//! builder.set_demand(lift, crane, 1)?;
//! builder.set_demand(place, crane, 2)?;
//! builder.set_demand(weld, crane, 1)?;
//! builder.add_precedence(lift, place, 1)?;
//! let project = builder.build()?;
//!
//! let best = multipass::solve(&project)?;
//! assert_eq!(best.schedule.makespan, 4);
//! assert_eq!((best.scheme, best.rule), (Scheme::Serial, Rule::Lst));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! The passes share one critical path analysis and one workspace per scheme,
//! so multipass takes the time of the eight passes. It accepts what the
//! schemes accept, classical RCPSP, and refuses the rest with their
//! [`SgsError`].

use crate::cpm;
use crate::model::Project;
use crate::parallel_sgs;
use crate::serial_sgs::{self, Rule, SgsError, SgsSchedule, check_classical, priority};

/// A schedule-generation scheme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scheme {
    /// The [serial scheme](crate::serial_sgs), which builds active schedules.
    Serial,
    /// The [parallel scheme](crate::parallel_sgs), which builds non-delay
    /// schedules.
    Parallel,
}

impl Scheme {
    /// Every scheme, in the order in which multipass breaks ties.
    pub const ALL: [Scheme; 2] = [Scheme::Serial, Scheme::Parallel];

    /// Returns the scheme's lower-case name, `serial` or `parallel`.
    pub fn name(self) -> &'static str {
        match self {
            Scheme::Serial => "serial",
            Scheme::Parallel => "parallel",
        }
    }
}

/// The best schedule of multipass and the pass that built it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultipassSchedule {
    pub schedule: SgsSchedule,
    pub scheme: Scheme,
    pub rule: Rule,
}

/// Runs every scheme under every rule and returns the first schedule of least
/// makespan, as [the module](self) describes.
///
/// # Errors
///
/// An [`SgsError`] if the project is not classical RCPSP, or if
/// [`cpm::solve`] refuses it.
pub fn solve(project: &Project) -> Result<MultipassSchedule, SgsError> {
    check_classical(project)?;
    let analysis = cpm::solve(project).map_err(SgsError::Cpm)?;
    let successors = priority::successor_lists(project);
    let priorities = Rule::ALL.map(|rule| (rule, priority::priority_keys(project, rule, &analysis, &successors)));
    let mut workspaces = Workspaces::default();
    let mut best: Option<MultipassSchedule> = None;
    for scheme in Scheme::ALL {
        for &(rule, ref keys) in &priorities {
            let (starts, makespan) = workspaces.run(project, &successors, scheme, keys)?;
            if best.as_ref().is_none_or(|best| makespan < best.schedule.makespan) {
                best = Some(MultipassSchedule {
                    schedule: SgsSchedule {
                        starts: starts.to_vec(),
                        makespan,
                    },
                    scheme,
                    rule,
                });
            }
        }
    }
    Ok(best.expect("every scheme and rule makes at least one pass"))
}

/// One workspace per scheme, reused across the rules.
#[derive(Default)]
struct Workspaces {
    serial: serial_sgs::Workspace,
    parallel: parallel_sgs::Workspace,
}

impl Workspaces {
    /// Runs `scheme` with the given priorities and returns the starts and makespan of its
    /// schedule. The two schemes share `keys` for each rule.
    fn run(
        &mut self,
        project: &Project,
        successors: &[Vec<usize>],
        scheme: Scheme,
        keys: &[i64],
    ) -> Result<(&[i64], i64), SgsError> {
        match scheme {
            Scheme::Serial => {
                let list = priority::eligible_order(successors, keys);
                self.serial.decode(project, &list)?;
                Ok((self.serial.starts(), self.serial.makespan()))
            }
            Scheme::Parallel => {
                let priorities = priority::by_priority(keys);
                self.parallel.schedule(project, &priorities)?;
                Ok((self.parallel.starts(), self.parallel.makespan()))
            }
        }
    }
}
