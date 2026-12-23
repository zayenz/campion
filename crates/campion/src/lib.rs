//! Campion's algorithm families, each behind a Cargo feature of the same name.
//!
//! `pbqp`, `graph`, `path-search`, `flow`, `stable-matching`, `clique`, `project-scheduling`,
//! `machine-scheduling`, `clustering` and `network` are default features.
//! `resource-constrained-path` and `shop-scheduling` are off by default until their
//! algorithms reach preview.

/// Partitioned Boolean Quadratic Programming, from `campion-pbqp`.
///
/// ```
/// use campion::pbqp::Instance;
/// use campion::pbqp::exact::{self, Config, Inputs};
///
/// let mut builder = Instance::<i64>::builder();
/// builder.add_node(vec![1, 2])?;
/// let instance = builder.build()?;
///
/// let solved = exact::solve(&instance, Config::DFS_BAB_WDEG_EDAC, &Inputs::default())?;
/// let solution = solved.report.outcome.solution().unwrap();
/// assert_eq!(solution.assignment(), &[0]);
/// assert_eq!(solution.cost(), 1);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[cfg(feature = "pbqp")]
pub use campion_pbqp as pbqp;

/// Graph data structures and graph algorithms, from `campion-graph`.
///
/// ```
/// use campion::graph::Graph;
/// use campion::graph::spanning::minimum_spanning_forest;
///
/// let path = Graph::from_edges(3, &[0, 1], &[1, 2])?;
/// let forest = minimum_spanning_forest(&path, &[2_i64, -1])?;
///
/// assert_eq!(forest.weight, 1);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[cfg(feature = "graph")]
pub use campion_graph as graph;

/// Shortest and longest paths on `campion-graph` graphs, from `campion-path-search`.
///
/// ```
/// use campion::graph::{Digraph, NodeId};
/// use campion::path_search::dijkstra::shortest_paths;
/// use campion::path_search::single_source::Instance;
///
/// let graph = Digraph::from_edges(3, &[0, 1], &[1, 2])?;
/// let weights = [2_i64, 3];
/// let instance = Instance::directed(&graph, &weights, NodeId::new(0))?;
///
/// assert_eq!(shortest_paths(&instance)?.distances, [0, 2, 5]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[cfg(feature = "path-search")]
pub use campion_path_search as path_search;

/// Network analysis on `campion-graph` graphs, from `campion-network`.
///
/// ```
/// use campion::graph::Graph;
/// use campion::network::diameter;
/// use campion::network::distance::Instance;
///
/// let path = Graph::from_edges(3, &[0, 1], &[1, 2])?;
///
/// assert_eq!(diameter::solve(&Instance::undirected(&path))?.length, 2);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[cfg(feature = "network")]
pub use campion_network as network;

/// Maximum clique, maximum independent set and minimum vertex cover on `campion-graph`
/// graphs, from `campion-clique`.
///
/// ```
/// use campion::clique::max_clique::solve;
/// use campion::graph::Graph;
///
/// let triangle = Graph::from_edges(3, &[0, 1, 2], &[1, 2, 0])?;
/// let report = solve(&triangle, Default::default());
///
/// assert_eq!(report.outcome.solution().map(|clique| clique.cost()), Some(3));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[cfg(feature = "clique")]
pub use campion_clique as clique;

/// Minimum-cost flow on `campion-graph` digraphs, from `campion-flow`.
///
/// ```
/// use campion::flow::ssp::solve;
/// use campion::flow::{Arc, FlowOutcome, Network};
/// use campion::graph::Digraph;
///
/// let graph = Digraph::from_edges(2, &[0], &[1])?;
/// let network = Network::new(graph, vec![2, -2], vec![Arc { lower: 0, capacity: 3, cost: 4 }])?;
///
/// let FlowOutcome::Optimal(optimal) = solve(&network)? else { panic!("the network is feasible") };
/// assert_eq!(network.check_optimal(&optimal), Ok(8));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[cfg(feature = "flow")]
pub use campion_flow as flow;

