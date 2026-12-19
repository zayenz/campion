//! Shortest paths on the graphs of `campion-graph`.
//!
//! [`single_source`] holds the single-source shortest path problem: an [`Instance`] of a
//! [`Digraph`](campion_graph::Digraph) or a [`Graph`](campion_graph::Graph), a weight per
//! edge and a source, with the checks that confirm a result without trusting the search.
//! [`dijkstra::shortest_paths`] solves it when no weight is negative, and
//! [`bellman_ford::shortest_paths`] solves it with negative weights too, or finds a cycle
//! of negative total weight that the source reaches. In a graph with no cycle,
//! [`dag_paths::shortest_paths`] and [`dag_paths::longest_paths`] take linear time:
//!
//! ```
//! use campion_graph::{Digraph, NodeId};
//! use campion_path_search::single_source::Instance;
//! use campion_path_search::{bellman_ford, dag_paths, dijkstra};
//!
//! let graph = Digraph::from_edges(3, &[0, 1], &[1, 2])?;
//! let instance = Instance::directed(&graph, &[2_i64, 3], NodeId::new(0))?;
//!
//! let paths = dijkstra::shortest_paths(&instance)?;
//! assert_eq!(paths.distances, [0, 2, 5]);
//! assert_eq!(instance.check_shortest_paths(&paths.distances, &paths.parents), Ok(()));
//! assert_eq!(bellman_ford::shortest_paths(&instance)?, bellman_ford::ShortestPathsOutcome::Optimal(paths));
//! assert_eq!(dag_paths::longest_paths(&instance)?.lengths, [Some(0), Some(2), Some(5)]);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`all_pairs`] holds the problem of shortest paths between every pair of nodes, which
//! [`floyd_warshall::shortest_paths`] solves for dense graphs and
//! [`johnson::shortest_paths`] for sparse ones, with negative weights too.
//!
//! [`contraction_hierarchy`] preprocesses a [`Digraph`](campion_graph::Digraph) once and
//! then answers repeated queries between two nodes much faster than Dijkstra's algorithm,
//! with the same distances and a path of original edges. On request it gives evidence for
//! an answer from a search of the original graph, which can take as long as Dijkstra's
//! algorithm.
//!
//! For a single query between two nodes, [`astar`] searches towards the target with a
//! consistent heuristic, and [`bidirectional`] searches from both ends at once. Both stop
//! early and give the distance of Dijkstra's algorithm with a path, and on request a
//! potential or an unreachable set that
//! [`Instance::check_point_to_point`](single_source::Instance::check_point_to_point)
//! confirms in linear time. [`yen`] finds the k shortest simple paths between two nodes by
//! Yen's algorithm.
//!
//! [`min_mean_cycle`] finds a cycle of least mean weight in a
//! [`Digraph`](campion_graph::Digraph) by Howard's policy iteration, with potentials
//! that prove no cycle has a lower mean. [`min_ratio_cycle`] finds a cycle of least weight
//! over transit time, of which the mean is the case with every time one.
//!
//! [`difference_constraints`] keeps potentials that satisfy a growing system of
//! difference constraints, repairs them per added constraint, rejects a constraint that
//! closes a negative cycle with that cycle, and undoes additions back to a mark. Its
//! [`DenseDifferenceConstraints`](difference_constraints::DenseDifferenceConstraints)
//! also keeps all-pairs distances and reports the pairs whose distance fell.
//!
//! [`girth`] finds a shortest cycle of a [`Graph`](campion_graph::Graph) or a
//! [`Digraph`](campion_graph::Digraph), whose number of edges is the girth.
//!
//! - [`single_source`] holds the instance, the result, the range rule and the checks.
//! - [`dijkstra`] holds Dijkstra's algorithm and its reusable workspace.
//! - [`bellman_ford`] holds the Bellman-Ford algorithm.
//! - [`dag_paths`] holds shortest and longest paths in topological order.
//! - [`all_pairs`] holds the all-pairs instance, its result, its range rule and its checks.
//! - [`floyd_warshall`] holds the Floyd-Warshall algorithm.
//! - [`johnson`] holds Johnson's algorithm.
//! - [`contraction_hierarchy`] holds contraction hierarchies, their query workspace and
//!   the check of a query.
//! - [`astar`] holds A* search and its reusable workspace.
//! - [`bidirectional`] holds bidirectional Dijkstra and its reusable workspace.
//! - [`min_mean_cycle`] holds the minimum mean cycle problem, Howard's policy iteration
//!   and the checks of its results.
//! - [`min_ratio_cycle`] holds the minimum ratio cycle problem and the checks of its
//!   results.
//! - [`girth`] holds the shortest cycle of a graph or digraph.
//! - [`difference_constraints`] holds the incremental workspace of difference
//!   constraints.
//! - [`yen`] holds Yen's k shortest simple paths.
//! - `formats` holds the `p ratio` file form, a weight and a transit time per arc, with
//!   the `formats` feature.
//! - [`brute_force`] holds the oracles that tests compare the algorithms with.
//!
//! An infinite weight makes its edge absent, and a node the source cannot reach has an
//! infinite distance. The `runner` feature adds the `campion-runner` adapters, which read
//! DIMACS `p sp` files through `campion-graph`, and `p ratio` files through `formats`.
//!
//! [`Instance`]: single_source::Instance

pub mod all_pairs;
pub mod astar;
pub mod bellman_ford;
pub mod bidirectional;
pub mod brute_force;
pub mod contraction_hierarchy;
pub mod dag_paths;
pub mod difference_constraints;
pub mod dijkstra;
pub mod floyd_warshall;
#[cfg(feature = "formats")]
pub mod formats;
pub mod girth;
mod howard;
pub mod johnson;
mod labels;
pub mod min_mean_cycle;
pub mod min_ratio_cycle;
#[cfg(feature = "runner")]
pub mod runner;
pub mod single_source;
pub mod yen;
