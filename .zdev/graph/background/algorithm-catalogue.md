# Algorithm catalogue and consumers

Read this when you decide which algorithms beyond MST, flows and matching enter `campion-graph`, which become family crates, and what the graph representation must offer them.

Provenance: sources were fetched 2026-11-04. A linked statement is an observation from that source. *(KB: slug)* marks the local cpkb corpus at `/Users/zayenz/lab/knowledge/cpkb`, and *(local)* marks source read on this machine. Verdicts and anything marked *Inference* are our own judgement. **Unverified** marks claims we could not check.

## Summary

- The PBQP plan names far fewer graph algorithms than expected: no treewidth, min-fill, components or biconnected splitting. See [PBQP](#pbqp-the-first-consumer).
- Production solvers use a small graph core. CP-SAT's constraint and presolve code pulls in SCC, topological sort, connected components and max flow. Iterative SCC with reusable memory is the most reused algorithm in every solver read here.
- *Inference:* the new first set is DFS events, SCC, biconnectivity, topological order, Dijkstra, Bellman-Ford with a cycle witness, degeneracy, elimination orders and tree decompositions.
- Every NP-hard solver is a family crate. `campion-graph` keeps their polynomial building blocks.
- The features that MST, flow and matching do not force are mask views, a mutable elimination graph, bitset adjacency, sorted adjacency and a neighbour trait for implicit graphs.

## Consumers

### PBQP, the first consumer

We searched `.zdev/pbqp/` for each notion. "Stated" means the plan says it. "Absent" means it does not, so any use there is our proposal.

| Notion | Where | Status | What it asks of the graph |
|---|---|---|---|
| Degree-0, 1, 2 elimination (R0, RI, RII) | `brief.md:73-76`; `background/bounds-search-and-certification.md:18-23` | Stated | Degree buckets on a mutable graph; RII creates or updates an edge |
| Perfect elimination order on SSA interference graphs | `background/reference-implementations.md:153-154` | Stated, as a Buchwald et al. fact | MCS or LexBFS, chordality test |
| Chordal instance generator | `brief.md:242` | Stated | Chordal and k-tree generators |
| Instruction-selection DAG and grid/MRF generators | `brief.md:244-245` | Stated | DAG and grid generators |
| Elimination stack and backpropagation | `brief.md:157`; `background/reference-implementations.md:118-120` | Stated; the order comes from worklists, not an ordering algorithm | A recorded elimination order |
| RN selection by degree | `brief.md:231-232` | Stated | Degree queries |
| Stable ids, O(1) edge disconnection, change journal | `brief.md:130-131`, `:171`; `background/reference-implementations.md:77-82` | Stated | Free lists, swap-and-pop with back-indices, a disconnected state |
| Structural change under trailing | `background/bounds-search-and-certification.md:87-88` | Stated | Undoable edits |
| Parallel edges as a metamorphic test | `brief.md:216` | Stated | Multigraph tolerance |
| Complete graphs (ProteinDesign) | `background/instances-and-formats.md:50` | Stated | Decomposition cannot help there (*inference*) |
| ∞-diagonal "interference" edges, `Coloring` family | `brief.md:136`; `background/instances-and-formats.md:56` | Metadata only; no colouring reduction | Nothing yet |
| Tree decomposition | `background/bounds-search-and-certification.md:33` | Only as toulbar2's BTD-HBFS, not a plan item | Tree decomposition type |
| Treewidth, min-fill, connected components, biconnected splitting | none | Absent | |

Why the absent items still matter:

- toulbar2 builds its tree decomposition from an order chosen by `-O`: MCS, minimum degree, minimum fill-in, maximum spanning tree, reverse Cuthill-McKee or approximate minimum degree. `-B` selects BTD or RDS-BTD, `-j` and `-r` limit cluster and separator sizes, and `-e` eliminates small degrees on the fly ([toulbar2 manual](https://dyn.manpages.debian.org/trixie/toulbar2/toulbar2.1)).
- BTD-HBFS uses HBFS bounds within clusters ([Allouche et al., CP 2015](https://miat.inrae.fr/schiex/Doc/Export/hbfs.pdf)). This is the toulbar2 baseline the brief must track on the first benchmark track.
- In one comparison, BTD used a min-fill decomposition and every configuration first split connected components *(KB: `2014-blet-experimental-comparison-of-btd-and-intelligent-b`)*.
- The islet, twig and series rules of treewidth preprocessing remove degree-0, 1 and 2 vertices ([Bodlaender et al.](https://arxiv.org/abs/1301.2256)). *Inference:* these are R0, RI and RII in structural form, so series-parallel generators give instances that should reduce without RN, a cheap test oracle.
- *Inference:* a chordal graph's treewidth is its largest clique minus one, so SSA interference graphs get a decomposition for free and their width follows register pressure. With about 16 options per node in the public instances (`background/reference-implementations.md:170-171`), exact dynamic programming over it looks useful only at low pressure, so its value is ordering and splitting.
- Control-flow graphs of structured programs have bounded treewidth and pathwidth ([Conrado et al., OOPSLA 2023](https://2023.splashcon.org/details/splash-2023-oopsla/42/The-Bounded-Pathwidth-of-Control-Flow-Graphs)). [Cai and Goharshady 2026](https://arxiv.org/abs/2602.03588) solve partial CSPs over such graphs, with register allocation as an example, in O(|G|·|D|⁶). That graph is the CFG, not the PBQP interference graph, so the bound does not transfer directly.

**PBQP needs first:** connected components of the residual graph, then MCS and a perfect elimination order for the chordal generator and static ordering. Min-fill and tree decompositions come next, for any BTD-style search.

### Constraint solvers and vallmo

| Constraint | Graph work | Evidence |
|---|---|---|
| alldifferent (domain) | Maximum matching, then SCC of the residual graph | [Régin 1994](https://cdn.aaai.org/AAAI/1994/AAAI94-055.pdf): Hopcroft-Karp for the first matching, repair after deletions. Gecode `int/view-val-graph/graph.hpp`: greedy then augmenting matching, iterative `scc()` on region-allocated stacks *(local)*. [CP-SAT](https://github.com/google/or-tools/blob/stable/ortools/sat/all_different.cc) seeds each call with the previous matching |
| global cardinality | Flow, then SCC | [Régin 1996](https://cdn.aaai.org/AAAI/1996/AAAI96-031.pdf): O(\|X\|²\|V\|) time. Gecode `int/gcc/dom-sup.hpp` *(local)* |
| circuit | SCC, plus subtree back-edge rules on one DFS | Gecode `int/circuit/base.hpp` strips Tarjan down to a single-SCC test with Carlsson's rule and a Francis-Stuckey rule *(local)*. Glasgow's [`circuit_scc.hh`](https://github.com/ciaranm/glasgow-constraint-solver/blob/main/gcs/constraints/circuit/circuit_scc.hh) adds small-cycle prevention |
| tree, forest (directed) | Dominators | Beldiceanu et al. filtered with strong articulation points; [Fages and Lorca, CP 2011](https://hal.archives-ouvertes.fr/hal-00644787/file/TreeConstraint.pdf) reach GAC in O(n+m) with dominators |
| reachable, connected (undirected) | Cut vertices and bridges of the residual graph | [Glasgow's note](https://github.com/ciaranm/glasgow-constraint-solver/blob/main/dev_docs/connectivity-proofs.md): these two rules are exactly what closes the gap to GAC, in one O(n+m) pass. They matter because search turns 2-connected inputs into 1-connected ones |
| reachable (directed) | Not one dominator tree | Same note: an existential root defeats a super-root dominator tree, so Glasgow searches per candidate root |
| dag | SCC | A cycle lies inside one SCC; propagation is GAC with no cut vertices or dominators ([connectivity note](https://github.com/ciaranm/glasgow-constraint-solver/blob/main/dev_docs/connectivity-proofs.md)) |
| tree, path (undirected, Glasgow) | Reachable plus counting; union-find suggested | [Connectivity note](https://github.com/ciaranm/glasgow-constraint-solver/blob/main/dev_docs/connectivity-proofs.md): not GAC, and a union-find cycle check is "the obvious later strengthening" |
| weighted spanning tree | MST bound, Rerooted-Union-Find for explanations | *(KB: `2016-una-weighted-spanning-tree-constraint-with-explanati`)* |
| bounded path | Directed tree and path-weight bound | *(KB: `2016-una-a-bounded-path-propagator-on-directed-graphs`)* |
| weighted circuit | Lagrangian 1-tree, bridges, 2-edge cutsets | *(KB: `2019-isoart-integration-of-structural-constraints-into-tsp-m`)*; [`one_tree_lower_bound.h`](https://github.com/google/or-tools/blob/stable/ortools/graph/one_tree_lower_bound.h) |
| difference constraints | Shortest paths with edges that switch on and off | Glasgow [`difference_graph.hh`](https://github.com/ciaranm/glasgow-constraint-solver/blob/main/gcs/constraints/difference/difference_graph.hh): a half-reified edge exists only while its condition holds |
| vertex cover | Matching-based crown kernels inside a propagator | *(KB: `2016-carbonnel-propagation-via-kernelization-the-vertex-cover-c`)* |

- MiniZinc's [graph globals](https://docs.minizinc.dev/en/stable/lib-globals-graph.html) take a **fixed** `from`/`to` graph plus Boolean `ns` and `es` selections. `circuit` instead uses a successor array. *Inference:* the propagator's graph is a fixed CSR under changing masks, or an implicit successor structure, and is never rebuilt from scratch by necessity.
- Graph includes in OR-tools' SAT layer ([`stable`](https://github.com/google/or-tools/tree/stable/ortools/sat)), by file: `all_different.cc`, `circuit.cc` and `clause.cc` use SCC; `cp_model_presolve.cc` uses SCC and topological sort; `precedences.cc` uses topological sort; `diffn_util.cc` uses components and SCC; `routing_cuts.cc` uses components and max flow; `cp_model_symmetries.cc` uses its own `find_graph_symmetries.h`.
- SAT uses the same core. [CaDiCaL](https://github.com/arminbiere/cadical/blob/master/src/decompose.cpp) runs Tarjan on the binary implication graph for equivalent literals and a [bounded transitive reduction](https://github.com/arminbiere/cadical/blob/master/src/transred.cpp). CP-SAT's [`clause.cc`](https://github.com/google/or-tools/blob/stable/ortools/sat/clause.cc) expands at-most-ones implicitly, and a comment records over an hour without its guard against under a second with it.

**vallmo needs first:** iterative SCC with a reusable workspace, alongside warm-started matching. Then one-pass bridges and cut vertices, MST with rollback union-find, and dominators.

### Proof logging

- VeriPB-certified graph solvers exist for clique, weighted clique, maximal-clique enumeration and maximum common subgraph, with mean logging slowdowns of 28.6 to 298.9 ([Gocht et al., CP 2020](https://doi.org/10.1007/978-3-030-58475-7_20); *KB: `2020-gocht-certifying-solvers-for-clique-and-maximum-common`*).
- Graph colouring followed: ZykovColor with VeriPB and CakePB, average logging overhead under 14% and checking at 1.4× solving time. The fractional chromatic bound cannot be logged, because VeriPB has no rationals, and logging found a real bug ([Dold et al., CP 2026](https://doi.org/10.4230/LIPIcs.CP.2026.21)).
- Glasgow's alldifferent keeps Hall sets and groups deletions by SCC to justify them ([`gac_all_different.cc`](https://github.com/ciaranm/glasgow-constraint-solver/blob/main/gcs/constraints/all_different/gac_all_different.cc)). Its connectivity proofs rest on a breadth-first unfolding, which is Θ(n(n+m)) rows, but it made each inference a single RUP step where the distance encoding did not ([note](https://github.com/ciaranm/glasgow-constraint-solver/blob/main/dev_docs/connectivity-proofs.md)).
- *Inference:* `campion-graph` should return witnesses, not Booleans: a component, a region with no entering edge, BFS levels, a cycle. [McConnell et al.](https://portal.mardi4nfdi.de/wiki/Publication:465678) treat certifying algorithms in general. Existing examples are Boost's `find_odd_cycle` and `is_kuratowski_subgraph` ([list](https://www.boost.org/doc/libs/1_86_0/libs/graph/doc/table_of_contents.html)) and [linear-time dominator certificates](https://arxiv.org/abs/1210.8303).

## The split: `campion-graph` or a family crate

The architecture gives `campion-graph` "graph data structures and graph algorithms" and gives a family crate one problem class with a model, formats, solvers, checker, oracle, generators and runner adapter (`docs/architecture.md:52`, `:84-98`; ADR 0001). *Inference:* the rule below follows from those definitions.

An algorithm belongs in `campion-graph` when all of these hold:

1. It runs to completion in polynomial or output-sensitive time.
2. Its input is a graph plus weights, with no model of its own.
3. Its result needs no `Feasible` or `Unknown` status.
4. Other algorithms call it as a subroutine, or it is a textbook primitive.

Anything else is a family: an NP-hard optimisation with budgets, an anytime incumbent, an oracle, its own formats and possibly proofs. Polynomial heuristics for hard problems stay in `campion-graph` when other algorithms use them as subroutines, for example min-fill ordering and greedy colouring. The exact solver for the same problem goes in the family.

## Traversal and structure

| Candidate | Purpose in Campion | Standing | Needs | Verdict |
|---|---|---|---|---|
| BFS, DFS with events | Base of everything; BFS levels for proofs | [Boost](https://www.boost.org/doc/libs/1_86_0/libs/graph/doc/table_of_contents.html) has visitors. petgraph 0.8.3's `depth_first_search` is recursive with `Control::Prune` and `Break` *(source read)* | Workspace, masks | First. Iterative, with discover, tree, back, cross and finish events and early exit |
| Topological order | Precedence, DAG passes | In OR-tools and used by CP-SAT presolve | Cycle witness | First |
| SCC: Tarjan | Propagators, 2-SAT, DAG condensation | [Tarjan and Zwick](https://arxiv.org/abs/2201.07197) survey the DFS family. [NetworkX](https://github.com/networkx/networkx/blob/main/networkx/algorithms/components/strongly_connected.py) follows it iteratively. [OR-tools](https://github.com/google/or-tools/blob/stable/ortools/graph/strongly_connected_components.h) is iterative with a reusable class and emits reverse topological order. petgraph's Pearce-based `tarjan_scc` says "this implementation is recursive" *(source read)* | Neighbour trait, workspace, explicit frames | **First.** Iterative only; recursion is a stack hazard on deep graphs (*inference*) |
| SCC: Kosaraju, Gabow | | Kosaraju needs a reverse graph and two passes; Gabow's form was not compared here | | Excluded; one SCC algorithm suffices |
| Biconnected components, bridges, cut vertices, block-cut tree | Reachable, TSP, PBQP splitting | One DFS, as Glasgow shows; in Boost, petgraph and rustworkx-core | Edge ids, to treat parallel edges correctly | First |
| Bipartite test | Matching, colouring | [Boost `find_odd_cycle`](https://www.boost.org/doc/libs/1_86_0/libs/graph/doc/table_of_contents.html) | Odd-cycle witness | First |
| Dominators | tree, path, Zirium | [Georgiadis et al.](https://jgaa.info/index.php/jgaa/article/download/paper119/2847): all similar overall; simple Lengauer-Tarjan and Semi-NCA most consistently fast; simple LT preferred where guarantees matter; Cooper's iterative form easiest and good for small graphs. [LLVM](https://github.com/llvm/llvm-project/blob/main/llvm/include/llvm/Support/GenericDomTreeConstruction.h) chose Semi-NCA, O(n²) worst case, with depth-based incremental updates. petgraph has Cooper, [O(V²)](https://docs.rs/petgraph/0.8.3/petgraph/algo/dominators/fn.simple_fast.html); Boost has LT | Predecessor lists, DFS numbering | Later, first in line: simple LT, as propagators want the guarantee. Incremental updates only on evidence |
| Transitive closure and reduction | Precedences, implication graphs | petgraph `tred` is DAG-only *(source read)*; [CaDiCaL](https://github.com/arminbiere/cadical/blob/master/src/transred.cpp) limits the effort of its reduction | Bitset rows | Later |
| Eulerian paths | Christofides, routing | In [OR-tools](https://github.com/google/or-tools/tree/stable/ortools/graph) | Edge ids, used-edge flags | Later |
| Cycle detection | Everywhere | Falls out of DFS and SCC | | First, as a witness from topological order |
| Fundamental cycle basis | | In rustworkx and NetworkX | Spanning tree | Later, no consumer |
| Minimum cycle basis | | [Mehlhorn and Michail](https://d-michail.github.io/assets/papers/implMCBjournal.pdf): hybrid O(m²n²); [survey](https://people.mpi-inf.mpg.de/~mehlhorn/ftp/SurveyCycleBases.pdf) | GF(2) algebra | Excluded, no consumer |
| Elementary cycle enumeration | | NetworkX: non-recursive Johnson, Gupta-Suzumura when bounded; Boost: Hawick | | Later, on demand |
| 2-SAT by SCC | Solver presolve | Aspvall et al. **Unverified**, not fetched. Implication-graph SCC is in CaDiCaL and CP-SAT | SCC | Documentation example, not an API |

## Shortest paths

Shortest paths are the most consumed family after SCC, through difference constraints, column generation and Johnson's reweighting. All should be generic over `Cost`, and ∞ and overflow behaviour come from `campion-core`.

| Candidate | Purpose | Standing | Needs | Verdict |
|---|---|---|---|---|
| Dijkstra | Base primitive; min-cost flow with potentials | [Larkin et al.](https://arxiv.org/abs/1403.0252): wall-clock tracks cache misses; implicit-4 does well on the USA road map where Fibonacci is about 3× slower; small heaps favour implicit heaps, large ones pairing. [Chen et al.](https://cs.utexas.edu/ftp/techreports/tr07-54.pdf): no decrease-key wins in most cases | Non-negative check, workspace | First. Implicit 4-ary heap with lazy deletion. Benchmark before adding an indexed heap |
| Bucket and radix queues | Small integer weights | Common in the SPLIB line; **Unverified** here | Weight bound | Later, only with a measured need |
| [Duan et al. 2025](https://www.alphaxiv.org/abs/2504.17033v2) | | O(m log^(2/3) n); practical speed unproven | | Excluded |
| Bellman-Ford with negative-cycle certificate | Difference constraints, Johnson | [Cherkassky and Goldberg](https://www.imada.sdu.dk/u/jbj/DM817/Negativicyclefinding.pdf): Tarjan's subtree disassembly makes a classical algorithm competitive across a wide range of problems | Cycle out, potentials out | First. FIFO with subtree disassembly, returning potentials or a negative cycle, both checkable |
| SPFA | | petgraph ships it. *Inference:* it is FIFO Bellman-Ford with weaker cycle detection | | Excluded as a separate entry |
| DAG shortest and longest path | Schedules, DP | Boost `dag_shortest_paths` | Topological order | First, about twenty lines (*inference*) |
| Johnson | Sparse all-pairs | petgraph, Boost | Both of the above | Later |
| Floyd-Warshall | Small dense all-pairs | petgraph, Boost; *KB: `2012-planken-computing-all-pairs-shortest-paths-by-leveraging`* uses low treewidth instead | Dense matrix | Later |
| A*, bidirectional Dijkstra | Point-to-point | [OR-tools](https://github.com/google/or-tools/tree/stable/ortools/graph) has bounded, bidirectional and multi-source Dijkstra | Heuristic callback, reverse arcs | Later; no consumer needs them yet |
| Yen's k-shortest | Alternatives, column generation | Yen remains the best general bound, O(kn(m+n log n)); node classification is the practical improvement ([2025 paper](https://www.arxiv.org/pdf/2509.26094)). petgraph's [`k_shortest_path`](https://docs.rs/petgraph/0.8.3/petgraph/algo/k_shortest_path/fn.k_shortest_path.html) returns k-th path lengths only, not paths | Banned-edge masks | Later |
| Resource-constrained shortest path | Column generation | NP-hard; [Boost](https://www.boost.org/doc/libs/1_86_0/libs/graph/doc/r_c_shortest_paths.html) uses label extension and dominance, citing Irnich and Desaulniers; bidirectional A* in *KB: `2021-ahmadi-a-fast-exact-algorithm-for-the-resource-constrai`* | A model of resources | Family crate, if ever |
| Contraction hierarchies | Road routing | Exact, [continent-scale](https://econpapers.repec.org/RePEc:inm:ortrsc:v:46:y:2012:i:3:p:388-404), but a query structure over a static network | Shortcut graph | Excluded. Campion is not a routing engine |

## Hard exact solvers

All are family crates under the split above. The third column lists what stays in `campion-graph`.

| Family | Standing | Graph-crate pieces | Verdict |
|---|---|---|---|
| Maximum clique | [Prosser's study](https://arxiv.org/abs/1207.4616): BBMC is MCSa over bitsets, typically about 2× faster, though the ratio moved with the machine; minimum-width ordering best overall. [CliSAT](https://optimization-online.org/2022/04/8874/) adds partial MaxSAT and CP filtering to colouring bounds, and its authors report beating the state of the art on hard dense instances; its comparison with MoMC is **Unverified**, as the full text returned 403. [Walteros and Buchanan](https://optimization-online.org/2018/07/6710/): real graphs have small clique-core gaps, so O(m^1.5) when the gap is constant; hard benchmarks do not | Bitset graph, degeneracy order, greedy colouring bound | Family. Proofs known. BBMC first |
| Maximal clique enumeration | [Eppstein et al.](https://arxiv.org/abs/1006.5440): degeneracy-ordered Bron-Kerbosch near-optimal, O(dn3^(d/3)). [Eppstein and Strash](https://arxiv.org/abs/1103.0318): matches Tomita's speed in linear space, where Tomita's adjacency matrix does not fit. [OR-tools](https://github.com/google/or-tools/blob/stable/ortools/graph/cliques.h): non-recursive, resumable, over an `is_arc` callback | The algorithm itself, streaming to a callback | `campion-graph`, later. Output-sensitive, no model |
| Independent set, vertex cover | [Akiba and Iwata](https://arxiv.org/abs/1411.2680): branch-and-reduce is practical; its LP reduction runs on bipartite matching. [KaMIS](https://github.com/KarlsruheMIS/KaMIS), MIT: ReduMIS, weighted branch-and-reduce. *KB: `2013-cai-numvc-an-efficient-local-search-algorithm-for-mi`*: NuMVC on DIMACS and BHOSLIB. [WeGotYouCovered](https://arxiv.org/abs/1908.06795), PACE 2019 winner: kernels, local search, branch-and-reduce and a clique solver | Matching, components, degree queues, induced subgraphs | Family. Kernelisation is the deliverable |
| Graph colouring | DSATUR in petgraph, rustworkx. *KB: `2020-hebrard-constraint-and-satisfiability-reasoning-for-grap`*: clause learning beats other SAT approaches and DSATUR, with k-core peeling for large sparse graphs. ZykovColor is certified | Greedy and DSATUR heuristics, k-core, clique bound | Family for exact. Heuristics in `campion-graph`, later |
| Subgraph isomorphism | [Glasgow](https://github.com/ciaranm/glasgow-subgraph-solver), MIT: bitset domains, supplemental graphs, degree sequences, fast alldifferent, proof logging. [Solnon](https://iapr.org/archives/gbr2019/data/pages/gbrsolnon.pdf), 14,621 instances: RI and VF3 fastest on easy instances, Glasgow clearly best on hard ones, and solvers complement each other. One [2025 paper](https://www.biorxiv.org/content/10.1101/2025.02.28.640915.full.pdf) reports over 500 GB peak for Glasgow on its tests | Bitset graph, degree sequences, matching | Family, later. See [open decision 6](#d-open-decisions) |
| Isomorphism and canonical labelling | [nauty and Traces](https://pallini.di.uniroma1.it/), Apache 2.0: Traces beats competitors on many hard graphs ([paper](https://arxiv.org/abs/1301.1493)). [dejavu](https://arxiv.org/abs/2011.09375) beats them on most of the standard library. [sassy](https://arxiv.org/abs/2302.06351) is a preprocessor for any of them. bliss licence **Unverified**; saucy is by request | Colour refinement | Not now. Run as a reference. CP-SAT wrote its own; SCIP's use **Unverified** |
| TSP | [Concorde](https://www.math.uwaterloo.ca/tsp/concorde/index.html): academic use only. LKH non-commercial per third parties ([elkai](https://www.github.com/fikisipi/elkai)); first-party terms **Unverified**. Held-Karp 1-tree and DP in [OR-tools](https://github.com/google/or-tools/tree/stable/ortools/graph) | MST, 1-tree, min cut, matching, Euler | Family, later. Iris already reads TSPLIB. Licences keep Concorde external |
| Hamiltonian paths | [FHCP](https://arxiv.org/abs/1902.10352): 1001 structurally hard instances | | Not separate; a TSP-family case |
| PACE problems (dominating set, hitting set, feedback sets, Steiner) | [PACE](https://pacechallenge.org/) | | Family when a consumer appears |

**A future solver family needs first:** degeneracy order, induced-subgraph extraction and the bitset graph, then matching.

## Structural

| Candidate | Purpose | Standing | Needs | Verdict |
|---|---|---|---|---|
| k-core, degeneracy order | Clique, colouring, BK, kernels | [Batagelj and Zaveršnik](https://arxiv.org/abs/cs/0310049): O(m) | Bucket queue | First; cheap and shared by four families |
| Chordal test, PEO | PBQP, treewidth | [NetworkX](https://github.com/networkx/networkx/blob/main/networkx/algorithms/chordal.py) uses MCS after Tarjan-Yannakakis; Hack proves SSA interference chordal *(KB: `2006-hack-register-allocation-for-programs-in-ssa-form`)* | Sorted adjacency | First. MCS, with PEO or a chordless cycle as witness |
| LexBFS | Interval, modular work | No source checked: **Unverified** | | Later; MCS is enough for chordality |
| Min-degree, min-fill | PBQP ordering, BTD | [Bodlaender and Koster](https://ics-archive.science.uu.nl/research/techreps/repo/CS-2008/2008-032.pdf): both are simple and appear to perform very well, and fill-in does better after triangulation minimisation. [NetworkX](https://github.com/networkx/networkx/blob/main/networkx/algorithms/approximation/treewidth.py) ships both | Mutable elimination graph | **First** |
| MCS-M, reverse Cuthill-McKee, AMD | Alternative orders | MCS-M in NetworkX; all in toulbar2's `-O` list | | Later |
| Tree decomposition type | BTD, DP, width reports | Built from a fill-in graph (same report). PACE `.td` has an [external validator](https://pacechallenge.org/2017/treewidth/) | Bags, tree, check | First. Include a validity check |
| Exact and PACE-grade treewidth | | [Tamaki's PID](https://arxiv.org/abs/1704.05286) solved all public PACE 2017 exact instances. [PACE 2017 results](https://www.thenetworkcenter.nl/News/article/192/Winners-PACE-challenge-2017): exact Larisch and Salfelder, then Ohtsuka and Tamaki; heuristic Makii et al., then Strasser, whose [FlowCutter](https://arxiv.org/abs/1709.08949) alone solved all instances | | Later, experimental at most; run as references |
| Modular decomposition | | [Corneil et al.](https://arxiv.org/abs/0710.3901): earlier linear-time algorithms were all "rather complicated" | | Excluded, no consumer |
| Planarity | Sparse-instance structure | [Boyer-Myrvold](https://www.boost.org/doc/libs/1_86_0/libs/graph/doc/table_of_contents.html) in Boost, with Kuratowski check; [Brandes's left-right](https://www.cs.ubc.ca/~will/536E/papers/LRPlanarityBrandes.pdf) in NetworkX and rustworkx-core. Which is faster: **Unverified** | Embedding structure | Later, on demand; left-right, following NetworkX and rustworkx-core |
| Interval, comparability recognition | | Not researched further | | Excluded, no consumer |
| Partitioning | Nested dissection, parallel splitting | [METIS](https://github.com/KarypisLab/METIS), Apache 2.0; [KaHIP](https://github.com/KaHIP/KaHIP), MIT | | Reference only. Read METIS format |

## Network analysis

NetworkX has centrality, link analysis and communities ([index](https://networkx.org/documentation/stable/reference/algorithms/index.html)). igraph has [Leiden, Louvain, Infomap and more](https://igraph.org/c/doc/igraph-Community.html). [rustworkx-core](https://github.com/Qiskit/rustworkx) has `centrality.rs`, and petgraph has `page_rank`.

**Verdict: excluded.** Campion's purpose is combinatorial optimisation, graphs, inference and proofs (`docs/architecture.md:11-13`). None of these feeds a solver, and these libraries already serve those users. Two narrow exceptions are triangle counts and degree statistics as instance features for benchmarks. *Inference:* modularity clustering is an optimisation problem and appears in the OpenGM set (`.zdev/pbqp/background/instances-and-formats.md:62`), so that route stays open through PBQP rather than through `campion-graph`.

## Generators

Behind the `generators` feature, seeded, sharing `campion-testkit` conventions.

| Generator | Why | Source | Verdict |
|---|---|---|---|
| G(n,p), G(n,m) | Property tests | [Batagelj and Brandes](https://algo.iti.kit.edu/_media/projects/spp1126/files/bb-eglrn-05.pdf): linear time and space | First |
| Path, cycle, complete, star, grid, tree | Edge cases, PBQP grids | [rustworkx-core](https://github.com/Qiskit/rustworkx) has these | First |
| Random DAG | Topological order, PBQP instruction selection | | First |
| k-tree, random chordal, series-parallel | Known treewidth, PBQP oracles | *Inference:* the known answer makes them oracles | First |
| Barabási-Albert | Skewed degrees | Same Batagelj and Brandes paper | Later |
| Random regular | Clique study (Prosser used k-regular graphs) | Steger-Wormald: **Unverified** | Later |
| Dijkstra stress | Heap choice | `grid phard`, `grid slong`, `grid ssquare`, `acyc pos`, used by [Larkin et al.](https://arxiv.org/abs/1403.0252) | Later, in benchmarks |
| Negative-cycle families | Bellman-Ford | [Cherkassky and Goldberg](https://www.imada.sdu.dk/u/jbj/DM817/Negativicyclefinding.pdf) | Later |
| Dinic and blossom adversaries | | See the flows and matching tracks | |
| Phase-transition subgraph instances | Family benchmarks | [Solnon](https://iapr.org/archives/gbr2019/data/pages/gbrsolnon.pdf): small hard instances from McCreesh et al. | With the family |

## Formats

The Iris format library holds DIMACS CNF, TSPLIB, TSPTW, job shop, Sudoku and nonogram, but no graph format *(local: `~/gecode/iris/formats/README.md`)*. The architecture says DIMACS graph formats should be contributed there (`docs/architecture.md:142-144`).

| Format | Shape | Traps | Verdict |
|---|---|---|---|
| [DIMACS flow](http://archive.dimacs.rutgers.edu/pub/netflow/general-info/specs.tex) | `p max\|min\|asn NODES ARCS`, `n ID …`, `a SRC DST …` | Arc fields depend on the problem | First |
| [DIMACS matching](http://archive.dimacs.rutgers.edu/pub/netflow/general-info/specs.tex) | `p edge N M`, `e W V COST`; each edge once | Same `p edge` as colouring, with a third field | First |
| [DIMACS colouring](https://mat.tepper.cmu.edu/COLOR/instances.html) `.col` | `p edge N M`, `e U V` | Instances also come as binary `.col.b`, and Iris is text-only, so those need a hand-written reader or conversion | First for text |
| DIMACS shortest path `.gr` ([JGraphT notes](https://jgrapht.org/javadoc/org.jgrapht.io/org/jgrapht/nio/dimacs/DIMACSFormat.html)) | `p sp N M`, `a U V W` | Shares `.gr` with PACE; the challenge page returned 404 | First |
| [PACE `.gr`, `.td`](https://pacechallenge.org/2017/treewidth/) | `p tw N M`, then bare `U V`; `s td …` and bags | Dispatch on the `p` line, never the extension | First |
| [Matrix Market](https://math.nist.gov/MatrixMarket/formats.html) | Banner, then 1-based coordinates | `symmetric` stores one triangle; `pattern` has no values | Later; gives access to SuiteSparse and Network Repository |
| [METIS](https://github.com/KarypisLab/METIS/raw/master/manual/manual.pdf) | Header `n m [fmt [ncon]]`, then one line per vertex; 1-based, `%` comments | Each edge is on two lines but counted once in `m` | Later; KaMIS reads this as `.graph` |
| SNAP | `#` comments, pairs of ids | Sparse ids, mixed base, and the header is optional: `ca-GrQc` has one, `email-Eu-core` has none | Later; needs id compaction |
| LAD, labelled LAD | Per-vertex lists | [Glasgow's README](https://github.com/ciaranm/glasgow-subgraph-solver) describes readers | With the family |

## Benchmark sets

The manifest needs a source URL, checksum and known optimum or best bound (`docs/architecture.md:243-244`). Trick's colouring list marks many optima `?`, so "unknown" must be a legal value.

| Source | Use | Licence or status |
|---|---|---|
| [SuiteSparse](https://sparse.tamu.edu/about) | Large sparse graphs | Matrices CC-BY 4.0 |
| [Network Repository](https://networkrepository.com/policy.php) | Large real graphs | CC BY-SA, plus per-dataset citation requests. Read through search only; the page refused direct fetch |
| [SNAP](https://snap.stanford.edu/data/) | Social and web graphs | **Unverified** |
| [DIMACS challenges](http://archive.dimacs.rutgers.edu/Challenges/) | First: flows, matching. Second: clique, colouring. Ninth: shortest paths. Tenth: partitioning | Archived, no longer maintained |
| [COLOR instances](https://mat.tepper.cmu.edu/COLOR/instances.html) | Colouring | Terms **Unverified** |
| [PACE](https://pacechallenge.org/) | Treewidth, vertex cover and yearly problems, with verifiers | The 2017 call required open data licences for submitted instances; per-year terms **Unverified** |
| LEMON instances | Flow | Host refused connections from here, so **Unverified**. [Király and Kovács](https://arxiv.org/abs/1207.6381) describe the study |
| [FHCP](https://arxiv.org/abs/1902.10352) | Hamiltonian | 1001 instances; licence **Unverified** |
| Solnon's subgraph set | Subgraph isomorphism | Site timed out, so **Unverified**; contents from her abstract |
| Bliss graph collection | Isomorphism | Used by [McKay and Piperno](https://arxiv.org/abs/1301.1493) |

Manifests only fetch data, so Campion does not redistribute it. ShareAlike still matters if derived instances are ever published with the PBQP corpus.

## (a) Recommended tiers

This is beyond MST, min cut and matching. Each tier assumes the crate-appears-with-a-consumer rule.

| Tier | Item | Reason |
|---|---|---|
| First | Iterative DFS with events, BFS with levels | Base of the rest; levels serve proofs |
| First | Connected components | PBQP splitting, every family |
| First | Iterative Tarjan SCC, condensation | Most reused algorithm in the solvers read |
| First | Topological order with cycle witness, DAG paths | CP-SAT uses it; a few lines beyond DFS |
| First | Bridges, cut vertices, block-cut tree | Exact gap to GAC for reachable; PBQP splitting |
| First | Bipartite test with odd cycle | Matching needs it |
| First | Dijkstra (4-ary, lazy) | Primitive for flow and later algorithms |
| First | Bellman-Ford with negative-cycle or potential output | Difference constraints, with checkable results |
| First | k-core, degeneracy order | Shared by clique, colouring, BK, kernels |
| First | Chordal test, PEO (MCS) | The only ordering named in the PBQP plan |
| First | Min-degree and min-fill orders | toulbar2's route to decompositions |
| First | Tree decomposition with validity check | Baseline parity for BTD-style search |
| First | Core generators; DIMACS and PACE readers | Oracles, and the preview gate's benchmarks |
| Later | Dominators (simple LT) | First in line, once vallmo's tree constraints start |
| Later | Bitset graph | Arrives with the first clique, colouring or closure work |
| Later | Bron-Kerbosch with degeneracy order | Output-sensitive; no consumer yet |
| Later | Greedy colouring, DSATUR | Clique bound and exact-colouring seed |
| Later | Transitive closure and reduction | Bitset-backed; precedences |
| Later | Euler, Johnson, Floyd-Warshall, A*, bidirectional, Yen | Standard, cheap, consumer-driven |
| Later | MCS-M, reverse Cuthill-McKee, AMD, treewidth lower bounds | Only if the first orders fall short |
| Later | Planarity, fundamental cycle basis, cycle enumeration | No consumer |
| Later | Matrix Market, METIS, SNAP readers | Needed for large benchmark sets |
| Family | Maximum clique | NP-hard, proofs known, bitset solver |
| Family | Independent set, vertex cover | Kernelisation is the product |
| Family | Exact colouring | Certified precedent |
| Family | Subgraph isomorphism | Hard search, proofs known; boundary question |
| Family | TSP, including Hamiltonian cycles | Needs MST, min cut and matching together |
| Family | Resource-constrained shortest path | NP-hard, has a model |
| Family | PACE-style problems | When a consumer appears |
| Excluded | Kosaraju, Gabow | One SCC algorithm is enough |
| Excluded | SPFA, Fibonacci heaps, Duan et al. | No practical gain over the chosen forms |
| Excluded | Contraction hierarchies | Routing engine, not a solver |
| Excluded | Minimum cycle basis, modular decomposition, interval and comparability recognition | No consumer, high cost |
| Excluded | Partitioning | METIS and KaHIP stay references |
| Excluded | Canonical labelling, for now | nauty and Traces as references; revisit with a symmetry consumer |
| Excluded | Centrality, PageRank, communities, layout | Outside Campion's purpose |

## (b) Consumers and what they need

The orderings are *inference*. PBQP's rows are our proposal, since its plan does not ask for these algorithms.

| Consumer | Needs first | Then | Representation |
|---|---|---|---|
| PBQP, S1-S2 | Components, degree queues | MCS and PEO | Own mutable graph, read through a trait |
| PBQP, S5 onward | Min-fill, tree decomposition | Biconnected splitting | Snapshot into an elimination graph |
| vallmo alldifferent, GCC, circuit | SCC with workspace | Warm-started matching, flow | Implicit or CSR plus masks |
| vallmo reachable, tree, path, dag | Bridges, cut vertices, SCC | Dominators, union-find with rollback | Fixed CSR, node and edge masks |
| vallmo weighted circuit, spanning tree | MST, 1-tree | Bridges, 2-cuts | Weights in a separate array |
| vallmo difference constraints | Bellman-Ford, potentials | Incremental updates | Edges that switch on and off |
| Clique, colouring families | Degeneracy, bitset graph | Greedy colouring, BK | Dense bitset, complement rows |
| Independent set, vertex cover | Matching, components, degree queues | Induced subgraphs | Mutable sparse kernel graph |
| Subgraph isomorphism | Bitset graph, degree sequences | Matching, SCC | Dense bitset, labels |
| TSP | MST, min cut, matching | Euler, shortest paths | Dense matrix, sparse candidates |
| Zirium (possible) | Dominators | SCC | `~/projects/zirium/crates/zirium/src/semantic.rs:2162` answers dominance from entry and exit intervals; it has its own code today, so this is unconfirmed |

## (c) What this needs from the graph representation

MST, flow and matching force a static, weighted, id-stable graph with paired reverse arcs. See those tracks. The list below is what they do not force. All recommendations are *inference* from the evidence cited.

| Requirement | Who needs it | Evidence | Recommendation |
|---|---|---|---|
| **Neighbour trait over dense ids** | SCC on residual graphs, circuit, implicit at-most-ones, A* | OR-tools SCC takes any `operator[]`; cliques take `is_arc`. Glasgow keeps the residual graph implicit; expanding at-most-ones in CP-SAT would be quadratic | Algorithms take a minimal read trait with `node_bound()` and `out_neighbours(v)`. This is graph access, not a solver trait, so ADR 0002 stands |
| **Vertex and edge mask views** | All MiniZinc graph globals, Yen, Glasgow residual graphs, PBQP's disconnected edges | `ns`, `es`; Glasgow's `hypothetical_node` | Pass bitset masks to algorithms, with no copy. Mask, not rebuild, on the propagator path |
| **Compacted induced subgraph** | Components, kernels, BK per-vertex subproblems, LNS | Eppstein et al.'s per-vertex sets | `subgraph_into(workspace)` with new-to-old and old-to-new maps |
| **Mutable elimination graph** | Min-fill, min-degree, kernels | Fill-in adds edges; RII does too | One dedicated type: adjacency sets with vertex removal and edge insertion. Not CSR |
| **Bucket degree queue** | k-core, RI/RII worklists, kernels | Batagelj and Zaveršnik | Share one structure; LLVM's `std::set` worklists are not a model |
| **Sorted adjacency** | Min-fill counts, triangle counts, `has_edge`, chordal check | Fill-in counts non-adjacent neighbour pairs | Sort at build; binary-search `has_edge`; linear-merge intersection |
| **Dense bitset graph** | Clique, colouring, subgraph isomorphism, closure | BBMC stores neighbourhood and inverse neighbourhood as bit strings; Glasgow's bitset domains. Eppstein and Strash show the memory limit | A separate `BitGraph`, built from a sparse graph under a vertex permutation, with a back-map and optional complement rows. Never the default |
| **Dense matrix** | Floyd-Warshall, explicit TSPLIB, complete-graph costs | ProteinDesign is complete | A plain row-major `n×n` cost slice, not a graph type |
| **Undirected as a first-class kind, edge ids shared by both half-edges** | Bridges, Euler, `es[e]`, matching, PBQP edges | Glasgow's [bridge pass](https://github.com/ciaranm/glasgow-constraint-solver/blob/main/dev_docs/constraints/reachable.md) skips only the copy it entered by, so a doubled edge is never a bridge | Undirected half-arcs carry one edge id |
| **Predecessor lists on request** | Dominators, reverse search, bidirectional | OR-tools `ReverseArcStaticGraph` | A build option, off by default |
| **Weights outside the graph** | Lagrangian 1-tree, reduced costs, proofs, FFI | OR-tools permutes external weights after `Build()` | Slices indexed by edge id, generic over `Cost`. Keep edge ids stable under build |
| **Multigraph and self-loops tolerated, simple checked** | PBQP `brief.md:216`, Glasgow self-loop semantics | Clique and colouring assume simple graphs | A `simple` builder check that merges or rejects duplicates |
| **Ids `u32`** | All | OR-tools advises 32-bit over `size_t` | One width at the FFI |
| **No recursion, reusable workspaces, deterministic order** | ADR 0011 and `docs/architecture.md:112-118`, deep graphs | petgraph's recursive SCC and DFS; OR-tools' reusable SCC class | Explicit frames; insertion-ordered adjacency; no hash iteration |
| **Resumable enumeration** | BK, cycle enumeration | OR-tools `RunIterations` | Callback or iterator with early stop, honouring core limits |
| **Witness types** | Proofs, checking | [Proof logging](#proof-logging) | Cycle, region, potentials, PEO or chordless cycle returned as data |
| **Rollback union-find** | Spanning-tree propagators | De Uña et al.'s Rerooted-Union-Find | Coordinate with the MST track |

*Inference:* two read-only types plus one mutable type cover this: a CSR `Graph`, a `BitGraph` and an `EliminationGraph`. PBQP's D4 graph should stay in `campion-pbqp` and implement the read trait, because Δ vectors, trailing and interning are PBQP's own.

## (d) Open decisions

1. **Is `campion-graph` a family for maturity purposes?** The gates need a runner adapter, an oracle and a command-line path (`docs/architecture.md:203-207`), and the registry has a `family` field. A foundation crate sits below `campion-runner`, while the `runner` feature makes a crate depend on it, and the layer rule forbids that. Options: exempt foundation crates from the gate; or put the adapters in `campion-runner` for graph; or add a thin `campion-graph-tools` crate.
2. **Does PBQP take a `campion.graph.Graph`?** `docs/architecture.md:158-159` uses that as the reason for one Python extension, but D4 gives PBQP its own graph. We recommend a read trait plus conversion, which weakens that example.
3. **Should the PBQP plan add graph work?** It names no treewidth, min-fill or components, yet the toulbar2 baseline uses them. Decide whether S1 splits components and whether BTD-style search joins S5.
4. **Who owns generic graph readers?** Family crates own their reader specs, but DIMACS graph formats serve several crates. `campion-graph` behind `formats` is the obvious home.
5. **How are clique, independent set and vertex cover split?** ADR 0001 says related classes get separate crates with converters. Solvers here cross freely: WeGotYouCovered runs a clique solver on vertex cover. One family or three?
6. **Is a subgraph-isomorphism solver a constraint engine?** Glasgow's solver is a "constraint programming style backtracker", and Campion has no propagation framework. A dedicated solver seems in scope, as PBQP's reduce-propagate-branch is, but it may fit vallmo better.
7. **Is PACE-grade treewidth in scope?** Exact solvers are research projects. We suggest references only unless BTD needs better widths.
8. **Are bitsets a dependency or our own?** `campion-graph` needs them for masks and `BitGraph`. Decide between an external crate and a small internal type, given Diplomat and determinism.
9. **Does vallmo set the priority?** Embeddable SCC, masks and dominators are justified only by vallmo. If it is far off, the first set can shrink to what PBQP and the three starting algorithms use.
10. **Is the network-analysis exclusion right for Python users?** `campion.graph` users may expect it. rustworkx and NetworkX exist, so we recommend holding the line.
11. **What is the licence policy for references?** Concorde is academic-only, and CC BY-SA instances carry ShareAlike. Decide what Tier 2 may call and what a published corpus may include.