/// The critical path method, temporal networks and resource-constrained project
/// scheduling, from `campion-project-scheduling`.
///
/// ```
/// use campion::project_scheduling::{Project, cpm};
///
/// let mut builder = Project::builder();
/// let first = builder.add_activity(3)?;
/// let second = builder.add_activity(2)?;
/// builder.add_precedence(first, second, 3)?;
/// let project = builder.build()?;
///
/// assert_eq!(cpm::solve(&project)?.duration, 5);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[cfg(feature = "project-scheduling")]
pub use campion_project_scheduling as project_scheduling;

/// Single-machine, parallel-machine and fixed-interval scheduling, from
/// `campion-machine-scheduling`.
///
/// ```
/// use campion::machine_scheduling::{Instance, Machines, Objective, smith};
///
/// let mut builder = Instance::builder(Machines::Single, Objective::WeightedCompletion);
/// let long = builder.add_job(3)?;
/// builder.add_job(1)?;
/// builder.set_weight(long, 2)?;
/// let instance = builder.build()?;
///
/// assert_eq!(smith::solve(&instance)?.value, 9);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[cfg(feature = "machine-scheduling")]
pub use campion_machine_scheduling as machine_scheduling;

/// Flow-, job- and open-shop scheduling, from `campion-shop-scheduling`.
///
/// ```
/// use campion::shop_scheduling::{Instance, MachineId, Shop, Visit, johnson};
///
/// let visits = |first, second| {
///     [
///         Visit { machine: MachineId::new(0), processing_time: first },
///         Visit { machine: MachineId::new(1), processing_time: second },
///     ]
/// };
/// let mut builder = Instance::builder(Shop::Flow, 2);
/// builder.add_job(&visits(3, 6))?;
/// builder.add_job(&visits(5, 2))?;
/// let instance = builder.build()?;
///
/// assert_eq!(johnson::solve(&instance)?.makespan, 11);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[cfg(feature = "shop-scheduling")]
pub use campion_shop_scheduling as shop_scheduling;

/// Elementary resource-constrained shortest paths on `campion-graph` digraphs, from
/// `campion-resource-constrained-path`.
///
/// ```
/// use campion::graph::{Digraph, NodeId};
/// use campion::resource_constrained_path::{Instance, labelling};
///
/// // The direct edge costs more than the way through node 1, which exceeds the budget.
/// let graph = Digraph::from_edges(3, &[0, 0, 1], &[2, 1, 2])?;
/// let instance = Instance::new(graph, NodeId::new(0), NodeId::new(2), vec![1, 2, 2], vec![3], vec![5, 1, 1])?;
///
/// let report = labelling::solve(&instance, Default::default());
/// assert_eq!(report.outcome.solution().map(|path| path.cost()), Some(5));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[cfg(feature = "resource-constrained-path")]
pub use campion_resource_constrained_path as resource_constrained_path;

/// Stable marriage, hospitals/residents, stable roommates and egalitarian or minimum-weight
/// stable marriage, from `campion-stable-matching`.
///
/// ```
/// use campion::stable_matching::check::Pair;
/// use campion::stable_matching::gale_shapley::stable_matching;
/// use campion::stable_matching::{AgentId, TwoSided};
///
/// // Two residents compete for the one place of a hospital that prefers the second.
/// let [first, second] = [AgentId::new(0), AgentId::new(1)];
/// let instance = TwoSided::new(vec![vec![first], vec![first]], vec![vec![second, first]], vec![1])?;
///
/// assert_eq!(stable_matching(&instance), [Pair { proposer: second, receiver: first }]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[cfg(feature = "stable-matching")]
pub use campion_stable_matching as stable_matching;

/// k-means and other clustering of points, from `campion-clustering`.
///
/// ```
/// use campion::clustering::kmeans::Instance;
/// use campion::clustering::{Points, lloyd};
///
/// // Two pairs of points, one around (0, 0.5) and one around (10, 10.5).
/// let points = Points::new(vec![0.0, 0.0, 0.0, 1.0, 10.0, 10.0, 10.0, 11.0], 4, 2)?;
/// let instance = Instance::new(points.view(), 2)?;
/// let report = lloyd::solve(&instance, lloyd::Options::default(), Default::default())?;
///
/// assert_eq!(report.outcome.solution().map(|clustering| clustering.cost()), Some(1.0));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[cfg(feature = "clustering")]
pub use campion_clustering as clustering;
