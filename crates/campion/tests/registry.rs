//! Keeps `algorithms.toml` consistent with the code.
//!
//! Every solver id in a family's `runner::SOLVER_IDS` needs an entry, unless it
//! is one of the PBQP benchmark configurations in `PBQP_CONFIGURATION_IDS`, and
//! every entry needs an id that one of those lists holds. A solver gets its
//! entry, at experimental, in the task that makes it runnable; a promotion task
//! only raises the level. A new family's `SOLVER_IDS` joins `algorithm_ids`.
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

/// The rule that a missing entry breaks, for the failure message.
const RULE: &str = "every solver that a runner adapter exposes gets its entry, at experimental, \
    in the task that makes it runnable, whatever older task or brief text says; \
    a promotion task only raises the level";

/// The PBQP runner's ids that name benchmark configurations of a registered
/// algorithm rather than algorithms of their own, so they need no entry.
const PBQP_CONFIGURATION_IDS: [&str; 20] = [
    "pbqp.dfs_bab_rii",
    "pbqp.dfs_bab_wdeg",
    "pbqp.dfs_bab_fdac",
    "pbqp.dfs_bab_edac",
    "pbqp.dfs_bab_ratio",
    "pbqp.dfs_bab_max_degree",
    "pbqp.dfs_bab_wdeg_fdac",
    "pbqp.dfs_bab_wdeg_fdac_rii",
    "pbqp.dfs_bab_wdeg_edac_rii",
    "pbqp.hbfs_wdeg_edac",
    "pbqp.dfs_bab_wdeg_edac_luby",
    "pbqp.dfs_bab_wdeg_fdac_alt",
    "pbqp.dfs_bab_wdeg_edac_dee",
    "pbqp.dfs_bab_wdeg_edac_dee_sns",
    "pbqp.portfolio",
    "pbqp.dfs_bab_max_degree_edac",
    "pbqp.dfs_bab_edac_luby",
    "pbqp.dfs_bab_max_degree_edac_luby",
    "pbqp.hbfs_edac",
    "pbqp.hbfs_max_degree_edac",
];

/// The ids that the families' runner adapters report, which need an entry.
fn algorithm_ids() -> Vec<&'static str> {
    [
        campion_pbqp::runner::SOLVER_IDS,
        campion_graph::runner::SOLVER_IDS,
        campion_path_search::runner::SOLVER_IDS,
        campion_clique::runner::SOLVER_IDS,
        campion_flow::runner::SOLVER_IDS,
        campion_stable_matching::runner::SOLVER_IDS,
        campion_clustering::runner::SOLVER_IDS,
        campion_project_scheduling::runner::SOLVER_IDS,
        campion_network::runner::SOLVER_IDS,
        campion_machine_scheduling::runner::SOLVER_IDS,
    ]
    .concat()
    .into_iter()
    .filter(|id| !PBQP_CONFIGURATION_IDS.contains(id))
    .collect()
}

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
    campion_pbqp::fusion,
    campion_pbqp::heuristic,
    campion_pbqp::heuristic::beam,
    campion_pbqp::lns,
    campion_pbqp::local_search,
    campion_graph::arborescence,
    campion_graph::assignment,
    campion_graph::brute_force,
    campion_graph::chordal,
    campion_graph::circulation,
    campion_graph::colouring,
    campion_graph::cut,
    campion_graph::cut_tree,
    campion_graph::degeneracy,
    campion_graph::dominators,
    campion_graph::euler,
    campion_graph::flow,
    campion_graph::matching,
    campion_graph::scc,
    campion_graph::spanning,
    campion_graph::tree_decomposition,
    campion_graph::triangles,
    campion_graph::truss,
    campion_graph::two_sat,
    campion_path_search::astar,
    campion_path_search::bellman_ford,
    campion_path_search::bidirectional,
    campion_path_search::brute_force,
    campion_path_search::contraction_hierarchy,
    campion_path_search::dag_paths,
    campion_path_search::dijkstra,
    campion_path_search::floyd_warshall,
    campion_path_search::johnson,
    campion_path_search::min_mean_cycle,
    campion_path_search::min_ratio_cycle,
    campion_path_search::yen,
    campion_network::betweenness,
    campion_network::brute_force,
    campion_network::closeness,
    campion_network::diameter,
    campion_network::eccentricity,
    campion_network::eigenvector,
    campion_network::hits,
    campion_network::katz,
    campion_network::leiden,
    campion_network::louvain,
    campion_network::pagerank,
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
    campion_clustering::dbscan,
    campion_clustering::experimental::e_means,
    campion_clustering::fasterpam,
    campion_clustering::gonzalez,
    campion_clustering::hamerly,
    campion_clustering::kmeans_1d,
    campion_clustering::linkage,
    campion_clustering::lloyd,
    campion_clustering::minibatch,
    campion_machine_scheduling::brute_force,
    campion_machine_scheduling::activity_selection,
    campion_machine_scheduling::assignment,
    campion_machine_scheduling::carlier,
    campion_machine_scheduling::edd,
    campion_machine_scheduling::interval_partitioning,
    campion_machine_scheduling::jps,
    campion_machine_scheduling::lawler,
    campion_machine_scheduling::lawler_moore,
    campion_machine_scheduling::list,
    campion_machine_scheduling::lpt,
    campion_machine_scheduling::mcnaughton,
    campion_machine_scheduling::moore_hodgson,
    campion_machine_scheduling::smith,
    campion_machine_scheduling::spt,
    campion_machine_scheduling::weighted_intervals,
    campion_project_scheduling::brute_force,
    campion_project_scheduling::cpm,
    campion_project_scheduling::forward_backward,
    campion_project_scheduling::multipass,
    campion_project_scheduling::parallel_sgs,
    campion_project_scheduling::serial_sgs,
    campion_project_scheduling::stn,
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
    /// The α|β|γ class, which only scheduling entries record.
    class: Option<String>,
}

