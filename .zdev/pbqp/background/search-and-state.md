# Search layer for the exact PBQP solver

Read this when you design the S1/S2 core data structures (search state,
decisions, nodes, incumbent) and want them to admit DFS-BAB, LDS, HBFS,
CABS/A*, work stealing, local search and proof logging later without a
rewrite.

Provenance: *(KB: id)* is the local cpkb corpus; *(paper)* is a publication
read on the web; *(source: path@commit)* is code read in this session;
*Inference* is our own reasoning. Code read: Gecode `0c81e65ae5` (including
`78e6f93457`, `550aa13fc5`, `55df02d0f2`, `e88f66d2b3`), toulbar2 `4d13826c`,
didp-rs `59a5330` (the latter two as cpkb submodules).

## 1. The unit of work: node = replayable path + bound (+ optional state)

**What the literature does.**

- HBFS stores an open node ν as "a sequence of decisions ν.δ" and its lower
  bound ν.lb. It picks the node with minimum lb (ties: maximum depth),
  replays δ from the root, runs DFS with at most Z backtracks, and pushes the
  open right branches back. min lb(open) is the anytime global lower bound
  *(paper: Allouche et al., CP 2015, doi:10.1007/978-3-319-23219-5_2; KB:
  2022-beldjilali-parallel-hybrid-best-first-search)*. This confirms the
  earlier *inference* that HBFS stores open nodes as decision paths.
- Open nodes "just contain decisions δ and lower bound lb, avoiding the extra
  O(ed) space required for incrementality during BFS". Replay is batched:
  "merging all decisions into one" so that a single fixpoint is computed
  *(paper: HBFS §3)*.
- In toulbar2 an `OpenNode` is `(cost, first, last)`: a slice into one
  shared `CPStore` vector of `ChoicePoint{varIndex, value, op, reverse}`, with
  ops ASSIGN, REMOVE, INCREASE, DECREASE. Sibling open nodes share their
  prefix. `Solver::restore` turns propagation off, applies all assignments
  with `assignLS`, then applies removals and propagates once *(source:
  src/search/tb2solver.hpp:29–215, tb2solver.cpp:4379–4475@4d13826c)*.
- HBFS adapts Z to keep the recomputation ratio NodesRecompute/Nodes in
  [α, β] = [5 %, 10 %], with Z ≤ N = 2¹⁴ *(KB: 2022-beldjilali…)*.

**How each strategy consumes a node.** *Inference*, except where cited.

| Strategy | Node fields used | Selection | Restoration it needs |
|---|---|---|---|
| DFS-BAB | path implicit in the stack | LIFO | undo to parent (trail) or a copy |
| LDS | path + discrepancy count | fewest discrepancies | replay or a copy. HBFS with discrepancy order and Z = 1 *is* LDS *(paper: HBFS §3.1)* |
| Restarts | empty path + new seed or weights | — | the root |
| HBFS | path + lb + depth | min lb, then max depth | batch replay from the root (toulbar2) or from a nearer snapshot |
| A* | path + lb (+ state key) | min lb | Gecode and DIDP store full states |
| CABS | path + lb + rank + state key + depth | best W per layer | stored states in the beam; replaying W paths per layer costs too much |
| Work stealing / EPS | path (+ lb) | shallow or confidence-based | replay on the thief |

**Conclusion.** One record serves every strategy:
`Node { path: PathRef, lb: Cost, depth, aux: u64 /* discrepancies or rank */,
state: Option<Snapshot> }`. Here `PathRef` points into a shared prefix store,
like toulbar2's CPStore or an arena trie. Replaying the path is the universal
fallback, and the snapshot is a cache. The abstraction stops being enough in
two places:

1. **Best-first frontiers with dominance (CABS, A*).** These need a
   *state key* at insertion time, before the child has been propagated. The
   key must therefore be computable from the parent plus the decision, or
   from the path alone (see §2b).
2. **The decision type.** A path must hold *decisions as constraints*
   (`Assign(v,a)`, `Remove(v,a)`), not branch indices. With weakly monotonic
   propagation, replaying "alternative 1" can choose a different variable;
   Schulte and Tack replay the decision constraints instead *(KB:
   syntheses/state-restoration-and-search-behaviour; 2009-schulte-weakly-monotonic-propagators)*.
   Soft arc consistency closures are not unique and depend on the order of
   EPTs (*Inference*, from the order-dependence of AC*/EDAC; we did not
   re-check a source). So replay keeps the same *solutions*. Even with a
   deterministic order, batched replay (one propagation run after all
   decisions) can reach a state incomparable with the incremental one;
   determinism only guarantees that the same replay gives the same state.

