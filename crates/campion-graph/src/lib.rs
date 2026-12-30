//! Graph data structures for Campion.
//!
//! [`Graph`] is an undirected multigraph and [`Digraph`] a directed one. Both
//! are immutable and carry no payload: weights and other per-edge data live in
//! the caller's slices, indexed by [`EdgeId`]. Parallel edges and self-loops are
//! kept, each with its own id.
//!
//! Nodes and edges have dense ids, and edge ids follow input order. Each edge
//! `e` has two arcs, one per direction: `2e` runs from `ends(e)[0]` to
//! `ends(e)[1]`, and `2e + 1` runs the other way. So `a ^ 1` is the reverse of
//! arc `a` and `a >> 1` is its edge, which [`ArcId::rev`] and [`ArcId::edge`]
//! compute. Arc ids are not storage positions, so sorting a node's arcs changes
//! no id.
//!
//! Build a graph from endpoint arrays, or edge by edge with [`GraphBuilder`]:
//!
//! ```
//! use campion_graph::{ArcId, EdgeId, Graph, NodeId};
//!
//! let graph = Graph::from_edges(3, &[2, 0], &[0, 1])?;
//!
//! assert_eq!(graph.ends(EdgeId::new(0)), [NodeId::new(2), NodeId::new(0)]);
//! assert_eq!(graph.neighbours(NodeId::new(0)), [NodeId::new(1), NodeId::new(2)]);
//! assert_eq!(graph.arcs(NodeId::new(0)), [ArcId::new(2), ArcId::new(1)]);
//! # Ok::<(), campion_graph::GraphError>(())
//! ```
//!
//! [`bfs`] and [`dfs`] search a [`Graph`], and [`directed_bfs`] and
//! [`directed_dfs`] search a [`Digraph`] along its out-arcs. [`dfs_visit`] and
//! [`directed_dfs_visit`] report each step of a depth-first search as a
//! [`DfsEvent`], and stop when asked. [`BfsWorkspace`] repeats breadth-first
//! searches of a [`SimpleGraph`] without allocating. [`components`]
//! labels connected components, and [`two_colour`] returns [`Sides`] or an
//! [`OddCycle`]:
//!
//! ```
//! use campion_graph::{Graph, NodeId, bfs, two_colour};
//!
//! let path = Graph::from_edges(3, &[0, 1], &[1, 2])?;
//! assert_eq!(bfs(&path, NodeId::new(0)).levels, [Some(0), Some(1), Some(2)]);
//! assert!(two_colour(&path).unwrap().is_right(NodeId::new(1)));
//!
//! let triangle = Graph::from_edges(3, &[0, 1, 2], &[1, 2, 0])?;
//! assert_eq!(two_colour(&triangle).unwrap_err().arcs.len(), 3);
//! # Ok::<(), campion_graph::GraphError>(())
//! ```
//!
//! [`fundamental_cycles`] gives a fundamental cycle basis as edge ids, one cycle
//! per edge outside a spanning forest.
//!
//! [`spanning::minimum_spanning_forest`] runs Kruskal's algorithm over a slice of
//! weights, and the result can be checked without trusting it:
//!
//! ```
//! use campion_core::{Solution, SolutionChecker};
//! use campion_graph::spanning::{Instance, minimum_spanning_forest};
//! use campion_graph::{EdgeId, Graph};
//!
//! let triangle = Graph::from_edges(3, &[0, 1, 2], &[1, 2, 0])?;
//! let weights = [4_i64, 1, 2];
//!
//! let forest = minimum_spanning_forest(&triangle, &weights)?;
//! assert_eq!(forest.edges, [EdgeId::new(1), EdgeId::new(2)]);
//! assert_eq!(forest.weight, 3);
//!
//! let claimed = Solution::new(forest.edges, forest.weight).unwrap();
//! assert_eq!(Instance::new(&triangle, &weights)?.check(&claimed), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`spanning::filter_kruskal`] and [`spanning::prim`] return the same edges, and
//! [`spanning::dense_prim`] serves complete graphs given as a cost matrix.
//! [`spanning::minimum_one_tree`] gives the 1-tree of the Held-Karp bound, and
//! [`spanning::random_spanning_tree`] a uniformly random spanning tree.
//! [`spanning::k_best_spanning_trees`] lists the k cheapest spanning trees in order
//! of weight.
//!
//! [`matching::maximum_bipartite_matching`] runs Hopcroft-Karp on a graph split
//! by [`Sides`], and returns a König cover that proves its matching maximum.
//! [`matching::MatchingWorkspace`] repeats the solve without allocating, and
//! restores a maximum matching after a [`Mask`] hides part of the graph:
//!
//! ```
//! use campion_graph::matching::{Instance, maximum_bipartite_matching};
//! use campion_graph::{EdgeId, Graph, two_colour};
//!
//! let path = Graph::from_edges(4, &[0, 1, 2], &[1, 2, 3])?;
//! let sides = two_colour(&path)?;
//!
//! let matching = maximum_bipartite_matching(&path, &sides)?;
//! assert_eq!(matching.edges, [EdgeId::new(0), EdgeId::new(2)]);
//!
//! let instance = Instance::new(&path);
//! assert_eq!(instance.check_cover(&matching.edges, &matching.cover), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`matching::maximum_matching`] runs Edmonds' algorithm on any graph, and returns a
//! Gallai-Edmonds set that proves its matching maximum.
//! [`matching::GeneralMatchingWorkspace`] repeats the solve without allocating, and
//! starts from a partial matching:
//!
//! ```
//! use campion_graph::matching::{Instance, maximum_matching};
//! use campion_graph::Graph;
//!
//! let triangle = Graph::from_edges(3, &[0, 1, 2], &[1, 2, 0])?;
//!
//! let matching = maximum_matching(&triangle);
//! assert_eq!(matching.edges.len(), 1);
//!
//! let instance = Instance::new(&triangle);
//! assert_eq!(instance.check_barrier(&matching.edges, &matching.barrier), Ok(()));
//! assert!(instance.check_barrier(&[], &matching.barrier).is_err());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`matching::maximum_weight_matching`] finds a matching of greatest weight on any graph,
//! and [`matching::maximum_cardinality_matching`] a heaviest matching among the largest,
//! by the weighted blossom. Duals certify the first, and duals and a barrier the second,
//! on `i64` always and on `f64` as [`matching`] says.
//! [`matching::minimum_weight_perfect_matching`] finds a perfect matching of least weight
//! in the same way, or a barrier that proves that none exists:
//!
//! ```
//! use campion_graph::matching::{WeightedInstance, maximum_weight_matching};
//! use campion_graph::{EdgeId, Graph};
//!
//! let path = Graph::from_edges(4, &[0, 1, 2], &[1, 2, 3])?;
//! let weights = [1, 10, 1];
//!
//! let matching = maximum_weight_matching(&path, &weights)?;
//! assert_eq!(matching.edges, [EdgeId::new(1)]);
//!
//! let instance = WeightedInstance::new(&path, &weights)?;
//! assert_eq!(instance.check_maximum_weight(&matching.edges, &matching.duals), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`assignment::minimum_assignment`] finds a least-cost assignment by shortest
//! augmenting paths, for a graph split by [`Sides`], and
//! [`assignment::dense_minimum_assignment`] for a cost matrix. Both take rectangular
//! shapes and forbidden pairs, and their potentials certify the result.
//! [`assignment::AssignmentWorkspace`] and [`assignment::DenseAssignmentWorkspace`]
//! repeat the solve without allocating, solve again from the last result after costs
//! change, and give the least cost of an assignment that uses each pair:
//!
//! ```
//! use campion_graph::assignment::{AssignmentOutcome, DenseInstance, dense_minimum_assignment};
//!
//! // Two rows and three columns, with one forbidden pair.
//! let costs = [4.0, f64::INFINITY, 1.0, 2.0, 0.0, 5.0];
//!
//! let AssignmentOutcome::Optimal(found) = dense_minimum_assignment(2, 3, &costs)? else {
//!     panic!("both rows have a column");
//! };
//! assert_eq!(found.columns, [Some(2), Some(1)]);
//! assert_eq!(found.cost, 1.0);
//!
//! let instance = DenseInstance::new(2, 3, &costs)?;
//! let certified = instance.check_potentials(&found.columns, &found.row_potentials, &found.column_potentials);
//! assert_eq!(certified, Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`assignment::bottleneck_assignment`] finds an assignment whose largest pair cost is
//! least, by a threshold search over Hopcroft-Karp matchings, and a Hall violator below
//! that cost certifies it. [`assignment::k_best_assignments`] lists the k cheapest
//! distinct assignments by Murty's partitioning, solving each subproblem from its parent's
//! matching and potentials.
//!
//! [`flow::maximum_flow`] finds a maximum flow by Dinitz's algorithm, on a [`Digraph`]
//! or a [`Graph`], with the minimum cuts closest to each terminal.
//! [`flow::FlowWorkspace`] repeats the solve without allocating. [`flow::push_relabel`]
//! and [`flow::PushRelabelWorkspace`] find the same value and cuts by push-relabel, with
//! highest-label or first-in, first-out selection. A cut of the flow's value certifies
//! the flow and the cut alike, on `i64` always and on `f64` as [`flow`] says:
//!
//! ```
//! use campion_graph::flow::{FlowOutcome, Instance, maximum_flow};
//! use campion_graph::{Digraph, NodeId};
//!
//! let graph = Digraph::from_edges(3, &[0, 0, 1], &[1, 2, 2])?;
//! let capacities = [4_i64, 1, 2];
//! let instance = Instance::directed(&graph, &capacities, NodeId::new(0), NodeId::new(2))?;
//!
//! let FlowOutcome::Optimal(found) = maximum_flow(&instance) else {
//!     panic!("every capacity is finite");
//! };
//! assert_eq!(found.value, 3);
//! assert_eq!(found.flows, [2, 1, 2]);
//! assert_eq!(instance.check_cut(&found.flows, &found.closest_to_source), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`cut::global_minimum_cut`] finds the lightest way to split a [`Graph`] in two, by
//! Stoer and Wagner's algorithm. A cut's value can be recomputed from the input, and
//! tests compare its minimality with [`brute_force`] and with [`flow`]:
//!
//! ```
//! use campion_graph::Graph;
//! use campion_graph::cut::{CutOutcome, Instance, global_minimum_cut};
//!
//! let path = Graph::from_edges(3, &[0, 1], &[1, 2])?;
//! let weights = [4_i64, 1];
//!
//! let CutOutcome::Optimal(found) = global_minimum_cut(&Instance::new(&path, &weights)?) else {
//!     panic!("every weight is finite");
//! };
//! assert_eq!(found.value, 1);
//! assert_eq!(found.side, [false, false, true]);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`cut::hao_orlin`] finds the lightest cut of a [`Digraph`], counting only the arcs
//! that leave the first set for the second, by Hao and Orlin's algorithm. It also takes a
//! [`Graph`], on which it finds Stoer and Wagner's value.
//!
//! [`cut_tree::minimum_cut_tree`] answers every pair of nodes at once, by Gusfield's
//! algorithm, with n − 1 flows. The lightest tree edge on the path between two nodes is
//! the value of a minimum cut between them, up to rounding on `f64`, and
//! [`cut_tree::Instance::check_minimum`] proves a tree on `i64`, and on `f64` as
//! [`cut_tree`] says:
//!
//! ```
//! use campion_graph::cut_tree::{Instance, minimum_cut_tree};
//! use campion_graph::{Graph, NodeId};
//!
//! let path = Graph::from_edges(3, &[0, 1], &[1, 2])?;
//! let weights = [4_i64, 1];
//! let instance = Instance::new(&path, &weights)?;
//!
//! let tree = minimum_cut_tree(&instance);
//! assert_eq!(tree.minimum_cut(NodeId::new(0), NodeId::new(2)), Some(1));
//! assert_eq!(tree.total, 5);
//! assert_eq!(instance.check_minimum(&tree.edges), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`connectivity`] builds on [`flow`] for edge-disjoint and vertex-disjoint paths, each
//! with a cut of their number that proves them, and for vertex connectivity:
//!
//! ```
//! use campion_graph::connectivity::{Instance, vertex_connectivity, vertex_disjoint_paths};
//! use campion_graph::{Graph, NodeId};
//!
//! let square = Graph::from_edges(4, &[0, 1, 2, 3], &[1, 2, 3, 0])?;
//! assert_eq!(vertex_connectivity(&square), 2);
//!
//! let instance = Instance::undirected(&square, NodeId::new(0), NodeId::new(2))?;
//! let found = vertex_disjoint_paths(&instance);
//! assert_eq!(found.paths.len(), 2);
//! assert_eq!(
//!     instance.check_vertex_disjoint(&found.paths, &found.separator, &found.direct_edges),
//!     Ok(())
//! );
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`closure`] builds on [`flow`] too, for a heaviest closure of a node-weighted [`Digraph`]
//! and a densest subgraph of a [`Graph`], each with a minimum cut that proves it.
//!
//! [`circulation::solve`] finds a flow on a [`Digraph`] that meets lower and upper bounds
//! per edge and a supply per node, by one maximum flow, or a barrier set of nodes that
//! proves that none exists, by Hoffman's condition. [`circulation::Instance`] checks
//! either. [`circulation::CirculationWorkspace`] re-solves as upper bounds fall and rise,
//! starting from its previous flow, and reports which edges no feasible flow can move off
//! their bound, with a separating set of nodes for each.
//!
//! [`biconnectivity::decompose`] finds the bridges, cut vertices, biconnected and
//! 2-edge-connected components and block-cut tree of a [`Graph`], with chains that let
//! [`biconnectivity::Instance`] prove the bridges exact.
//!
//! [`scc::strongly_connected_components`] finds the strongly connected components of a
//! [`Digraph`] by Tarjan's algorithm, with no recursion. [`scc::topological_order`] orders
//! its nodes or returns a cycle, [`scc::condensation`] contracts each component, and
//! [`scc::SccWorkspace`] repeats the solve without allocating, under a [`Mask`]:
//!
//! ```
//! use campion_core::{Solution, SolutionChecker};
//! use campion_graph::Digraph;
//! use campion_graph::scc::{Instance, strongly_connected_components};
//!
//! let graph = Digraph::from_edges(3, &[0, 1, 2], &[1, 2, 1])?;
//!
//! let components = strongly_connected_components(&graph);
//! assert_eq!(components.labels, [0, 1, 1]);
//!
//! let claimed = Solution::new(components.labels, i64::from(components.count)).unwrap();
//! assert_eq!(Instance::new(&graph).check(&claimed), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`dulmage_mendelsohn::decompose`] splits a graph divided by [`Sides`] into the parts that
//! every maximum matching treats alike, and so says which edges some maximum matching
//! contains, as an alldifferent propagator needs.
//! [`dulmage_mendelsohn::DecompositionWorkspace`] repeats it under a [`View`] without
//! allocating.
//!
//! [`transitive::closure`] answers which nodes of a [`Digraph`] reach which, and
//! [`transitive::reduction`] picks input edges that keep the same reachability, minimal
//! on a graph with no cycle. Both build on [`scc::condensation`].
//! [`feedback_arc_set::greedy`] picks edges whose removal leaves no cycle, by the greedy
//! order of Eades, Lin and Smyth.
//!
//! [`cycles::simple_cycles`] streams every simple cycle of a [`Digraph`] to a callback
//! that can stop it, by Johnson's algorithm on top of [`scc`].
//!
//! [`colour_refinement::stable_colouring`] finds the coarsest stable colouring of a
//! [`Graph`] by colour refinement, and [`colour_refinement::refine`] refines a given
//! colouring. Both name the colours canonically.
//!
//! [`arborescence::minimum_arborescence`] finds the lightest way to reach every node of a
//! [`Digraph`] from a root, by Tarjan's form of Edmonds' algorithm, or the nodes the root
//! cannot reach. Weights can be negative. Duals prove the result minimum on `i64`, and on
//! `f64` as [`arborescence`] says:
//!
//! ```
//! use campion_graph::arborescence::{ArborescenceOutcome, Instance, minimum_arborescence};
//! use campion_graph::{Digraph, EdgeId, NodeId};
//!
//! let graph = Digraph::from_edges(3, &[0, 1, 2, 0], &[1, 2, 1, 2])?;
//! let weights = [4_i64, 1, 1, 9];
//! let instance = Instance::new(&graph, &weights, NodeId::new(0))?;
//!
//! let ArborescenceOutcome::Optimal(found) = minimum_arborescence(&instance) else {
//!     panic!("the root reaches every node");
//! };
//! assert_eq!(found.edges, [EdgeId::new(0), EdgeId::new(1)]);
//! assert_eq!(found.weight, 5);
//! assert_eq!(instance.check_optimal(&found.edges, &found.duals), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`arborescence::k_best_arborescences`] lists the k cheapest arborescences in order of
//! weight.
//!
//! [`dominators::dominator_tree`] finds the immediate dominator of every node that a root
//! of a [`Digraph`] reaches, by Lengauer and Tarjan's algorithm, with a low-high order that
//! [`dominators::Instance::check_low_high`] confirms in linear time without computing
//! dominators. [`dominators::DominatorWorkspace`] repeats the solve without allocating,
//! under a [`View`] that [`dominators::Instance::in_view`] applies:
//!
//! ```
//! use campion_graph::dominators::{Instance, dominator_tree};
//! use campion_graph::{Digraph, NodeId};
//!
//! // Node 2 is reached from node 0 directly and by way of node 1, and node 3 only from 2.
//! let graph = Digraph::from_edges(4, &[0, 0, 1, 2], &[1, 2, 2, 3])?;
//! let instance = Instance::new(&graph, NodeId::new(0))?;
//!
//! let tree = dominator_tree(&instance);
//! let root = Some(NodeId::new(0));
//! assert_eq!(tree.immediate_dominators, [None, root, root, Some(NodeId::new(2))]);
//! assert_eq!(instance.check_low_high(&tree.immediate_dominators, &tree.low_high_order), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`two_sat::solve`] decides a 2-SAT formula over the strongly connected components of
//! its implication graph, by Aspvall, Plass and Tarjan's algorithm, and returns a
//! satisfying assignment or a cycle of implications from a literal to its negation and
//! back, which [`two_sat::Formula`] checks:
//!
//! ```
//! use campion_graph::two_sat::{Formula, Literal, Satisfiability, solve};
//!
//! // x alone, and not x or not x: no assignment satisfies both.
//! let x = Literal::positive(0);
//! let formula = Formula::new(1, vec![[x, x], [!x, !x]])?;
//!
//! let Satisfiability::Unsatisfiable(cycle) = solve(&formula) else {
//!     panic!("x cannot be both true and false");
//! };
//! assert_eq!(formula.check_cycle(&cycle), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`euler::solve`] finds an Euler circuit or trail of a [`Graph`] or a [`Digraph`] by
//! Hierholzer's algorithm, with no recursion, or an obstruction that proves that none
//! exists. [`euler::Instance`] checks either:
//!
//! ```
//! use campion_graph::Graph;
//! use campion_graph::euler::{EulerOutcome, Instance, solve};
//!
//! // Two triangles that share node 0, with a self-loop on node 1, which a trail uses too.
//! let graph = Graph::from_edges(5, &[0, 1, 2, 0, 3, 4, 1], &[1, 2, 0, 3, 4, 0, 1])?;
//! let instance = Instance::Undirected(graph);
//!
//! let EulerOutcome::Circuit(circuit) = solve(&instance) else {
//!     panic!("every node has even degree");
//! };
//! assert_eq!(circuit.len(), 7);
//! assert_eq!(instance.check_circuit(&circuit), Ok(()));
//! # Ok::<(), campion_graph::GraphError>(())
//! ```
//!
//! [`vertex_cover::matching_cover`] and [`vertex_cover::local_ratio_cover`] find vertex
//! covers within twice the smallest size and the least weight, each with a lower bound
//! that proves it.
//!
//! [`tree::LowestCommonAncestors`] answers lowest common ancestor queries in constant time
//! after O(n log n) preprocessing, and [`tree::isomorphic`] and [`tree::rooted_isomorphic`]
//! decide whether two trees are the same up to relabelling, by canonical forms.
//!
//! [`SimpleGraph`] and [`SimpleDigraph`] give the simple graph underneath a multigraph,
//! with each distinct neighbour once and no self-loop, as the network measures count.
//! [`degree`] computes exact degree statistics and degree assortativity on them, with
//! ratios as an exact [`Ratio`]. [`triangles`] counts the triangles that hold each node,
//! and gives local and average clustering and transitivity, on the same view.
//! [`truss`] gives each edge its truss number by Wang and Cheng's peeling, with a
//! peeling order that its checker confirms.
//!
//! [`BitGraph`] keeps a simple graph as one adjacency bitset row per node, for algorithms
//! that intersect neighbourhoods, and gives its induced subgraphs and complement.
//!
//! [`degeneracy::core_decomposition`] finds every node's core number and a degeneracy order
//! of a [`Graph`] by Batagelj and Zaveršnik's peeling, and [`degeneracy::Instance`] proves
//! them correct:
//!
//! ```
//! use campion_graph::Graph;
//! use campion_graph::degeneracy::{Instance, core_decomposition};
//!
//! // A triangle with a pendant node 3 on node 0.
//! let graph = Graph::from_edges(4, &[0, 1, 2, 0], &[1, 2, 0, 3])?;
//!
//! let cores = core_decomposition(&graph);
//! assert_eq!(cores.core_numbers, [2, 2, 2, 1]);
//! assert_eq!(cores.degeneracy, 2);
//!
//! let instance = Instance::new(&graph);
//! assert_eq!(instance.check_decomposition(&cores.core_numbers, &cores.order, cores.degeneracy), Ok(()));
//! # Ok::<(), campion_graph::GraphError>(())
//! ```
//!
//! [`colouring`] colours a [`Graph`] greedily by DSATUR, largest-first, smallest-last or
//! recursive largest first, and [`colouring::greedy_clique`] bounds the number of colours
//! from below:
//!
//! ```
//! use campion_graph::Graph;
//! use campion_graph::colouring::{dsatur, greedy_clique};
//!
//! // A five-cycle, which needs three colours, though its largest clique has two nodes.
//! let graph = Graph::from_edges(5, &[0, 1, 2, 3, 4], &[1, 2, 3, 4, 0])?;
//!
//! assert_eq!(dsatur(&graph).colour_count, 3);
//! assert_eq!(greedy_clique(&graph).len(), 2);
//! # Ok::<(), campion_graph::GraphError>(())
//! ```
//!
//! [`edge_colouring::colour_edges`] colours the edges of a [`Graph`] so that no two of one
//! colour share a node, with exactly the maximum degree of colours if the graph is bipartite,
//! and with at most one more by Misra and Gries's algorithm if it is simple.
//!
//! [`chordal::recognise`] decides whether a [`Graph`] is chordal, with a perfect elimination
//! order or a chordless cycle as proof. On a chordal graph the order gives a maximum clique,
//! an optimal colouring and a maximum independent set:
//!
//! ```
//! use campion_graph::Graph;
//! use campion_graph::chordal::recognise;
//!
//! // A four-cycle with the chord between nodes 0 and 2.
//! let graph = Graph::from_edges(4, &[0, 1, 2, 3, 0], &[1, 2, 3, 0, 2])?;
//!
//! let order = recognise(&graph).unwrap();
//! assert_eq!(order.maximum_clique().len(), 3);
//! assert_eq!(order.colouring().colour_count, 3);
//! assert_eq!(order.maximum_independent_set().len(), 2);
//! # Ok::<(), campion_graph::GraphError>(())
//! ```
//!
//! [`planarity::solve`] decides whether a [`Graph`] is planar by the left-right test, and
//! returns the order of the edges around each node of a drawing without crossings, or a
//! subdivision of K5 or K3,3. [`planarity::Instance`] checks either:
//!
//! ```
//! use campion_graph::Graph;
//! use campion_graph::planarity::{Instance, PlanarityOutcome, solve};
//!
//! // Two triangles that share the edge between nodes 1 and 2.
//! let graph = Graph::from_edges(4, &[0, 1, 2, 1, 2], &[1, 2, 0, 3, 3])?;
//!
//! let PlanarityOutcome::Planar(embedding) = solve(&graph) else {
//!     panic!("the triangles lie side by side");
//! };
//! assert_eq!(embedding.face_count, 3);
//! assert_eq!(Instance::new(&graph).check_embedding(&embedding), Ok(()));
//! # Ok::<(), campion_graph::GraphError>(())
//! ```
//!
//! [`tree_decomposition::min_fill`] and [`tree_decomposition::min_degree`] build a tree
//! decomposition from a greedy elimination order, [`tree_decomposition::mcs_m`] from a
//! minimal one, and its width bounds the treewidth from above:
//!
//! ```
//! use campion_graph::Graph;
//! use campion_graph::tree_decomposition::min_fill;
//!
//! // A four-cycle with the chord between nodes 0 and 2 needs no fill.
//! let graph = Graph::from_edges(4, &[0, 1, 2, 3, 0], &[1, 2, 3, 0, 2])?;
//!
//! let elimination = min_fill(&graph);
//! assert!(elimination.fill_edges.is_empty());
//! assert_eq!(elimination.decomposition.width(), 2);
//! # Ok::<(), campion_graph::GraphError>(())
//! ```
//!
//! [`UnionFind`], [`RollbackUnionFind`], [`FourAryHeap`], [`BucketQueue`] and
//! [`EliminationGraph`] are building blocks of these algorithms, and
//! [`brute_force`] holds the oracles that tests compare the algorithms with.
//!
//! The default `formats` feature adds [`formats`], which reads and writes the
//! DIMACS `p edge`, `p asn`, `p max`, `p min`, `p sp` and `p cnf` forms, whitespace edge lists,
//! Matrix Market coordinate files and METIS graphs. The `generators` feature adds seeded graph and weight
//! generators. The `runner` feature adds the `campion-runner` adapters.

