# Decomposition during search

Why and how Campion's exact search splits into independent components, at
the root and at search nodes. This note adapts decomposition during search
(DDS; Mann, Tack and Will 2007, cpkb
`2007-mann-decomposition-during-search-for-propagation-base`) from solution
counting in a propagation solver to PBQP branch and bound. User decision,
2026-11-23: design DDS now, with the root split as its depth-0 case, instead
of a root-only split followed by a separate decision.

## 1. Why now: the second Loom report

On 2026-11-23 the outside user behind the layout-selection report
(summarised in the layout-generator task, pbqp-123) sent a second package
measured at `82cc6db`. Its instance files stay out of the repository. The
package's legal-prefix components are the residual components after
singleton conditioning and splitting, done on the caller's side. Measured on
`b49d111`, M1 Max, one run at a time, one-minute load 13–44 (measured under
load):

| GPT-OSS component-00 (12,024 nodes) | Result at 60 s | Nodes | Time |
|---|---|---:|---:|
| `pbqp.dfs_bab_wdeg_edac` (default) | incumbent 48,838, bound 26,897 | 319,541 | 60 s |
| `pbqp.dfs_bab_wdeg_edac_dee` | incumbent 48,838, bound 26,897 | 250,728 | 60 s |
| `pbqp.hbfs_wdeg_edac` | incumbent 44,842, bound 28,433 | 199,628 | 60 s |
| `pbqp.dfs_bab_wdeg_vac` | optimal 44,842 | 227 | 2.3 s |
| `pbqp.dfs_bab_wdeg_edac_rii` | optimal 44,842 | 1 | 1.9 s |

Over all 40 legal-prefix components with a 10 s limit, RII proves all 40
and the default 39; the next hardest, Llama component-00, takes the default
2,058 nodes and 0.56 s and RII one node and 0.08 s.

The instances are chains around a few hubs (pbqp-123's context: about 85%
of nodes have degree 2). Why the default fails is not established. R0 and
RI already eliminate pendant chains and tree-shaped components at each
propagation fixpoint, so independent chains left after fixing a hub do not
by themselves explain repeated search. What remains are cycles and
interconnected cores, which RII shortens and the default does not. The
hypothesis for pbqp-088 to test is that, below a hub decision, the residual
graph falls into several such cores, and plain depth-first branch and bound
multiplies their search: a poor choice in one core is retried under every
choice in the others. RII's root proof shows only that degree-2
elimination suffices here, not that fragmentation is the cause. pbqp-088
found that the fragmentation part holds on the compiler track and on the one
generated layout entry that searches (§6). Whether fragmentation is the cause
is still open.

## 2. What DDS is

DDS adds one step to depth-first search: after propagation, if the current
problem's constraint graph has two or more connected components, solve
them separately and combine the results (an AND node), instead of
branching over their union (an OR node). The check runs at every node, so
it uses independence that propagation and search reveal. Counting
multiplies component counts, and enumeration combines partial solutions.
The search heuristic is unchanged, so dynamic orderings keep working.

The paper's evaluation is on counting, with search trees 5 to 680 times
smaller on graph colouring and runtime gains below that. Its discussion
(§8) adds that first experiments with a DDS extension of branch and bound
"show much smaller benefits than for counting", as did AND/OR branch and
bound. Optimization prunes with a bound that a combined search already
shares, so the redundancy DDS removes is smaller. The measurement in
pbqp-088 and the DDS task's benchmark decide whether the gain is real here.

## 3. The lessons, adapted to PBQP branch and bound

1. **Check after propagation.** In DDS, assigned variables and entailed
   constraints leave the graph. In PBQP a decided node is fixed, and the
   default's reductions R0, RE and RI remove nodes and edges: R0 eliminates
   a node without live edges, RI one with a single live edge, and RE
   disconnects an edge whose live reparametrised entries share one finite
   cost. Under EDAC, projection exposes a separable edge,
   C(a, b) = u(a) + v(b), as constant, and RE removes it. The optional RII
   and RM also eliminate nodes but create replacement edges. Components are
   those of the live graph at the node's propagation fixpoint.
