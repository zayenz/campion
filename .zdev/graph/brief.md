# Graph algorithms

This brief records the plan the user agreed on 2026-11-05 after the research of
2026-11-04. It is the authoritative synthesis for the area. Where the user did
not rule on a detail, the recommendation stands as a decision and can be
reopened. Sources are in the files under [Background](#background), and
[ADR 0014](../../docs/adr/0014-graph-algorithms-in-a-foundation-crate.md)
records the crate decision. On 2026-11-11 the user widened the area to a
complete classical toolbox; [Classical toolbox](#classical-toolbox-2026-11-11)
records that plan, and the roadmap note
[roadmap-2026-11.md](../_notes/roadmap-2026-11.md) its sources.

## Objective

Give `campion-graph` a well-chosen set of graph algorithms, starting with
minimum spanning trees, minimum cuts and matching, on a graph representation
that serves them. Matching covers bipartite and general graphs, cardinality
and weighted, which requires Edmonds' blossom algorithm. Strongly connected
components and minimum arborescences follow in the same crate.

Observable success:

- From Rust, a caller builds a graph from edge arrays and gets a minimum
  spanning forest, a minimum s-t cut, a global minimum cut, a maximum
  bipartite matching, an optimal assignment, maximum cardinality and maximum
  weight matchings on general graphs, strongly connected components and a
  minimum arborescence.
- Each of these is a preview algorithm: registered, reached as
  `campion graph …`, measured on a benchmark manifest and documented.
- Python and C++ users reach the same algorithms with the same results.
- Every result can be checked by an independent checker that uses a
  certificate from the algorithm: a cut for a flow, duals for a weighted
  matching, a König or Gallai-Edmonds witness for a cardinality matching.
- Every algorithm agrees with a brute-force oracle on small generated
  instances, and with NetworkX or SciPy on larger ones.
- Results are deterministic and do not depend on hashing. They are unchanged
  by repeating a call, and optimal values are unchanged by permuting edges.
- The workspaces of matching, flow and SCC allocate nothing per call once they
  have warmed up.

## Boundaries and non-goals

- This area owns `campion-graph`. It extends the shared tools for a second
  family: `campion-bench`, `campion-cli`, the facade and the bindings.
- It does not change `campion-pbqp`, whose mutable graph with a change journal
  stays its own.
- Path algorithms belong to `campion-path-search` and the `path-search` area.
  Tasks there wait on tasks here, never the other way round.
- NP-hard solvers do not go in `campion-graph`. Maximum clique, independent
  set and vertex cover belong to the `clique` area; exact colouring, subgraph
  isomorphism and TSP are later family crates
  ([hard families](../_notes/hard-families.md)).
- Network analysis belongs to the `network` area. Its building blocks (degree
  statistics, triangles, clustering, k-truss) land in `campion-graph` through
  that area's tasks; distances, centrality and communities go to
  `campion-network`.
- Min-cost flow belongs to the `flow` area (`campion-flow`), and stable matching
  to the `stable-matching` area.
- Theory-only algorithms are out of scope, for example Chazelle's MST, Orlin's
  max flow and almost-linear flow.

## Terms

- **Node, edge, arc.** Nodes and edges have dense ids. Each edge has two arcs,
  one per direction. A directed edge uses one and leaves the other at zero
  capacity.
- **Workspace.** A caller-owned struct holding one algorithm's buffers and its
  last result, reused between calls.
- **Mask.** A bitset over nodes or edges that hides them from an algorithm
  without changing the graph.
- **Certificate.** Data returned with a result that lets a checker confirm it
  without trusting the algorithm.

## Representation

[representation.md](background/representation.md) has the evidence and the
signature sketches. The main finding is that serious algorithms copy generic
graphs into dense arrays anyway: rustworkx's and JGraphT's blossoms both do. A
generic interface therefore buys a copy and a set of trait bounds.

- **Types.** `Graph` and `Digraph` are concrete and immutable, with one private
  layout, no payload and no type parameters. Two types reject the wrong kind at
  compile time. Both are multigraphs. Parallel edges and self-loops are kept,
  with their own ids, and algorithms treat self-loops as inert.
- **Ids.** `NodeId`, `EdgeId` and `ArcId` are `u32` newtypes, and `u32` is a
  permanent limit. Edge ids stay in input order. Arcs of edge `e` are `2e` and
  `2e + 1`, so `a ^ 1` is the reverse and `a >> 1` the edge. Arc ids are not
  storage positions.
- **Storage.** An edge list plus CSR adjacency sorted by head, then arc id. The
  edge list stays directly readable, because building adjacency can cost ten
  times as much as Kruskal itself.
- **Weights.** `&[C]` slices indexed by `EdgeId`, with `C: Cost` on the
  algorithm rather than the graph. One graph serves `i64`, `f64` and repeated
  reweighting.
- **Change.** Masks, caller-owned weight arrays and warm-started workspaces.
  There is no structural mutation. Contraction and blossoms live inside
  workspaces. `Mask` is a small bitset of our own, with no dependency.
- **Bipartite graphs.** A `Graph` plus a checked `Sides` argument, as in igraph
  and NetworkX. An undirected `Graph` already gives both directions, and a
  masked view can be bipartite when the whole graph is not. The matching track
  asked for a separate type.
- **Traits.** None. A two-method read trait arrives with the first implicit
  graph, such as SCC on a residual graph.
- **Workspaces.** Matching, flow and SCC, which other solvers will call in their
  loops, have a struct that owns its buffers, plus a one-line free function.
  Other algorithms are free functions until a caller needs more.
- **Reverse arcs.** The flow track asked for CSR positions with an explicit
  `rev` array. Paired ids keep edge ids in input order with no permutation for
  callers. Neither was measured. If benchmarks favour positions, the flow
  workspace can gather a private layout without changing public ids.
- **petgraph.** Neither adopted nor implemented. Its generics cannot cross
  Diplomat, its `Csr` cannot run its own flow code, and its trunk is being
  rewritten. Converting from it is a few lines through `from_edges`.
- **Bindings.** One opaque graph, plain arrays in and out, and `-1` for "none".
  Python takes arrays through `pyo3::buffer`, which adds no dependency.
  Immutability fits PyO3 `frozen` classes and releasing the GIL.

## Algorithm set

| Stage | Contents |
|---|---|
| G0: foundation | Crate, ids, `Graph`, `Digraph`; BFS, iterative DFS, components, bipartite test; generators; `p edge` format; `campion-bench` for several solvers |
| G1: spanning trees | Union-find, Kruskal, order-only forest checker; then Filter-Kruskal and Prim (4-ary heap and dense form) |
| G2: bipartite matching | Matching checkers; Hopcroft-Karp with the Duff-Wiberg pass and a minimum-degree start; König cover; repair from an existing matching; shortest-augmenting-path assignment (dense, sparse, rectangular, forbidden pairs) with potentials |
| G3: flows and cuts | Dinic; closest source and sink cuts with a flow and cut checker; Stoer-Wagner; Gusfield cut tree; disjoint paths and vertex connectivity as library builders over Dinic |
| G4: general cardinality matching | Edmonds with union-find and implicit blossoms, warm start, Gallai-Edmonds witness |
| G5: general weighted matching | Galil's O(n³) weighted blossom, `maxcardinality`, minimum-weight perfect wrapper, dual certificate |
| G6: directed | Iterative Tarjan SCC, condensation, topological order with a cycle witness; Tarjan arborescence with duals |
| Promotion | One task per stage states measured figures and raises each solver's registry entry, added at experimental when the solver landed, to preview |
| G7: reach | Python and C++ bindings, a task per stage and language; Tier 2 cross-checks |

G1, G2 and G3 are independent once G0 and the first algorithm are in. G4 builds
on G2 and G5 on G4, and G6 takes its masks from G2. G5 is much the largest stage and has the worst
record of bugs elsewhere. Boost's old code failed on over half of large random
graphs, so [matching.md](background/matching.md#known-bugs-and-subtleties) lists
the failure shapes to test.

The connectivity, structural and stronger-flow groups once listed here as
"later" are now stages G8 to G12 below. Still later, on evidence only: EIBFS as
`experimental`, and an O(nm log n) blossom if a benchmark shows O(n³) is too
slow.

Deliberately excluded: Edmonds-Karp and Ford-Fulkerson (dominated by Dinic),
Karger-Stein (Monte Carlo, and measured worse), Micali-Vazirani (hard, with
troubled proofs and no evidence of winning), fully dynamic MST and
connectivity, Kosaraju and Gabow (SCC exists), Boykov-Kolmogorov as a default
(erratic, GPL reference code), exact treewidth (references only), canonical
labelling (nauty, Traces and dejavu dominate), modular decomposition, interval
and comparability recognition, and the minimum cycle basis.

## Classical toolbox (2026-11-11)

The user wants a complete classical toolbox, so algorithms excluded earlier
only for lack of a consumer come in. The stages follow G7:

| Stage | Contents |
|---|---|
| G8: connectivity structure | DFS event visitor; bridges, cut vertices, biconnected and 2-edge-connected components, block-cut tree; rollback union-find |
| G9: orders, colouring, decompositions | Bucket queue, k-core and degeneracy order; greedy colourings (largest-first, smallest-last, DSATUR, RLF); chordal test with PEO (MCS) and the chordal clique, colouring and independent set; `EliminationGraph`, min-degree, min-fill, MCS-M; tree decomposition with validator and PACE `.gr`/`.td` I/O; k-tree, chordal and series-parallel generators |
| G10: directed classics | Dominators (simple Lengauer-Tarjan or Semi-NCA) with a low-high certificate; 2-SAT over SCC; transitive closure and reduction; Euler trails and circuits |
| G11: flow extensions | Feasible circulation and b-flow with lower bounds; maximum-weight closure and densest subgraph; push-relabel; Hao-Orlin directed global min cut |
| G12: structure, later | Left-right planarity; maximal clique enumeration; colour refinement; edge colouring; Dulmage-Mendelsohn; vertex cover approximation and Nemhauser-Trotter kernel; cycle bases, cycle enumeration, feedback arc set; k-best spanning trees and the 1-tree; LCA and tree isomorphism; treewidth lower bounds; more generators. Trimmed on 2026-12-12: see [Order of work](#order-of-work) |
| GA: assignment | Workspace and reoptimisation; forced-pair costs; harder manifest and measured JV initialisation; bottleneck assignment; Murty k-best |

Decisions for these stages:

- **Registered or not.** Algorithms that solve a problem of their own get a
  registry entry, a command, a manifest and a page, and reach preview through a
  promotion task per stage: degeneracy, greedy colouring (one solver,
  `graph.dsatur`; largest-first, smallest-last and RLF are `--algorithm`
  modes with tests but no manifest of their own), chordal recognition, min-degree and min-fill tree decompositions, dominators, 2-SAT,
  Euler trails, circulation, push-relabel, Hao-Orlin, bottleneck assignment and
  k-best assignment. Building blocks have none: the DFS visitor, bridges and
  biconnected components, rollback union-find, transitive closure, the closure
  and densest-subgraph builders, and `EliminationGraph`.
- **Solver ids** follow `graph.<algorithm>`, for example `graph.degeneracy`,
  `graph.dsatur`, `graph.chordal`, `graph.min_fill`, `graph.min_degree`,
  `graph.dominators`, `graph.two_sat`, `graph.euler`, `graph.circulation`,
  `graph.push_relabel`, `graph.hao_orlin`, `graph.bottleneck_assignment` and
  `graph.k_best_assignment`.
- **pbqp-070.** The min-fill order and tree decomposition are built here (G9).
  `pbqp-070` now applies them to the PBQP interaction graph and waits on the
  graph task.
- **Assignment embedding.** The assignment solver gains a workspace with no
  allocation per call, re-solving from existing duals, and forced-pair costs
  (the optimum with i→j forced, for every pair). vallmo's weighted alldifferent
  and cost-GCC, Murty, and the PBQP clique bound (pbqp area) consume them.
  Prefer cost scaling (Goldberg-Kennedy) to auction if large sparse instances
  ever matter, and never both.
- **Bindings.** A Python task and a C++ task per stage after its promotion, as
  in G7.

Sources for these stages: the roadmap note, section 1 and 2, and
[algorithm-catalogue.md](background/algorithm-catalogue.md). Key references:
Batagelj-Zaveršnik (k-core, arXiv cs/0310049); Bodlaender-Koster (min-fill);
Georgiadis et al., JGAA (dominators) and the low-high certificate (arXiv
1210.8303); hi_pr (push-relabel, arXiv 1507.01926); Eppstein-Strash (maximal
cliques, arXiv 1103.0318); Miller-Stone-Cox (Murty, IEEE TAES 33(3) 1997); the
dynamic Hungarian algorithm (CMU-RI-TR-07-27).

## Order of work

Decided 2026-12-12 after the external review. Work that a named caller needs
comes first, then finishing what is built, then the rest of the toolbox.

1. **vallmo workloads.** Circulation repair with residual evidence
   (`graph-093`), then dominators under a view (`graph-094`), and a direct
   check of SCC labels under a view (graph-098). vallmo's CP solver
   calls these in its propagation loops ([ADR 0011](../../docs/adr/0011-vallmo-depends-on-campion.md)
   keeps the propagation rules and explanations in vallmo; the graph API returns
   flows, component labels, reachable sets and barriers).
2. **Lexicographic range rules.** graph-097 makes every range rule
   that a `Lex` cost can reach bound each component (see Overflow below). It is
   a correctness fix and runs as soon as it is ready.
3. **Assignment group.** Promotion with refreshed figures (`graph-069`), then
   Python and C++ (`graph-070`, `graph-071`).
4. **Cheap measurements and cleanups.** Graph preparation against algorithm
   work for degeneracy, triangles and k-truss (graph-099), where
   a negative result is acceptable; allocation-free blossom duals (`graph-096`);
   the minor-min-width bound (`graph-088`), kept off by default if it costs more
   than the heuristic whose gap it reports.
5. **G12, trimmed.** Maximal clique enumeration (`graph-073`) and its promotion
   and bindings (`graph-076` to `graph-078`, which now cover it alone).
   Planarity, edge colouring, k-best spanning trees, k-best arborescences and
   further generators (`graph-072`, `graph-075`, `graph-084`, `graph-085`,
   `graph-089`) were parked until a caller needed them; the user unparked all
   five on 2026-12-29 (graph-101), after k-best assignment reached preview.
   Planarity and edge colouring are then promoted and bound (graph-102 to
   graph-104); the other three are library building blocks.

## Settled decisions

- **Crate.** The user's request is the need for `campion-graph`, and it follows
  the family rules (ADR 0014). Spanning trees, matching, flows and cuts stay
  modules of it. The user expects some areas to become separate crates and
  named path search. Others can move out when they grow formats of their own.
  Assignment meets that trigger (the `p asn` format and several solvers) but
  stays here by decision, with matching and graph storage: it shares matching,
  dense potentials and edge ids with the rest of the crate, and a new crate
  would touch PBQP's clique slot, machine scheduling, the bindings and format
  routing without changing an algorithm. Reopen this only for a standalone
  assignment model or a dependency `campion-graph` should not carry
  (decided 2026-12-12 after the external review; graph-100
  records it in ADR 0014).
- **Maturity.** These are known algorithms, so they are built at
  their final module path, with no stay in `experimental::`. An algorithm task
  delivers the library code, tests, adapter, command, manifest and documentation
  page. Measured figures must come from a clean commit that already holds the
  algorithm, so a later promotion task per stage states them on its pages and raises
  the registry entries to preview. Every runnable solver gets its registry entry
  at experimental when it lands (user decision of 2026-11-14, `structure-012`). Preview's cross-check is a second
  algorithm in the crate where one exists. Building blocks that solve no problem
  of their own, such as union-find, BFS and components, have no registry entry
  or command. The brute-force oracles sit at `campion_graph::brute_force`, an
  oracle module outside `experimental::`, as ADR 0006 allows, with an experimental
  registry entry. One entry and one adapter cover the module. The adapter solves
  spanning forests, and later oracles are library functions beside it.
- **Publishing.** The crate has `publish = false` until `promote-spanning`
  removes it. The command line depends on the crate before that, so a crates.io
  release has to wait for that task.
- **Solver ids.** Run records and the registry use `graph.kruskal`,
  `graph.filter_kruskal`, `graph.prim`, `graph.brute_force`,
  `graph.hopcroft_karp`, `graph.assignment`, `graph.dinic`, `graph.stoer_wagner`,
  `graph.cut_tree`, `graph.edmonds`, `graph.weighted_blossom`, `graph.scc` and
  `graph.arborescence`.
- **Modes.** `--max-cardinality`, `--perfect` and `--longest` are flags on one
  solver, not solvers of their own. A manifest has no solver parameters, so it
  measures the default mode and tests cover the others.
- **Benchmarks.** One manifest per solver, `benchmarks/graph-<solver>.toml`,
  because a manifest names one solver.
  Manifests use `known.optimum` only, because `best_bound` assumes minimising,
  and every instance must be feasible, because `Known` treats infeasible as a
  contradiction. A manifest holds at least three generated instances of rising
  size. Public sets are later work. Its header says where its optima come from:
  the oracle for small entries, otherwise the solver's own result accepted by its
  checker, which catches regressions as in `pbqp-generated.toml`. A results line
  holds the whole certificate: edge ids, a label per node, or a distance matrix.
  Results are evidence and are not committed: the documentation page states the
  figures and their commit. Timing at larger sizes belongs in divan.
- **Recorded cost.** The cost in a run record is the problem's objective value,
  whichever direction it runs: forest weight, matching size or weight, assignment
  cost, flow or cut value, arborescence weight. A problem with no single
  objective records a summary: the component count for SCC, and the sum of finite
  distances for path problems. Such a sum is checked and overflow is an error,
  because `Cost::plus` saturates. `Optimal` means the best value for the
  problem's direction.
- **Witnesses.** Library results carry witnesses, such as a negative cycle or a
  Gallai-Edmonds set. An adapter reports `Infeasible` without its witness, except
  `graph.planarity`, which keeps the Kuratowski subdivision under the run record's
  `evidence` (graph-072).
- **Command line.** `campion graph <problem> <file>`, with `--algorithm` where a
  problem has several, and `--json` as in `campion pbqp solve`. Integer costs. A
  root or source defaults to the first node, and `--root` or `--source` sets it,
  so manifests need no solver parameters.
- **Formats.** DIMACS `p edge`, `p asn`, `p max` and `p sp`, with reader specs in
  `crates/campion-graph/formats/` and hand-written writers. Readers dispatch on
  the `p` line and adapters ignore the `format` the runner passes. The runner
  still needs an extension to exist, so generated instances use `.dimacs`.
  Contributing the specs to Iris is outside this area.
- **Infinity.** It keeps its meaning in `Cost`, a forbidden choice. An infinite
  edge is absent from a spanning tree or matching, and may not be cut in a flow.
  If every s-t cut contains one, the outcome is infeasible.
- **Overflow.** Costs never saturate silently. An algorithm that sums costs
  checks the input range on entry and returns an error if sums could reach
  infinity. It does not compute in `i128`. A range rule bounds each component
  of a `Lex` cost separately, through `Cost::components()`, because `Lex`
  reports infinity only for its leading component and clamps trailing ones in
  release builds; the largest cost in `Cost` order says nothing about them
  (decided 2026-12-12 after the external review). `closure` stays exact `i64`,
  a documented exception in `docs/conventions.md`, until a second caller needs
  another numeric type: its range and its densest-subgraph scaling are integer
  arguments that a generic signature would not carry (decided 2026-12-12 after
  the external review).
- **Halving.** Blossom duals need exact halving, so a sub-trait of `Cost` in
  `campion-core` adds `half` on even values. `i64` is the exact type. `f64` gives
  a valid matching that may be suboptimal, and the documentation says so.
- **Ties.** Ordering by (cost, edge id) is a public guarantee, so every MST
  algorithm returns the same edges.
- **Limits.** These polynomial algorithms run to completion. A time
  limit does not stop them, the runner refuses a node limit for them, and they
  report optimal or infeasible. No cancellation token is added to core.
- **Licences.** Permissive code may be ported with attribution. GPL code
  (Boykov-Kolmogorov, Blossom VI, igraph) and Blossom V are read for ideas only,
  and are at most opt-in Tier 2 oracles.

## Testing

Broader regression coverage, because the main risk is a silently wrong optimum.
Each algorithm tests public behaviour: checkers against deliberately wrong
results, algorithms against brute-force oracles on small generated instances,
and property tests over permuted edges, using the `campion-testkit` conventions.
Workspaces have a test with a counting allocator. A checker that validates a
ranked list (complete, distinct, in order) does not prove its rank, so a k-best
algorithm also compares its entire cost list with an exhaustive oracle on tiny
instances with ties and parallel edges, and its page says which evidence
establishes what (decided 2026-12-12 after the external review). A workspace
that takes a view is tested against the same algorithm on the visible subgraph
built explicitly, because ignoring part of a mask can give plausible but wrong
results. Matching also ports NetworkX's
named blossom cases and adds large random graphs and constant weights. Tier 2
cross-checks against NetworkX and SciPy are opt-in, as `docs/architecture.md`
describes.

## Validation

Run `just rust` for changes confined to Rust, and `just check` for changes that
reach the bindings. For this brief and the background files, run
`git diff --check` and `zdev check --format json`.

## Background

The files record what was found, with sources, on 2026-11-04. Where one
conflicts with this brief, this brief is the synthesis. All of them mark
inference and anything unverified. Nothing was compiled or benchmarked, and
vallmo could not be inspected, so claims about it rest on the architecture.

- [representation.md](background/representation.md): how libraries represent
  graphs, the proposed design, and what each feature costs.
- [matching.md](background/matching.md): bipartite, assignment and general
  matching, duals, certificates, bugs and licences.
- [flows-and-cuts.md](background/flows-and-cuts.md): max flow, min cut, cut
  trees, min-cost flow and the numeric contract.
- [spanning-and-connectivity.md](background/spanning-and-connectivity.md): MST,
  arborescence, union-find and certificates.
- [algorithm-catalogue.md](background/algorithm-catalogue.md): the wider
  catalogue, its consumers, the crate split, formats and benchmark sets.

Contraction hierarchies, excluded in the catalogue, are now wanted and belong to
the `path-search` area.