pub mod arborescence;
pub mod assignment;
pub mod biconnectivity;
mod bipartite;
mod bit_graph;
pub mod brute_force;
mod builder;
pub mod chordal;
pub mod circulation;
pub mod closure;
pub mod colour_refinement;
pub mod colouring;
pub mod connectivity;
pub mod cut;
pub mod cut_tree;
mod cycle_basis;
pub mod cycles;
pub mod degeneracy;
pub mod degree;
mod digraph;
pub mod dominators;
pub mod dulmage_mendelsohn;
pub mod edge_colouring;
mod elimination_graph;
pub mod euler;
pub mod feedback_arc_set;
pub mod flow;
#[cfg(feature = "formats")]
pub mod formats;
#[cfg(feature = "generators")]
pub mod generators;
mod graph;
mod heap;
mod ids;
mod layout;
mod mask;
pub mod matching;
pub mod maximal_cliques;
pub mod planarity;
mod ratio;
mod rollback_union_find;
#[cfg(feature = "runner")]
pub mod runner;
pub mod scc;
mod simple;
pub mod spanning;
pub mod transitive;
mod traversal;
pub mod tree;
pub mod tree_decomposition;
pub mod triangles;
pub mod truss;
pub mod two_sat;
mod union_find;
pub mod vertex_cover;

