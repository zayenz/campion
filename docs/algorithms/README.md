# Algorithm pages

One page per algorithm, grouped by family. Each page states its maturity;
`algorithms.toml` is the registry.

## PBQP

- [PBQP brute-force solver](pbqp-brute-force.md)
- [PBQP branch and bound with dom/wdeg and EDAC](pbqp-dfs-bab-wdeg-edac.md)
- [PBQP branch and bound with dom/wdeg, EDAC and an alternating root](pbqp-dfs-bab-wdeg-edac-alt.md)
- [PBQP branch and bound with dom/wdeg, EDAC and a local-search seed](pbqp-dfs-bab-wdeg-edac-ls.md)
- [PBQP depth-first branch and bound](pbqp-dfs-bab.md)
- [PBQP fusion moves](pbqp-fusion.md)
- [PBQP parallel hybrid best-first search with dom/wdeg and EDAC](pbqp-phbfs-wdeg-edac.md)
- [PBQP RN heuristic](pbqp-rn-heuristic.md)

## Graphs

- [Minimum arborescence](graph-arborescence.md)
- [Minimum-cost assignment](graph-assignment.md)
- [Bottleneck assignment](graph-bottleneck-assignment.md)
- [Chordal recognition](graph-chordal.md)
- [Feasible circulations and b-flows](graph-circulation.md)
- [Gusfield cut tree, disjoint paths and vertex connectivity](graph-cut-tree.md)
- [Hao-Orlin directed global minimum cut](graph-hao-orlin.md)
- [Core decomposition and degeneracy](graph-degeneracy.md)
- [Dinic maximum flow and minimum s-t cuts](graph-dinic.md)
- [Dominator trees](graph-dominators.md)
- [Greedy colouring](graph-dsatur.md)
- [Edmonds' maximum matching on general graphs](graph-edmonds.md)
- [Euler trails and circuits](graph-euler.md)
- [Filter-Kruskal's minimum spanning forest](graph-filter-kruskal.md)
- [Hopcroft-Karp maximum bipartite matching](graph-hopcroft-karp.md)
- [k-best assignments](graph-k-best-assignment.md)
- [k-truss decomposition](graph-k-truss.md)
- [Kruskal's minimum spanning forest](graph-kruskal.md)
- [Prim's minimum spanning forest](graph-prim.md)
- [Push-relabel maximum flow](graph-push-relabel.md)
- [Strongly connected components](graph-scc.md)
- [Stoer-Wagner global minimum cut](graph-stoer-wagner.md)
- [Min-fill and min-degree tree decompositions](graph-tree-decomposition.md)
- [Triangles, clustering and transitivity](graph-triangles.md)
- [2-SAT over strongly connected components](graph-two-sat.md)
- [Weighted matching on general graphs](graph-weighted-blossom.md)

## Path search

- [A* search](path-search-astar.md)
- [Bellman-Ford shortest paths](path-search-bellman-ford.md)
- [Bidirectional Dijkstra](path-search-bidirectional.md)
- [Contraction hierarchies](path-search-contraction-hierarchy.md)
- [Shortest and longest paths in DAGs](path-search-dag-paths.md)
- [Dijkstra's shortest paths](path-search-dijkstra.md)
- [Floyd-Warshall all-pairs shortest paths](path-search-floyd-warshall.md)
- [Johnson all-pairs shortest paths](path-search-johnson.md)
- [Minimum mean cycle](path-search-min-mean-cycle.md)
- [Minimum ratio cycle](path-search-min-ratio-cycle.md)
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

- [The critical path method](project-cpm.md)
- [Simple temporal networks](project-stn.md)
- [The serial schedule-generation scheme](project-serial-sgs.md)
- [The parallel schedule-generation scheme](project-parallel-sgs.md)
- [Multipass](project-multipass.md)
- [Forward-backward improvement](project-forward-backward.md)

## Machine scheduling

- [Activity selection](machine-activity-selection.md)
- [The assignment reduction for R‖ΣCj](machine-assignment.md)
- [Carlier's branch and bound](machine-carlier.md)
- [Graham's list scheduling](machine-list.md)
- [Jackson's EDD rule](machine-edd.md)
- [Jackson's preemptive schedule](machine-jps.md)
- [Interval partitioning](machine-interval-partitioning.md)
- [Lawler's algorithm](machine-lawler.md)
- [Lawler and Moore's dynamic program](machine-lawler-moore.md)
- [The longest processing time rule](machine-lpt.md)
- [McNaughton's wrap-around rule](machine-mcnaughton.md)
- [Moore and Hodgson's algorithm](machine-moore-hodgson.md)
- [The shortest processing time rule](machine-spt.md)
- [Smith's rule](machine-smith.md)
- [Weighted interval scheduling](machine-weighted-intervals.md)

## Stable matching

- [Gale-Shapley](stable-matching-gale-shapley.md)
- [Optimal stable marriage](stable-matching-optimal.md)
- [Stable roommates](stable-matching-roommates.md)

## Clustering

- [Brute force for k-means, k-medoids and k-center](clustering-brute-force.md)
- [DBSCAN](clustering-dbscan.md)
- [e-means (experimental)](clustering-e-means.md)
- [FasterPAM for k-medoids](clustering-fasterpam.md)
- [Gonzalez's k-center](clustering-gonzalez.md)
- [Hamerly's accelerated k-means](clustering-hamerly.md)
- [Exact one-dimensional k-means](clustering-kmeans-1d.md)
- [Hierarchical linkage](clustering-linkage.md)
- [Lloyd's algorithm for k-means](clustering-lloyd.md)
- [Mini-batch k-means](clustering-minibatch.md)

## Network analysis

- [Diameter by iFUB](network-diameter.md)
- [Eccentricities, radius, centre and periphery by Takes-Kosters bounding](network-eccentricity.md)
- [Closeness and harmonic closeness by a search from every node](network-closeness.md)
- [Node and edge betweenness by Brandes' algorithm](network-betweenness.md)
- [PageRank by power iteration](network-pagerank.md)
- [Eigenvector centrality by power iteration on A + I](network-eigenvector.md)
- [Katz centrality by fixed-point iteration](network-katz.md)
- [HITS hubs and authorities by power iteration on AᵀA](network-hits.md)
- [Communities by Louvain](network-louvain.md)
- [Connected communities by Leiden](network-leiden.md)
