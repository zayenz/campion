# Graph representation and API design

Read this when you design or change the `campion-graph` types, ids, weights, workspaces or bindings, or when you weigh an existing graph library against our own types.

Provenance: sources were fetched 2026-11-04. Claims cite the source or documentation they were read from, and *(source read)* marks code read directly where a link would not show it. LEMON's site refused connections, so LEMON claims come from an unofficial clone last pushed in 2019, <https://github.com/tpet/lemon>. Iris is a private repository, read through `gh`. *Inference:* marks my own reasoning. Nothing here was benchmarked or compiled. **Unverified** marks claims that could not be checked.

## Recommendation in brief

- Two concrete immutable types, `Graph` and `Digraph`, over one private layout, with no payload and no type parameters.
- `u32` newtype ids. Nodes and edges are dense. Arcs are `2e` and `2e + 1`, so `a ^ 1` is the reverse and `a >> 1` the edge. Arc ids are not storage positions, so edge ids stay in input order and nobody applies a permutation.
- Weights are `&[C]` slices indexed by `EdgeId`, with `C: Cost`. Change is expressed through masks, caller-owned arrays and warm-startable workspaces, not mutation.
- No traits in the first slice. Add one two-method read trait when the first implicit graph needs traversal.
- Do not build on petgraph. The bindings see one opaque graph, plain arrays and `-1` for "none".

## What the libraries do

| Library | Storage | Ids | Weights | Abstraction | Mutation |
|---|---|---|---|---|---|
| petgraph 0.8 `Graph` | Linked arcs in `Vec`s | `u32` default, compact, removal swaps | Payload | 21 visit traits | Mutable |
| petgraph `Csr` | CSR, no parallel edges | `u32` nodes, `usize` edges | Payload | Partial trait coverage | Mostly add-only |
| rustworkx | petgraph `StableGraph` | Holes, reused | `Py<PyAny>` payload, `weight_fn` | petgraph traits | Mutable |
| OR-Tools | List and static, reverse-arc variants | Plain `int32_t` default | External arrays | Template on graph class | Build then use |
| LEMON | List, Smart, Static | Handle classes, `int` inside | External maps | Concepts | Per class |
| Boost Graph | `adjacency_list`, CSR | Descriptors | Property maps | About a dozen concepts | Per class |
| igraph | Edge list plus index vectors | 64-bit default | Attributes or vectors | One C type | Rebuild, O(V+E) |
| NetworKit | `vector<vector<>>` | `uint64_t` | `double` beside adjacency | One class, runtime flags | Mutable |
| SciPy csgraph | SciPy sparse CSR | `int32` positions | Matrix values | Functions | None |
| NetworkX | Dict of dict of dict | Hashable | Attributes | Duck typing | Mutable |
| graph-tool | Vector adjacency, four ints per edge | Contiguous vertices | Property maps | `GraphView` filters | Mutable |
| Graphs.jl | `Vector{Vector{T}}` | `T<:Integer`, from 1 | Matrix or vector argument | About 10 functions | Mutable |
| JGraphT | Generic `Graph<V,E>`, plus `jgrapht-opt` integer CSR | Objects | Graph method | One interface, adaptors | Mutable |
| neo4j `graph` | CSR, parallel build | Generic `Idx` | Inline in target | Small capability traits | None |
| GBBS, GAP, Galois | CSR | 32-bit | Inline in neighbour | Templates | Mostly none |
| fast_paths | `InputGraph` to `FastGraph` | Plain integers | Inline | None | Build then freeze |

Sources appear in the sections below. The pattern is clear *(Inference)*: libraries built for algorithms use dense integers, external values and a build step. Libraries built for data science use payloads and mutation, and then copy into integers before heavy work.

## 1. Core representations

| Representation | Build | Memory (32-bit ids) | Iteration | Mutation | Order |
|---|---|---|---|---|---|
| CSR / forward star | O(n+m) counting sort | 4 B per node, 4 to 8 B per arc | Contiguous, best | None | Fixed by the sort |
| Linked arcs in arrays | O(1) per arc | Arc: head plus next | Chases indices | O(1) add, removal possible | Depends on history |
| `Vec` per node | Amortised O(1) per arc | One `Vec` header per node | Contiguous per node, one indirection | O(degree) removal | Insertion, unless swap-removed |
| Edge list | O(m) | 8 B per edge | Global scan only | Append | Input |
| Bitset matrix | O(n²/w + m) | n²/8 bytes | Row scan, O(1) test | O(1) | Numeric |
| Hash maps | O(1) expected per arc | Large | Scattered | O(1) expected | Must be pinned down |

