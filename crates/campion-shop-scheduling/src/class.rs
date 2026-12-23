//! The shop classes that the algorithms accept, and the error for an instance
//! outside an algorithm's class.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::model::{Instance, Shop};

/// The reason an algorithm refused an instance outside the α|β|γ class it
/// solves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassError {
    /// The algorithm needs the shop type `required`, not the instance's
    /// `found`.
    Shop { required: Shop, found: Shop },
    /// The algorithm needs `required` machines, not the instance's `found`.
    MachineCount { required: usize, found: usize },
}

impl Display for ClassError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Shop { required, found } => {
                write!(
                    formatter,
                    "the algorithm needs {}, not {}",
                    described(*required),
                    described(*found)
                )
            }
            Self::MachineCount { required, found } => {
                write!(formatter, "the algorithm needs {required} machines, not {found}")
            }
        }
    }
}

impl Error for ClassError {}

/// The shop type in a sentence, with its article.
fn described(shop: Shop) -> &'static str {
    match shop {
        Shop::Flow => "a flow shop",
        Shop::Job => "a job shop",
        Shop::Open => "an open shop",
    }
}

/// Refuses an instance whose shop type is not `required`.
pub(crate) fn refuse_other_shop(instance: &Instance, required: Shop) -> Result<(), ClassError> {
    if instance.shop() != required {
        return Err(ClassError::Shop {
            required,
            found: instance.shop(),
        });
    }
    Ok(())
}

/// Refuses an open shop, for an algorithm that takes flow and job shops. A
/// flow shop is a job shop whose routes all follow machine id order.
pub(crate) fn refuse_open_shop(instance: &Instance) -> Result<(), ClassError> {
    if instance.shop() == Shop::Open {
        return Err(ClassError::Shop {
            required: Shop::Job,
            found: Shop::Open,
        });
    }
    Ok(())
}

/// Refuses an instance that does not have `required` machines.
pub(crate) fn refuse_other_machine_count(instance: &Instance, required: usize) -> Result<(), ClassError> {
    if instance.machine_count() != required {
        return Err(ClassError::MachineCount {
            required,
            found: instance.machine_count(),
        });
    }
    Ok(())
}