/// Lists what is wrong with the registry text, given the ids of the runnable
/// algorithms.
fn problems(registry: &str, algorithm_ids: &[&str]) -> Vec<String> {
    let registry: Registry = toml::from_str(registry).unwrap();
    let mut problems = Vec::new();
    let mut ids = HashSet::new();
    for Algorithm {
        id,
        family,
        module,
        maturity,
        source,
        class,
    } in &registry.algorithms
    {
        if !ids.insert(id.as_str()) {
            problems.push(format!("{id}: registered twice"));
        }
        if !algorithm_ids.contains(&id.as_str()) {
            problems.push(format!("{id}: no runner adapter exposes this algorithm"));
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
        if class.as_ref().is_some_and(|class| class.trim().is_empty()) {
            problems.push(format!("{id}: empty class"));
        }
    }
    for id in algorithm_ids.iter().filter(|id| !ids.contains(*id)) {
        problems.push(format!("{id}: a runner adapter exposes it but it has no entry; {RULE}"));
    }
    problems
}

/// A valid entry for the id `example`.
const EXAMPLE_ENTRY: &str = r#"
    [[algorithm]]
    id = "example"
    family = "pbqp"
    module = "campion_pbqp::exact"
    maturity = "preview"
    source = "A paper"
    "#;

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
    problems(&registry, &["example"])
}

#[test]
fn the_registry_agrees_with_the_code() {
    let registry = include_str!("../../../algorithms.toml");
    assert_eq!(problems(registry, &algorithm_ids()), Vec::<String>::new());
}

#[test]
fn a_runnable_algorithm_must_have_an_entry() {
    let problems = problems(EXAMPLE_ENTRY, &["example", "unregistered"]);
    assert_eq!(
        problems,
        [format!(
            "unregistered: a runner adapter exposes it but it has no entry; {RULE}"
        )]
    );
}

#[test]
fn an_entry_must_name_a_runnable_algorithm() {
    let problems = problems(EXAMPLE_ENTRY, &[]);
    assert_eq!(problems, ["example: no runner adapter exposes this algorithm"]);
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
    let problems = problems(&EXAMPLE_ENTRY.repeat(2), &["example"]);
    assert_eq!(problems, ["example: registered twice"]);
}

#[test]
fn a_maturity_level_must_be_known() {
    let problems = problems_of_entry("campion_pbqp::brute_force", "beta", "A paper");
    assert_eq!(problems, ["example: unknown maturity level beta"]);
}

#[test]
fn a_class_must_not_be_empty() {
    let registry = format!("{EXAMPLE_ENTRY}class = \" \"\n");
    let problems = problems(&registry, &["example"]);
    assert_eq!(problems, ["example: empty class"]);
}

#[test]
fn a_source_must_be_named() {
    let problems = problems_of_entry("campion_pbqp::brute_force", "stable", " ");
    assert_eq!(problems, ["example: no source"]);
}