2. **Decompose only when it pays.** DDS folds solved single-variable
   components into another component and splits only when at least two
   components have an undecided variable. The prototype's speedup fell
   short of its tree reduction because it rebuilt the constraint graph at
   every node; incremental maintenance was the stated fix. In Campion the
   observer events (working/events.rs, including `NodeEliminated` and
   `EdgeDisconnected`) and the engine's forward change feed
   (working/feed.rs, `GraphChange`, including `EdgeCreated` and
   `EdgeDisconnected` but no node elimination) report forward changes only.
   Undo emits no inverse changes, and a `HistoryToken` invalidates cached
   history, so an incremental component cache must handle created edges,
   edge generations and restoration, or rebuild after a backtrack. pbqp-088
   measured what a check costs, and §6 gives the resulting check policy.
3. **Order components fail-first.** DDS applies the variable heuristic to
   the whole problem and explores first the component holding the chosen
   variable, so a failure is found in the first component. In branch and
   bound a component fails when it is infeasible or cannot beat its budget.
4. **Give every component a budget, and keep outcomes apart.** This step
   is not in DDS, which only counts, but comes from AND/OR branch and bound
   (Marinescu and Dechter 2005, cpkb
   `2005-marinescu-and-or-branch-and-bound-for-graphical-models`). With
   incumbent U, the node's constant c₀ (counted once, outside every
   component) and lower bounds lbⱼ of the other components, component i,
   the first included, can improve the incumbent only below
   U − c₀ − Σⱼ≠ᵢ lbⱼ. A proved sibling replaces its lbⱼ by its optimum and
   tightens the others' budgets. A component search has four outcomes that
   must stay distinct:
   - **infeasible:** no assignment at all, which closes the AND node and
     may make the original instance infeasible;
   - **optimal:** an optimum with a witness;
   - **cutoff:** a proof that nothing beats the budget, a lower bound that
     closes the AND node under the current incumbent but says nothing about
     feasibility;
   - **interrupted:** a limit stopped it, leaving its best bound and
     witness, if any.

   Today `Dfs::finish` reports an exhausted search without an incumbent as
   infeasible, which is wrong for a component searched below a budget: it
   may have assignments above the budget.
5. **Make the split a branching choice, but not only that.** Gecode's DDS
   is a branching that restricts the variable heuristic to one component
   per branch, and for a CSP propagate(P)|X̂ = propagate(P|X̂). Campion's
   propagation is not component-local in that sense: unary projection's
   `prune_reaching` revisits nodes across the graph when c₀ rises or the
   cutoff falls, and `SearchState::propagate` takes one whole-state
   cutoff. Restricting node selection to a component is the starting
   mechanism. The AND step must also define how a component's budget maps
   to the state's c₀ and cutoff, how bounds and pruning in one component
   affect its siblings, when a component is complete, and how state is
   restored between siblings. Working on one graph without copies remains
   the aim, but its correctness rests on that contract.
6. **Choose orderings that create splits.** The paper's hybrid selects the
   variable of highest degree and breaks ties with the problem's own
   heuristic; it found many decompositions without hurting fail-first. Cut
   vertices and small separators are stronger choices. Degree-first can
   conflict with dom/wdeg and with last conflict, so it needs measuring.
   Breaking dom/wdeg ties by degree is a weaker, Campion-specific variant.
   §6 gives pbqp-088's measurement and the ordering that the DDS task uses.
7. **Combine witnesses carefully.** dfs.rs offers only complete
   assignments today. A global incumbent exists only when every component
   has a checked witness extending the current path. The composed cost is
   c₀ plus the components' best costs, and an interrupted or cut-off
   component adds its lower bound to the AND node's bound.

