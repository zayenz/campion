# Flows and cuts

Read this when you choose, build or test max-flow, minimum-cut, cut-tree, connectivity or min-cost-flow algorithms for `campion-graph`.

Provenance: sources were fetched 2026-11-04 and are cited next to each claim.
**Unverified** marks claims that could not be checked, and *Inference:* marks
my own reasoning. [Source limits](#source-limits) lists papers read only in
part. The request's "mst and account and matching" was read as a dictation
error for "min cut", which agrees with `.zdev/graph/brief.md`.

## Recommendation in brief

- **First max-flow algorithm: Dinic.** It is not the fastest. It is the
  simplest strongly polynomial algorithm, gives flow and cut in one phase, and
  keeps its whole state in the residual array, which suits Gomory-Hu, Menger
  and warm starts.
- **Second: push-relabel** with gap and global relabelling, which Hao-Orlin also
  needs. **Third: EIBFS**, as `experimental`. No algorithm wins everywhere.
- **Keep flows and cuts in `campion-graph`** as modules. Split min-cost flow out
  only when it grows its own model, formats and runner adapter.

## Consumers in Campion

- Observation: a grep of `.zdev/pbqp` and `docs` for "graph cut", "QPBO", "roof
  duality", "alpha-expansion", "max-flow" and "min-cut" finds nothing, so the
  PBQP plan does not consume cuts today.
- `docs/architecture.md` names "matching, flows and PBQP bounds inside vallmo
  propagators" as embedded uses. *Inference:* the global cardinality constraint
  is the likeliest first flow consumer.
- *Inference:* a PBQP instance with two options per node is a quadratic
  pseudo-Boolean function, so QPBO could fix variables for that subclass.

## Maximum flow

These hold for every algorithm below unless its row says otherwise.

- **Graph:** arcs grouped by tail, a paired reverse arc, and a residual per arc.
- **Numerics:** add, subtract and compare. See [Numeric contract](#numeric-contract).
- **Certificate:** a feasible flow and a cut of equal value
  (<https://users-cs.au.dk/~gerth/ae15/slides/certifying.pdf>). *Inference:* the
  check is O(n + m) and fits the core checking trait without VeriPB. My searches
  found no VeriPB work on flows.
- **Oracle:** enumerate the 2^(n-2) s-t cuts for small n. Tier 2 cross-checks
  against LEMON, OR-Tools or NetworkX.
- **Workspace:** labels, queue, current arcs, excess and residuals, sized once.
  Initialisation can dominate total time (Verma and Batra,
  <https://bmva-archive.org.uk/bmvc/2012/BMVC/paper061/paper061.pdf>), so
  resetting capacities must not rebuild the arcs.

| Algorithm | Bound | Standing and evidence | Pitfalls and specifics |
|---|---|---|---|
| Ford-Fulkerson | O(mF) on integers | Teaching only. May not terminate on irrational capacities, with a smallest example of 6 vertices and 8 edges (<https://www.tu-chemnitz.de/informatik/TI/lehre/archiv/ws20212022/ti1/uebung/zwick_ford.pdf>). | Exclude. |
| Edmonds-Karp | O(nm²) | Dominated. In JGraphT, push-relabel and Dinic were about 489.7 and 58.9 times faster (<https://arxiv.org/abs/1904.08355>). | No advantage over Dinic. |
| Dinic | O(n²m); O(min(n^(2/3), m^(1/2))·m) on unit capacities (<https://orsj.org/wp-content/or-archives50/pdf/e_mag/Vol.43_01_002.pdf>); O(m√n) on bipartite matching (<https://courses.csail.mit.edu/6.854/16/Notes/n10-blocking_flows.html>) | SciPy's default (<https://github.com/scipy/scipy/blob/main/scipy/sparse/csgraph/_flow.pyx>). Second to push-relabel in JGraphT. BK was 2-5 times faster on most vision tests (BK paper, <https://pub.ista.ac.at/~vnk/papers/BK-PAMI04.pdf>). Naive Dinic often beat naive rivals, while push-relabel had more room for heuristics (<https://cs.au.dk/~gerth/advising/thesis/jakob_mark_friis_steffen_beier_olesen.pdf>). | Current-arc pointer per phase. *Inference:* keep the blocking-flow search iterative for long paths. Warm-starts from any feasible flow. |
| Push-relabel, highest label | O(n²√m) (<https://github.com/google/or-tools/blob/stable/ortools/graph/generic_max_flow.h>) | hi_pr is "clearly superior" on DIMACS (Baumstark et al., <https://arxiv.org/abs/1507.01926>). NetworkX default (<https://github.com/networkx/networkx/blob/main/networkx/algorithms/flow/maxflow.py>). Generally worst on vision (Jensen et al., <https://arxiv.org/abs/2202.00418>). | Phase 1 gives the cut, phase 2 a feasible flow. LEMON "cannot handle infinite or very large capacities", and its `init` accepts a flow or preflow (<https://github.com/mikolmogorov/Flye/blob/886b8c17412cdf3a2868a28237bca6c5ad1da156/lib/lemon/lemon/preflow.h>). |
| Push-relabel, FIFO | O(n³) (BK paper) | Gap relabelling helps highest-label and barely affects FIFO (<https://link.springer.com/doi/10.1007/PL00009180>). FIFO beat hi_pr on almost all of Baumstark et al.'s large modern graphs. | Only the active-node queue differs, so benchmark both. |
| Boykov-Kolmogorov (BK) | O(mn²\|C\|), \|C\| the cut value | Most memory-efficient, but erratic: over 6 hours on `4Dpipe small`, where HPF and EIBFS took under 30 s (Jensen et al.). Poor with density (Verma and Batra). Wins when initialisation dominates. | Pseudo-polynomial. Reference code is GPL-3 (<https://github.com/pmneila/PyMaxflow/blob/master/maxflow/src/core/graph.h>). |
| IBFS | O(n²m) (<https://www.microsoft.com/en-us/research/wp-content/uploads/2011/01/ibfs-proc.pdf>) | Faster and more robust than BK on vision. Superseded by EIBFS. | No robust dynamic form. |
| Excesses IBFS (EIBFS) | O(mn²) (<https://www.microsoft.com/en-us/research/wp-content/uploads/2016/11/ghkktw_ESA2015.pdf>) | With HPF, best overall in Jensen et al. Loses by 25-50 times to HPF and two-level push-relabel on `rmf-long`. | Natural dynamic form, with forests reset every O(m) work. A variant with non-integer capacities exists (Jensen et al.). |
| Hochbaum pseudoflow (HPF) | O(mn log n) (<https://hochbaum.ieor.berkeley.edu/html/pub/pseudoflow-IPCO98.pdf>) | Best worst case in Jensen et al. With no prior knowledge, HPF-H-L gives an expected 64% of optimal performance. Weak on oriented MRF and U-Net datasets. | Measured for the cut; flow extraction "usually only adds a small overhead". No dynamic form found. |
| Orlin | O(nm) (<https://dspace.mit.edu/handle/1721.1/88020>) | Theory. No implementation found (**Unverified** that none exists). | Exclude. |
| Chen et al. | m^(1+o(1)) log U log C (<https://arxiv.org/abs/2203.00671>) | Theory. A 2024 partial implementation has stubs (<https://arxiv.org/abs/2407.10034>). | Exclude. |

GridCut wins whenever it applies (Jensen et al.), but it is commercial and
limited to grids.

### Measured standing

From the EIBFS paper's Table 1, including initialisation. Times are relative to
EIBFS, so above 1 means EIBFS was faster.

| Instance | n/1024 | m/n | BK | HPF | Two-level PR |
|---|---|---|---|---|---|
| BVZ-tsukuba (stereo) | 108 | 4.0 | 1.02 | 3.50 | 7.49 |
| gargoyle-med | 8640 | 4.0 | 11.73 | 0.93 | 2.35 |
| ALE graph 2007 000033 | 168 | 27.3 | 175.23 | 27.29 | 24.03 |
| superres graph | 42 | 15.1 | 0.19 | 0.99 | 1.98 |
| punch-us22p | 1596 | 2.8 | 2.98 | 0.32 | 0.76 |
| rmf-long.n4 (DIMACS) | 264 | 5.8 | 7.87 | 0.04 | 0.02 |
| wash-rlg-wide.n2048 (DIMACS) | 128 | 5.9 | 213.70 | 0.19 | 0.32 |

- Jensen et al. tested 495 vision problems. "No algorithm is dominant" apart from
  GridCut on 6-connected grids, and relative times are bimodal for all of them.
- Bytes per undirected arc at 32 bits, from their memory table: HI-PR 40, HPF 48,
  EIBFS 72, index-based EIBFS 50, BK 64, index-based BK 24. Replacing pointers
  with indices improved EIBFS by a median of over 20%.
- Arc packing, keeping a node's arcs adjacent, cuts solve time at some build cost
  (Jensen et al.). Kolmogorov also attributes his fastest codes' lead mostly to
  forward-star locality (<https://arxiv.org/abs/2204.10169>).
- *Inference:* no source I found measures Dinic against EIBFS or HPF. Benchmark
  it in `campion-bench` before ranking it.

## Minimum s-t cuts

- **Closest to source:** nodes reachable from s in the residual graph. **Closest
  to sink:** the complement of nodes that reach t. OR-Tools exposes both
  (`GetSourceSideMinCut`, `GetSinkSideMinCut`). *Inference:* the cut is unique
  exactly when the two sides partition V, an O(n + m) check.
- **All minimum cuts (Picard-Queyranne).** Minimum cuts are the closures of a
  relation from any max flow, closed under union and intersection, and shrinking
  strong components gives a DAG. Enumeration cannot be polynomial in general
  (<https://publications.polymtl.ca/5993/1/EP-R-79-15_Picard.pdf>), so return the
  DAG and offer a bounded iterator.
- *Inference:* flow then residual SCC recurs in Picard-Queyranne, roof-duality
  persistency (<https://rucore.libraries.rutgers.edu/rutgers-lib/25771/>) and
  Régin's filter, so build it once.

## Global minimum cut

| Algorithm | Bound | Standing and evidence | Numerics and graph needs |
|---|---|---|---|
| Stoer-Wagner | O(mn + n² log n) | Henzinger, Noe, Schulz and Strash (HNSS) left it out as "far slower" than NOI and Hao-Orlin (<https://arxiv.org/abs/1708.06127>). Simple and deterministic. | Undirected, non-negative. *Inference:* add and compare suffice. Boost merges through an `assignments` map (<https://www.boost.org/doc/libs/1_82_0/boost/graph/stoer_wagner_min_cut.hpp>). One user reports float drift from add-then-subtract (<https://lists.boost.org/Archives/boost/2020/04/248728.php>). |
| NOI (Nagamochi-Ono-Ibaraki) | O(mn + n² log n) | Fastest exact code on HNSS's clustered graphs. A bounded queue and a VieCut seed gave up to 2.5 times (<https://arxiv.org/abs/1808.05458>, <https://arxiv.org/abs/2609.07204>). | Undirected, stated for positive integer weights. *Inference:* f64 needs a heap, not buckets. Contracts between rounds. |
| Hao-Orlin | O(nm log(n²/m)) (<https://core.ac.uk/download/4380044.pdf>); LEMON's form O(n²√m) (<https://github.com/mikolmogorov/Flye/blob/886b8c17412cdf3a2868a28237bca6c5ad1da156/lib/lemon/lemon/hao_orlin.h>) | Directed or undirected. Chekuri et al.: HO and NI are best, each with a bad case, and both lose asymptotically on bicycle wheels (<https://ftp.mirrorservice.org/sites/www.bitsavers.org/pdf/mit/lcs/tr/MIT-LCS-TR-0719.pdf>). | Push-relabel based, so it needs subtraction. LEMON's undirected use needs only the first of its two phases. |
| Karger, Karger-Stein | O(m log³ n), O(n² log³ n); now O(m log² n) (<https://arxiv.org/abs/1911.01145>) | One Karger-Stein iteration was non-optimal on 20% of clustered, 52% of hyperbolic and 36% of real-world runs, slower than every other code, and crashed on very large graphs (HNSS). | Monte Carlo, against deterministic embedded results. Needs contraction. |
| VieCut | Heuristic | Fastest in HNSS, averaging 2.37 times the next code on real graphs and reaching 4.85. Wrong on 1% of hyperbolic runs. | Inexact, so only an upper bound for an exact solver. |
| Deterministic near-linear | O(m polylog n) (<https://arxiv.org/abs/1411.5123>, <https://research.google/pubs/deterministic-near-linear-time-minimum-cut-in-weighted-graphs/>) | Theory only. HNSS found one slower in preliminary tests. | Exclude. |

- **Padberg-Rinaldi tests** matter most. Chekuri et al. report they "practically
  trivialize" TSP instances and call omitting them "a serious mistake".
- **Certificate and oracle:** *Inference:* a global cut has no compact optimality
  witness, so recompute its value and test minimality by 2^(n-1) enumeration and
  differential runs. Chekuri's generators and bicycle wheels separate the
  algorithms well.

## Cut trees, connectivity and disjoint paths

- **Gomory-Hu** needs n−1 max flows with contraction. **Gusfield** needs n−1 on
  the original graph, in about five added lines
  (<https://epubs.siam.org/doi/10.1137/0219009>). Its simple form gives an
  equivalent flow tree, with values only; a cut-tree variant also exists
  (<https://javadoc.scijava.org/JGraphT/org/jgrapht/alg/flow/GusfieldGomoryHuCutTree.html>).
- **Evidence:** Gusfield is often faster and Gomory-Hu more robust
  (<https://users.cs.duke.edu/~debmalya/papers/eoa16-gomoryhusurvey.pdf>).
  Kolmogorov's forward-star IBFS was consistently fastest on weighted graphs. On
  the 1024-node bike wheel it took 0.029 s against 3.25 s for Gusfield and 296 s
  for LEMON, which "does not appear to be competitive"
  (<https://arxiv.org/abs/2204.10169>).
- **Lessons:** keep terminal changes and contraction local, and share one
  workspace across all n−1 flows.
- **Limits:** no cut tree exists in general for directed graphs
  (<https://epubs.siam.org/doi/10.1137/S0097539792236730>).
- **Certificate and oracle:** each tree edge carries a checkable cut. Compare all
  pairs with direct max flow on small graphs.
- **Vertex connectivity:** split each node into in and out joined by a unit arc,
  giving 2n nodes and 2m+n arcs undirected
  (<https://github.com/networkx/networkx/blob/main/networkx/algorithms/connectivity/utils.py>).
  Esfahanian-Hakimi reduce the pairs tested; the count is **Unverified**
  (<https://cse.msu.edu/~cse835/Papers/Graph_connectivity_revised.pdf>).
- **Menger:** run unit-capacity flow and decompose it into paths. *Inference:* k
  paths and a cut of size k certify each other, and stopping at a requested k
  costs O(km).

## Minimum-cost flow

Bounds and measurements are from Király and Kovács
(<https://arxiv.org/abs/1207.6381>), with C the largest cost and U the largest
capacity. SP is one shortest-path computation.

| Algorithm | Bound | Standing and evidence | Pitfalls and numerics |
|---|---|---|---|
| Successive shortest paths (SSP) | O(nU·SP) | Instance-dependent, and fastest when few augmentations are needed. ROAD at n=116,920: SSP 0.26 s, cost scaling 4.61 s, simplex 2.97 s. | *Inference:* negative costs need one Bellman-Ford pass first. Suits incremental use. Tolerates f64 with care. |
| Cycle cancelling | O(nm²CU) | Drastically slower. | Useful only as a differential oracle. |
| Capacity scaling | O(m log U·SP) | An order of magnitude slower than SSP on NETGEN. | LEMON: integer capacities, real costs allowed, no negative cost on infinite arcs. |
| Cost scaling | O(n²m log(nC)) (<https://www.doi.org/10.1145/76359.76368>) | With CS2, the most robust; beats simplex on the largest networks. | Integer data; costs are multiplied to keep ε integral. OR-Tools: cannot detect infeasibility and may loop, so a max-flow pre-check runs, roughly doubling memory (<https://github.com/google/or-tools/blob/stable/ortools/graph/min_cost_flow.h>). |
| Network simplex | O(nm²CU), not reflecting practice | Fastest up to a few thousand nodes and on dense networks. | LEMON: integer data, reports `INFEASIBLE` and `UNBOUNDED`, gives `potential()` (<https://github.com/mikolmogorov/Flye/blob/886b8c17412cdf3a2868a28237bca6c5ad1da156/lib/lemon/lemon/network_simplex.h>). Needs a spanning-tree structure and pivot rule. |

- Normalised times at about two million arcs (Table 23): GOTO-8 cost scaling 1.00,
  simplex over 18; NETGEN-SR simplex 1.00, cost scaling 2.33; VISION CS2 1.00,
  cost scaling 1.39, simplex 2.46. LEDA often failed on large instances through
  numerical problems. See also Kovács's thesis
  (<https://people.inf.elte.hu/kpeter/download/phd_thesis_2019.pdf>).
- **Lower bounds and circulations:** LEMON takes `lowerMap` directly, and its
  `Circulation` returns a feasible circulation or an infeasibility `barrier()`.
  *Inference:* transportation is a bipartite instance and needs no own solver.
- **Certificates:** potentials with non-negative reduced costs on all residual
  arcs; a barrier cut for infeasibility; a negative cycle of infinite capacity for
  unboundedness. *Inference:* each checks in O(n + m) on integers.
- **Oracle:** enumerate tiny instances, and compare with cycle cancelling.

## Reductions and related uses

- **Project selection and closure** reduce to a min cut with infinite arcs
  (<https://hochbaum.ieor.berkeley.edu/html/pub/MS-50-anniversary-selection.pdf>).
- **Bipartite matching and assignment** reduce to unit and min-cost flow.
  *Inference:* dedicated matching code should win, so these serve as cross-checks.
- **Submodular pseudo-Boolean minimisation** reduces to a min cut
  (<https://pub.ista.ac.at/~vnk/papers/KZ-PAMI-graph_cuts.pdf>). **QPBO** extends
  this with two nodes per variable, giving partial optimality
  (<https://pub.ista.ac.at/~vnk/papers/RKLS-CVPR07.pdf>). Jensen et al.'s data has
  300 QPBO subproblems per matching problem, so small repeated solves matter.
- **Multiway cut** is NP-hard from three terminals, with a 2−2/k approximation
  (<https://collaborate.princeton.edu/en/publications/complexity-of-multiterminal-cuts/>).
- **Sparsest cut** is NP-hard (<https://www.cs.princeton.edu/~arora/pubs/arvstoc.pdf>).
- **Cutting-plane separation.** Padberg-Rao finds minimum odd cuts through a
  Gomory-Hu computation (<https://pubsonline.informs.org/doi/fpi/10.1287/moor.7.1.67>,
  <https://arxiv.org/abs/math/0607088>), and partial trees suffice (Kolmogorov).
  *Inference:* capacities are fractional LP values, so this needs f64.

## Embedded and incremental use

- *Inference:* raising a capacity keeps the flow valid, so only lowering one below
  its flow needs repair.
- **Kohli-Torr** repair by adding a constant to both terminal capacities, which
  leaves the optimum unchanged. Time is roughly proportional to the change, and
  video saw 5-10 times speed-up
  (<https://www.microsoft.com/en-us/research/wp-content/uploads/2016/12/iccv05.pdf>).
- **Dynamic EIBFS** fixes five kinds of violation, then continues. Results vary: BK
  took 11.78 times EIBFS on `person 16bins.inc` and 0.47 on `alue7065`.
- **Régin's GCC** finds a feasible flow in a value network with lower bounds and
  filters by residual strong components, with one augmenting step per repair
  (<https://cdn.aaai.org/AAAI/1996/AAAI96-031.pdf>). The cost version keeps an SSP
  flow, and landmarks avoid most shortest-path runs (<https://arxiv.org/abs/2502.02688>).
- *Inference, for vallmo:* the useful API is single augmentations on a caller-held
  residual, a residual SCC, and cheap snapshot and restore of residual arrays.

## Numeric contract

Observation: `Cost` in PBQP D2 offers saturating addition with ∞, subtraction of a
finite cost with ∞ − x = ∞, comparison, zero and ∞, with i64 ∞ at `i64::MAX`. It
has no multiplication or negation. D3 accepts negative input but normalises it away.

| Need | Used by | Fits `Cost`? |
|---|---|---|
| Add, subtract finite, compare | Max flows, cuts, SSP | Yes. |
| ∞ capacity | Closure, QPBO, GCC | Partly. *Inference:* residuals stay right, but flow must be read from the reverse arc because ∞ − ∞ is undefined. |
| Sums over a node or network | Excess, flow value | Risky. *Inference:* a saturated sum silently becomes ∞. OR-Tools separates arc and sum types and reports overflow; BK has `captype`, `tcaptype` and `flowtype`. |
| Signed values | Potentials, reduced costs | Not stated. Negation and a negative range are needed throughout, not just on input. |
| Multiplication | Total cost, cost scaling | No. OR-Tools requires cost × (n+1) not to overflow, and total cost may not fit. LEMON widens to `LargeCost`. |

- **i64.** *Inference:* follow D2 and reject at construction any instance whose
  finite sums could reach the sentinel. Treat ∞ as that sum plus one, and report an
  unbounded flow if the cut uses such an arc.
- **f64 max flow.** *Inference:* Dinic and push-relabel still terminate, because the
  limiting arc reaches exact zero (x − x = 0). Flow and cut values may differ by
  rounding, and LEMON has a `Tolerance` class for this.
- **f64 min-cost flow.** LEMON's cost scaling and simplex need integers, and NetworkX
  warns about floats in simplex
  (<https://github.com/networkx/networkx/blob/main/networkx/algorithms/flow/networksimplex.py>).
  Use SSP with reduced costs clamped at zero (*Inference*), or scale to i64 as D2's
  readers do. Proofs stay integer-only (ADR 0012).

## Source limits

- Abstract, excerpt or secondary account only: Kovács's journal paper, Cherkassky
  and Goldberg, Hao-Orlin, Orlin, Gusfield, Benczúr, Goldberg and Tsioutsiouliklis,
  Padberg-Rao and Kohli-Torr's PAMI paper.
- LEMON headers come from Flye's vendored copy, as the official host refused
  connections. Licences of the EIBFS and HPF codes are **Unverified**.

## (a) Recommended tiering

| Tier | Item | Reason |
|---|---|---|
| First | Dinic | Simplest strongly polynomial flow, and the base for the rest. |
| First | Closest cuts, uniqueness test, flow and cut checker | O(n + m) on the residual; the oracle for later engines. |
| First | Stoer-Wagner | Simplest deterministic global cut; later a cross-check for NOI. |
| First | Gusfield tree, Menger paths, vertex connectivity by splitting | Small builders over Dinic. |
| First | SSP with potentials and lower bounds | Simplest min-cost flow; suits i64, f64 and incremental use. |
| Later | Push-relabel, both selection rules | Strong on general graphs; prerequisite for Hao-Orlin. |
| Later | Picard-Queyranne DAG | Cheap once residual SCC exists. |
| Later | NOI with Padberg-Rinaldi tests; Hao-Orlin | Faster undirected cut when benchmarks demand it; the directed cut. |
| Later | Network simplex, then cost scaling | The robust winners at scale; integer-only. |
| Later | EIBFS (`experimental`), HPF if benchmarks justify it | Best on vision and dynamic use; lose on DIMACS. |
| Later | Closure builder, circulation, isolating-cut heuristic, Padberg-Rao | Thin layers, added when a consumer appears. |
| Later | Public incremental API | Wait for vallmo; keep residual state reusable meanwhile. |
| Later | QPBO in `campion-pbqp`, VieCut (`experimental`) | Only if the PBQP plan or an exact solver wants them. |
| Excluded | Ford-Fulkerson, Edmonds-Karp | Dominated by Dinic. |
| Excluded | BK as a default | Pseudo-polynomial and erratic; EIBFS covers its niche. |
| Excluded | Karger, Karger-Stein | Monte Carlo and measured worse. |
| Excluded | Orlin, Chen et al., near-linear cuts, almost-linear Gomory-Hu | Theory with no practical evidence. |
| Excluded | Sparsest cut, exact multiway cut | NP-hard; outside a foundation crate. |
| Excluded | Public cycle cancelling, capacity scaling | Dominated; cycle cancelling may live in tests. |
| Excluded | Grid solvers, parallel variants | No generic parallel method consistently beat serial (Jensen et al.). |

## (b) What this needs from the graph representation

Most important first. Design choices are *Inference* from the cited code.

1. **Static CSR with an explicit `rev` array**, with `rev[rev[a]] = a`. SciPy has
   `rev_edge_ptr`, BK a `sister` pointer, and OR-Tools states the same rule. The
   `a ^ 1` trick does not survive sorting arcs by tail.
2. **Topology separate from values.** Residuals live in arc-indexed workspace
   arrays, as in OR-Tools' `residual_arc_capacity_`, so reset is O(m) and capacity
   updates touch no topology.
3. **An undirected edge is one arc pair** with capacity on both sides, as in BK's
   `add_edge(cap, rev_cap)`. Directed arcs give their reverse capacity 0. Paired
   arcs also remove the need for a separate in-CSR.
4. **Stable input-edge to arc mapping.** Sorting permutes arcs, so results must map
   back, as in OR-Tools' `arc_permutation_`. Parallel edges stay separate; self-loops
   are ignored.
5. **Residual-filtered traversal.** BFS and SCC take a predicate, not a subgraph.
6. **Contraction as a rebuild from a node-label map**, not mutation. Stoer-Wagner can
   use the labels alone. Local contraction is a later optimisation.
7. **Node splitting as a builder**, with a map back to original nodes and edges.
8. **`u32` indices**, though HNSS could not run a 32-bit code at m ≥ 2³¹.
9. **Struct or parallel-array layout left to benchmarks**, as arc packing trades
   build time for solve time.
10. **Apart from the PBQP graph**, which is mutable with a change journal. Flow use
    there takes a CSR snapshot.

## (c) Open decisions

1. **Crate.** I recommend `campion-graph` over a `campion-flow` family: the brief
   places cuts there, they share arcs with matching, and crates appear only on
   need. But the architecture ties `experimental`, `runner` and maturity to family
   crates. Does `campion-graph` act as a family? Does min-cost flow split out later?
2. **Numeric trait.** Extend `Cost`, or add a capacity trait with a wider sum type? Is
   min-cost flow i64-only at first, with `i128` totals?
3. **Infinite capacities.** Clamp and report unbounded, as proposed, or reject them?
4. **f64 max flow.** Offer it with a tolerance now, or wait for a consumer?
5. **Licensing.** BK is GPL-3, and Campion is MIT or Apache-2.0. Confirm a rule of
   implementing from papers only.
6. **Benchmark target.** DIMACS, Jensen et al.'s dataset (DOI 10.11583/DTU.17091101),
   or vallmo-style small repeated solves? The answer changes the ranking above.
7. **QPBO.** Should the PBQP plan adopt it?
8. **Randomised code.** May `experimental` hold seeded heuristics such as VieCut?
