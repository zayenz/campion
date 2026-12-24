//! The `campion._campion` extension module.

use pyo3::prelude::*;

mod clique;
mod clustering;
mod flow;
mod graph;
mod machine_scheduling;
mod network;
mod path_search;
mod pbqp;
mod project_scheduling;
mod shop_scheduling;
mod stable_matching;

/// A handle that stops a running solve from another thread.
///
/// Pass it to a solve that takes one, and call `cancel()` from any thread
/// while the solve runs. Once cancelled, it stays cancelled.
// Frozen, so any thread may call it without a borrow check: the inner handle
// is `Sync`.
#[pyclass(frozen, module = "campion")]
pub(crate) struct Cancellation(pub(crate) campion_core::Cancellation);

#[pymethods]
impl Cancellation {
    /// Returns a handle that nothing has cancelled.
    #[new]
    fn new() -> Self {
        Self(campion_core::Cancellation::new())
    }

    /// Asks every solve that holds this handle to stop.
    fn cancel(&self) {
        // One atomic store, so it needs no detach from the interpreter.
        self.0.cancel();
    }

    /// Returns whether the handle has been cancelled.
    fn is_cancelled(&self) -> bool {
        self.0.is_cancelled()
    }
}

#[pymodule(gil_used = false)]
mod _campion {
    use pyo3::prelude::*;

    #[pymodule_export]
    use crate::Cancellation;

    #[pymodule_export]
    use crate::clique::clique;

    #[pymodule_export]
    use crate::clustering::clustering;

    #[pymodule_export]
    use crate::flow::flow;

    #[pymodule_export]
    use crate::graph::graph;

    #[pymodule_export]
    use crate::machine_scheduling::machine_scheduling;

    #[pymodule_export]
    use crate::network::network;

    #[pymodule_export]
    use crate::path_search::path_search;

    #[pymodule_export]
    use crate::pbqp::pbqp;

    #[pymodule_export]
    use crate::project_scheduling::project_scheduling;

    #[pymodule_export]
    use crate::shop_scheduling::shop_scheduling;

    #[pymodule_export]
    use crate::stable_matching::stable_matching;

    /// Returns the Campion version.
    #[pyfunction]
    fn version() -> &'static str {
        campion_core::version()
    }
}