- OR-Tools gives exact costs *(source read)*: `ListGraph` takes `ArcIndexType*nodes + (ArcIndexType+NodeIndexType)*arcs`, `StaticGraph` takes `ArcIndexType*nodes + 2*NodeIndexType*arcs`, and the reverse variants take `2*ArcIndexType*nodes + 2*(ArcIndexType+NodeIndexType)*arcs`. That is 16 B per arc with its reverse ([graph.h](https://github.com/google/or-tools/blob/stable/ortools/graph/graph.h)).
- LEMON's `StaticDigraph` stores "two int values for each node and only four int values for each arc", and is the fastest to iterate ([static_graph.h](https://github.com/tpet/lemon/blob/master/lemon/static_graph.h)). `SmartDigraph` and `ListDigraph` trade that for growth and deletion ([smart_graph.h](https://github.com/tpet/lemon/blob/master/lemon/smart_graph.h), [list_graph.h](https://github.com/tpet/lemon/blob/master/lemon/list_graph.h)).
- OR-Tools says the graphs are "primarily designed to be constructed first and then used", and that one can always "construct a static graph from a dynamic one before calling a complex algo". It also calls storing edges first, then counting degrees in one pass, "a lot more efficient cache-wise" ([graph.h](https://github.com/google/or-tools/blob/stable/ortools/graph/graph.h)).
- CSR dominates in systems built for speed: [GAP](https://github.com/sbeamer/gapbs/blob/master/src/graph.h), [Ligra](https://github.com/jshun/ligra), [GBBS](https://github.com/ParAlg/gbbs/blob/master/gbbs/graph.h), [Galois](https://github.com/IntelligentSoftwareSystems/Galois/blob/master/libgalois/include/galois/graphs/LC_CSR_Graph.h), [neo4j `graph`](https://github.com/neo4j-labs/graph/blob/main/crates/builder/src/graph/csr.rs). Historic precedent is LEDA's `static_graph`, with `start_construction` and `finish_construction` ([manual](https://leda.uni-trier.de/leda/manual/static_graph.html)).
- igraph stores `from` and `to` with index vectors `oi`, `ii`, `os`, `is` ([igraph_datatype.h](https://github.com/igraph/igraph/blob/main/include/igraph_datatype.h)). That is an edge list plus sorted views, close to what is recommended here. Deleting edges costs O(V+E).
- petgraph's `Graph` is linked, "based on the graph datastructure used in rustc" ([graph_impl/mod.rs](https://github.com/petgraph/petgraph/blob/0.8/src/graph_impl/mod.rs)).
- The spanning track reports that forcing CSR on Kruskal can cost ten times the MST itself, so the edge list must stay directly readable ([spanning-and-connectivity.md](spanning-and-connectivity.md)).

*Inference:* keep both an edge list and CSR. The edge list gives Kruskal and Borůvka a scan, and gives every result a stable edge number. CSR gives everything else its adjacency. Dense bitset graphs and row-major matrices serve other algorithms and belong in separate later types or entry points, as the [catalogue](algorithm-catalogue.md) concludes. **Unverified:** the arrays in Ahuja, Magnanti and Orlin, because MIT DSpace returned 429.

## 2. Identity and handles

**Newtypes or generics.** OR-Tools uses plain integers with a template parameter, and allows strong integer types ([graph.h](https://github.com/google/or-tools/blob/stable/ortools/graph/graph.h)). petgraph's docs say to "ignore this parameter completely unless you need a very big graph" ([graph_impl/mod.rs](https://github.com/petgraph/petgraph/blob/0.8/src/graph_impl/mod.rs)). Graphs.jl and neo4j `graph` carry an index type parameter throughout.

**Width.** OR-Tools defaults to `int32_t` "since almost all graphs that fit into memory do not need bigger indices". NetworKit's [RFC #427](https://github.com/networkit/networkit/pull/427) on 32-bit ids estimated roughly half the memory. igraph defaults to 64-bit but can be configured to 32 ([igraph_types.h](https://github.com/igraph/igraph/blob/main/include/igraph_types.h)). The flow track notes that one 32-bit code could not run at m ≥ 2³¹ ([flows-and-cuts.md](flows-and-cuts.md)).

**Density.** Every generic library pays for non-dense ids. The Boost FAQ answers "Why does algorithm X work with vecS but not listS?" with "The algorithm needs a vertex index" ([faq.adoc](https://github.com/boostorg/graph/blob/develop/doc/modules/ROOT/pages/faq.adoc)). petgraph's docs say compact indices "simplifies some graph algorithms", and `StableGraph` lacks `NodeCompactIndexable` ([visit/mod.rs](https://github.com/petgraph/petgraph/blob/0.8/src/visit/mod.rs)). rustworkx's blossom opens with a comment that indices "may not be contiguous however the algorithm operates on contiguous indices" and builds a `HashMap` ([max_weight_matching.rs](https://github.com/Qiskit/rustworkx/blob/main/rustworkx-core/src/max_weight_matching.rs)). JGraphT's sparse Edmonds builds a vertex index map into `int[]` arrays ([source](https://github.com/jgrapht/jgrapht/blob/master/jgrapht-core/src/main/java/org/jgrapht/alg/matching/SparseEdmondsMaximumCardinalityMatching.java)).

**Edge and arc.** LEMON separates `Edge` and `Arc`, with "each edge can also be regarded as two oppositely directed arcs" ([concepts/graph.h](https://github.com/tpet/lemon/blob/master/lemon/concepts/graph.h)). Its `SmartGraph` and `ListGraph` implement `source(e)` as `arcs[e.id ^ 1].target` *(source read)*.

**Reverse arc addressing:**

| Scheme | Where | Property |
|---|---|---|
| `a ^ 1` on paired ids | LEMON undirected; rustworkx blossom endpoints (`p ^ 1`, `p / 2`) | No array. Arcs are not sorted by tail, so adjacency needs another array |
| `~a`, negative reverse | OR-Tools `ReverseArcListGraph` only | Reverse arcs span `[-num_arcs, 0)`, which forces signed ids |
| Explicit `opposite[a]` | OR-Tools `ReverseArcStaticGraph`; SciPy `rev_edge_ptr` | Arc id is the CSR position, so values scan in order, at 4 B per arc |
| Pointer | Boykov-Kolmogorov `sister` ([graph.h](https://github.com/pmneila/PyMaxflow/blob/master/maxflow/src/core/graph.h)) | Arcs allocated in pairs |
| Property map | Boost `rev_map` ([max flow](https://github.com/boostorg/graph/blob/develop/doc/modules/ROOT/pages/algorithms/network_flow/boykov_kolmogorov_max_flow.adoc)) | The caller adds and maps every reverse edge |

Correction to the area's working assumption: OR-Tools' `~arc` holds only in the list graph. The static graph returns `opposite_[arc]` ([graph.h](https://github.com/google/or-tools/blob/stable/ortools/graph/graph.h)). GOBLIN documents arc indices with a direction bit ([reference](https://goblin2.sourceforge.net/refman/pageTclReference.html)); its exact encoding is **Unverified**.

**The cost of positional ids.** OR-Tools' `Build(&permutation)` "may permute the arc index", so callers must `Permute` their weights. `SimpleMaxFlow` then keeps `arc_permutation_` to hide this ([max_flow.h](https://github.com/google/or-tools/blob/stable/ortools/graph/max_flow.h)). OR-Tools also notes it is "not possible to have both the outgoing arcs and the incoming ones form a consecutive range", while outgoing plus opposite incoming can be.

**Parallel edges and self-loops.** Policies differ. rustworkx defaults to multigraphs ([graph.rs](https://github.com/Qiskit/rustworkx/blob/main/src/graph.rs)). `Csr` and `GraphMap` forbid parallel edges. `mwmatching` forbids both parallel edges and loops ([repository](https://github.com/ahenshaw/mwmatching)). GAP's builder drops both ([builder.h](https://github.com/sbeamer/gapbs/blob/master/src/builder.h)). Self-loop semantics cause bugs: petgraph [#978](https://github.com/petgraph/petgraph/issues/978) reports `UndirectedAdaptor` yielding a directed loop twice, and trunk commit #1078 counts loops twice in undirected graphs. The PBQP plan splits edges into parallel pairs as a metamorphic test ([brief](../../pbqp/brief.md)), and the catalogue and spanning tracks both ask for tolerance with no implicit deduplication.

*Inference:* use plain `u32` inside newtypes, not a generic index. Newtypes prevent mixing node, edge and arc numbers. A generic index would reach every signature and cannot cross Diplomat. Pairing arc ids and decoupling them from positions gives `a ^ 1` with no `rev` array, and input order for edge ids with no permutation.

## 3. Weights

Observed models:

- **Payload.** petgraph keeps one weight per edge. `dinics` requires `G::EdgeWeight: Sub + PositiveMeasure` and returns flows in a `Vec` by edge index ([dinics.rs](https://github.com/petgraph/petgraph/blob/0.8/src/algo/maximum_flow/dinics.rs)). Its docs add the workaround: "You can create several graphs using the equal node indices but with differing weights or differing edges".
- **External arrays.** OR-Tools: "Node or arc annotations (weight, cost, ...) are not part of the graph class, they can be stored outside in one or more arrays". LEMON's `NodeMap`, `ArcMap` and `EdgeMap` are external, but need an `AlterationNotifier` to resize when the graph changes ([alteration_notifier.h](https://github.com/tpet/lemon/blob/master/lemon/bits/alteration_notifier.h)). igraph, Graphs.jl (`kruskal_mst(g, weight_vector)`) and graph-tool property maps do the same.
- **Closures.** rustworkx-core's `weight_fn: FnMut(G::EdgeRef) -> Result<i128, E>`, which at the Python level means a callback per edge ([matching/mod.rs](https://github.com/Qiskit/rustworkx/blob/main/src/matching/mod.rs)).
- **Inline.** GAP's `NodeWeight{v,w}`, GBBS's `tuple<uintE,W>`, neo4j's `Target<NI,EV>`. The spanning track notes inlined weights scan faster, so a workspace may copy them.
- **Fixed type.** NetworKit `edgeweight = double` ([Globals.hpp](https://github.com/networkit/networkit/blob/master/include/networkit/Globals.hpp)). SciPy casts: `_flow.pyx` to `int32`, MST validation to `float64` ([_validation.py](https://github.com/scipy/scipy/blob/main/scipy/sparse/csgraph/_validation.py)).
- One critic of the external model, on the Boost list in 2004, asked "why managing those properties are left to the client" and found the scaffolding "generally large" ([post](https://listarchives.boost.org/Archives/boost/2004/04/63549.php)). That thread is old.

*Inference:* a slice indexed by `EdgeId` wins for Campion. Several weight sets cost nothing. A changed capacity is a changed array. numpy arrays and C++ spans map onto it directly. ADR 0012 is met by `C: Cost` on the algorithm, while the graph itself stays non-generic, so one `Graph` serves `i64` and `f64`. Length is checked once per call.

`Cost` itself needs work that the graph cannot do. It has `plus`, `minus`, `ZERO` and `INFINITY`, no negation or halving, and saturates at `i64::MAX`, which is also infinity ([cost.rs](../../../crates/campion-core/src/cost.rs)). `minus` panics when the subtrahend is infinite. Blossom duals need more: LEMON scales them by `dualScale` 4 ([matching.h](https://github.com/tpet/lemon/blob/master/lemon/matching.h)), rustworkx widens to `i128`, igraph takes `eps`. OR-Tools reports `INT_OVERFLOW` rather than saturating ([generic_max_flow.h](https://github.com/google/or-tools/blob/stable/ortools/graph/generic_max_flow.h)). The flow track raises the same question.

## 4. Abstraction

Observed costs of generality:

- **petgraph 0.8.** `visit/mod.rs` has 21 public traits, "rather loosely coupled", and its coverage table has gaps: `Csr` and `List` lack `IntoNeighborsDirected`, `IntoEdgesDirected` and `EdgeIndexable` ([visit/mod.rs](https://github.com/petgraph/petgraph/blob/0.8/src/visit/mod.rs)). `dinics` needs both of the last two, so `Csr` cannot run the crate's own max flow. Maintainers describe a "very long history" ([#469](https://github.com/petgraph/petgraph/issues/469)), and [#551](https://github.com/petgraph/petgraph/issues/551) and [#552](https://github.com/petgraph/petgraph/issues/552) plan a rework.
- **Boost.** Its Python-bindings page concedes "long compile times that slow the development cycle" ([python.html](https://www.boost.org/doc/libs/1_87_0/libs/graph/doc/python.html)). The CSR graph is "immutable after construction" and `undirectedS` is "not supported" ([docs](https://github.com/boostorg/graph/blob/develop/doc/modules/ROOT/pages/graph_classes/compressed_sparse_row.adoc)).
- **rustworkx.** `max_weight_matching` lists seven trait bounds, then copies into `Vec<(usize,usize,i128)>`, `endpoints[p]` and `neighbor_endpoints: Vec<Vec<usize>>` ([source](https://github.com/Qiskit/rustworkx/blob/main/rustworkx-core/src/max_weight_matching.rs)). `stoer_wagner_min_cut` copies into a `StableUnGraph` to contract ([min_cut.rs](https://github.com/Qiskit/rustworkx/blob/main/rustworkx-core/src/connectivity/min_cut.rs)).
- **Standalone blossom crates** need no graph trait: `mwmatching` takes `(usize,usize,i32)` tuples, and [`integer-blossom`](https://docs.rs/crate/integer-blossom/1.2.1/source/README.md), [`blossom`](https://bitbucket.org/wiebecnossen/blossom/) and [`hopcroft-karp`](https://docs.rs/hopcroft-karp/latest/hopcroft_karp/) take edge lists or their own structures. OR-Tools' `MinCostPerfectMatching` takes `AddEdgeWithCost(int,int,int64_t)` ([perfect_matching.h](https://github.com/google/or-tools/blob/stable/ortools/graph/perfect_matching.h)).
- **Floor.** Graphs.jl's interface still has about 10 required functions ([interface.md](https://github.com/JuliaGraphs/Graphs.jl/blob/master/docs/src/ecosystem/interface.md)). neo4j `graph` uses small capability traits per storage.

Adaptors:

| View | Where | Note |
|---|---|---|
| Reversed | LEMON `ReverseDigraph`, JGraphT `EdgeReversedGraph`, gryf `Transpose` | Free with paired arcs: swap segments |
| Undirected | LEMON `Undirector`, petgraph `UndirectedAdaptor`, graph-tool `GraphView(g, directed=...)` | Free with paired arcs: whole range |
| Filtered | LEMON `SubDigraph`, `FilterArcs`; graph-tool `GraphView(efilt=...)`; NetworkX `hide_edges` | Bool maps. graph-tool claims "minimum overhead" ([quickstart](https://graph-tool.skewed.de/static/docs/stable/quickstart.html)) |
| Residual | LEMON `ResidualDigraph`, built from `Undirector` and `FilterArcs`; NetworkX builds a new `DiGraph` ([flow/utils.py](https://github.com/networkx/networkx/blob/main/networkx/algorithms/flow/utils.py)) | Flow codes use an arc array instead |
| Contracted | LEMON `ListDigraph::contract`; `NagamochiIbaraki` keeps private arrays ([nagamochi_ibaraki.h](https://github.com/tpet/lemon/blob/master/lemon/nagamochi_ibaraki.h)) | Algorithm-internal in practice |

LEMON's `adaptors.h` runs to 3638 lines ([source](https://github.com/tpet/lemon/blob/master/lemon/adaptors.h)). petgraph's adaptors have shown leak bugs: `NodeFiltered` exposes hidden elements through delegated `NodeIndexable`, `EdgeIndexable` and `DataMap::edge_weight` ([#977](https://github.com/petgraph/petgraph/issues/977)).

*Inference:* the concrete-first argument rests on one observation. Serious algorithms convert to dense arrays anyway, so a generic interface buys a copy plus a set of bounds. Paired arcs provide reversed, undirected and residual views as ranges of one layout, and the flow track wants a predicate rather than a subgraph, so only filtering needs an argument.

Mask argument or monomorphised view: a mask costs one predictable branch per arc and no extra code paths, and crosses FFI as an array. A generic view would compile each algorithm per view and cannot cross FFI. This cost is unmeasured.

The catalogue track asks for a minimal read trait, because SCC on implicit residual graphs and at-most-one structures should not expand them. That is a real need, but only for traversal. Blossom, MST and flow all need edge ids, which an implicit graph may lack. So add a two-method trait with its first such consumer, as ADR 0002 allows: it is graph access, not a solver trait.

## 5. Directed, undirected and bipartite

**Type parameter.** petgraph's `Ty`. **Runtime flag.** igraph (`directed`), NetworKit (`directed`, `weighted`, `edgesIndexed`). **Separate types.** rustworkx's `PyGraph` and `PyDiGraph`; neo4j's `DirectedCsrGraph` and `UndirectedCsrGraph`. GBBS has `symmetric_graph` and `asymmetric_graph`, "defined separately" to "avoid errors where an algorithm intended for symmetric graphs (e.g., biconnectivity) is not mistakenly called on a directed graph" ([graph.h](https://github.com/ParAlg/gbbs/blob/master/gbbs/graph.h)). **Refinement.** LEMON's `Graph` also models `Digraph`, with one arc pair per edge. OR-Tools has no undirected graph. It advises two arcs per edge, or a reverse-arc graph with `edge_annotations[arc<0 ? OppositeArc(arc) : arc]` ([graph.h](https://github.com/google/or-tools/blob/stable/ortools/graph/graph.h)).

No library surveyed has a bipartite graph type that algorithms require. igraph passes a bool per vertex, `igraph_maximum_bipartite_matching(graph, types, ...)` ([matching.c](https://github.com/igraph/igraph/blob/main/src/misc/matching.c)). NetworkX "does not have a custom bipartite graph class" and uses a node attribute, with explicit `top_nodes` when disconnected ([bipartite](https://github.com/networkx/networkx/blob/main/networkx/algorithms/bipartite/__init__.py)). graph-tool takes `bipartite=` as a vertex property map. SciPy's biadjacency rows and columns are the sides ([_matching.pyx](https://github.com/scipy/scipy/blob/main/scipy/sparse/csgraph/_matching.pyx)). OR-Tools has an implicit `CompleteBipartiteGraph`, and pathfinding runs `kuhn_munkres(&Weights)` on a matrix ([source](https://github.com/evenfurther/pathfinding/blob/main/src/kuhn_munkres.rs)).

*Inference:* use separate types with shared private storage. Most algorithms are defined on exactly one kind, so the compiler should reject the wrong one, and no generic parameter is needed. Algorithms valid for both take a small private function over the shared layout. Bipartiteness is a checked argument: `Sides`, from `two_colour(&Graph)` or from caller data, verified in O(m). A `Bipartite` type would multiply the API and fail on masks, because a view of a graph can be bipartite when the graph is not. Dense assignment gets a matrix entry point.

## 6. Mutation and incremental use

Observed:

- **Build then use** is the OR-Tools, LEDA, GAP and `fast_paths` model: `InputGraph` then `freeze` ([repository](https://github.com/easbar/fast_paths)). NetworKit's proposed mutable and immutable split closed unmerged ([#1335](https://github.com/networkit/networkit/pull/1335)).
- **Masks.** graph-tool's filters need no copy. MiniZinc's graph globals take a fixed graph plus Boolean `ns` and `es`, which the catalogue track cites as the shape of vallmo's need.
- **Rebuild from domains.** CP-SAT's `AllDifferentConstraint` rebuilds `successor_` on each propagation and seeds from `prev_matching_` ([all_different.cc](https://github.com/google/or-tools/blob/stable/ortools/sat/all_different.cc)). So CP-SAT keeps no persistent mutable graph here.
- **Linked in solver memory.** Gecode's `view-val-graph.hh` links `Node` and `Edge` in the `Space`, and `sync()` unlinks pruned values ([source](https://github.com/Gecode/gecode/blob/master/gecode/int/view-val-graph.hh)).
- **Undo.** LEMON's `SmartDigraph::Snapshot::restore()` is "the only way for deleting nodes and/or arcs".
- **Warm start.** LEMON's `MaxMatching::matchingInit(map)` and `Preflow::init(flowMap)`, BK's `maxflow(reuse_trees)` with `mark_node`, pathfinding's `set_capacity`, and OR-Tools' `GenericMinCostFlow`, which supports "warm start and incrementality between solves" ([min_cost_flow.h](https://github.com/google/or-tools/blob/stable/ortools/graph/min_cost_flow.h)).

*Inference:* every incremental use named in the area fits an immutable topology:

| Use | Mechanism |
|---|---|
| Propagator after domain pruning | Graph over initial domains; the propagator clears bits in a `Mask`; matching is repaired from the workspace |
| Backtracking | The caller's trail restores the mask. Workspace state is only a seed, so a stale seed costs time, not correctness |
| Re-matching after edge deletion | Clear the bit; drop the pair if matched; augment |
| Changed capacities | New values in the caller's slice, or a workspace update method once a consumer wants residual reuse |
| New edges | Rebuild, O(n+m), or reserve masked edges in advance |

No undo log is needed in `campion-graph`, because vallmo has its own trail. vallmo itself could not be inspected, so this rests on `docs/architecture.md` and the precedents above.

**PBQP.** Its D4 and D7 ask for stable ids, O(1) edge disconnection, per-edge trailed Δ vectors and a change journal ([brief](../../pbqp/brief.md)). None of this fits a frozen graph and all of it is PBQP-specific. Keep it in `campion-pbqp`, with no dependency on `campion-graph`. If PBQP later wants a graph algorithm, it takes a snapshot, as the OR-Tools header suggests and the flow track concludes. A mutable elimination graph, if wanted, is its own later type, as the catalogue says.

## 7. Embedding

Observed:

- **Staged classes.** LEMON's `Bfs` has `init`, `addSource`, `processNextNode`, `start`, `run`. `Preflow` has `init`, `startFirstPhase`, `startSecondPhase`, `run`, `runMinCut`. `MaxMatching` has `init`, `greedyInit`, `matchingInit`, `startSparse`, `startDense` ([preflow.h](https://github.com/tpet/lemon/blob/master/lemon/preflow.h), [matching.h](https://github.com/tpet/lemon/blob/master/lemon/matching.h)).
- **Solver objects.** OR-Tools' `GenericMaxFlow` takes `SetArcCapacity`, `Solve`, `GetSourceSideMinCut`. `MinCostPerfectMatching` has `Reset(n)`, with memory reuse still "eventually".
- **Free functions.** `BuildKruskalMinimumSpanningTree(graph, comparator)` ([minimum_spanning_tree.h](https://github.com/google/or-tools/blob/stable/ortools/graph/minimum_spanning_tree.h)); all of SciPy and petgraph.
- **Separate query object.** `fast_paths` keeps the graph immutable and holds buffers in a `PathCalculator` the caller reuses.
- **Hidden state.** `integer-blossom` pools buffers per thread. igraph has global `igraph_set_interruption_handler` and `igraph_set_error_handler`, with thread caveats ([igraph_interrupt.h](https://github.com/igraph/igraph/blob/main/include/igraph_interrupt.h)). **Determinism:** rustworkx returns `HashSet<(usize,usize)>`. SciPy warns output "may vary with SciPy and Python version". OR-Tools documents deterministic `ListGraph` iteration.
- **Builders.** gryf's `ShortestPaths::on(&graph).goal(x).run(y)` dispatches by problem ([repository](https://github.com/pnevyk/gryf)).

Campion's requirements are no allocation per call, determinism and no global state (`docs/architecture.md`, "Embedding in other solvers"). `Limits` has `time` and search `nodes`, and `Status` has `Optimal`, `Feasible`, `Infeasible` and `Unknown` ([solve.rs](../../../crates/campion-core/src/solve.rs)). Core has no cancellation token.

*Inference:* the `fast_paths` shape, with LEMON's phases kept internal. One workspace struct per algorithm owns its `Vec`s. The graph stays shared and read-only, so several threads can each use their own workspace. `Status` already fits: a matching stopped early is `Feasible`. Limits are polled at phase boundaries, because LEMON shows that these algorithms have natural phases. Public stage methods wait for a user. Results are slices borrowed from the workspace, and a one-line free function serves one-shot callers.

## 8. Bindings

Observed, for Python:

- SciPy takes arrays and returns arrays, with `-1` for unmatched. igraph does the same. Neither pays per-edge Python costs.
- rustworkx wraps `StableGraph<Py<PyAny>, Py<PyAny>, Ty>` in mutable pyclasses, iterates Python tuples in `extend_from_edge_list`, and calls `weight_fn` per edge. Holes in indices are visible to users ([graph.rs](https://github.com/Qiskit/rustworkx/blob/main/src/graph.rs)). This suits a Python data model, and its matching pays a Python call per edge.
- NetworKit reports about 2 s against 9 s end to end when loading through Arrow rather than per-edge Python ([#1331](https://github.com/networkit/networkit/issues/1331)), and considered construction from CSR ([#1422](https://github.com/networkit/networkit/pull/1422)).
- graph-tool has `get_edges()` and `get_out_neighbors()` returning numpy arrays ([quickstart](https://graph-tool.skewed.de/static/docs/stable/quickstart.html)).
- `#[pyclass(frozen)]` avoids runtime borrow errors, and "Frozen classes are likely to become the default" ([class.md](https://github.com/PyO3/pyo3/blob/main/guide/src/class.md)). `Python::detach` releases the GIL ([marker.rs](https://github.com/PyO3/pyo3/blob/main/src/marker.rs)).
- The `numpy` crate 0.30.0 requires pyo3 ^0.30 and ndarray, plus numpy at run time ([rust-numpy](https://github.com/PyO3/rust-numpy)). `pyo3::buffer` needs no dependency and is available on Campion's Python ≥ 3.11 ([buffer.rs](https://github.com/PyO3/pyo3/blob/main/src/buffer.rs)).

Observed, for C++ through Diplomat 0.17 ([types](https://github.com/rust-diplomat/diplomat/blob/main/book/src/types.md), [slices](https://github.com/rust-diplomat/diplomat/blob/main/book/src/types/slices.md)):

- Integers, bools, `Option`, `Result` and opaque types by reference or `Box` cross. `&[T]` becomes `diplomat::span<const T>`, and `&mut [T]` becomes `diplomat::span<T>`. Lifetimes let a method return borrowed data. Callbacks are "limited, experimental".
- At tag v0.17.0 the C++ backend enables `mutable_slices` and `abi_compatibles` but not `owned_slices` ([cpp/mod.rs](https://github.com/rust-diplomat/diplomat/blob/v0.17.0/tool/src/cpp/mod.rs)), so returned arrays should be borrowed or written into a caller's span. No generics cross the bridge *(Inference from the type list)*.

*Inference:* the same plain-array boundary serves both languages. An immutable, non-generic `Graph` needs no generics at the boundary, and it matches `frozen` and GIL release exactly. Python holds `Arc<Graph>`, so `campion.pbqp` or any other family can share it within the single extension (ADR 0003). The Rust newtypes vanish at the boundary, where ids are plain integers. `i64` and `f64` become `_i64` and `_f64` functions in C++, and a dtype dispatch in Python. Per-edge callbacks are not offered.

## 9. Input

LEMON's [dimacs.h](https://github.com/tpet/lemon/blob/master/lemon/dimacs.h) has `dimacsType` and readers for MIN, MAX, SP and MAT problems. SciPy and igraph build from whole arrays. Sparse-matrix practice builds in COO and converts to CSR for access ([Wikipedia](https://en.wikipedia.org/wiki/Sparse_matrix)). Iris has specs for `dimacs-cnf`, `jobshop`, `nonogram`, `sudoku`, `tsplib` and `tsptw`. Its `PLAN.md` adds DIMACS colouring `.col`, with no max-flow, shortest-path or matching spec, and promises columnar storage with "zero-copy slices" ([Iris](https://github.com/Gecode/iris), private).

*Inference:* `from_edges(n, sources, targets)` is the one bulk path. It suits Iris columns, numpy and spans alike. Each DIMACS reader subtracts one (DIMACS ids are 1-based, from general knowledge of the format) and hands back `(Graph, Vec<C>)`. Under ADR 0005, general formats such as `.max`, `.min`, `.gr` and `.col` are contributed to Iris, and `campion-graph` owns only the mapping. Iris's column integer width is **Unverified**, so plan a range check on the way into `u32`.

## 10. petgraph: adopt, interoperate or neither

Observed:

- 0.8.3 (2025-09-30) is the latest release, under `MIT OR Apache-2.0`. `master` carries a warning that it is "the new development version", and its `crates/petgraph/src/lib.rs` is a stub with `add()` that re-exports `petgraph_core` and `petgraph_old` ([lib.rs](https://github.com/petgraph/petgraph/blob/master/crates/petgraph/src/lib.rs)). New GAT-based traits are in [core/src/graph](https://github.com/petgraph/petgraph/blob/master/crates/core/src/graph/mod.rs). Commits were active up to 2026-10-31.
- Matching: `maximum_matching` is Gabow's O(V³), unweighted ([matching.rs](https://github.com/petgraph/petgraph/blob/0.8/src/algo/matching.rs)). Weighted matching is unreleased: [#902](https://github.com/petgraph/petgraph/issues/902) and [PR #1071](https://github.com/petgraph/petgraph/pull/1071), open since 2026-10-25. Bipartite matching by flow is in [PR #740](https://github.com/petgraph/petgraph/pull/740), open since 2025-02.
- rustworkx-core allows wide `hashbrown` and `ndarray` version ranges "because it's used in the public api".
- Ecosystem: `graphalgs` extends petgraph, and [graphina](https://github.com/habedi/graphina) wraps `StableGraph`. `rs-graph` ([docs](https://docs.rs/rs-graph/latest/rs_graph/)) is close in spirit, but GPL-3.0+.

Licences. Permissive, so code may be studied and ported with notice: petgraph (MIT/Apache-2.0), rustworkx and OR-Tools (Apache-2.0), LEMON and Boost (BSL-1.0), SciPy (BSD-3-Clause), NetworKit (MIT). Copyleft, so implement from papers: igraph (GPL-2.0 per GitHub), rs-graph (GPL-3.0+), BK maxflow (GPL-3 per the flow track). Weak copyleft: JGraphT (LGPL-2.1-or-later or EPL-2.0), GOBLIN (LGPL). **Unverified:** NetworkX (GitHub reports no SPDX match), graph-tool, Blossom V.

*Inference:* neither adopt nor implement petgraph's traits. Its generic types cannot cross Diplomat, `Csr` cannot run its flow code, the features Campion wants most are unreleased, and any public dependency would tie Campion's API to a trait system mid-rewrite. Interoperability costs nothing to leave open: `from_edges` is a few lines from any petgraph graph, and that belongs in documentation. Revisit a `petgraph` feature when its trunk ships and someone asks.

## (a) Recommended design

Sketches, not implementation. Names are proposals.

```rust
pub struct NodeId(u32);  // dense, 0..n
pub struct EdgeId(u32);  // dense, 0..m, input order, never permuted
pub struct ArcId(u32);   // 2e runs ends[e][0] -> ends[e][1], 2e + 1 the other way

impl ArcId { fn edge(self) -> EdgeId; fn rev(self) -> ArcId; fn is_forward(self) -> bool; }

pub struct Graph { .. }    // undirected multigraph
pub struct Digraph { .. }  // directed multigraph, same private storage

impl Graph {
    pub fn from_edges(n: u32, sources: &[u32], targets: &[u32]) -> Result<Graph, GraphError>;
    pub fn node_count(&self) -> u32;
    pub fn edge_count(&self) -> u32;
    pub fn ends(&self, e: EdgeId) -> [NodeId; 2];
    pub fn edges(&self) -> &[[NodeId; 2]];       // the edge list view
    pub fn neighbours(&self, v: NodeId) -> &[NodeId];
    pub fn arcs(&self, v: NodeId) -> &[ArcId];   // parallel to neighbours
    pub fn head(&self, a: ArcId) -> NodeId;
}
// Digraph adds out_neighbours, out_arcs, in_arcs and all_arcs.
// GraphBuilder gives add_nodes, add_edge -> EdgeId and build for incremental callers.
```

**Storage.** Private, shared by both types: `ends` by edge (8 B per edge), `offsets` (4 B per node, 8 B in `Digraph`), and `adj_head` and `adj_arc`, each `2m` entries. That totals 24 B per edge. OR-Tools and LEMON reach 16 B, and dropping `adj_head` would too, at the price of a random read per neighbour.

**Order.** Each node's arcs are sorted by head, then by arc id, using two stable counting passes, still O(n+m). This gives one documented order, `has_edge` by binary search and merge intersection, all of which the catalogue wants, with no build option. `Digraph` orders each node's range as out-arcs, then the reverses of its in-arcs. `out_arcs`, `in_arcs` and `all_arcs` are subranges, so in-arcs need no build option either.

**Views without adaptors.** Reversed means the other segment. Undirected means the whole range. Residual means the whole range filtered by `residual[a]`. An undirected edge in a flow is one pair with capacity on both sides, a directed edge has 0 on `2e + 1`, so one flow code serves `Graph` and `Digraph` without a directed copy.

```rust
pub struct Mask { .. }                    // bitset over nodes or edges
#[derive(Clone, Copy)]
pub struct View<'a> { pub nodes: Option<&'a Mask>, pub edges: Option<&'a Mask> }
impl View<'_> { pub const ALL: Self; }

pub struct MatchingWorkspace { .. }       // buffers plus the last matching
impl MatchingWorkspace {
    pub fn new() -> Self;
    pub fn maximum(&mut self, g: &Graph, view: View<'_>, limits: &Limits) -> Status;
    pub fn maximum_weight<C: Cost>(&mut self, g: &Graph, weight: &[C], view: View<'_>,
                                   limits: &Limits) -> Status;
    pub fn reoptimise(&mut self, g: &Graph, view: View<'_>, limits: &Limits) -> Status;
    pub fn mate(&self) -> &[u32];         // NONE = u32::MAX
    pub fn matched_edges(&self) -> &[EdgeId];
}
pub fn maximum_matching(g: &Graph) -> Matching;  // one-shot wrapper
pub fn minimum_spanning_forest<C: Cost>(g: &Graph, weight: &[C]) -> Vec<EdgeId>;
pub fn two_colour(g: &Graph) -> Option<Sides>;
```

Every workspace follows this shape. Bipartite matching takes `&Sides` and checks it. Results are dense, ties break by `EdgeId`, and no result depends on hashing.

**Later trait.** With the first implicit traversal consumer:

```rust
pub trait Adjacency {
    fn node_bound(&self) -> u32;
    fn neighbours(&self, v: NodeId) -> impl Iterator<Item = NodeId>;
}
```

**Bindings.**

```python
g = campion.graph.Graph(n, sources, targets)                 # array-likes, then frozen
mate = campion.graph.maximum_matching(g)                     # int array, -1 unmatched
tree = campion.graph.minimum_spanning_forest(g, weight)      # dtype picks i64 or f64
```

In C++, `Graph` and each workspace are opaque. `Graph::from_edges` takes spans and returns a `Result`. Weights arrive as `&[i64]` or `&[f64]` in suffixed functions. `mate()` returns a span borrowed from the workspace. Masks cross as `&[bool]` or `&[u64]` words.

**Alternatives considered:**

| Alternative | Who does it | Why it lost |
|---|---|---|
| `Graph<N, E>` payload | petgraph, rustworkx | One weight set; generics cannot cross Diplomat; `Graph` would not be one Python type |
| Generic graph traits | petgraph, Boost, LEMON | Algorithms copy to dense arrays anyway; compile time; coverage gaps |
| Arc id = CSR position, explicit `rev` | OR-Tools static, SciPy; proposed by the flow track | Permutation leaks to callers or needs a map; see below |
| `~arc` negatives | OR-Tools list graph | Signed ids; two index ranges for every arc array |
| Mutable graph with removal | petgraph, NetworKit, igraph | No named use needs it; holes or renumbering; breaks `frozen` |
| One flagged type | igraph, NetworKit | Wrong-kind calls become run-time errors |
| Adaptor types | LEMON, petgraph | Layout gives three for free; #977-type leaks; a mask covers the rest |
| Closures for weights | rustworkx-core | Callback per edge at Python; callers can materialise a slice |
| Generic index type | Graphs.jl, neo4j, OR-Tools | Reaches every signature; no measured need under 2³¹ edges |
| Lazily built CSR | None seen | Hidden state in a shared type; revisit if the Kruskal cost shows up |

**Disagreement with the flow track.** Its item 1 asks for CSR with an explicit `rev`, because `a ^ 1` "does not survive sorting arcs by tail". That holds only if arc id equals position, and this design separates them. The trade-off is in the flow hot loop. Paired ids read `residual[adj_arc[p]]`, a gather, and `residual[a ^ 1]` then sits on the same cache line. Positional ids scan `residual[p]` in order, and each push writes to `residual[rev[p]]`, a random access.

Neither is measured. If benchmarks favour positions, a flow workspace can gather private `cap[pos]` and `rev[pos]` arrays once and reuse them across solves, and the public ids need not change. OR-Tools' `FlowGraph` is a precedent for a flow-only layout ([flow_graph.h](https://github.com/google/or-tools/blob/stable/ortools/graph/flow_graph.h)).

## (b) Features, costs and consumers

Costs are per the layout above. Inference, using the flow, spanning and catalogue tracks for needs. The matching track had not reported when this was written, so check its needs against this table.

| Feature | Cost | Needed by | When |
|---|---|---|---|
| Dense `NodeId` | None | Everything | First |
| Dense `EdgeId`, input order | None | Kruskal ties, masks, results, bridges, Euler | First |
| Edge list `ends` | 8 B per edge | Kruskal, Borůvka, Karger; `head` of any arc | First |
| `offsets`, `adj_head` | 4 B per node, 8 B per edge | Prim, Stoer-Wagner, NOI, Hopcroft-Karp, blossom, BFS, DFS | First |
| `adj_arc` | 8 B per edge | Anything needing edge identity while scanning: Prim, blossom, Dinic, bridges | First |
| Paired `ArcId`, `a ^ 1` | No storage; flow arrays gather | Dinic, push-relabel, Hao-Orlin, Gomory-Hu, blossom endpoints | First |
| Sorted adjacency | One extra build pass | `has_edge`, intersection, min-fill | First |
| Parallel edges | Algorithms must tolerate or merge in a workspace | Contraction, Stoer-Wagner, PBQP tests; bridges need `EdgeId` | First |
| Self-loops | Each algorithm skips them | Input fidelity; inert in MST, cuts, matching | First |
| External `&[C]` weights | Length check; random reads by id in Prim | MST, cuts, flows, weighted matching | First |
| Reusable workspaces | One struct per algorithm | vallmo, Gomory-Hu, Held-Karp, repeated solves | First |
| `Digraph` split | 4 B per node | SCC, directed s-t cut, arborescence, dominators | First directed algorithm |
| `Mask` and `View` | One branch per arc, or node | vallmo, masked Kruskal, Yen, G − v | First propagator or k-best |
| `Sides` | n bits, O(m) check | Hopcroft-Karp, weighted bipartite matching | With bipartite matching |
| Warm-start state | Retained buffers | Régin filtering, repeated flows | With the first consumer |
| Dense assignment entry point | n×n slice | Hungarian, LAPJV, Prim on complete graphs | With assignment |
| `Adjacency` trait | One trait; one more instantiation per storage | SCC on implicit residual graphs, circuit | First implicit consumer |
| Compact induced subgraph | Function, plus maps | Components, kernels, LNS | When wanted |
| Flow position layout | Workspace arrays, about 12 B per arc for `i64` | Dinic if benchmarks favour it | After benchmarks |
| `BitGraph`, `EliminationGraph` | Separate types | Clique, colouring; min-fill | Catalogue track, later |

## (c) Open decisions

1. **Timing.** The structure brief's non-goals exclude creating `campion-graph` "before PBQP or a second family needs them", and `docs/architecture.md` says the same. The graph area now wants it, and PBQP as recommended here does not need it. Is the area itself the need? The briefs should then be reconciled.
2. **`Graph` and `Digraph`.** Architecture names one `campion.graph.Graph` and says graphs "must be one opaque type". I read that as identity across libraries, not a count of classes. Is a second class acceptable, or do you want one type with a directed flag?
3. **Paired ids or positions.** Do you accept the difference from the flow track, subject to a benchmark of Dinic with both layouts? The same benchmark should settle whether `adj_head` earns 24 B per edge over 16 B.
4. **The `u32` cap.** The design limits m to under 2³¹. Is that a permanent limit? I recommend yes.
5. **numpy or the buffer protocol.** The `numpy` crate gives nicer code but adds `ndarray` and a run-time numpy requirement. `pyo3::buffer` adds nothing, but needs manual dtype handling and allocation of results.
6. **Self-loop policy.** Keep them, as recommended, with degree counting two? Or reject them at build, as `mwmatching` does? The spanning and catalogue tracks want them kept.
7. **Sorted or insertion-order adjacency.** Sorted is recommended, while the catalogue names both. Users may expect insertion order.
8. **`Cost` for matching.** Blossom needs halved duals and wide sums. Extend `Cost`, add a trait, or fix the first version to `i64` with `i128` inside? Overflow must become a status, not a saturated infinity. The flow track asks the same.
9. **Limits and cancellation.** `Limits::nodes` counts search nodes, which polynomial algorithms lack. Should it count phases, or is a separate work unit needed? Should a cancellation token enter core?
10. **Mask representation.** Own bitset or external crate, as the catalogue also asks? `&[bool]` or `&[u64]` at the boundary?
11. **PBQP.** Confirm that it keeps its own graph with no `campion-graph` dependency, and that any snapshot or `Adjacency` implementation waits for a concrete need.
12. **petgraph interoperability.** Documentation only, as recommended, or a feature?
