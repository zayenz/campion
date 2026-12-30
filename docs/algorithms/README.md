# Algorithm pages

One page per algorithm, grouped by family. Each page states its maturity;
[`algorithms.toml`](../../algorithms.toml) is the registry.

| Family | Crate | Pages | CLI subcommand | Python & C++ |
|---|---|---:|---|---|
| [PBQP](#pbqp) | `campion-pbqp` | 9 | `campion pbqp` | yes |
| [Graphs](#graphs) | `campion-graph` | 29 | `campion graph` | yes |
| [Path search](#path-search) | `campion-path-search` | 11 | `campion path-search` | yes |
| [Clique, independent set and vertex cover](#clique-independent-set-and-vertex-cover) | `campion-clique` | 3 | `campion clique` | yes |
| [Minimum-cost flow](#minimum-cost-flow) | `campion-flow` | 3 | `campion flow` | yes |
| [Project scheduling](#project-scheduling) | `campion-project-scheduling` | 7 | `campion project` | yes |
| [Machine scheduling](#machine-scheduling) | `campion-machine-scheduling` | 15 | `campion machine` | yes |
| [Shop scheduling](#shop-scheduling) | `campion-shop-scheduling` | 5 | `campion shop` | yes |
| [Stable matching](#stable-matching) | `campion-stable-matching` | 3 | `campion stable-matching` | yes |
| [Clustering](#clustering) | `campion-clustering` | 10 | `campion clustering` | yes |
| [Network analysis](#network-analysis) | `campion-network` | 10 | `campion network` | yes |

## PBQP

- [PBQP branch and bound with dom/wdeg, EDAC and the LAP clique bound](pbqp-dfs-bab-wdeg-edac-lap.md) (default exact solver for integer costs)
- [PBQP branch and bound with dom/wdeg and EDAC](pbqp-dfs-bab-wdeg-edac.md) (default for lexicographic and `f64` costs)
- [PBQP branch and bound with dom/wdeg, EDAC and an alternating root](pbqp-dfs-bab-wdeg-edac-alt.md)
- [PBQP branch and bound with dom/wdeg, EDAC and a local-search seed](pbqp-dfs-bab-wdeg-edac-ls.md)
- [PBQP brute-force solver](pbqp-brute-force.md)
- [PBQP depth-first branch and bound](pbqp-dfs-bab.md)
- [PBQP fusion moves](pbqp-fusion.md)
- [PBQP parallel hybrid best-first search with dom/wdeg and EDAC](pbqp-phbfs-wdeg-edac.md)
- [PBQP RN heuristic](pbqp-rn-heuristic.md)
- [PBQP exact solver techniques and experimental configurations](pbqp-exact-techniques.md) (guide)

## Graphs

- [2-SAT over strongly connected components](graph-two-sat.md)
- [Bottleneck assignment](graph-bottleneck-assignment.md)
- [Chordal recognition](graph-chordal.md)
- [Core decomposition and degeneracy](graph-degeneracy.md)
- [Dinic maximum flow and minimum s-t cuts](graph-dinic.md)
- [Dominator trees](graph-dominators.md)
- [Edge colouring](graph-edge-colouring.md)
- [Edmonds' maximum matching on general graphs](graph-edmonds.md)
- [Euler trails and circuits](graph-euler.md)
- [Feasible circulations and b-flows](graph-circulation.md)
- [Filter-Kruskal's minimum spanning forest](graph-filter-kruskal.md)
- [Greedy colouring](graph-dsatur.md)
- [Gusfield cut tree, disjoint paths and vertex connectivity](graph-cut-tree.md)
- [Hao-Orlin directed global minimum cut](graph-hao-orlin.md)
- [Hopcroft-Karp maximum bipartite matching](graph-hopcroft-karp.md)
- [k-best assignments](graph-k-best-assignment.md)
- [k-truss decomposition](graph-k-truss.md)
- [Kruskal's minimum spanning forest](graph-kruskal.md)
- [Maximal cliques](graph-maximal-cliques.md)
- [Min-fill and min-degree tree decompositions](graph-tree-decomposition.md)
- [Minimum arborescence](graph-arborescence.md)
- [Minimum-cost assignment](graph-assignment.md)
- [Planarity](graph-planarity.md)
- [Prim's minimum spanning forest](graph-prim.md)
- [Push-relabel maximum flow](graph-push-relabel.md)
- [Stoer-Wagner global minimum cut](graph-stoer-wagner.md)
- [Strongly connected components](graph-scc.md)
- [Triangles, clustering and transitivity](graph-triangles.md)
- [Weighted matching on general graphs](graph-weighted-blossom.md)

## Path search

- [A* search](path-search-astar.md)
- [Bellman-Ford shortest paths](path-search-bellman-ford.md)
- [Bidirectional Dijkstra](path-search-bidirectional.md)
- [Contraction hierarchies](path-search-contraction-hierarchy.md)
- [Dijkstra's shortest paths](path-search-dijkstra.md)
- [Floyd-Warshall all-pairs shortest paths](path-search-floyd-warshall.md)
- [Johnson all-pairs shortest paths](path-search-johnson.md)
- [Minimum mean cycle](path-search-min-mean-cycle.md)
- [Minimum ratio cycle](path-search-min-ratio-cycle.md)
- [Shortest and longest paths in DAGs](path-search-dag-paths.md)
- [Yen's k shortest simple paths](path-search-yen.md)

## Clique, independent set and vertex cover

- [Maximum clique](clique-max-clique.md)
- [Maximum independent set](clique-max-independent-set.md)
- [Minimum vertex cover](clique-min-vertex-cover.md)

## Minimum-cost flow

- [Chinese postman](flow-chinese-postman.md)
- [Network simplex](flow-network-simplex.md)
- [Successive shortest paths](flow-ssp.md)

## Project scheduling

- [Forward-backward improvement](project-forward-backward.md)
- [Lower bounds for RCPSP: LB0, LB1 and interval energy](project-lower-bounds.md) (guide)
- [Multipass](project-multipass.md)
- [Seeded sampling over activity lists (experimental)](project-sampling.md)
- [Simple temporal networks](project-stn.md)
- [The critical path method](project-cpm.md)
- [The parallel schedule-generation scheme](project-parallel-sgs.md)
- [The serial schedule-generation scheme](project-serial-sgs.md)

## Machine scheduling

- [Activity selection](machine-activity-selection.md)
- [Carlier's branch and bound](machine-carlier.md)
- [Graham's list scheduling](machine-list.md)
- [Interval partitioning](machine-interval-partitioning.md)
- [Jackson's EDD rule](machine-edd.md)
- [Jackson's preemptive schedule](machine-jps.md)
- [Lawler and Moore's dynamic program](machine-lawler-moore.md)
- [Lawler's algorithm](machine-lawler.md)
- [McNaughton's wrap-around rule](machine-mcnaughton.md)
- [Moore and Hodgson's algorithm](machine-moore-hodgson.md)
- [Smith's rule](machine-smith.md)
- [The assignment reduction for R‖ΣCj](machine-assignment.md)
- [The dynamic program over job subsets](machine-subset-dp.md)
- [The longest processing time rule](machine-lpt.md)
- [The shortest processing time rule](machine-spt.md)
- [Weighted interval scheduling](machine-weighted-intervals.md)

## Shop scheduling

- [Giffler and Thompson's algorithm](shop-giffler-thompson.md)
- [Johnson's rule](shop-johnson.md)
- [NEH with Taillard's acceleration](shop-neh.md)
- [Shifting bottleneck](shop-shifting-bottleneck.md)
- [Tabu search with the N5 neighbourhood](shop-tabu-search.md)

## Stable matching

- [Gale-Shapley](stable-matching-gale-shapley.md)
- [Optimal stable marriage](stable-matching-optimal.md)
- [Stable roommates](stable-matching-roommates.md)

## Clustering

- [Brute force for k-means, k-medoids and k-center](clustering-brute-force.md)
- [DBSCAN](clustering-dbscan.md)
- [e-means](clustering-e-means.md), preview for the measured regime: n = 100,000 and
  k = 4096 on SIFT and DEEP only, with seconds from a heavily loaded machine and Faiss 5
  to 11 times faster; no Python or C++ binding yet
- [Exact one-dimensional k-means](clustering-kmeans-1d.md)
- [FasterPAM for k-medoids](clustering-fasterpam.md)
- [Gonzalez's k-center](clustering-gonzalez.md)
- [Hamerly's accelerated k-means](clustering-hamerly.md)
- [Hierarchical linkage](clustering-linkage.md)
- [Lloyd's algorithm for k-means](clustering-lloyd.md)
- [Mini-batch k-means](clustering-minibatch.md)

## Network analysis

- [Closeness and harmonic closeness by a search from every node](network-closeness.md)
- [Communities by Louvain](network-louvain.md)
- [Connected communities by Leiden](network-leiden.md)
- [Diameter by iFUB](network-diameter.md)
- [Eccentricities, radius, centre and periphery by Takes-Kosters bounding](network-eccentricity.md)
- [Eigenvector centrality by power iteration on A + I](network-eigenvector.md)
- [HITS hubs and authorities by power iteration on AᵀA](network-hits.md)
- [Katz centrality by fixed-point iteration](network-katz.md)
- [Node and edge betweenness by Brandes' algorithm](network-betweenness.md)
- [PageRank by power iteration](network-pagerank.md)

## Resource-constrained paths

`campion-resource-constrained-path` is a library without registry entries, CLI or bindings
yet, so it has no algorithm pages.

- [Resource-constrained path solvers compared with ESPPRC](resource-constrained-path-espprc.md) (comparison)
