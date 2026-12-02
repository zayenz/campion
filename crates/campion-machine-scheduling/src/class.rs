//! The α|β|γ classes that the rules accept, and the error for an instance
//! outside a rule's class.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::model::{Instance, JobId, Machines, Objective};

/// The reason a rule refused an instance outside the α|β|γ class it solves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassError {
    /// The machine environment is not [`Machines::Single`].
    MachineEnvironment,
    /// The machines are uniform or unrelated, where the rule needs one or
    /// identical machines.
    NonIdenticalMachines,
    /// Some job has a release date after 0.
    ReleaseDates,
    /// The instance has precedences.
    Precedences,
    /// The instance does not allow preemption, which the rule's schedule
    /// needs.
    NonPreemptive,
    /// The instance allows preemption, which the rule does not.
    Preemption,
    /// Some jobs have different weights.
    UnequalWeights,
    /// The rule minimises `required`, not the instance's objective `found`.
    Objective { required: Objective, found: Objective },
}

impl Display for ClassError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::MachineEnvironment => write!(formatter, "the rule needs a single machine"),
            Self::NonIdenticalMachines => write!(formatter, "the rule needs one or identical machines"),
            Self::ReleaseDates => write!(formatter, "the rule does not allow release dates"),
            Self::Precedences => write!(formatter, "the rule does not allow precedences"),
            Self::NonPreemptive => write!(formatter, "the rule needs preemption"),
            Self::Preemption => write!(formatter, "the rule does not allow preemption"),
            Self::UnequalWeights => write!(formatter, "the rule needs equal weights"),
            Self::Objective { required, found } => {
                write!(formatter, "the rule minimises {required:?}, not {found:?}")
            }
        }
    }
}

impl Error for ClassError {}

/// Refuses an instance that is not on a single machine without release dates
/// and precedences, minimising `objective`. Preemption is allowed, since
/// without release dates it improves no regular objective on one machine.
pub(crate) fn refuse_outside_class(instance: &Instance, objective: Objective) -> Result<(), ClassError> {
    refuse_unless_one_machine_without_release_dates(instance)?;
    refuse_precedences(instance)?;
    refuse_other_objective(instance, objective)
}

/// Refuses an instance as [`refuse_outside_class`] does, but allows
/// precedences.
pub(crate) fn refuse_outside_class_allowing_precedences(
    instance: &Instance,
    objective: Objective,
) -> Result<(), ClassError> {
    refuse_unless_one_machine_without_release_dates(instance)?;
    refuse_other_objective(instance, objective)
}

/// Refuses an instance that is not on a single machine with preemption and
/// without precedences, minimising `objective`. Release dates are allowed.
pub(crate) fn refuse_outside_preemptive_class(instance: &Instance, objective: Objective) -> Result<(), ClassError> {
    if *instance.machines() != Machines::Single {
        return Err(ClassError::MachineEnvironment);
    }
    refuse_precedences(instance)?;
    refuse_other_objective(instance, objective)?;
    if !instance.allows_preemption() {
        return Err(ClassError::NonPreemptive);
    }
    Ok(())
}

/// Refuses an instance that is not on a single machine without preemption and
/// precedences, minimising `objective`. Release dates are allowed.
pub(crate) fn refuse_outside_non_preemptive_class(instance: &Instance, objective: Objective) -> Result<(), ClassError> {
    if *instance.machines() != Machines::Single {
        return Err(ClassError::MachineEnvironment);
    }
    refuse_precedences(instance)?;
    refuse_other_objective(instance, objective)?;
    if instance.allows_preemption() {
        return Err(ClassError::Preemption);
    }
    Ok(())
}

/// Refuses an instance that is not on one or identical machines without
/// release dates and precedences, minimising `objective`. One machine counts
/// as a single identical machine.
pub(crate) fn refuse_outside_identical_class(instance: &Instance, objective: Objective) -> Result<(), ClassError> {
    if !matches!(instance.machines(), Machines::Single | Machines::Identical { .. }) {
        return Err(ClassError::NonIdenticalMachines);
    }
    if instance.has_release_dates() {
        return Err(ClassError::ReleaseDates);
    }
    refuse_precedences(instance)?;
    refuse_other_objective(instance, objective)
}

/// Refuses an instance with release dates, precedences or preemption, or
/// that does not minimise `objective`. Every machine environment counts as
/// unrelated machines.
pub(crate) fn refuse_outside_unrelated_class(instance: &Instance, objective: Objective) -> Result<(), ClassError> {
    if instance.has_release_dates() {
        return Err(ClassError::ReleaseDates);
    }
    refuse_precedences(instance)?;
    if instance.allows_preemption() {
        return Err(ClassError::Preemption);
    }
    refuse_other_objective(instance, objective)
}

/// Refuses an instance whose jobs do not all have the same weight.
pub(crate) fn refuse_unequal_weights(instance: &Instance) -> Result<(), ClassError> {
    let mut weights = (0..instance.job_count()).map(|index| instance.weight(JobId::new(index)));
    match weights.next() {
        Some(first) if weights.any(|weight| weight != first) => Err(ClassError::UnequalWeights),
        _ => Ok(()),
    }
}

fn refuse_unless_one_machine_without_release_dates(instance: &Instance) -> Result<(), ClassError> {
    if *instance.machines() != Machines::Single {
        return Err(ClassError::MachineEnvironment);
    }
    if instance.has_release_dates() {
        return Err(ClassError::ReleaseDates);
    }
    Ok(())
}

fn refuse_precedences(instance: &Instance) -> Result<(), ClassError> {
    if instance.has_precedences() {
        return Err(ClassError::Precedences);
    }
    Ok(())
}

fn refuse_other_objective(instance: &Instance, objective: Objective) -> Result<(), ClassError> {
    if instance.objective() != objective {
        return Err(ClassError::Objective {
            required: objective,
            found: instance.objective(),
        });
    }
    Ok(())
}
