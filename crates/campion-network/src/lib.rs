//! Network analysis on the graphs of `campion-graph`.
//!
//! [`distance`] holds the input of the distance measures: a
//! [`Graph`](campion_graph::Graph) or a [`Digraph`](campion_graph::Digraph), unweighted or
//! with strictly positive integer weights, and the multigraph semantics of its distances.
//! [`diameter::solve`] finds the exact diameter, the largest distance between two nodes,
//! by iFUB on a graph and by a search from every node on a digraph, with a witness pair
//! and a certificate that
//! [`Instance::check_diameter`](distance::Instance::check_diameter) confirms. Self-loops
//! never shorten a distance, and parallel edges count once, or by the lightest with
//! weights:
//!
//! ```
//! use campion_graph::Graph;
//! use campion_network::diameter;
//! use campion_network::distance::Instance;
//!
//! // A cycle of six nodes, with a parallel edge and a self-loop that change nothing.
//! let graph = Graph::from_edges(6, &[0, 1, 2, 3, 4, 5, 0, 3], &[1, 2, 3, 4, 5, 0, 1, 3])?;
//! let instance = Instance::undirected(&graph);
//!
//! let found = diameter::solve(&instance)?;
//! assert_eq!(found.length, 3);
//! assert_eq!(instance.check_diameter(&found), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`eccentricity::solve`] finds every node's eccentricity, by Takes-Kosters bounding on a
//! graph and by a search from every node on a digraph, with the same distances, and the
//! [`Eccentricities`](eccentricity::Eccentricities) give the radius, the centre and the
//! periphery. They also list the searches' sources, from which
//! [`Instance::check_eccentricities`](distance::Instance::check_eccentricities) confirms
//! every eccentricity.
//!
//! [`closeness::solve`] finds every node's closeness, an exact rational with the
//! Wasserman-Faust correction for nodes that do not reach it, and its harmonic closeness,
//! by a search from every node, with the same distances taken to each node.
//! [`Instance::check_closeness`](distance::Instance::check_closeness) compares it with a
//! slower recomputation from all-pairs distances.
//!
//! [`betweenness::solve`] finds every node's and every edge's betweenness by Brandes'
//! algorithm, over the same shortest paths, with exact `u128` path counts that report
//! overflow or `f64` counts that report a value that is not finite.
//! [`Instance::check_betweenness`](distance::Instance::check_betweenness) compares it with
//! a slower recomputation from all-pairs distances and path counts.
//!
//! [`pagerank::solve`] finds PageRank and personalised PageRank scores by power
//! iteration, with a residual that
//! [`Links::check_pagerank`](pagerank::Links::check_pagerank) recomputes. It counts every
//! link, self-loops and parallel edges included, as NetworkX's `pagerank` does on a
//! multigraph.
//!
//! [`eigenvector::solve`] finds the eigenvector centrality of a connected graph by power
//! iteration on A + I, which converges on bipartite graphs too, with its residual
//! ‖Ax − λx‖₂ that [`Links::check_eigenvector`](pagerank::Links::check_eigenvector)
//! recomputes. Its adjacency matrix counts links as PageRank does.
//!
//! [`katz::solve`] finds the unnormalised Katz centrality x = αAᵀx + β1 by fixed-point
//! iteration, with an affine residual that
//! [`Links::check_katz`](pagerank::Links::check_katz) recomputes, and an error bound when
//! α times the largest in-degree is below one. It counts links as PageRank does.
//!
//! [`hits::solve`] finds HITS hubs and authorities by power iteration on AᵀA, each
//! normalised to sum 1, with the residuals of both eigen-equations that
//! [`Links::check_hits`](pagerank::Links::check_hits) recomputes, and refuses a graph on
//! which they are not unique. It counts links as PageRank does.
//!
//! [`modularity::Instance`] scores a partition of a graph's nodes by modularity and by
//! the constant Potts model, exactly as scaled integers, for unweighted graphs and for
//! non-negative integer weights, and compares two partitions by `campion-clustering`'s
//! adjusted Rand index and normalised mutual information. These are the building blocks
//! of community detection.
//!
//! [`louvain::solve`] finds communities by seeded, deterministic Louvain, comparing
//! modularity gains exactly as those scaled integers, and ends where no single node can
//! move to raise the modularity.
//!
//! [`leiden::solve`] finds communities by seeded Leiden, for modularity or the constant
//! Potts model, with the same exact gains. Every community it returns is connected, and
//! no single node can move to raise the quality.
//!
//! - [`distance`] holds the instance of the distance measures and its weight rules.
//! - [`diameter`] holds iFUB, the search from every node of a digraph, the reusable
//!   workspace and the checker.
//! - [`eccentricity`] holds Takes-Kosters bounding, the search from every node of a
//!   digraph, the reusable workspace and the checker.
//! - [`closeness`] holds the search from every node for both closeness measures, its
//!   reusable workspace and the recomputing check.
//! - [`betweenness`] holds Brandes' algorithm, its reusable workspace and the recomputing
//!   check.
//! - [`pagerank`] holds power iteration, its reusable workspace and the checker.
//! - [`eigenvector`] holds power iteration on A + I, its reusable workspace and the
//!   checker.
//! - [`katz`] holds fixed-point iteration, its reusable workspace and the checker.
//! - [`hits`] holds power iteration on AᵀA, its reusable workspace and the checker.
//! - [`modularity`] holds the quality instance and the agreement measures.
//! - [`louvain`] holds local moving, aggregation and the reusable workspace.
//! - [`leiden`] holds refinement, the split into connected parts and the reusable
//!   workspace, and shares Louvain's local moving and aggregation.
//! - [`brute_force`] holds the oracles that tests compare the measures with.
//!
//! The `generators` feature adds the `generators` module, with the planted-partition model. The
//! `runner` feature adds the `campion-runner` adapters, which read the graph layouts of
//! `campion-graph`.

pub mod betweenness;
pub mod brute_force;
pub mod closeness;
mod community_search;
pub mod diameter;
pub mod distance;
pub mod eccentricity;
pub mod eigenvector;
#[cfg(feature = "generators")]
pub mod generators;
pub mod hits;
pub mod katz;
pub mod leiden;
pub mod louvain;
pub mod modularity;
pub mod pagerank;
#[cfg(feature = "runner")]
pub mod runner;
