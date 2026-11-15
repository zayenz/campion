//! Keeps `algorithms.toml` consistent with the code.
//!
//! The compiler checks the module paths in `MODULES`, and an entry may only
//! name a module listed there. A new algorithm therefore needs its module
//! added to the `checked_modules!` call as well as its entry in the registry.
//! Add any feature the module needs to the family's test dependency.
//!
//! A family's crate is `campion-<family>`, so its modules start with
//! `campion_<family>::`, with each hyphen of the family as an underscore.

use std::collections::HashSet;

use serde::Deserialize;

const MATURITY_LEVELS: [&str; 3] = ["experimental", "preview", "stable"];

/// Imports each module, which fails the build if it is not public, and lists
/// the paths in `MODULES`.
macro_rules! checked_modules {
    ($($module:path),+ $(,)?) => {
        $(
            #[allow(unused_imports)]
            use $module as _;
        )+
        const MODULES: &[&str] = &[$(stringify!($module)),+];
    };
}

checked_modules!(
    campion_pbqp::brute_force,
    campion_pbqp::exact,
    campion_pbqp::heuristic,
    campion_graph::arborescence,
    campion_graph::assignment,
    campion_graph::brute_force,
    campion_graph::chordal,
    campion_graph::colouring,
    campion_graph::cut,
    campion_graph::cut_tree,
    campion_graph::degeneracy,
    campion_graph::flow,
    campion_graph::matching,
    campion_graph::scc,
    campion_graph::spanning,
    campion_graph::tree_decomposition,
    campion_graph::triangles,
    campion_graph::truss,
    campion_path_search::bellman_ford,
    campion_path_search::brute_force,
    campion_path_search::contraction_hierarchy,
    campion_path_search::dag_paths,
    campion_path_search::dijkstra,
    campion_path_search::floyd_warshall,
    campion_path_search::johnson,
    campion_path_search::min_mean_cycle,
    campion_path_search::min_ratio_cycle,
    campion_network::brute_force,
    campion_network::diameter,
    campion_clique::brute_force,
    campion_clique::independent_set,
    campion_clique::max_clique,
    campion_clique::vertex_cover,
    campion_flow::brute_force,
    campion_flow::chinese_postman,
    campion_flow::network_simplex,
    campion_flow::ssp,
    campion_stable_matching::brute_force,
    campion_stable_matching::gale_shapley,
    campion_stable_matching::optimal,
    campion_stable_matching::roommates,
    campion_clustering::brute_force,
    campion_clustering::hamerly,
    campion_clustering::kmeans_1d,
    campion_clustering::lloyd,
    campion_clustering::minibatch,
    campion_machine_scheduling::brute_force,
    campion_machine_scheduling::edd,
    campion_machine_scheduling::smith
);

#[derive(Deserialize)]
struct Registry {
    #[serde(rename = "algorithm")]
    algorithms: Vec<Algorithm>,
}

#[derive(Deserialize)]
struct Algorithm {
    id: String,
    family: String,
    module: String,
    maturity: String,
    source: String,
}

/// Lists what is wrong with the registry text.
fn problems(registry: &str) -> Vec<String> {
    let registry: Registry = toml::from_str(registry).unwrap();
    let mut problems = Vec::new();
    let mut ids = HashSet::new();
    for Algorithm {
        id,
        family,
        module,
        maturity,
        source,
    } in &registry.algorithms
    {
        if !ids.insert(id) {
            problems.push(format!("{id}: registered twice"));
        }
        let is_in_family = module.starts_with(&format!("campion_{}::", family.replace('-', "_")));
        if !is_in_family || !MODULES.contains(&module.as_str()) {
            problems.push(format!("{id}: {module} is not a checked module of family {family}"));
        }
        if !MATURITY_LEVELS.contains(&maturity.as_str()) {
            problems.push(format!("{id}: unknown maturity level {maturity}"));
        }
        if source.trim().is_empty() {
            problems.push(format!("{id}: no source"));
        }
    }
    problems
}

fn problems_of_entry(module: &str, maturity: &str, source: &str) -> Vec<String> {
    let registry = format!(
        r#"
        [[algorithm]]
        id = "example"
        family = "pbqp"
        module = "{module}"
        maturity = "{maturity}"
        source = "{source}"
        "#
    );
    problems(&registry)
}

#[test]
fn the_registry_agrees_with_the_code() {
    let registry = include_str!("../../../algorithms.toml");
    assert_eq!(problems(registry), Vec::<String>::new());
}

#[test]
fn a_module_must_be_a_checked_module_of_the_family() {
    for module in [
        "campion_pbqp::no_such_module",
        "campion_pbqp::formats::no_such_module",
        "campion_pbqp::builder",
        "campion_core::brute_force",
    ] {
        let problems = problems_of_entry(module, "stable", "A paper");
        assert_eq!(
            problems,
            [format!("example: {module} is not a checked module of family pbqp")]
        );
    }
}

#[test]
fn an_id_must_be_registered_once() {
    let entry = r#"
        [[algorithm]]
        id = "example"
        family = "pbqp"
        module = "campion_pbqp::exact"
        maturity = "preview"
        source = "A paper"
        "#;

    let problems = problems(&entry.repeat(2));

    assert_eq!(problems, ["example: registered twice"]);
}

#[test]
fn a_maturity_level_must_be_known() {
    let problems = problems_of_entry("campion_pbqp::brute_force", "beta", "A paper");
    assert_eq!(problems, ["example: unknown maturity level beta"]);
}

#[test]
fn a_source_must_be_named() {
    let problems = problems_of_entry("campion_pbqp::brute_force", "stable", " ");
    assert_eq!(problems, ["example: no source"]);
}