pub use bipartite::{OddCycle, Sides, SidesError, two_colour};
pub use bit_graph::{BitGraph, InducedSubgraph};
pub use builder::{GraphBuilder, GraphError};
pub use cycle_basis::fundamental_cycles;
pub use digraph::Digraph;
pub use elimination_graph::{EliminationGraph, EliminationStep};
pub use graph::Graph;
pub use heap::{BucketQueue, FourAryHeap};
pub use ids::{ArcId, EdgeId, NodeId};
pub use mask::{Mask, View, ViewError};
pub use ratio::Ratio;
pub use rollback_union_find::{Mark, RollbackUnionFind};
pub use simple::{SimpleDigraph, SimpleGraph};
pub use traversal::{
    Bfs, BfsWorkspace, Components, Dfs, DfsEvent, Parent, bfs, components, dfs, dfs_visit, directed_bfs, directed_dfs,
    directed_dfs_visit,
};
pub use union_find::UnionFind;

/// The largest component magnitude bounds every priority, even for negative
/// trailing components of lexicographically positive costs. Scalars use their
/// existing range checks.
fn component_magnitude<C: campion_core::Cost + Copy>(cost: C) -> u64 {
    cost.components()
        .and_then(|parts| parts.iter().map(|x| x.unsigned_abs()).max())
        .unwrap_or(0)
}
