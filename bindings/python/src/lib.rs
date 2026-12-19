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
mod stable_matching;

#[pymodule(gil_used = false)]
mod _campion {
    use pyo3::prelude::*;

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
    use crate::stable_matching::stable_matching;

    /// Returns the Campion version.
    #[pyfunction]
    fn version() -> &'static str {
        campion_core::version()
    }
}