## 4. Interactions to settle in the design

- **wdeg and last conflict.** Edge weights stay global, so conflicts
  learned in one component still guide the rest; the last-conflict node
  counts only if it lies in the current component.
- **HBFS and the parallel portfolio.** An open list of OR nodes cannot hold
  AND nodes directly; BTD-HBFS keeps an open list per cluster. Components
  are natural parallel work. A first version keeps HBFS and the portfolio
  on the unsplit search.
- **Warm starts, assumptions and value ordering.** These are maps from
  original node IDs and restrict to each component unchanged. Assumptions
  that conflict across a split are found before it, at the root.
- **Discrepancy limits.** A limit on the whole search's discrepancies has
  no obvious meaning per component, so such solves keep the unsplit search,
  as pbqp-131 does at the root, unless the docs show the meaning is kept.
- **Cancellation.** A component finishing must not trigger the global stop
  signal (pbqp-131's context).
- **Proofs.** VeriPB needs the composed bound derived from the components'
  bounds. Proof mode keeps the unsplit search until a proof task designs
  the composition, as pbqp-131 does at the root.
- **Caching.** DDS does not cache. Caching a component's result under its
  boundary assignment, as BTD and AND/OR search with context caching do,
  is a separate step, worth it only if the same components recur under
  equal boundaries. The brief's dropped "AND/OR branch and bound" entry
  concerns static pseudo-tree search with caching, as in daoopt, not
  dynamic decomposition.

## 5. Plan

- pbqp-131 builds the split and composition at the root as a reusable
  AND-node step: shared budget, fail-first component order, the four
  component outcomes, composed status, bounds and witnesses.
- pbqp-088 measured fragmentation during search, the cost of the component
  check and the effect of a degree-first ordering, on the pairwise,
  compiler and generated layout tracks (§6).
- The DDS task (pbqp-132) applies the AND node at search nodes, registered at
  experimental, and measures it; s5b-study (pbqp-089) decides promotion.
- A separate task (pbqp-133) evaluates RII at the root and during search, and VAC, as
  default candidates on the same tracks; s5b-study consumes its result.

## 6. Measured fragmentation, check cost and ordering (pbqp-088)

### Setup

- **Runs.** Measured 2026-11-30 on the M1 Max from `c9e6d3f`, with the
  instrumentation on the branch `pbqp-088-measure`: `333ecdd` for the
  recorder and orderings, `cedd6cd` and `700653f` for the driver and the
  analysis. The instrumentation stays off main.
- **Load.** The one-minute load was 34–141 around the 60 s runs and 82–98
  around the node-budget runs, so every figure was measured under load. The
  compared orderings ran side by side. Counts from the node-budget runs and
  from searches that finished do not depend on load; counts from unfinished
  60 s runs depend on how far search got under the recorded load. Check costs
  are ratios within one process.
- **Evidence.** `results.md`, plus per-run JSONL with per-node records and a
  summary for every search, in the task's evidence.
- **Configurations.** All runs use `pbqp.dfs_bab_wdeg_edac` and change only
  node selection:
  - the default: dom/wdeg with last conflict;
  - the paper's hybrid: highest live degree, with dom/wdeg breaking ties and
    last conflict kept as an override;
  - the hybrid without last conflict;
  - the weak variant: degree breaks dom/wdeg ties.
- **Tracks.** The pairwise study manifests (43 entries), the compiler track
  (30) and the five runnable i64 entries of benchmarks/pbqp-layout.toml.
  `layout-17473-full` is a range refusal: the generator stops with "the
  finite costs are too large to add up safely", and the entry waits on i128
  (pbqp-124).
- **What is counted.**
  - A *search node* is one whose propagation reached a fixpoint without
    failing. Failed nodes are counted apart.
  - Components are those of the undecided nodes (live, with two or more
    options) and the live edges between them.
  - Live decided nodes never occurred: R0 and RI eliminate them at the
    fixpoint. So these components are those of the live graph.
  - A *hub* is a node whose live degree at the stable root is at least
    max(6, ⌈3 × the mean⌉).

### Fragmentation (60 s runs, all search nodes)

Proved counts at 60 s:

- Default: 43 of 43 pairwise, 25 of 30 compiler and 5 of 5 layout entries.
- Weak variant: the same.
- Hybrid, with or without last conflict: CELAR6-SUB1 is lost, and pairwise
  PAR2 rises from 1.65 s to 3.05 s.

On the compiler track only the five instances that no ordering proves search
below the root. The layout track's three feasible entries and its 470-variable
entries close at the root. Only `layout-3153-full` searches, and it is proved
in 0.2 s.

| class | ordering | search nodes | split share | first split depth (median) | components per split | second-largest (mean) |
|---|---|---:|---:|---:|---:|---:|
| compiler (5 searched) | default | 4.30 M | 63.1% | 2 | 14.2 | 12.0 |
| | hybrid | 7.82 M | 99.8% | 2 | 12.9 | 6.2 |
| | hybrid, no last conflict | 18.7 M | 100% | 2 | 11.8 | 4.1 |
| | weak | 4.27 M | 64.5% | 2 | 13.8 | 11.6 |
| layout-3153-full | default / weak | 111 | 98.2% | 0 (20 at the root) | 39.2 | 21.9 |
| | hybrid | 90 | 97.8% | 0 | 36.6 | 18.3 |
| pairwise (31 searched) | default | 179 k | 0.91% | 12 | 2.0 | 3.2 |
| | hybrid | 197 k | 5.8% | 10 | 2.0 | 3.3 |
| | hybrid, no last conflict | 338 k | 43.9% | 10.5 | 2.0 | 3.6 |
| | weak | 169 k | 0.94% | 12 | 2.0 | 3.3 |

Splits on pairwise come from CELAR (1.8% of its nodes under the default),
grids (4.2%) and a few regalloc nodes (0.08%). They almost always give two
components, the smaller of about three nodes; seven splits under the default
gave three components.

On the compiler track, four of the five open instances split at every search
node from depth 0–5 down:

- `mpi_miller_rabin` into 2 components;
- `convertToWithoutRowidTable` into 16;
- `sqlite3GenerateConstraintChecks` into 42;
- `BZ2_compressBlock` into 51.

Each has a hub of degree 100–1,349. The fifth, `ecjpake_zkp_write` (29 nodes,
a hub of degree 28), splits at 33.5% of its nodes under the default and at
99.6% under the hybrid.

### The hypothesis of §1

**It held on the compiler track.**

- Under the default, 79.8% of search nodes below a hub assignment split,
  against 5.6% of the rest.
- 70.5% of a hub assignment's children split; under the hybrid, 99.4%.
- On every track and ordering, every component at a split node is cyclic
  (edges ≥ nodes).
- No component of two or more nodes has a node of undecided degree ≤ 1, so
  RI has nothing left to remove.
- 26% (default) to 71% (hybrid without last conflict) of the undecided nodes
  at split nodes have degree 2, which RII would shorten.

**On the generated layout track it holds too, but on weak evidence.**

- `layout-3153-full` has 20 cyclic components at the root and about 39 below
  its hub, and 92% of their nodes have degree 2.
- The generator does not reproduce the hardness of the second Loom report,
  whose components were not measured.

**What it does not show.** It shows that plain DFS searches the union of
independent cores on every open compiler instance. It does not show that this
is why those instances stay open; pbqp-132's benchmark decides that.

### Check cost on equal work (5,000-node budget)

The from-scratch check scans the nodes, labels components by depth-first
search and counts each component's nodes and edges. Here it is set against
the node's own propagation (default ordering):

| track | Σ check / Σ propagation, search nodes | same, all nodes | per-node median (p90) | check median | incremental re-labelling |
|---|---:|---:|---|---:|---:|
| compiler | 9.9% | 6.6% | 13% (232%) | 2.9 µs | 16% |
| layout-3153-full | 6.9% | 2.5% | 60% (101%) | 12.9 µs | 2.8% |
| pairwise | 1.9% | 0.9% | 2.8% (11%) | 0.5 µs | 60% |

The hybrid orderings give 9.7–10.3% on compiler, and on pairwise 1.2% with
last conflict and 2.3% without. In the
60 s runs, where every node was checked, the check cost 6.4% of compiler
propagation under the default and 11% under the hybrid. On compiler the check
can outweigh a cheap node's propagation (p90 above 100%), but the totals stay
near 10%.

**Can the kernel's change events drive an incremental check?** Yes, but it is
not yet worth the cost.

- **Every split-relevant change is reported.** A reduction disconnects a
  node's edges before it eliminates the node, and a decision removes options.
  So `EdgeDisconnected`, `OptionRemoved` and `EdgeCreated`, and the matching
  observer events, report every forward change that can split or join a
  component.
- **But the tracker needs its own state.** The engine drops the feed's changes
  once delivered, and undo writes nothing. A tracker needs its own consumer
  (a kernel observer or a second cursor) and each frame's labels, saved or
  trailed, to restore on backtrack.
- **The saving is small.** Re-labelling only the parent's components that
  lost a node or an edge would touch 16–27% of the from-scratch work on
  compiler, 3% on layout and 60% on pairwise. That saves at most 4–6× on a
  check that costs about 10% of propagation where splits matter.

### Recommendation for the DDS task (pbqp-132)

**Check policy: check at every node, from scratch.** This is the paper's
every-node baseline.

- Check every search node that ends stable, from scratch, inside the current
  component only. A component's own search then checks less as the components
  shrink.
- No rate limit:
  - On compiler, 63–100% of nodes split, so a rate limit would miss most
    splits.
  - On pairwise, where splits are rare, the check costs 1–2% of propagation.
- No incremental tracker. Revisit it only if DDS profiling shows the check
  well above 10% of solve time.

**Ordering: keep the default.** Use dom/wdeg with last conflict, restricted
to the current component as §4 says.

- Under the default, four of the five open compiler instances already split
  at every node.
- Without DDS, the paper's hybrid proves nothing more on the compiler track,
  and costs CELAR6-SUB1 and pairwise PAR2 ×1.85.
- With last conflict kept, the hybrid is only partly degree-first. Last
  conflict makes about half of its selections (49.5% compiler, 76.5%
  pairwise), and 80% of those on compiler are not of highest degree.
- Dropping last conflict makes the hybrid fully degree-first, but it searches
  1.9× the pairwise nodes and 4.3× the compiler nodes in 60 s.
- The weak variant is indistinguishable from the default.
- Both hybrids raised splits on an open instance: on `ecjpake_zkp_write`
  from 33.5% under the default to 99.6% with last conflict and 99.9999%
  without. A second DDS measurement should try the hybrid both with and
  without last conflict.

## 7. Decomposition during search measured (pbqp-132)

`pbqp.dfs_bab_wdeg_edac_dds` splits every stable search node below the root
into its components, as §5 planned, with the check policy of §6: every node,
from scratch, no rate limit, dom/wdeg with last conflict.

### Setup

- **Runs.** Measured 2026-12-24 on the M1 Max (10 cores), rustc 1.98.1,
  default release profile, from the task's feature code before its
  last rebase; a rerun after the rebase gave the same node counts on the gap and
  layout tracks.
- **Configurations.** `pbqp.dfs_bab_wdeg_edac` (the default), `_dds`, `_rii`
  and `_lap`, on the 8 gap, 30 compiler and 5 runnable layout entries of
  `pbqp-gap.toml`, `pbqp-compiler.toml` and `pbqp-layout.toml`.
- **Timed runs.** One process per entry and configuration at 60 s of wall
  time, under `/usr/bin/time -l`, strictly one at a time under the
  measurement lock. The four configurations ran back to back per entry in an
  order rotated per entry and round. Two rounds.
- **Load.** The one-minute load was 10.0 at the start of round 1 and 5.1 at
  its end, and 4.8 and 32.3 around round 2, so the timed figures count as
  measured under load. During round 2 one untimed process of the
  node-budget runs below shared the machine.
- **Node-budget runs.** Every entry under the four configurations and under
  `_rii` with `dds` on, with a limit of 2,000,000 search nodes, from a
  throwaway harness that prints `Solved::nested_splits`. Counts from these
  runs and from finished searches do not depend on load.
- **Rule, fixed before measuring.** Node counts on entries both
  configurations prove first, then CPU time (user plus system) on the same
  entries, then proved count and PAR2 at 60 s per track, averaged over
  tracks. Rank by proved count, then PAR2; PAR2 within 1% is a tie, which
  goes to the configuration with fewer features.

### Node counts on entries both prove

Every proved run took the same number of nodes in both rounds. The default
and `_dds` both prove 38 entries. `_dds` never takes more nodes, and takes
fewer on three:

| Entry | default | `_dds` | ratio | AND nodes below the root |
|---|---:|---:|---:|---:|
| CELAR6-SUB0 | 116 | 110 | 0.948 | 2 |
| CELAR6-SUB1 | 171,171 | 158,412 | 0.925 | 251 |
| layout-3153-full | 160 | 147 | 0.919 | 14 |

The other 35 take equal nodes, 31 of them 1 node: the root proves them, so
nothing below it can split.

Against `_rii`, `_dds` takes more nodes on five entries (CELAR6-SUB0 110 to
91, CELAR7-SUB0 320 to 295, cap131 580 to 561, example 915 to 348,
layout-3153-full 147 to 1) and fewer on CELAR6-SUB1 (158,412 to 176,977,
0.895). Against `_lap` it matches the default except on layout-3153-full,
where `_lap` takes 212.

### CPU time on the same entries

Medians over the two rounds, on the 14 entries where either side takes at
least 0.05 s:

- `_dds` against the default: median ratio 1.000, range 0.941–1.031. The
  only gap above timer resolution is CELAR6-SUB1, 16.89 s against 17.88 s
  (0.944). The extremes of the range are 0.080 s against 0.085 s and
  0.165 s against 0.160 s.
- `_dds` against `_rii`: median 0.982, range 0.637–1.111. CELAR6-SUB1 takes
  16.89 s against 22.66 s (0.745), layout-3153-full 0.36 s against 0.57 s.
- `_dds` against `_lap`: median 1.000, range 0.909–1.018.

### Proved and PAR2 at 60 s (measured under load)

| Configuration | gap proved, PAR2 | compiler proved, PAR2 | layout proved, PAR2 | proved | PAR2, tracks averaged |
|---|---|---|---|---:|---:|
| `_lap` | 8/8, 2.34 | 30/30, 0.74 | 5/5, 0.30 | 43 | 1.13 |
| default | 8/8, 2.34 | 25/30, 20.23 | 5/5, 0.29 | 38 | 7.62 |
| `_dds` | 8/8, 2.22 | 25/30, 20.21 | 5/5, 0.29 | 38 | 7.57 |
| `_rii` | 8/8, 2.97 | 25/30, 20.17 | 5/5, 0.38 | 38 | 7.84 |

The ranking is `_lap`, the default, `_dds`, `_rii`. `_dds`'s PAR2 is 0.6%
below the default's, a tie under the rule, which goes to the default.
`_dds` proves nothing that the default does not, and both rounds agree.

### The five open compiler entries

The default, `_dds` and `_rii` leave the same five compiler entries open at
60 s; `_lap` proves all five. At 60 s all three end with the same incumbent
and bound on four of them. On `BZ2_compressBlock.2` `_dds` ends at
27,000,000 against 26,000,000 for the other two in both rounds, a loss.

How far each gets in 60 s differs. `_dds` reaches about twice the default's
nodes on `convertToWithoutRowidTable.0` (6.9 against 3.3 million) and about
half on `sqlite3GenerateConstraintChecks.0` (0.17 against 0.22–0.36
million).

At 2,000,000 nodes, the incumbent and the bound of the default, `_dds`,
`_rii` and `_rii` with `dds` are equal on each of the four entries other
than `BZ2_compressBlock.2`. There all four keep the root's bound,
23,000,000, and the two with `dds` still hold 27,000,000 where the other two
have found the optimum, 26,000,000. Below the root a component offers no
solution of its own: a better incumbent appears only when every component
of every enclosing AND node has finished, so splitting deep in an open
search can delay it.

### Splits below the root

AND nodes below the root, as a share of search nodes, at 2,000,000 nodes or
to the proof:

| Entry | `_dds` AND nodes (share) | components | `_rii` with `dds` AND nodes (share) | components |
|---|---:|---:|---:|---:|
| ecjpake_zkp_write.0 | 54,293 (2.7%) | 108,586 | 156,636 (7.8%) | 313,272 |
| mpi_miller_rabin.0 | 46,549 (2.3%) | 95,502 | 58,478 (2.9%) | 117,157 |
| convertToWithoutRowidTable.0 | 56,296 (2.8%) | 112,939 | 2 | 7 |
| sqlite3GenerateConstraintChecks.0 | 127,334 (6.4%) | 361,105 | 73,315 (3.7%) | 206,205 |
| BZ2_compressBlock.2 | 103,093 (5.2%) | 347,321 | 106,470 (5.3%) | 281,503 |
| CELAR6-SUB1 | 251 (0.16%) | 502 | 46 (0.03%) | 92 |
| CELAR6-SUB0 | 2 | 4 | 0 | 0 |
| layout-3153-full | 14 | 68 | 0 (RII proves it at the root) | 0 |

No other entry splits below the root under either. Most AND nodes have two
components: 2.0 on average on the first three compiler entries, 2.8 on
`sqlite3GenerateConstraintChecks.0` and 3.4 on `BZ2_compressBlock.2`.

These shares are far below the 33.5–100% of nodes that §6 saw split. §6
counted every node whose live graph had come apart, and a node below a
split stays split. Here only the node where a region falls apart is an AND
node; the nodes inside its components count only when they fall apart
again.

**Substantial splits under RII.** RII does not remove the splits on the
open compiler entries: `_rii` with `dds` still makes AND nodes at 2.9–7.8%
of its nodes on four of them, and on `ecjpake_zkp_write.0` at nearly three
times the rate of `_dds`. On CELAR6-SUB1 it splits at 46 nodes and proves
in 146,788 nodes, fewer than the default (171,171), `_dds` (158,412) and
`_rii` (176,977). On the remaining entries RII leaves nothing to split.

### Verdict

- Sound on every entry: the same optima in every proved run, which the
  bench checks against the manifests' known values.
- Node counts never rise against the default, and fall by 5–8% on the three
  entries that split.
- The splits do not close any open entry. At equal nodes the bounds of the
  open compiler entries do not move, and on `BZ2_compressBlock.2` the
  incumbent is worse, at 60 s and at 2,000,000 nodes.
- CPU time matches the default except on CELAR6-SUB1, where it is 5.6%
  lower.
- `_dds` ranks third of the four, tied with the default within 1% and behind
  it under the tie rule. It stays at experimental.

What this cannot show: unloaded absolute times; whether an open entry would
close on a quiet machine; CPU time free of contention; or the hybrid
ordering of §6 under DDS, which this task did not try, since it keeps the
default ordering.