## 2. CABS, DIDP and Gecode's A*/CABS, and what they mean for PBQP

**CABS.** CABS repeats layer-by-layer beam search with widths 1, 2, 4, …,
carrying the incumbent forward. Candidates are ranked by g + h (prefix cost
plus dual bound). It prunes by bound against the incumbent and by state
dominance. Dropping a node because the beam is full is a heuristic loss.
Dropping it because its bound reaches the incumbent is sound. A pass that
truncated nothing proves optimality or infeasibility *(KB:
topics/search/complete-anytime-beam-search;
2023-kuroiwa-solving-domain-independent-dynamic-programming-p)*.

- In didp-rs, each pass reports a dual bound: the minimum over the bounds of
  generated successors in the current layer and of states the beam removed
  *(source: dypdl-heuristic-search/src/search_algorithm/beam_search.rs:160–275@59a5330)*.
  The incumbent is optimal if nothing was pruned or if cost equals the dual
  bound.
- CABS led average coverage on 6 of 9 DIDP classes, but CP stayed strong on
  bin packing *(KB: 2023-kuroiwa…)*.
- Under tight memory, fixed-width BSS, BULB and BUDDS compete with CABS *(KB:
  2026-chen-linear-memory-beam-search…)*.

**DIDP modelling.** A DIDP model gives:

- a state (set, element and numeric variables);
- transitions with preconditions, effects and costs;
- base cases and state constraints;
- a dual bound function h;
- dominance: a hashable key plus a partial order on states with equal key,
  plus "resource" preferences.

Dominance must also compare prefix costs: a better residual problem reached
at a higher cost does not dominate *(KB: modelling-and-dominance;
systems/didp-rs, StateRegistry)*. RPID's `Dominance` trait separates
`key` from `compare`; equal keys with default equality give plain duplicate
detection *(KB: 2025-kuroiwa-rpid…; systems/rpid)*. Propagation can be
attached per state, for example a Pumpkin model per RPID state *(KB:
2026-marijnissen…)*, or fixpoint propagation whose inferred precedences
become part of the state *(KB: 2026-legrand-cp-or-dp…; abstract only, no
numbers)*.

**Gecode's experimental A* and CABS.**

- Guidance is a `HeuristicGuidance{sense, bound, rank?, dominates?,
  dominance_key?}` of callbacks over a stable `Space`. `bound` must be
  optimistic and exact on solutions. `rank` only orders nodes and never
  prunes. `dominates(a,b)` must be transitive, and a key restricts which
  nodes are compared *(source: gecode/search.hh:1234–1278@0c81e65ae5)*.
- Every open node is a *clone*, so `c_d` and `a_d` are ignored. Every child
  of every expanded node is cloned and propagated. The documentation warns
  that shallow propagation must therefore be cheap *(ibid.)*.
- `Entry{space, bound, rank, key, depth, order, revision}`. `revision`
  records which incumbent the node was last constrained with, so nodes are
  re-constrained lazily when popped *(source: gecode/search/heuristic.hh)*.
- The `Beam` is a bounded heap with key buckets. `offer` first deletes
  dominated entries, then replaces the worst entry, and records the best
  discarded bound. The width doubles only if a discarded bound could still
  improve the incumbent (`improving`). `frontier_limit` caps the number of
  stored nodes *(source: heuristic.hh, cabs.cpp)*.
- Since `550aa13fc5`, the incumbent is replaced only on
  `Space::compare == SC_BETTER`, as BAB does. The bound still orders and
  prunes.
- We found no global dual-bound reporting in the CABS code we read. `next()`
  returns only improving solutions.
- Parallelism: `Par::Frontier` keeps one mutex-protected frontier. Workers
  *lease* a node, expand it outside the lock and submit children in batches
  of up to 8. A* and CABS are small subclasses with
  `open/select/submit/advance` *(source: gecode/search/par/frontier.hh)*.
- `e88f66d2b3`: TSPTW switched to "assign the next customer on every
  alternative" because prefix-keyed dominance ignores value exclusions on
  the unassigned suffix. **A state key is only sound if the residual problem
  is a function of the key.** With binary `x≠a` branching, removed values
  belong to the state.

**(a) PBQP as a DP.** *Inference.*

