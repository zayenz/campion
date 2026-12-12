# Algorithm roadmap

Status: **agreed 2026-11-11, then turned into zdev areas.** The area briefs
(`graph`, `flow`, `path-search`, `network`, `scheduling`, `stable-matching`,
`pbqp`, `clique`) are now authoritative; this note keeps the original synthesis
and its sources. The hard families not yet planned are in
[hard-families.md](hard-families.md).

**Priority update, 2026-12-12** (after the external review). "Checkable first"
and "reuse before novelty" still hold, and the roadmap now grows more slowly.
Finish the commissioned graph and scheduling blocks, the proof and hard-instance
work (PBQP proofs, clique and vertex-cover challenge sets), then the agreed
elementary-path baseline in `resource-constrained-path`. The weighted-interval
DP in machine scheduling is the cheaper next proof consumer. After that, the
next hard family is certified colouring; the rest of [section 9](#9-hard-families-later)
waits for a caller or an instance set. These are priority choices, not new
areas.

User answers to [Decisions needed](#decisions-needed): (1) brief edits only, no
ADR; (2) `campion-flow` with ADR 0014's reason amended; (3) three scheduling
crates and the vallmo boundary as proposed; (4) multigraphs handled gracefully;
(5) QAP as a PBQP benchmark source; (6) one crate for clique, independent set and
vertex cover; (7) a redundant global slot in the Δ state is reasonable for the
LAP clique bound; (8) fixed-interval problems in machine scheduling.

This plan widens Campion beyond PBQP, graphs and shortest paths. The user has
asked for four things:

- network analysis, which the graph brief had excluded;
- the basics of scheduling;
- the classical assignment problems;
- the classical graph algorithms that are still missing.

It also keeps the algorithms next to PBQP that an earlier analysis proposed,
now checked against sources. The research used the local cpkb corpus
(paper ids are given as `cpkb:<id>`) and web sources. Claims marked
*Unverified* still need checking before a task relies on them.

## Principles applied

- **Checkable first.** Exact, integer-valued algorithms with a certificate or an
  independent checker come before randomised or float-heavy ones. Where a float
  method enters, it needs a real check, such as PageRank's residual bound.
- **Reuse before novelty.** The first algorithms in each area are those that
  stand on code we already have: Dinic, matching, assignment, SCC, Dijkstra and
  DAG paths.
- **One crate per problem class** (ADR 0001). Building blocks go in
  `campion-graph`. A group gets its own family crate when it has a model, formats
  and solvers of its own, or when it needs `campion-path-search`.
- **The vallmo boundary** (ADR 0011). Campion provides solvers, bounds,
  relaxations, checks and embeddable building blocks with witnesses. Rules whose
  only purpose is to narrow domains belong to vallmo.

## Overview

| Area | Crates | Size | First wave |
|---|---|---|---|
| [Graph toolbox](#1-graph-toolbox-campion-graph) | `campion-graph` | large | structure, orders, tree decompositions |
| [Assignment](#2-assignment-campion-graph-assignment) | `campion-graph` | medium | workspace, forced-pair costs |
| [Flow](#3-min-cost-flow-campion-flow) | new `campion-flow` | medium | successive shortest paths |
| [Path search](#4-path-search-additions) | `campion-path-search` | small | minimum mean cycle |
| [Network analysis](#5-network-analysis-campion-network) | `campion-graph`, new `campion-network` | large | triangles, k-core, distances, betweenness |
| [Scheduling](#6-scheduling) | new `campion-project-scheduling`, `campion-machine-scheduling`, `campion-shop-scheduling` | large | CPM, SGS, single-machine rules |
| [Stable matching](#7-stable-matching-campion-stable) | new `campion-stable` | small | Gale-Shapley |
| [PBQP-adjacent](#8-pbqp-adjacent-work) | `campion-pbqp` | medium | persistency measurement, fusion |
| [Hard families](#9-hard-families-later) | new crates, one each | large each | maximum clique with VeriPB |

[Sequencing](#sequencing) gives the proposed order across areas.

---

## 1. Graph toolbox (`campion-graph`)

### Already planned but never built

The 2026-11-04 catalogue rated these "First", but none is in the code:

- DFS with events
- bridges and cut vertices
- k-core
- the chordal test
- min-degree and min-fill orders
- tree decompositions
- k-tree, chordal and series-parallel generators
- PACE `.gr`/`.td` I/O
- rollback union-find
- successive-shortest-path min-cost flow

### Earlier exclusions to promote

These were excluded only because nothing used them yet. A complete classical
toolbox is now a goal in itself, so they come in:

- dominators
- 2-SAT as an API
- Euler trails
- greedy colouring and DSATUR
- Bron-Kerbosch
- transitive closure and reduction
- planarity
- fundamental cycle bases and cycle enumeration
- circulations and closure

### Exclusions that stand

These have technical reasons:

- Kosaraju and Gabow (SCC exists).
- Edmonds-Karp and Ford-Fulkerson (dominated by Dinic).
- Karger-Stein.
- Boykov-Kolmogorov as a default: erratic, and the reference code is GPL.
- Micali-Vazirani.
- Theory-only algorithms.
- Fully dynamic MST.
- Public cycle-cancelling and capacity scaling.
- Exact treewidth: references only.
- Canonical labelling: nauty, Traces and dejavu dominate.
- Modular decomposition and interval recognition.
- Minimum cycle basis.

### Stages

**G8. Connectivity structure**

| Task | Delivers | Certificate / check | Needs |
|---|---|---|---|
| DFS event visitor | Iterative DFS with discover, tree, back, cross and finish events and early exit | — | traversal |
| Bridges, cut vertices, biconnected and 2-edge-connected components, block-cut tree | Hopcroft-Tarjan low-points over edge ids, so a doubled edge is never a bridge | A bridge's removal disconnects (BFS); every non-bridge lies on a returned cycle. A Schmidt chain-decomposition certificate is *Unverified* | DFS events |
| Rollback union-find | Undo to a mark | Differential against a fresh union-find | — |

**G9. Orders, colouring and decompositions** (absorbs pbqp-070)

| Task | Delivers | Certificate / check | Needs |
|---|---|---|---|
| Bucket queue; k-core and degeneracy order | Batagelj-Zaveršnik O(m) | The peeling order (≤ k later neighbours) and the k-core (minimum degree k) prove optimality | — |
| Greedy colourings | Largest-first, smallest-last, DSATUR, RLF | Proper-colouring check; a greedy clique as lower bound | k-core |
| Chordal test, PEO | Maximum cardinality search plus the Tarjan-Yannakakis check; maximum clique, optimal colouring and maximum independent set on chordal graphs | A PEO, or a chordless cycle | sorted adjacency |
| `EliminationGraph`; min-degree, min-fill, MCS-M | Elimination orders (Bodlaender-Koster: min-degree and min-fill "perform very well") | The fill graph is chordal (its PEO checks) | — |
| Tree decomposition, PACE `.gr`/`.td` I/O | Bags from an order, width, validator | Edge coverage and connected bags per vertex; the external PACE validator as a cross-check | min-fill |
| Generators | k-tree and partial k-tree, random chordal, series-parallel | A known treewidth makes them oracles | — |

**G10. Directed and small classics**

| Task | Delivers | Certificate / check | Needs |
|---|---|---|---|
| Dominators | Simple Lengauer-Tarjan or Semi-NCA (Georgiadis et al., JGAA: "most consistently fast") | Low-high order, checkable in linear time (arXiv 1210.8303) | DFS, `in_arcs` |
| 2-SAT | Over SCC (Aspvall-Plass-Tarjan; citation *Unverified*) | An assignment, or an implication cycle x → ¬x → x | SCC |
| Transitive closure and reduction | Condensation, then bitset rows in reverse topological order | The closure of the reduction equals the closure of the input | SCC, bitset type |
| Euler trail and circuit, directed and undirected | Iterative Hierholzer | Each edge used once, or an obstruction (odd degree, in/out imbalance, second component) | edge ids |

**G11. Flow extensions inside the graph crate**

| Task | Delivers | Certificate / check | Needs |
|---|---|---|---|
| Feasible circulation and b-flow with lower bounds | Reduction to max flow (as in LEMON `Circulation`) | A flow, or a Hoffman barrier set | Dinic |
| Max-weight closure, densest subgraph | Min cut with ∞ arcs; Goldberg's densest subgraph | The cut | Dinic |
| Push-relabel | Highest-label and FIFO, with gap and global relabelling (hi_pr is "clearly superior" on DIMACS, arXiv 1507.01926) | Existing flow and cut checker | — |
| Hao-Orlin | Directed global minimum cut, which is missing today | Cut plus flow | push-relabel |

**G12. Later, on demand**

- Left-right planarity with an embedding (checked by Euler's formula) or a
  Kuratowski subdivision.
- Maximal clique enumeration: degeneracy-ordered Tomita pivoting
  (Eppstein-Strash), streaming and resumable.
- Colour refinement (1-WL), deterministic and canonical
  (Berkholz-Bonsma-Grohe O((n+m) log n)).
- Edge colouring: Misra-Gries Δ+1, and bipartite Δ colours by matchings.
- Dulmage-Mendelsohn decomposition, which serves alldifferent and GCC.
- Vertex cover: 2-approximation, Bar-Yehuda-Even, and the Nemhauser-Trotter
  LP kernel via bipartite matching.
- Fundamental cycle basis, simple-cycle enumeration (Johnson), and the greedy
  feedback arc set (Eades-Lin-Smyth).
- k-best spanning trees and arborescences, the 1-tree, and Wilson's random
  spanning tree.
- Lowest common ancestor (Euler tour + RMQ) and tree isomorphism (AHU).
- Treewidth lower bounds: degeneracy, minor-min-width, and Tamaki's
  certified minors (arXiv 2202.07793).
- Generators: Barabási-Albert, random regular, named graphs, Havel-Hakimi.

---

## 2. Assignment (`campion-graph::assignment`)

The existing solver is the Crouse/SciPy shortest-augmenting-path method. It is
dense, sparse and rectangular, and it handles forbidden pairs and returns
potentials. It has no workspace, though: each `search::solve` allocates. So it
cannot be embedded in a vallmo propagator yet, and nothing can warm-start it.

| # | Task | Delivers | Certificate / check |
|---|---|---|---|
| A1 | Workspace and reoptimisation | No allocation per call; `resolve` after row or column cost changes and newly forbidden pairs, repairing duals (dynamic Hungarian, CMU-RI-TR-07-27) | Existing potentials check; differential test against a solve from scratch |
| A2 | Forced-pair costs | The optimum with i→j forced, for all pairs: one residual Dijkstra per row from the potentials, O(n³) dense. This is the basis for weighted-alldifferent and cost-GCC filtering, Murty, and the QAP and PBQP LAP bounds (`cpkb:2026-sewa-singleton-node-consistency-for-quadratic-assignm`) | Forced-LAP and brute-force oracles |
| A3 | Harder LAP manifest, then measure JV initialisation | Low cost range, geometric costs, McGeoch `C*i*j`. Adopt column reduction, reduction transfer and augmenting row reduction only if they win | Unchanged |
| A4 | Bottleneck assignment | Threshold search over sorted costs with warm-started Hopcroft-Karp | Matching at t*, plus a Hall violator or König cover below t* |
| A5 | k-best assignments | Murty with Miller-Stone-Cox dual inheritance, O(kN³); cross-check against fastmurty | Each solution's cost and distinctness; a partition certificate (design inference); brute force |
| A6 | Later: cost scaling (Goldberg-Kennedy CSA) | Large sparse integer LAP. Prefer CSA to auction and keep "never both". Sparse LAPMOD only if benchmarks ask | Potentials |

Generalised assignment, QAP and 3-index assignment are NP-hard. They are
handled under [Hard families](#9-hard-families-later) and
[PBQP-adjacent work](#8-pbqp-adjacent-work).

---

## 3. Min-cost flow (`campion-flow`)

This is a new family crate. It has its own model (supplies, lower bounds,
costs), the DIMACS `p min` format and its own solvers, which meets
ADR 0014's revisit condition. ADR 0014's stated reason, "it needs Dijkstra",
is weak: assignment already runs a Dijkstra-like search inside
`campion-graph`.

| # | Task | Delivers | Certificate / check |
|---|---|---|---|
| F1 | Crate, model, `p min` reader and writer, brute-force oracle (cycle cancelling as the oracle only) | — | Potentials with reduced cost ≥ 0 on residual arcs; infeasibility as a supply/capacity cut; unboundedness as a negative cycle with ∞ capacity |
| F2 | Successive shortest paths with potentials and lower bounds | Wins when few augmentations are needed (Király-Kovács, arXiv 1207.6381). Suits f64 and incremental use | Same |
| F3 | Builders: transportation, bipartite b-matching, semi-assignment (the GCC-with-costs core, `cpkb:2024-schmied-efficient-implementation-of-the-global-cardinali`) | — | Same |
| F4 | Network simplex with Block Search pivoting | LEMON's default, fastest on small and dense networks | Tree potentials; cross-check against F2, NetworkX and OR-tools |
| F5 | Chinese postman | Undirected: Johnson paths between odd nodes plus a minimum-weight perfect matching. Directed: min-cost flow | Matching duals plus potentials |
| F6 | Later: cost scaling (CS2 style) | Robust at scale | Potentials |

Benchmarks: DIMACS NETGEN, GRIDGEN and GOTO generators (the Király-Kovács
suite).

---

## 4. Path-search additions

| # | Task | Delivers | Certificate / check |
|---|---|---|---|
| P1 | Minimum mean and minimum ratio cycle | Howard's policy iteration (fastest in Dasdan et al., DAC 1999), with Karp O(nm) as the oracle. Serves cyclic scheduling and Boost/LEMON parity | A cycle with mean μ, plus potentials showing that weights − μ have no negative cycle |
| P2 | Girth | BFS from each node | A cycle plus BFS bounds |
| P3 | Later: A*, bidirectional Dijkstra, Yen k-shortest paths | Point-to-point and alternatives | Path checks |

Eccentricity and diameter are in the network area (N3).

---

## 5. Network analysis (`campion-network`)

The scope changes here. `.zdev/graph/brief.md` and the catalogue verdict say
"excluded" and must be revised.

**Placement.**

- **`campion-graph`:** the building blocks that other families need. These are
  degree statistics, triangles, clustering, k-core and k-truss.
- **New `campion-network` family:** distances, centralities, PageRank,
  modularity and community detection, and network generators. Weighted measures
  need Dijkstra from `campion-path-search`, which `campion-graph` cannot use.
- **Exact modularity maximisation** is NP-hard and becomes its own later family
  ([section 9](#9-hard-families-later)).

**Multigraph semantics.** Campion's graphs are multigraphs. Network measures
need a stated simple-graph view (skip loops, collapse parallel edges, as
NetworkX does). This is decided once, in N0.

| # | Task | Delivers | Certificate / check |
|---|---|---|---|
| N0 | Simple-graph view; degree statistics, assortativity; triangles, local and average clustering, transitivity | Triangles by degree-ordered orientation with an edge iterator, O(m·arboricity) (Ortmann-Brandes 2014) | Exact integers (i128); results as rationals. Node iterator against edge iterator, brute force and NetworkX |
| N1 | Network formats and manifests | Iris specs for whitespace edge lists (SNAP, KONECT), Matrix Market coordinate and METIS, contributed to the Iris library. Manifests for SNAP/KONECT/Network Repository graphs, pinning triangle, clustering and diameter values (how exactly SNAP computes these is *Unverified*) | Checksums |
| N2 | k-truss | Wang-Cheng support peeling, O(m^1.5) | Peeling-order certificate |
| N3 | Distance measures | iFUB with 4-Sweep for the diameter (O(nm) worst case, few BFS runs in practice); Takes-Kosters bounding for all eccentricities; radius, centre, periphery; closeness and harmonic closeness; unweighted, and weighted through path-search. Start nodes chosen deterministically (maximum degree, then lowest id) | A witness pair checked by one BFS, plus the bound log. Floyd-Warshall oracle |
| N4 | Exact Brandes betweenness, node and edge | O(nm) unweighted, O(nm + n² log n) weighted. Sources in id order for determinism. **σ overflows u64**: corner-to-corner on a 34×34 grid is C(68,34) ≈ 2.8e19, so use checked u128 or f64 | Brute-force oracle with exact rationals; NetworkX |
| N5 | Modularity and CPM evaluator; Louvain, then Leiden; SBM/planted-partition generator; NMI and ARI | Leiden guarantees connected communities and beats Louvain (arXiv 1810.08473). Seeded node order. With integer weights 4m²·Q is an integer, so gains compare exactly | Post-conditions: every community is connected, no single move improves Q, and the checker recomputes Q. Compare quality, not partitions, with NetworkX |
| N6 | PageRank and personalised PageRank; then eigenvector, Katz, HITS | Pull-based power iteration on in-CSR, sequential summation, an explicit dangling-node policy | Residual r gives ‖x − x*‖₁ ≤ r/(1−α); dense linear-solve oracle. ‖Ax − λx‖ for the eigen-measures, with explicit policies for bipartite and disconnected graphs |
| N7 | Bindings and promotion, per stage | — | — |

**Later:** approximate betweenness (KADABRA, seeded, with statistical tests),
label propagation, link-prediction indices, BA/WS/configuration-model
generators, LFR (it can fail, so it needs retry semantics), and cut clustering
on the Gomory-Hu tree.

**Excluded:** Infomap, layout, embeddings, SBM inference, game-theoretic
centralities and temporal networks. All are float-heavy with no checkable
output.

---

## 6. Scheduling

The scope changes here too. This needs an ADR recording the crate split and
the vallmo boundary.

**Crates, split by model shape.** One crate per α|β|γ class would be absurdly
fine. One `campion-scheduling` would need the early general model that ADR 0001
rejects.

| Crate | Model | Covers |
|---|---|---|
| `campion-project-scheduling` | Activities, durations, generalised precedences (minimum and maximum lags), renewable resources | CPM, STN consistency, RCPSP and RCPSP/max |
| `campion-machine-scheduling` | Jobs (p, r, d, w, prec, pmtn) on 1, P, Q or R machines, with an objective | Single and parallel machines, and fixed intervals |
| `campion-shop-scheduling` | Jobs as operation sequences; a solution is a set of machine orders on the disjunctive graph | F, J and O shops. Depends on machine-scheduling (Carlier inside shifting bottleneck) |

There is no α|β|γ dispatcher. Each algorithm checks its own preconditions, and
`algorithms.toml` records its class.

**The vallmo boundary.** Campion owns pure functions over fixed task data
(est, lct, p, demand, capacity) that are solvers, bounds, relaxations or checks
in their own right, with workspaces and witness sets. Examples are Jackson's
preemptive schedule, overload and energy checks returning the violating set Ω,
timetable profiles, energetic lower bounds and disjunctive-graph evaluation.

vallmo owns every rule that only narrows domains:

- edge-finding
- not-first/not-last
- detectable precedences
- time-table edge finding (TTEF)
- energetic adjustments
- Θ-Λ filtering
- lazy clause generation

This mirrors alldifferent: matching and SCC live in Campion, Régin's filtering
in vallmo. The theta-tree is a grey zone, added when vallmo asks for it
(Vilím; `cpkb:2025-hebrard-disjunctive-scheduling-in-tempo`).

### Stages

**SC0. ADR and area.** Record the split and the boundary.

**SC1. Project scheduling, P0**

| Task | Delivers | Certificate / check | Needs |
|---|---|---|---|
| Model, builder, schedule checker, generator | — | Precedence and resource-profile check | — |
| CPM: earliest/latest starts, slack, critical path | DAG longest path | A tight chain summing to Cmax, plus potentials | path-search `dag_paths` |
| STN / time lags | Bellman-Ford; Floyd-Warshall for the minimal network | Potentials, or a negative-cycle witness | path-search |
| Brute-force oracle | Enumerate precedence-feasible activity lists through the serial SGS (optimal for regular objectives; Kolisch 1996, *Unverified*) | — | SGS |

**SC2. RCPSP heuristics and bounds**

| Task | Delivers | Certificate / check |
|---|---|---|
| Serial and parallel SGS, priority rules (LFT, LST, MTS, GRPW), multipass, on a reusable timetable-profile workspace | `cpkb:2000-hartmann-experimental-evaluation-of-state-of-the-art-heur` | Schedule checker |
| PSPLIB `.sm` Iris spec; j30 manifest (all optima known) | Fetch only; PSPLIB's licence was not found | Checksums |
| Forward-backward improvement (Valls, Ballestín and Quintanilla 2005); LB0 and LB1; j60 and j120 manifests with best bounds | — | Recomputed bounds |

**SC3. Machine scheduling, P0**

| Task | Problem | Certificate / check |
|---|---|---|
| Model, checker, oracle | — | — |
| Smith's WSPT | 1‖ΣwjCj | Adjacent-ratio order |
| EDD (Jackson) | 1‖Lmax | Due-date lower bound |
| Moore-Hodgson; Lawler-Moore DP | 1‖ΣUj; 1‖ΣwjUj | Oracle |
| Lawler's backward algorithm | 1\|prec\|fmax | Oracle |
| McNaughton wrap-around | P\|pmtn\|Cmax | Meets max(pmax, Σp/m) |
| List scheduling, LPT | P‖Cmax | Gap to max(pmax, ⌈Σp/m⌉) |
| SPT; R‖ΣCj as an assignment | P‖ΣCj, R‖ΣCj | Assignment duals |
| Activity selection, weighted interval scheduling, interval partitioning | Fixed intervals | Stabbing points; a point of maximum depth |

**SC4. Embeddable single-machine pieces**

- Jackson's preemptive schedule (1|rj,pmtn|Lmax), with workspace and Ω witness.
- Carlier's branch and bound for 1|rj|Lmax.
- The subset DP for 1‖ΣwjTj as an oracle.
- An OR-Library wt reader, with wt40 and wt50 manifests (optima for 124 and 115
  of the 125 instances in each set).

**SC5. Shop scheduling, P0**

- Model and an incremental disjunctive-graph evaluator (heads, tails, critical
  blocks).
- Checker and oracle.
- Reuse the Iris job-shop spec; add a Taillard-layout spec.
- Johnson's rule (F2‖Cmax).
- NEH with Taillard's acceleration.
- A Taillard seed generator, checked against the published instances, which
  avoids redistribution questions.

**SC6. Job-shop heuristics**

- Giffler-Thompson with dispatching rules.
- Nowicki-Smutnicki tabu search with N5.
- Manifests from JSPLIB (no licence, so fetch only) and DMU, with current bounds
  from optimizizer.com.

**SC7. Shifting bottleneck**, using Carlier.

**Later, each on a trigger:**

- time-cost trade-off (after `campion-flow`)
- energetic and LP bounds for RCPSP
- iterated greedy for flow shop
- Tanaka's SSDP for ΣwjTj
- Hu and Coffman-Graham
- Gonzalez-Sahni for open shop
- the theta-tree (when vallmo asks)
- `campion-bin-packing` with exact P‖Cmax (BPPLIB is CC BY-NC-ND, so fetch
  only), deferred on 2026-12-12 until an instance set or caller needs it

**Excluded:**

- PERT statistics.
- LP-based approximation (Lenstra-Shmoys-Tardos) and PTASs.
- Exact CP scheduling: that is vallmo's.

---

## 7. Stable matching (`campion-stable`)

This was excluded as "not a graph or `Cost` problem". That reason argues for a
separate family, not for leaving it out. It is cheap, classical and easy to
certify.

| # | Task | Delivers | Certificate / check |
|---|---|---|---|
| M1 | Crate, preference-list format (there is no standard), generator, enumeration oracle | — | Blocking-pair check in O(L) |
| M2 | Gale-Shapley for stable marriage and hospitals/residents, proposer-optimal | — | Same |
| M3 | Irving's stable roommates | Two phases | Blocking-pair check; non-existence through Tan's stable partitions is *Unverified* |
| M4 | Rotation poset; egalitarian and minimum-weight stable matching as a minimum-weight closed set | Min cut through Dinic (Irving-Leather-Gusfield; `cpkb:2017-siala-rotation-based-formulation-for-stable-matching`) | Min-cut certificate plus stability |

Benchmarks: 460 synthetic roommates instances
(`cpkb:2024-boehmer-a-map-of-diverse-synthetic-stable-matching-insta`), and
matchingR as a cross-check.

Excluded: SMTI and hospitals/residents with couples, which are NP-hard and suit
CP or SAT.

---

## 8. PBQP-adjacent work

These go into the `pbqp` area as new tasks. The results of the checks:

- **Partial optimality.** Shekhovtsov, Swoboda and Savchynskyy
  (arXiv 1508.07902) show that DEE is a special case of their improving
  substitutions. They report labels eliminated on OpenGM: ProteinFolding 55.7%,
  against 4.6% for Kovtun.
- **QPBO** on two-option PBQP only matches the local-polytope bound. Its value
  is speed plus fixes, and only for d = 2 (for example the PIC2011 Grid).
- **AND/OR branch and bound is dropped.** In Hurley et al. 2016, daoopt solved
  1,812 of 2,564 instances against toulbar2's 2,220, and toulbar2 took the top
  three places at UAI 2022 MPE. BTD-style caching (070, 087) is the better route.
- **Marginals and the partition function are dropped.** They need f64, are
  #P-hard and cannot be certified.
- **QAP needs no family.** It is a dense PBQP. Read QAPLIB, and the qaplib
  directory of the Cost Function Library, as a PBQP benchmark source. Sewa
  et al.'s LAP-based alldifferent in toulbar2 beats CP-SAT and CPLEX on QAPLIB
  (AAAI-26; `cpkb:2026-sewa-quadratic-assignment-problems-in-cost-function-n`).

| # | Task | Delivers | Placement |
|---|---|---|---|
| Q1 | Measure persistency potential, outside the tree | Shekhovtsov's public code and toulbar2 `-dee` on the pairwise track; labels eliminated and time against Campion's root after EDAC; count the d = 2 instances. Decides Q3 and Q5 | Before pbqp-079 |
| Q2 | Fusion worker through D7 domain restriction | Fuse pairs from a pool (tabu, RN, beam, incumbent) by restricting each node to {aᵢ, bᵢ} and running exact search with a node cap: fusion as LNS, no QPBO needed. Measure the register-renaming risk on the compiler track | S4, after 074, before 076 |
| Q3 | QPBO root step for binary nodes, only if Q1 justifies it | Dinic on the doubled graph; a ×2-scaled Δ-certificate; constant-witness `red` fixes. Answers open decision 7 in `flows-and-cuts.md` | After Q1 |
| Q4 | LAP/GCC clique-bound prototype for pbqp-086 | Per interference clique, a min-cost assignment of nodes to registers or spill, using A1/A2. It dominates the spill-count bound and the de Givry-Katsirelos clique cut (`cpkb:2017-givry-clique-cuts-in-weighted-constraint-satisfaction`). Needs a D16 decision | With 086 |
| Q5 | Improving-substitution pruning, if Q1 shows gains over DEE | Extends 079/080; certificate is a reparametrisation of g; proof by `red` with extension-variable witnesses (needs a VeriPB check first) | After Q1 |
| Q6 | Bucket elimination below a width threshold | Cheap exact path when width × log₂ d is small; proof by the DP recipe of 055 | After 070 |
| Q7 | QAPLIB and CFL qaplib reader | An extra dense pairwise benchmark that exercises Q4 | Any time |

---

## 9. Hard families (later)

Each is its own crate and its own area, planned when it starts. The order below
is the 2026-11-11 proposal; on 2026-12-12 it changed as follows, and
[hard-families.md](hard-families.md) holds the current order:

- `campion-clique` is built (area `clique`).
- Exact colouring comes next, built on DSATUR and the clique solver's lower
  bound, following ZykovColor.
- `campion-tsp` starts only with an actual routing or geometry workload.
- `campion-isomorphism` moves ahead of `campion-gap` and `campion-steiner` if a
  subgraph use appears.
- Exact modularity, a general knapsack crate, assignment variants unrelated to
  an existing caller and a new bin-packing stack wait until an instance set or
  caller justifies them.

The original order:

1. **`campion-clique`**: maximum clique with MCS/BBMC colour bounds and
   Gocht-style VeriPB logging (`cpkb:2020-gocht-certifying-solvers-for-clique-and-maximum-common`).
   - It is the second consumer of `campion-proof`, which then gains `rup`, `pol`
     and `red` writers that PBQP's S6 also needs.
   - It might also hold independent set and vertex cover (Nemhauser-Trotter
     kernel, NuMVC, as in WeGotYouCovered, the PACE 2019 winner).
2. **Exact colouring** with certified proofs
   (`cpkb:2026-katsirelos-end-to-end-certified-graph-colouring`: logging
   overhead under 14%).
3. **`campion-tsp`**: nearest neighbour and insertion, Christofides, 2-opt and
   Or-opt with neighbour lists, the 1-tree bound, and Held-Karp DP as the oracle.
   It reuses MST, Euler, blossom and min cut. Iris already reads TSPLIB. LKH and
   Concorde stay external for licence reasons.
4. **`campion-gap`**: generalised assignment, with a Lagrangian bound by knapsack
   DP, a greedy start plus ejection chains, and branch and bound. Manifests from
   OR-Library gap1–12 and Yagiura's types A–E.
5. **`campion-steiner`**: the Mehlhorn 2-approximation, Dreyfus-Wagner DP and PACE
   2018 instances.
6. **`campion-isomorphism`**: VF2++, and subgraph isomorphism in the Glasgow
   style with VeriPB.
7. **Exact modularity / clique partitioning**: Aloise et al. column generation and
   Bayan-style branch and cut. VeriPB is plausible.

---

## Sequencing

Four waves. Within a wave the areas are independent and can run in parallel
with PBQP. The waves are as agreed on 2026-11-11; the priority update of
2026-12-12 at the top of this note orders what comes after them.

| Wave | Work | Why now |
|---|---|---|
| 1 | G8, G9 (absorbing pbqp-070); A1, A2; Q1 | Building blocks for nearly everything later; PBQP needs 070 and Q1 decides two PBQP tasks |
| 2 | `campion-flow` F1–F4; G10; N0–N4; SC0, SC1, SC3; P1 | The keystone flow crate, then the cheap exact core of three new areas |
| 3 | N5–N7; SC2, SC4–SC7; `campion-stable`; G11; A3–A5; F5; Q2, Q4 | Heuristics, embeddable pieces and second-wave measures |
| 4 | `campion-clique` with proofs; G12; then the other hard families | These need the bitset graph, colouring and campion-proof extensions |

## Infrastructure these areas need

- **Iris specs:**
  - edge list, Matrix Market, METIS, PACE `.gr`/`.td`
  - PSPLIB `.sm`, Taillard job shop and flow shop, OR-Library wt
  - QAPLIB, DIMACS `p min`
  - a Campion preference-list format

  General formats go to the Iris library.
- **Fetch-only sources**, which must never be committed:
  - BPPLIB (NC-ND)
  - JSPLIB (no licence)
  - PSPLIB and OR-Library (licence not found)
  - SNAP and Network Repository (per-dataset terms)
- **Manifests** must allow "unknown" optima. Many scheduling and colouring
  instances are open.
- **Bindings** follow promotion to preview, as for the graph area.

## Decisions needed

1. **Scope.** Network analysis, scheduling basics and stable matching come into
   scope. This revises `.zdev/graph/brief.md` (Boundaries) and the catalogue's
   verdicts. Does it need an ADR, or only brief edits?
2. **Min-cost flow placement.** A `campion-flow` family, with the reason in
   ADR 0014 rewritten from "needs Dijkstra" to "has its own model and formats".
3. **Scheduling crates.** Three crates by model shape, as proposed, or start with
   one crate per area of activity and split later? Also confirm the vallmo
   boundary statement.
4. **Multigraph semantics** for network measures: a simple-graph view decided
   once, in N0.
5. **QAP** as a PBQP benchmark source (proposed), rather than its own family.
6. **Clique and MIS/vertex cover:** one family crate or two?
7. **D16 in PBQP:** does the LAP clique bound (Q4) justify a redundant global slot
   in the Δ state?
8. **Fixed-interval problems** in machine-scheduling now (proposed), or wait for
   a consumer?
