//! The `campion._campion` extension module.

use pyo3::prelude::*;

#[pymodule(gil_used = false)]
mod _campion {
    use pyo3::prelude::*;

    /// Returns the Campion version.
    #[pyfunction]
    fn version() -> &'static str {
        campion_core::version()
    }
}