- Fix an order π. After assigning x_{π1..πk}, the residual problem depends
  on the assigned part only through the *boundary* B_k: the assigned nodes
  with an unassigned neighbour.
- A finer and still sound key is the vector of induced unary costs
  u_i(·) = Σ_{j∈assigned, j~i} C_ij(x_j, ·) for each unassigned node i
  adjacent to the assigned set, normalised by moving min u_i into g. This is
  Chu et al.'s idea of keying on the residual subproblem projected onto the
  unfixed variables *(KB: 2010-chu-automatically-exploiting-subproblem-equivalence)*.
- For interference edges (∞ on the diagonal), u_i reduces to "the set of
  registers forbidden at i". Different boundary assignments that use the
  same registers next to i then merge.
- Dominance: same unassigned set, g_A ≤ g_B and u_i^A ≤ u_i^B pointwise ⇒
  A dominates B.
- The number of states per layer is at most ∏_{v∈B_k} d_v. The width of the
  best order is the vertex separation number, which equals pathwidth.
  Forward DP with this key is therefore O(n·d^{pw+1}).
- RI and RII are the same recurrence run as elimination: folding
  min_a [c_i(a)+C_ij(a,·)] into j is a DP message. Bucket or variable
  elimination runs in treewidth; layered forward search runs in pathwidth.
  BTD-HBFS gets treewidth by caching per separator assignment, with
  per-cluster open lists *(paper: HBFS §4)*.
- AND/OR search with context caching (Marinescu & Dechter) is the
  graphical-model counterpart. *Unverified*, not read in this session.

**(b) When duplicate detection pays.** *Inference.*

- It pays when the residual graph, after RI/RII/RM, has small separators
  relative to log(d): series-parallel or tree-like leftovers, grid MRFs with
  few labels (binary segmentation on a 20-wide grid has at most 2²⁰ boundary
  states), and instruction-selection DAGs with narrow cuts.
- It does not pay on dense CELAR or ProteinDesign graphs, where d is in the
  tens to hundreds.
- It does not pay on large interference cliques either. SSA interference
  graphs are chordal with treewidth maxlive − 1, and maxlive approaches the
  register count. Even all-different boundaries give about P(k, |B|) states.
  The register-set key helps there, but only when many boundary assignments
  forbid the same sets.
- Baumstark found naive PBQP B&B hopeless on SSA register-allocation
  instances. Costs are flat (optimum often 1) and the instances are mostly
  colouring, so bad partial solutions are not identified early *(paper:
  Baumstark, KIT BSc thesis 2019, §4.2,
  https://pp.ipd.kit.edu/uploads/publikationen/mbaumstark19bachelorarbeit.pdf)*.
  That is an argument for ∞-propagation, reductions and symmetry handling in
  S2, not for state-based DP.

**(c) Is CABS a good PBQP anytime search?** *Inference.* It is worth an
experimental slot (S4 or S5), not the S2 core.

- For: CABS with width 1 along the reduction or RN order is essentially
  early-decision RN. Wider beams are a natural "beam RN" primal heuristic
  with built-in diversity. It also yields per-pass dual bounds, and with
  d-way static-order branching it becomes an exact DP that exploits §2a
  where separators are small.
- Against: toulbar2's measured strength on pairwise WCSP comes from DFS and
  HBFS with strong incremental soft arc consistency (EDAC, VAC) *(KB:
  2022-beldjilali…; background doc, Hurley et al. 2016)*. CABS restarts
  re-expand from the root. A beam full of PBQP snapshots costs
  O(n·d + e·d) memory per node. Dominance needs static ordering to be
  effective.
- Cheap child bounds: in an AC*-normalised parent, every child Assign(i,a)
  has the admissible bound c0 + c′_i(a) at no extra cost. Rank children with
  it, and propagate only the children the beam admits. This avoids Gecode's
  "clone and propagate every child".
- A lighter variant (*Inference*): pure DP nodes (boundary key, g, path)
  with a static admissible h computed from one root reparametrisation. After
  root AC*, all reparametrised costs are ≥ 0, so h(partial) = c0 + the
  reparametrised cost of the assigned and boundary terms is admissible and
  incremental. The node then needs no snapshot.

**(d) Minimal interface S2 must expose.** This is §1 plus:

- `child_bounds(var) -> per-value lb` (cheap, from the reparametrised unary
  costs);
- `prefix_cost()`, the exact g of the assigned part, kept separate from c0.
  Dominance needs g, while ranking uses c0;
- `state_key(&self) -> Option<Key>` and `dominates(&a, &b)`, computed on
  *base* (interned) costs, not on Δ-dependent ones;
- branchers that can run in d-way assignment mode.

## 3. State restoration for PBQP

> Superseded on 2026-11-09 by [state-restoration.md](state-restoration.md),
> which measured these options and settled D17. Its recommended abstraction
> replaces the one below; this section is kept for its sources.

**Lessons.**

- Copying makes several live nodes cheap, which concurrent, parallel and
  best-first search need. Recomputation recovers the memory *(KB:
  1999-schulte-comparing-trailing-and-copying…;
  2000-schulte-programming-constraint-services)*.
- Gecode defaults are `c_d = 8` (a copy at least every 8 steps) and
  `a_d = 2` (adaptive recomputation adds a copy halfway along a long
  recompute). Recomputation is batched, with one propagation per path
  *(source: gecode/search.hh:121–126, 817–835)*.
- Hybrids that mix trailing and recomputation must untrail to a saved state
  above the common ancestor before recomputing *(KB:
  2009-reischuk-maintaining-state-in-propagation-solvers)*.
- toulbar2 is trailing-based. HBFS backtracks to the root and batch-replays
  *(source: tb2solver.cpp)*.

**PBQP state.** Mutable state is the Δ vectors (Σ_e (d_i+d_j)), unary costs,
domains, degrees and adjacency, the elimination stack, matrices created by
RII during search, and c0. Base matrices are immutable and interned.

A full copy is O(n·d + e·d) words. For n = 1000, e = 5000 and d = 16 that is
about 1.4 MB. A DFS step changes O(deg·d) entries (*Inference*).

| Use | Trailing | Copying | Recompute (path replay) | Recommendation |
|---|---|---|---|---|
| DFS-BAB | best: local Δ changes, LIFO undo | a copy per node is wasteful | — | trail |
| HBFS / LDS frontier | trail back to the root, then replay | snapshots of hot nodes | open node = path only | path + batch replay; optional snapshot cache, adaptively like `a_d` |
| CABS / A* | unusable for many live nodes | needed (Gecode, DIDP) | W replays per layer is too slow | snapshots, or light DP nodes (§2c) |
| Work stealing | the victim has no copies to hand over | Gecode: thief clones the victim's last copy and recomputes under the victim's lock | thief replays from its own root (D12) | replay |
| Local search / LNS | — | needs its own mutable assignment | — | separate state type |

**Recommended abstraction.** *Inference.* A `SearchState` with:

- `mark() -> Mark` and `undo_to(Mark)` (trail);
- `apply(Decision) -> Status`;
- `replay(&[Decision]) -> Status`, batched with one fixpoint;
- `Clone`, which is cheap to derive because matrices are `Arc`-interned and
  only Δ, unary, domain and adjacency vectors are copied.

These give trailing (DFS), recomputation (HBFS, stealing), copying
(snapshots) and a Gecode-style hybrid (snapshot every k, replay the rest).

**Build first:** trailing plus batch path replay. Keep `Clone` as the
snapshot primitive and as a test oracle. A property test can check that
`replay(path)` from the root equals the state reached incrementally (exact
when propagation order is deterministic; otherwise compare lb and the
solution set).

RII matrices created in search go in a per-worker arena released in LIFO
order on undo. Snapshots share them by `Arc`. O(1) edge disconnection with
index swap (LLVM style) is reversible when undone in LIFO order.

## 4. Parallel search basics (S3)

- **Work stealing changes search order**, and therefore total work. The
  steal depth should follow heuristic confidence *(KB:
  2009-schulte-confidence-based-work-stealing-in-parallel-const)*.
- Gecode's thief takes, under the victim's lock, the open alternative that
  leaves `steal_limit = 3` working entries deeper on the victim's path. It
  clones the nearest stored copy and recomputes *(source:
  gecode/search/par/path.hpp:250–289, dfs.hpp:129–151)*.
- **EPS** decomposes up front into many disjoint subproblems that propagation
  does not refute (NDI), about 30–100 per worker, and hands them out from a
  pool. Workers take the incumbent when they start a task and do not receive
  updates during it *(KB: 2013-r-gin-embarrassingly-parallel-search;
  2016-malapert…)*.
- **Parallel HBFS** is master and workers: the master owns the open list and
  sends the best node plus the incumbent. A worker runs DFS with its own Zᵢ
  and returns its open nodes. Burst mode helps ramp-up. Some speedups are
  linear *(KB: 2022-beldjilali…)*. This settles brief open question 10: the
  HBFS frontier *is* the work pool.
- **Shared incumbent.** *Inference.* An `AtomicI64` with `fetch_min` holds
  the cost, and a mutex holds the assignment. Relaxed loads are fine because
  the value only decreases. After normalisation f64 costs are ≥ 0, so their
  bit patterns order like integers and `AtomicU64::fetch_min` on `to_bits`
  works.
- **Determinism.** *Inference.* Free work stealing and a live incumbent are
  nondeterministic; Gecode documents parallel search as such. Deterministic
  options:
  1. EPS with a fixed decomposition and *no* incumbent sharing during tasks,
     combined in task order. This gives bit-for-bit results and statistics,
     at the cost of weaker pruning.
  2. Bulk-synchronous rounds: dispatch the k best HBFS open nodes, let each
     worker run a probe bounded by node count (not time), then merge open
     nodes and incumbents at a barrier in task order. This is deterministic
     parallel HBFS, and it serves both S3 and S5.

  Commercial MIP solvers use deterministic synchronisation by work units in
  a similar way (*unverified*).
- **What this needs from S1/S2:** state is `Send`; no globals; RNG seeded
  per task or path, not per thread; deterministic propagation and reduction
  queues (no `HashMap` iteration order, no default random hasher);
  decision-based paths; work measured in nodes; incumbent ties broken by
  (cost, lexicographic assignment).
- **Plan:** first a portfolio (configurations × seeds sharing the atomic
  UB), then EPS-style deterministic mode, then work stealing by replay. Grow
  HBFS master and workers in S5 on the same path store.

## 5. BAB integration

- **UB → propagation.** top = min(UB, ∞). NC* removes (i,a) when
  c0 + c_i(a) ≥ UB; a node fails when c0 ≥ UB. Treat values that reach top as
  ∞ so that RI/RII and ∞-propagation exploit them. Re-check open nodes
  lazily when popped, like Gecode's `revision` and HBFS's pruning of
  lb ≥ ub. S2 sets the f64 tolerance (open question 8).
- **Seeding.** Run the S1 heuristic (reductions plus RN) or a warm start
  before search. Hames recommends running B&B after the heuristic because
  its solution gives a tight initial UB *(LLVM-dev post, 2015,
  https://lists.llvm.org/pipermail/llvm-dev/2015-March/083115.html; via
  search summary, not re-read)*. The bounds Hames & Scholz 2006 used are
  still **unverified**: the paper text was not retrieved.
- **Value order:** prefer the incumbent's value (solution phase saving),
  then minimum reparametrised unary cost or the EAC support. toulbar2 uses
  last-solution and then EDAC values, with dom/wdeg and last-conflict
  variable ordering *(KB: 2022-beldjilali… §4)*. The RN selection rules
  (D10) become variable-ordering plug-ins.
- **On-the-fly reductions.**
  - After each node's fixpoint, apply R0/RE/RI/RII to nodes whose degree
    dropped.
  - Push eliminated nodes on a trailed elimination stack.
  - Branch only on live nodes.
  - At a leaf, backpropagate in reverse elimination order, then check the
    full assignment independently.
  - Paths never mention eliminations; replay re-derives them, which
    requires deterministic order.
  - Reductions make depth vary between paths, so CABS layers and dominance
    keys should be defined over *assigned original nodes* or used with
    reductions off.
  - toulbar2's `-e` does in-search elimination up to a degree bound
    (background doc).

## 6. Where shared search code lives (open question 2)

`docs/architecture.md` says Campion has "no propagation framework or search
tree", that core holds no generic solver traits, and that crates appear when
a consumer needs them.

**Recommendation** (*Inference*): build everything in
`campion-pbqp::search`, behind a PBQP-local `SearchState` trait seam.
Keep the generic pieces free of PBQP types and generic over `D: Decision`
and `C: Cost`:

- the path or prefix store;
- the open list ordered by lb;
- the atomic incumbent;
- the deterministic task pool;
- search statistics and observer events.

Moving them later is then mechanical. Extract a foundation crate (for
example `campion-search`) only when a second family needs the same engine.
That step needs an ADR, because it bends the "no search tree" principle.
vallmo keeps its own CP search.
