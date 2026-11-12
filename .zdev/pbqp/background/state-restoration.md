# State restoration for the exact PBQP search

This study answers brief open question 6, reopened on 2026-11-09: should
search restore state by trailing, by copying plus recomputation as in Gecode,
or by some hybrid? It records the evidence and tests the concerns raised
against trailing. It then proposes a target design, with the contracts it must
satisfy, and the tasks that reach it. It is a study, not a decision: D17
changes only when the user decides.

Snapshot: commit `2c88499`, 2026-11-09.

Provenance:
- *(KB: id)* is the local cpkb corpus.
- *(paper)* gives a DOI or URL.
- `path:line` is Campion source at the snapshot.
- **[meas]** is our measurement (§2).
- **[obs]** is stated in a source.
- **[inf]** is inference.

The measurements come from a throwaway prototype on branch `t3/28f6ca25`
(commits `8150449`, `bdedb94`, `11f1466`), which is never merged. It was
reviewed adversarially twice. The first independent review found real flaws
in the first round's model; the second round, which executes each policy end
to end, replaces that model. The second review checked the revised study
against the raw outputs and the prototype source; its corrections are folded
in here.

## Summary

1. **Restoration is a small part of PBQP search time** [meas]. In an executed
   DFS branch and bound with NC and AC*, propagation takes 91–97 % of elapsed
   time and trail undo itself 1.5–5.8 %. This holds across five cases and both
   d-way and binary branching. The tested alternatives gained little or no
   elapsed time over trailing, and they lost heavily when they added
   propagation or copied a large state per backtrack. The undo share is not a
   bound on what a different representation could save, since recording costs
   inside propagation and cache effects are not in it.
2. **Trailing is the best DFS policy on our cases, but not by a wide margin
   in time** [meas]:
   - A compact pure copy runs at 0.98–1.17× trailing's time. It copies only
     the live residual graph at every branch and shares frozen
     reconstruction data within the one DFS worker.
   - Gecode's copying plus recomputation (c_d = 8, a_d = 2) runs at
     1.0–3.7× with full copies and 1.0–1.7× with compact ones. The cause
     differs by case: on regalloc d-way the full copies dominate (3.9 s of
     restoration against 0.17 s of extra propagation), while on the 12×12
     grid batched replay dominates, re-running AC* and reductions at up to
     55 µs per replayed level.
   - Trailing has the lowest peak memory in every run: 0.2–55 MB. On the
     four tabled d-way cases the Gecode variants peak at 1.4–565 MB and the
     compact pure copy at up to 2.1 GB.
3. **Gecode's trade does not suit these PBQP cases** [inf, medium-high].
   Recomputation pays off when propagation is cheap relative to copying. Here
   one replayed level usually costs about as much as a full copy and more
   than a compact one. There are exceptions: on the 30×30 binary grid a
   replayed level (12.8 µs) is cheaper than both its full (23.1 µs) and
   compact (35.3 µs) copy. The claim is about these cases and this
   propagation, not about the solver family.
4. **Search needs states that can be materialised independently** [meas,
   inf]. In a beam of width 16–64:
   - Replaying each state's path from the root uses 6–49× less memory than
     full snapshots.
   - At 8 layers replay is usually faster (0.6–0.9× snapshot time), but
     7–8 % slower on the 12×12 grid.
   - At 32 layers replay is 1.2–1.9× slower.

   So frontier strategies need both forms, chosen per strategy. These are
   examples, not a switching threshold.
5. **The concerns raised about trailing are mostly about how the trail is
   coupled, not about undo itself**:
   - The engine reads its change feed from the trail. That coupling produced
     the most intricate engine logic (the fixpoint mark, residue eras and
     `set_up`) and a queue-order bug fixed in pbqp-024.
   - Strategies would hold raw trail marks.
   - The graph, its engine scratch and its observer cannot be forked into an
     independent state.

   All three need fixing in this redesign, not deferring.
6. **Recommendation** [inf, medium-high for the measured workload, medium for
   future workloads]:
   - Trailing for DFS.
   - An owned `SearchState` that can be forked into a complete, independent,
     history-free state.
   - Explicit decision paths with guarded batched replay as the open-node
     form, scoped to their cutoff and assumptions, with snapshots as a
     per-strategy choice.
   - The engine's change feed separated from undo, with a history token and
     identity-based reset of created-edge records.
   - Flat numeric storage.
   - A compact trail that still restores exactly.

   Conflict analysis is not built now, but the contracts it needs (decision
   ids, typed reasons that can name several antecedents, decision-level
   checkpoints and evidence lifetime) are settled in this redesign so that a
   levelled implication log can attach later.

## 1. Literature

| Source | Finding | Relevance |
|---|---|---|
| Schulte 1999, ICLP *(KB: 1999-schulte-comparing-trailing-and-copying-for-constraint-pr)* | Copying takes ¼ to ⅔ of runtime. Recomputation cuts memory and time, and adaptive recomputation flattens the cost curve [meas]. The comparison was across systems, with trailing memory simulated. | The cost depends on problem size, amount of propagation, depth and how much of the tree is explored [obs]. |
| Schulte 2000, *Programming Constraint Services* *(KB: 2000-schulte-programming-constraint-services)* | Adaptive recomputation runs within 1.02–1.17× of hand-tuned distances. Parallel search ships paths, not states [meas, obs]. | Path plus replay for stealing. |
| Reischuk, Schulte, Stuckey, Tack 2009, CP *(KB: 2009-reischuk-maintaining-state-in-propagation-solvers)* | A controlled comparison: one Gecode core under three policies. Trailing is "generally faster", by under 2× in almost all cases. Copied domains win slightly above about 40 % of variables modified per fixpoint, and trailing wins 24× at 0.52 % (Radiotherapy). The hybrid at recomputation distance 10 needs a median 20 % of trailing's peak memory [meas]. A hybrid must untrail to a copy above the common ancestor before recomputing [obs]. | The direction matches ours. Their 40 % is a share of variables, not of state bytes, so it is no numeric threshold for us. Their memory result is the reverse of ours; we infer, without an isolating measurement, that our large state and deep trees cause this (§2). |
| Tack 2009, thesis *(KB: 2009-tack-constraint-propagation)* | Copying "easily supports arbitrary exploration strategies". Recomputation must replay branching descriptions, not alternative numbers. The trail's order "can be useful for … conflict analysis" [obs]. | The basis of D17's decisions as constraints. |
| Choi, Henz, Ng 2001, CP (doi:10.1007/3-540-45578-7_17) | Coarse trailing competes with copying. Batch recomputation helped in every tested Figaro case. On 510-S-Queens, switching policy by depth beats every fixed policy [meas, slow prototype]. | Hybrids are established, on narrow evidence. |
| Lagerkvist, Schulte 2007, CP *(KB: 2007-lagerkvist-advisors-for-incremental-propagation)* | Advisors are essential for the complexity of some propagators, notably large-arity support-based ones, but eager use is wasteful [meas]. | Our AC* is support-based; the other classes need only coarse events (§3.4). |
| Gecode source, `search.hh:116–119` and `search/seq/path.hpp:229–290` | c_d = 8, a_d = 2, batched recomputation, the last-alternative optimisation (LAO). The experimental A*/CABS clones every child and ignores c_d and a_d [obs]. | Frontier search wants independent states. |

Every solver surveyed after Gecode uses trailing: Choco, OR-tools, CP-SAT,
toulbar2, Chuffed, Pumpkin and Huub. No measured comparison of trailing
against copying was found for them in the surveyed material.

Search other than DFS on these solvers takes one of two routes:
- untrail to an ancestor and batch-replay (toulbar2 HBFS,
  `tb2solver.cpp:4379–4475`; MaxiCP best-first);
- build a fresh model (CP-SAT LNS).

The Rust solvers Pumpkin and Huub keep explanations on their trail [obs]. This
survey found no later controlled comparison than Reischuk et al.

## 2. Measurements

**Set-up.**
- **Search:** DFS branch and bound from the RN_LLVM upper bound, with NC and
  AC* (round 2), using both d-way `Assign` and binary `x = a` / `x ≠ a`
  branching.
- **Cases:** uniform n = 1000, d = 16 (the D17 reference size); regalloc
  n = 500 with 16 registers; two 16-label grids (12×12 random and 30×30
  truncated linear); and one small case that completes.
- **Budgets and repetitions:** the same node budget for every policy, five
  repetitions, and a counting allocator for peak memory. Apple M1 Max,
  release build, i64 costs.

**The policies, all executed:**
- **T** is trailing as today.
- **G** is an adaptation of Gecode's copying plus recomputation: its rules for
  when to copy, LAO with copy consumption, batched recomputation that includes
  the next alternative, and adaptive midpoint copies. It is run with c_d = 8
  and 32, and with adaptive copying turned off. Two mechanics differ from
  Gecode (§6).
- **P** is pure copying at every branch.
- **"-compact"** variants copy only the live residual graph and share frozen
  data within the DFS worker.

The copying modes keep no undo history, but they still pay for change
notifications. Every policy reuses AC* residues as validated hints.

**Elapsed time as a multiple of T** (median of 5; the spread is about 1 %):

| case | branching | T ms | P | P-compact | G8 | G32 | G8-compact |
|---|---|---:|---:|---:|---:|---:|---:|
| uniform n1000 | d-way | 1 277 | 1.34 | 1.02 | 1.67 | 1.67 | 1.34 |
| uniform n1000 | binary | 1 154 | 1.26 | 1.06 | 1.35 | 1.41 | 1.14 |
| regalloc n500 | d-way | 1 516 | 3.90 | 1.17 | 3.66 | 3.64 | 1.13 |
| regalloc n500 | binary | 2 090 | 2.24 | 1.13 | 2.25 | 2.21 | 1.16 |
| grid 12×12 | d-way | 1 069 | 1.03 | 0.98 | 1.74 | 1.74 | 1.70 |
| grid 12×12 | binary | 1 004 | 1.01 | 0.99 | 1.31 | 1.45 | 1.29 |
| grid 30×30 | d-way | 6 018 | 1.01 | 1.01 | 1.00 | 1.00 | 1.00 |
| grid 30×30 | binary | 3 619 | 1.02 | 1.04 | 1.03 | 1.05 | 1.05 |
| complete n40 | d-way | 402 | 0.99 | 1.00 | 1.16 | 1.17 | 1.16 |
| complete n40 | binary | 370 | 0.99 | 1.01 | 1.17 | 1.17 | 1.17 |

**Peak allocated MB, d-way** (binary peaks differ):

| case | T | P | P-compact | G8 | G32 | G8-compact |
|---|---:|---:|---:|---:|---:|---:|
| uniform n1000 | 11 | 838 | 537 | 118 | 42 | 75 |
| regalloc n500 | 55 | 3 910 | 2 143 | 565 | 214 | 299 |
| grid 12×12 | 1.3 | 6.5 | 4.6 | 2.5 | 2.0 | 1.4 |
| grid 30×30 | 3.7 | 100 | 98 | 20 | 13 | 18 |

**Further observations** [meas]:

- **Per-node cost in T.** Propagation costs 17–584 µs per node, while undo
  costs 1.8–19 µs per backtrack.
- **Replay cost in G.** Amortised extra propagation per replayed level is
  5–55 µs, near zero on the 30×30 d-way grid; it is a derived statistic, not a
  timing of single levels. G's extra propagation reaches +74 % of T's on the
  12×12 grid. Without adaptive copies, d-way G rises to 2.4–2.5× T.
- **Residues.** Discarding residues on restore makes G8 1.5–1.6× slower than
  reusing them as validated hints (2.1–2.7× T). Keeping useful residues is
  sound performance advice, not a semantic requirement; created-edge records
  must still be reset when their identity changes.
- **Copy cost depends on layout.**
  - On uniform n1000, a copy with today's nested vectors is
    allocation-bound: about 87 µs, against 25 µs from flat Δ and unary
    arrays. Round 2 gave both sides the flat layout.
  - A full copy of regalloc's 7.3 MB state costs about 230 µs, against
    3.2 µs (d-way) or 6.3 µs (binary) for a compact one.
- **Live against frozen data.** At the states DFS copies, the visit-weighted
  median live residual is 0.3–2.3 % of a full copy on the sparse cases, but
  about 60 % on the 30×30 grid. Along a whole path, compact copies still sum
  to 36–74 % of full copies.
- **The trail.** Each entry is 48 bytes; the mix-weighted padding is about
  half under NC and AC* and a fifth under RI-heavy reduction. The root's trail
  entries are 1.5–65 % of the peak trail (3.1 MB at n = 1000), and search
  never undoes them.
- **Replay diverges from incremental search, soundly so far as checked.**
  Among round-1 comparisons where both succeeded, batched replay reached a
  different c₀ or different domains in 2–7 %, which is D18's order
  dependence. A further 433 of 3 388 samples with NC and AC* ended in a
  replay wipeout where incremental redo succeeded; all were states where
  incremental search also reached c₀ ≥ top. Every policy reaches the same
  final upper bound, and the same optimum on the complete case. These are
  useful checks, not a proof that every intermediate replay is sound.
- **Targeted soundness check.** A separate check with RII and created edges
  passes in 1 088 of 1 088 runs (49 395 checked states): every improving
  assignment consistent with the path is kept, and no created-edge endpoint
  record had a size mismatch after a restore. The check compares sizes, not
  identities; source inspection shows rebind rebuilds all created endpoints.
  The guard against deciding an already eliminated node fired in four
  executions, two distinct occurrences repeated by G8 and G8-compact, never in
  the 360 timed runs. The prototype guard skips the decision, which relaxes
  the path; the target design retreats instead (§5).

## 3. The concerns, tested

### 3.1 Change volume decides the winner

**Partly.** What decides it here is the ratio of propagation cost to
restoration cost, more than change volume as such. Propagation dominates, so
recomputation, which buys memory with extra propagation, is the wrong trade on
these cases. Undo and a compact copy are both cheap. Stronger bounds such as
EDAC and VAC make propagation dearer, but they also change tree size and the
savings from batching, so their effect is not simply against recomputation;
§6 lists reruns that could change the ranking.

### 3.2 Trailing makes propagator state harder

**True in general, and confirmed in our engine through coupling.** Trailing
solvers with incremental propagator state need backtrack hooks (Pumpkin
`notify_backtrack`, Huub `advise_of_backtrack`, CP-SAT reversible classes)
[obs].

Our classes keep little persistent state:
- queues are cleared on every run;
- NC resets `pruned_at`;
- AC* residues are untrailed hints, validated before use (Lecoutre & Hemery,
  IJCAI 2007).

The engine, however, learns what changed by reading the trail
(`changes_since`, `working.rs:722`; `propagation.rs:196–239`):
- the fixpoint mark doubles as evidence that residues are still trusted
  (`propagation.rs:212`);
- AC*'s `set_up` counts the edges created since a mark to tell which
  endpoint records are valid (`propagation/edge_projection.rs:95–150`);
- `Mark` is a bare length (`working.rs:244`), so loading another state into
  an engine would break these assumptions silently.

A separate forward change feed removes the dependence on retained undo
history. It does not remove cache invalidation by itself: undo still expands
domains, and created edge ids are reused. The engine therefore needs an
explicit history token, which is part of the design.

### 3.3 Trailing ties global state to the search node

**Supported as stated, and the remedy is architectural.** Gecode's CABS was
easy because a `Space` is a self-contained value [obs]. `WorkingGraph`
already owns its trail, but that is not enough:
- `Engine` is not `Clone` and remembers graph-history facts;
- the derived `Clone` copies the trail and the observer (`working.rs:268–306`);
- created-edge ids mean something only inside one graph.

What delivers the Gecode property is an explicit, complete fork: an
independent state without history, with defined treatment of engine scratch,
observers, created edges and frozen reconstruction data (§5). With it,
strategy code holds states as values. DFS, LDS, restarts, HBFS, stealing and
LNS also work from paths plus replay (toulbar2, MaxiCP) [obs]. Beams want
both forms (§2).

### 3.4 Detailed change information is rarely needed

**Supported for three of our four classes.** Hard propagation, the
reductions and NC use only the node or edge that changed
(`propagation/hard.rs:114`, `reductions.rs:157`, `unary_projection.rs:105`).

AC* uses per-option detail to limit support checks to pending values, but it
still loops over every option of its own (`edge_projection.rs:261`). toulbar2
runs AC from variable-level queues plus residues, with no per-value delta
[obs]. Which form pays for AC* is a measurement, and it can stay behind the
engine's change feed. No advisor hierarchy is warranted.

### 3.5 A trail gives conflict analysis

**Right in practice, with a correction.** Learning needs an append-only
implication log with decision levels and reasons, not an undo log. LCG
solvers merge the two because it is cheap (Chuffed, CP-SAT, Pumpkin, Huub)
[obs].

Our trail stores old values, not reasons; reasons go only to the observer
(`working.rs:558`, `working.rs:1026`). Batched replay does not reproduce
search's levels, so learning would need per-decision replay or explicit level
markers.

For PBQP:
- **Hard (∞) conflicts:** explanations start from the immutable ∞ masks, but
  they still depend on earlier removals, which may themselves be
  bound-dependent, and, after RI, RII or RM, on eliminated domains and derived
  matrices.
- **Cost conflicts:** there are precedents for backjumping (Zivan & Meisels
  2007), core-based WCSP (Delisle & Bacchus 2013) and LP-bound explanations
  (CP-SAT). We found no EPT-based 1UIP learning in the surveyed material
  [obs].

Restoration does not decide whether learning pays. A trail aligned with
decision checkpoints is, however, the natural host for a levelled log, so the
design settles the contracts that keep that path open.

### 3.6 Trailing is trickier in Rust

**Not for this state.** The graph owns its vectors and a typed enum of old
values, addressed by stable ids, and the EPT kernel is its only writer
[obs, `working.rs:269–292`; Δ and unary are still nested today, flat in the
prototype and the target]. The awkward parts are reversing swap-removals and
releasing created edges in order. Both exist and are tested.

## 4. Options

The target column states goals the redesign must meet and verify, not
measured results.

| Criterion | Trail as today | Copy + recompute (Gecode) | Compact pure copy | Target design (goals) |
|---|---|---|---|---|
| DFS time | best | 1.0–3.7× | 0.98–1.17× | = trail |
| DFS memory | lowest | 1.1–11× trail | 2.5–48× trail | ≤ trail (compact entries, root history dropped) |
| Beam, CABS, A* | W replays per layer | natural | needs shared frozen data | fork or path replay per strategy |
| HBFS, LDS, stealing | path + replay | nearest copy + replay | path + replay | path + replay, snapshot cache |
| Engine coupling | change feed is the trail | simple | simple | separate feed and history token |
| Conflict analysis | log can attach | needs per-decision replay | needs per-decision replay | log aligned with decision checkpoints |

## 5. Target design

The six parts below are the end state. Each lists the contract it must meet;
these contracts belong to this redesign, not to later work. None of them needs
a generic restoration-policy framework, copy-on-write pages, persistent arenas
or an advisor hierarchy.

### 5.1 Engine change feed and history token

The graph emits forward changes (today's `GraphChange` payloads, in FIFO
order) into a buffer; undo writes nothing to it.
- Every interested class receives every change, including changes from
  decisions applied before a propagation run. The engine drains the buffer at
  the start of each run.
- Undo, load and fork discard pending changes from the abandoned suffix.
- The engine trusts cached data only under a **history token**. Undo past a
  checkpoint, load, fork and root-history reset each produce a new token;
  equal trail lengths never establish continuity.
- Created-edge endpoint records are reset by identity (a generation per
  created edge), installed before any notification can touch that endpoint.
- Residues are always validated hints.

Propagation returns one of three outcomes: **stable** (fixpoint), **failed**,
or **partial** (stopped by a limit with sound but unfinished work). Initially
fork and checkpoint require a stable or failed state; a partial state can only
be undone. This is an explicit contract, not an omission.

### 5.2 Flat numeric storage

Δ and unary costs live in one contiguous array each, with per-edge and
per-node offsets, as in the prototype. Production propagation throughput and
full-fork cost are measured before and after. Domains and adjacency are packed
only where a measurement shows a benefit. The fork cost is whatever the
complete fork measures, not an assumed few memcpys.

### 5.3 Compact, exact trail

- Entries are packed (narrower ids, `EdgeMoved` split or narrowed). Widths are
  checked against representable limits and fail loudly rather than narrow
  silently.
- Every overwritten Δ, unary, projected and c₀ value is kept, including
  repeated writes, so i64 and f64 restore exactly. Saving only the moved
  amount is wrong for f64.
- Root history is dropped at the search root only after its notifications
  are delivered, the proof and root baseline are captured, and caches and
  checkpoints are reset. Nothing may keep an offset into discarded history.
- D19's listable moves, including unary → c₀ moves, stay available through a
  separate optional move journal. Neither the undo log nor the change feed
  serves that role.
- Saving a value once per level is an experiment, adopted only if it earns its
  complexity.

### 5.4 `SearchState`, decisions and fork

`SearchState` is an owned value holding the graph, the engine and a private
trail. `apply`, `propagate`, checkpoints, `undo_to`, guarded batched `replay`
and `fork` form its interface.

**Fork** returns a complete, independent, history-free state:
- It owns all mutable data: domains, Δ, unaries, projected amounts, c₀,
  adjacency and slots, buckets, elimination membership and records, and the
  graph-local created-edge mapping.
- It keeps frozen reconstruction data and the Δ of disconnected edges that
  elimination records use, as well as live residual data.
- Immutable matrices, metadata and source records (including RII/RM derived
  matrices) are shared through `Arc`, so their lifetime survives the parent's
  undo or destruction. Each fork owns its handle list, offsets and mutable
  overlays; `Arc` solves lifetime, not the meaning of graph-local indices.
- Deep copy of mutable state plus shared immutable data is a correct end
  state. The DFS-only compact scatter is not a fork.
- The engine gets fresh queues and copies residues as validated hints. No
  mutable queue or residue array is shared between states.
- Observers, worker and proof ids, statistics and the incumbent are session
  services, rebound explicitly, never duplicated with graph history. Replayed
  kernel events carry a recomputation flag, so statistics and proofs do not
  count them as new exploration.
- The solver state stays `Send` for i64 and f64; custom observers and cost
  bounds are constrained at the parallel entry point. Scoped borrowing of the
  immutable instance is enough.

**Checkpoints** are scoped to one state's history token. Undo past a
checkpoint, load, fork and root reset invalidate it; a stale checkpoint never
becomes valid again because another suffix has the same length. Strategies
never hold raw marks.

**Replay** applies a saved path from an ancestor:
- If a suffix decision targets a node that is already eliminated, replay
  retreats to an ancestor where every suffix target is live (or the targets
  are protected from elimination). It never skips the decision. Reconstructed
  assignments are checked against the saved path, including after a changed
  cutoff and midpoint reduction.
- `Assign` and `Remove` keep their idempotence and failure semantics, and
  replay never modifies frozen eliminated fields.
- Batched replay starts a new local history; it cannot recover the original
  intermediate fixpoints or levels.

**Certificates** extract equivalently after fork and restore. They still
return `None` with created edges, as today; restoration adds no RII
certificate system, but keeps the data and hooks for the planned elimination
proofs.

### 5.5 Open nodes and bounds

An open node is a decision path, a bound, and an optional snapshot.
- Bounds and snapshots are bound to the instance, the explicit path, the
  assumptions and the cutoff context. A bound valid under cost < U stays
  usable under a tighter cutoff, not under a relaxed U or different
  assumptions. The same holds for root pruning and root snapshots.
- When replay yields a weaker c₀ than the stored bound, the maximum of both
  stays valid.
- f64 pruning keeps its tolerance and normalised cost scale.
- The exact `prefix_cost` stays separate from c₀, as D17 already requires.
  Replay is not assumed to reproduce the same state, and no path-independent
  residual key is assumed.
- Each strategy chooses replay, fork or both. The prefix store and snapshot
  cache are built with the first frontier consumer, against these semantics.

### 5.6 Readiness for conflict analysis

- Direct decision removals share a `DecisionId`.
- Propagated removals carry a typed reason that can name several antecedents,
  the inference order or version, and the cutoff and assumption scope.
- Eliminated-domain and derived-matrix evidence stays alive while any reason
  that refers to it can still be consumed. Future reason and proof handles
  keep the referenced version or immutable record, not a reusable edge index.
- Checkpoints are decision levels only at actual decision boundaries, not at
  snapshot or materialisation points. Sequential replay can regenerate levels,
  given the retreat policy of §5.4; batched replay cannot.
- Full-path nogoods carry cutoff and scope guards.

These interfaces are settled now. A production implication graph and a 1UIP
analyser remain separate research; nothing here shows that learning will pay.

## 6. Plan

Each item is a task with checkable completion. The order puts the semantic
contracts first and the unmeasured trail encoding after the fork, so that an
encoding choice cannot delay the core architecture.

1. **Record D17 and update its consumers.** Record §5's contracts in the
   brief. Update pbqp-025 and other references that still promise
   strategy-facing raw marks and `Clone` (brief D17, task 025).
2. **Separate the engine's change feed** (§5.1), with the history token and
   identity-based endpoint reset. Heuristic output stays byte-identical
   (`tests/heuristic_results.rs`). Tests cover undo with pending changes and
   reuse of a created-edge id by a same-sized unrelated edge. D19's move
   access is kept.
3. **Flat Δ and unary storage** (§5.2). EPT, certificate and reconstruction
   behaviour and exact i64/f64 undo are preserved; propagation and full-copy
   throughput are compared on the existing bounded cases. Packing domains or
   adjacency only with a measured benefit.
4. **pbqp-025, rescoped: `SearchState`, explicit decisions, guarded replay and
   the complete fork** (§5.4, §5.5 semantics, §5.6 interfaces). Tests cover
   fork isolation after parent drop, parent undo and sibling mutation;
   independent engines and services; invalid checkpoints; path-faithful
   replay with the retreat fallback; cutoff scope; certificates where
   supported; and compile-time `Send`.
5. **The shared incumbent**, a separate task tested on its own.
6. **Compact trail and root-history reset** (§5.3). Measure actual bytes and
   throughput; restoration stays exact. Save-once only if the experiment earns
   it.
7. **With the first frontier consumer (S3 or S5):** the path-prefix store,
   incremental common-prefix replay and the snapshot-cache policy, including
   one production fork and replay exercise. These are consumer algorithms, not
   repairs to the fork.

Conflict analysis stays out of this chain. Its contracts are in items 1–4; a
levelled implication log, explanations from hard ∞ conflicts and path nogoods
form a later research slice.

## 7. Limitations and reruns

- **Coverage.** Synthetic instances only: five cases, one machine, i64 costs,
  one selection rule, NC and AC* only in the timed runs (RII and RM only in
  the correctness check), budgets of 10–20 k nodes, and one complete case.
  Real LLVM dumps, CELAR and ProteinDesign, f64 costs and other tree shapes
  could change the ranking.
- **G is an adaptation of Gecode, not a transcription:**
  - consumed LAO stack entries are kept rather than compressed at the next
    push, which adds bookkeeping in close timings;
  - alternatives are pruned dynamically by the stored bound, so LAO fires more
    often than in literal Gecode, and Gecode's BAB incumbent-constraining of
    saved spaces is not reproduced.
- **Unfairness against copying:**
  - copying modes still write the full 48-byte records as notifications
    (0.5–1.7 % of time);
  - the compact gather walks all nodes;
  - pooled unused buffers keep their capacity, which inflates reported
    memory;
  - full copies carry dead Δ that certificates may read;
  - the layouts were designed for trailing.

  These could reverse near ties; they do not show a faster, smaller copying
  implementation exists.
- **Unfairness against trailing:**
  - compact snapshots depend on frozen bytes kept in their DFS worker, so
    their timings do not transfer to an independently owned fork;
  - trail entries were not packed.
- **Not measured:** the complete fork of §5.4 with its own engine; the beam
  used full snapshots and one rebound scratch engine. A copy-first layout,
  persistent frozen structures, copy-on-write blocks, save-once entries and
  incremental beam replay were not tried.
- **Rerun the comparison** when EDAC or VAC lands, on real corpora, and
  before the frontier work in plan item 7. §8 is the EDAC rerun on real
  corpora (pbqp-058). VAC remains a rerun trigger.

## 8. Rerun before HBFS (pbqp-058)

This rerun asks how HBFS should restore an open node: by batched replay of
its path from the search root, by forking a snapshot, or by a mix. It answers
under the default configuration on both benchmark tracks, before sequential
HBFS (pbqp-059) is built. Unlike §1–§7, it measures the production
`SearchState::replay` and `fork` (§5.4), not a prototype policy.

**Provenance.**
- 2026-11-12, campion commit `97c7ec5`.
- Probe code on branch `probe/pbqp-058`, never merged: frontier hook,
  measurement and summary at `8a65e90`, results at `665b202`. The decision
  criteria were committed first, at `ee02bdd` (17:03), before any timed run.
- Apple M1 Max, 64 GB, macOS 27.0.1, on AC power. rustc 1.98.1, release
  build, i64 costs. One process at a time.
- **Machine load.** Other sessions kept the machine busy throughout, and
  waiting more than two hours did not bring it quiet. The reported set,
  `results/final`, takes 14 instances from a run at 20:06–20:14. The four
  instances a load spike hit then (CELAR6-SUB1, BZ2_compressBlock.2,
  mpi_miller_rabin, sqlite3GenerateConstraintChecks) come from a rerun at
  21:52–21:58, once other processes used under 2.5 cores. Every process over
  0.5 s in the reported set got 0.80–1.00 of a core (CPU time over wall
  time). The shorter ones ran under a load average of 37–60, with no
  per-process measure. A first full run under heavy load (one-minute load
  average 136–259, median 0.65 of a core) is kept in `results/run1`. It
  inflates the times, up to 4× on sqlite, and is only a partial check: its
  sqlite replay hit the 120 s guard after one of the three collected samples
  (64 targets against 256 in `results/final`). The criteria still give the
  same decision on all three data sets.

**Settings.**
- `pbqp.dfs_bab_wdeg_edac`: binary branching, dom/wdeg with last-conflict,
  EDAC with a budget of 10,000 repairs, RII and RM off. The RN_LLVM seed is
  passed as a warm start, which gives the same incumbent, value order and
  search: the frontier on regalloc-30-1 is identical. It also keeps RN's
  allocations out of the measured peak.
- Limits: 100,001 nodes or 60 s. The frontier is sampled at 100, 1,000,
  10,000 and 100,000 nodes, whichever are reached. All 18 instances stopped
  by proof or by the node limit.
- Instances: every track instance on which pbqp-049's run of the default
  searched at least 100 nodes. The class sizes are in Table 8.1.
- Targets: every open node of a sample, up to 64. Above 64, the first 32 in
  HBFS order (least bound, ties to the greatest depth) and 32 drawn from the
  rest with seed 58. 919 targets in all.
- Timing: one warm-up pass, then 3 timed passes in the same order. Each
  target keeps its median wall time.

**Method.**
- **Frontier (phase A).** A hook in DFS records every open branch that the
  incumbent's bound does not prune: the path prefix, the decision, the
  branch's bound and the parent's c₀. With binary branching each open frame
  holds one `Remove`, and a freshly opened frame also holds its `Assign`.
  t_node is DFS µs per node between the first and last sample, or the run's
  mean when there is only one sample.
- **Worker (phase B).** A `SearchState` with the same settings propagates the
  root to its fixpoint at the seed's bound, then drops its root history, as
  DFS does. Restores prune at the sample's upper bound.
- **R** replays the whole path on one long-lived worker. Its time includes
  undoing the previous restore. Decisions replayed = depth.
- **F** forks the parent's snapshot, applies the decision and propagates.
  The parent snapshot is prepared untimed, by batched replay of the parent's
  path and a fork. All of a sample's snapshots are held during its passes and
  dropped before the next sample. Decisions replayed = 1. Each snapshot
  serves one child under binary branching, so a real HBFS would move it
  rather than fork it again. F's time is an upper bound on that, while its
  memory is a lower bound, since snapshots of nodes pruned before their
  restore also cost memory.
- **M8 and M32** fork the deepest snapshot at a depth that is a multiple of
  k, at or above the parent, then replay the rest of the path on the fork.
  Decisions replayed = depth − snapshot depth.
- **Memory.** A byte-counting allocator gives each fork's size as the change
  in live bytes, and each process's peak after the instance is read. The
  memory of a policy's store is taken at the largest sample: the path store
  (distinct prefixes and open-node records) plus snapshots. The snapshot part
  is the number of distinct snapshot depths that the whole frontier needs ×
  the mean measured snapshot. Process peak RSS includes the instance and RN's
  transient, so allocator peaks are the cleaner comparison.
- **Z.** toulbar2's HBFS counts NodesRecompute += depth per restore and
  adapts Z to keep NodesRecompute/Nodes in [5 %, 10 %], with Z ≤ 2¹⁴ *(KB:
  2022-beldjilali-parallel-hybrid-best-first-search, Algorithm 1)*. At a node
  ratio ρ, a restore at mean depth d̄ is followed by a dive of d̄/ρ nodes.
  With e_X = t_X / t_node, the cost of a restore in DFS nodes, the share of
  time spent restoring is s_X(ρ) = e_X / (e_X + d̄/ρ). This is derived from
  measured costs; HBFS itself was not run.

**Criteria, fixed before the runs** (`probe-058/criteria.md`, `ee02bdd`):

> **Definitions.** Per instance: d̄ is the mean depth (decisions from the
> search root) of the restored targets. t_node is DFS µs per node from phase
> A, taken between the first and last sample to exclude setup, or as the
> run's mean when there is only one sample. t_X is the median restore time of
> policy X. e_X = t_X / t_node, the cost of a restore in DFS nodes. At the
> HBFS node-ratio target ρ, the dive length per restore is L = d̄/ρ, so the
> time share of restoration is s_X(ρ) = e_X / (e_X + d̄/ρ).
>
> **C1, replay only.** If the class median of s_R(10%) is at most 10% in
> every class, and no instance exceeds 20%, HBFS restores by batched replay
> from the search root, adapts Z by the toulbar2 node-count rule, and keeps
> no snapshot cache.
>
> **C2, cache.** Otherwise, take the first policy in the order M32, M8, F
> that meets C1's thresholds in every class, with snapshot memory at the
> largest sample of at most 256 MB per instance. It becomes HBFS's snapshot
> cache, with replay as the fallback. If none qualifies, choose replay and
> record the classes where restoration costs more than 10% as an S3 risk.
>
> **C3, simplicity.** A policy displaces a simpler one only if it is at
> least 1.25× faster in some class where the simpler one fails C1. The
> simplicity order is R, then M32, then M8, then F.
>
> **Recorded, not decisive.** Also record: the dive length that time-based
> adaptation would need, 9·e_R, against the 2^14 cap; how many restores fail
> under the sample's upper bound; and the fraction where replayed c₀ < stored
> bound (§5.5 keeps the maximum).

**Table 8.1. Time per restore by class** [meas]. Each cell is the range of
per-instance medians, in µs. "Replayed" is the mean number of decisions
replayed; it is d̄ for R and 1 for F.

| class | instances | targets | d̄ | t_node | R | F | M8 | M32 | replayed M8 | replayed M32 |
|---|---:|---:|---|---|---|---|---|---|---|---|
| public WCSP | 5 | 76 | 4.7–22.2 | 35–240 | 61–3 135 | 17–1 028 | 18–1 440 | 77–2 861 | 1.0–4.3 | 4.7–14.0 |
| regalloc | 4 | 64 | 6.5–10.3 | 21–48 | 35–114 | 18–36 | 35–107 | 50–144 | 2.5–4.1 | 6.5–10.3 |
| grid | 4 | 35 | 4.6–6.6 | 60–70 | 53–106 | 34–57 | 59–121 | 80–122 | 2.6–4.6 | 4.6–6.6 |
| compiler | 5 | 744 | 10.1–60.5 | 7.4–371 | 101–53 269 | 32–11 922 | 56–13 387 | 146–29 844 | 2.9–4.4 | 10.1–16.0 |

**Table 8.2. Share of time restoring, and memory, by class** [meas, and
derived for s]. s columns are class medians at ρ = 10 %, except "worst s_R",
the largest instance value. Memory is the range over instances, in MB:
"snapshot" is one fork, "store" is a policy's memory at the largest sample,
and "peak" is the allocator's process peak.

| class | e_R | s_R | s_F | s_M8 | s_M32 | worst s_R | snapshot | F store | M8 store | M32 store | peak DFS | peak R | peak F | peak M8 | peak M32 |
|---|---|---:|---:|---:|---:|---:|---|---|---|---|---|---|---|---|---|
| public WCSP | 1.8–13.0 | 2.7 % | 1.0 % | 1.5 % | 3.4 % | 8.9 % | 0.1–4.9 | 0.2–205 | 0.1–29 | 0.1–9.8 | 0.1–7.5 | 0.1–6.2 | 0.5–217 | 0.3–41 | 0.2–21 |
| regalloc | 1.7–2.6 | 2.5 % | 0.9 % | 2.4 % | 3.3 % | 2.7 % | 0.1 | 0.2–0.7 | 0.1–0.2 | 0.1 | 0.1–0.2 | 0.1–0.2 | 0.3–1.3 | 0.3–0.5 | 0.2–0.4 |
| grid | 0.8–1.8 | 2.5 % | 1.2 % | 1.9 % | 3.1 % | 3.6 % | 0.1 | 0.5–1.0 | 0.1–0.2 | 0.1 | 0.2–0.3 | 0.1–0.2 | 0.8–1.3 | 0.3–0.5 | 0.3–0.4 |
| compiler | 6.4–143 | 11.9 % | 4.1 % | 7.3 % | 14.9 % | 23.8 % | 0.2–75 | 1.3–9 341 | 0.6–1 341 | 0.2–373 | 0.3–106 | 0.2–91 | 1.8–4 953 | 1.2–1 436 | 0.6–543 |

R's path store stays under 12 kB on every instance.

**Table 8.3. Per instance** [meas, and derived for e and s]. Times are
median µs. F gives the fork and the rest (apply and propagate) in
parentheses; M_k gives the decisions replayed. Store is MB at the largest
sample.

| instance | samples (open nodes) | d̄ / max | t_node | R med / p90 | F (fork + rest) | M8 (replayed) | M32 (replayed) | snapshot | F / M8 / M32 store | e_R | s_R 10 % / 5 % | s_F / s_M8 / s_M32 | 9·e_R |
|---|---|---|---:|---|---|---|---|---:|---|---:|---|---|---:|
| CELAR6-SUB0 | 100(2) | 9.0 / 9 | 198 | 493 / 728 | 483 (20 + 463) | 493 (1.0) | 555 (9.0) | 0.2 | 0.2 / 0.2 / 0.2 | 2.5 | 2.7 / 1.4 | 2.6 / 2.7 / 3.0 | 22 |
| CELAR7-SUB0 | 100(3) | 4.7 / 11 | 168 | 759 / 1 241 | 75 (22 + 53) | 121 (2.0) | 1 077 (4.7) | 0.3 | 0.8 / 0.5 / 0.3 | 4.5 | 8.9 / 4.6 | 1.0 / 1.5 / 12.1 | 41 |
| CELAR6-SUB1 | 100(8) … 100k(3) | 22.0 / 63 | 208 | 1 180 / 2 445 | 101 (24 + 78) | 560 (3.3) | 726 (9.8) | 0.3 | 0.6 / 0.6 / 0.6 | 5.7 | 2.5 / 1.3 | 0.2 / 1.2 / 1.6 | 51 |
| cap131 | 100(43) | 22.2 / 43 | 240 | 3 135 / 3 477 | 1 028 (504 + 511) | 1 440 (4.3) | 2 861 (14.0) | 4.9 | 205 / 29 / 9.8 | 13.0 | 5.6 / 2.9 | 1.9 / 2.6 / 5.1 | 117 |
| example | 100(7) | 6.4 / 12 | 35 | 61 / 99 | 17 (12 + 4.9) | 18 (3.0) | 77 (6.4) | 0.1 | 0.4 / 0.1 / 0.1 | 1.8 | 2.7 / 1.4 | 0.8 / 0.8 / 3.4 | 16 |
| regalloc-20-1 | 100(6), 1k(4) | 6.5 / 12 | 21 | 35 / 81 | 20 (13 + 7.0) | 35 (2.5) | 50 (6.5) | 0.1 | 0.2 / 0.1 / 0.1 | 1.7 | 2.5 / 1.3 | 1.5 / 2.5 / 3.5 | 15 |
| regalloc-20-2 | 100(3) | 9.0 / 13 | 38 | 72 / 80 | 18 (13 + 4.9) | 60 (3.7) | 98 (9.0) | 0.1 | 0.2 / 0.1 / 0.1 | 1.9 | 2.1 / 1.0 | 0.5 / 1.7 / 2.8 | 17 |
| regalloc-30-1 | 100(11) … 10k(4) | 6.8 / 15 | 48 | 92 / 126 | 36 (24 + 11) | 102 (3.8) | 127 (6.8) | 0.1 | 0.3 / 0.2 / 0.1 | 1.9 | 2.7 / 1.4 | 1.1 / 3.0 / 3.7 | 17 |
| regalloc-30-2 | 100(8) … 100k(9) | 10.3 / 23 | 45 | 114 / 149 | 35 (21 + 14) | 107 (4.1) | 144 (10.3) | 0.1 | 0.7 / 0.2 / 0.1 | 2.6 | 2.4 / 1.2 | 0.8 / 2.3 / 3.0 | 23 |
| grid-8x8-1 | 100(7) | 4.9 / 9 | 60 | 106 / 173 | 57 (21 + 36) | 59 (2.6) | 122 (4.9) | 0.1 | 0.5 / 0.2 / 0.1 | 1.8 | 3.5 / 1.8 | 1.9 / 2.0 / 4.0 | 16 |
| grid-8x8-2 | 100(7) | 4.6 / 8 | 61 | 104 / 197 | 34 (20 + 14) | 121 (4.6) | 119 (4.6) | 0.1 | 0.6 / 0.1 / 0.1 | 1.7 | 3.6 / 1.8 | 1.2 / 4.2 / 4.1 | 15 |
| grid-9x9-1 | 100(6), 1k(5) | 6.6 / 13 | 64 | 68 / 199 | 53 (26 + 27) | 83 (3.7) | 98 (6.6) | 0.1 | 0.6 / 0.2 / 0.1 | 1.1 | 1.6 / 0.8 | 1.2 / 1.9 / 2.3 | 10 |
| grid-9x9-2 | 100(10) | 5.6 / 10 | 70 | 53 / 119 | 39 (25 + 13) | 76 (4.0) | 80 (5.6) | 0.1 | 1.0 / 0.2 / 0.1 | 0.8 | 1.3 / 0.7 | 1.0 / 1.9 / 2.0 | 7 |
| ecjpake_zkp_write | 100(7) … 100k(7) | 10.1 / 27 | 7.4 | 101 / 116 | 32 (25 + 7.3) | 56 (2.9) | 146 (10.1) | 0.2 | 1.3 / 0.6 / 0.2 | 13.6 | 11.9 / 6.3 | 4.1 / 6.9 / 16.3 | 122 |
| convertToWithoutRowidTable | 100(35) … 100k(39) | 20.5 / 53 | 24 | 883 / 1 011 | 257 (244 + 11) | 393 (4.4) | 1 262 (15.0) | 1.6 | 62 / 12 / 3.3 | 37.1 | 15.3 / 8.3 | 5.0 / 7.5 / 20.5 | 334 |
| BZ2_compressBlock.2 | 100(101) … 100k(77) | 60.5 / 137 | 193 | 8 660 / 9 143 | 2 679 (2 638 + 34) | 2 976 (4.3) | 4 003 (15.5) | 20 | 1 543 / 241 / 80 | 44.8 | 6.9 / 3.6 | 2.2 / 2.5 / 3.3 | 403 |
| mpi_miller_rabin | 100(13) … 100k(13) | 10.6 / 27 | 204 | 1 306 / 1 748 | 397 (268 + 127) | 1 715 (4.2) | 1 810 (10.6) | 2.5 | 32 / 9.8 / 2.5 | 6.4 | 5.7 / 2.9 | 1.8 / 7.4 / 7.8 | 58 |
| sqlite3GenerateConstraintChecks | 100(101) … 100k(125) | 46.0 / 142 | 371 | 53 269 / 85 209 | 11 922 (8 654 + 3 123) | 13 387 (4.4) | 29 844 (16.0) | 75 | 9 341 / 1 341 / 373 | 143.4 | 23.8 / 13.5 | 6.5 / 7.3 / 14.9 | 1 291 |

The full tables, with p90 for every policy, process peak RSS and the
trailing-DFS baseline, are in `probe-058/results/final/summary.md`.

**Observations.**
- **The pairwise tracks restore cheaply** [meas]. Replay costs 0.8–13 DFS
  nodes per restore, and at ρ = 10 % it takes 1.3–8.9 % of time (class
  medians 2.5–2.7 %). Every policy's store stays at or under 1 MB, except on
  cap131 (205 MB of forks for 43 open nodes of 4.9 MB each, and 29 MB for
  M8).
- **On large compiler graphs replay costs scale with the graph** [meas]. On
  sqlite3GenerateConstraintChecks (90 MB worker) a replay costs 53 ms, or 143
  DFS nodes, and on BZ2_compressBlock.2 it costs 8.7 ms. Each extra replayed
  decision costs about 1.1–1.3 ms on sqlite. This is read off R, M8 and M32,
  which replay 46, 4.4 and 16 decisions [inf].
- **Fork time is mostly the copy** [meas]. A fork costs 85–150 µs per MB of
  snapshot from 0.2 MB upwards (8.7 ms for 75 MB, 2.6 ms for 20 MB), and
  about 13 µs at minimum. Propagation after it is short, so F is the fastest
  policy on all 18 instances. But a store of
  fork snapshots for 77–125 open nodes reaches 1.5 GB (BZ2) and 9.3 GB
  (sqlite), against peaks of 29 and 106 MB for trailing DFS.
- **Z fits the cap** [derived]. Time-based adaptation would need dives of
  9·e_R = 7–1 291 nodes, well under 2¹⁴ everywhere. At ρ = 5 % the compiler
  class median of s_R falls to 6.3 %, with a worst instance of 13.5 %.

**Diagnostics** [meas].
- No restore raised an unexpected `StateError` under any policy; the only
  ones were the `StateError::Failed` refusals described below.
- 47 of 919 replays fail under the sample's upper bound, so HBFS would prune
  them on restore. F fails 45 and M8 45. Of F's, 9 (3 of M8's) are refusals
  to apply a decision to a fork of a failed parent snapshot, counted as
  failures.
- In 12 of 872 stable replays, the replayed c₀ is below the stored bound
  (CELAR6-SUB1 2, regalloc-30-1 1, regalloc-30-2 9), so §5.5's maximum is
  needed.

**Decision against the criteria.**
- **C1 fails.** The compiler class median of s_R(10 %) is 11.9 %, and
  sqlite3GenerateConstraintChecks reaches 23.8 %.
- **C2: no policy qualifies.**
  - M32 fails on time (compiler median 14.9 %, convertToWithoutRowidTable
    20.5 %) and on memory (sqlite 373 MB).
  - M8 meets the time thresholds (worst instance 7.5 %), but sqlite needs
    1.34 GB.
  - F meets them (worst 6.5 %), but BZ2 needs 1.5 GB and sqlite 9.3 GB.
- **C3 is not reached.**
- **Outcome: HBFS restores by batched replay of the path from the search
  root, adapts Z by toulbar2's node-count rule (recomputation 5–10 %,
  Z ≤ 2¹⁴), and keeps no snapshot cache.** The compiler class is recorded as
  an S3 risk. Its instances above 10 % are ecjpake_zkp_write (11.9 %),
  convertToWithoutRowidTable (15.3 %) and sqlite3GenerateConstraintChecks
  (23.8 %). pbqp-059's benchmark is the real test.
- **What it changes.** Summary item 4 said frontier strategies need both
  forms, chosen per strategy. For HBFS the choice is now replay only. In plan
  item 7, HBFS's snapshot-cache policy is "none". The path-prefix store and
  common-prefix replay remain, and the fork stays the snapshot primitive for
  beams and stealing.
- **If the risk materialises** [inf]: F and M8 meet the time thresholds, so
  a byte-budgeted snapshot cache is the measured alternative. Cheaper replay
  on large graphs, or ρ nearer 5 %, would also help. None of these is decided
  here.

**Limitations.**
- The frontier is a DFS frontier, the state of HBFS's first dive, not a
  steady-state HBFS open list. Z is derived from measured costs, not from
  running HBFS.
- Snapshots are built by batched replay, not by incremental search, so their
  states can differ from those a real HBFS would hold.
- F's memory is a lower bound and its time an upper bound (see Method).
- One machine, i64 costs only, RII and RM off, VAC absent. Classes hold 4–5
  instances, and 8 instances give only one sample.
- The machine was not quiet (see Provenance). The decision is the same on
  all three data sets, but single times can be off by tens of percent.

**Reproduce.**
1. `git worktree add /tmp/p058 probe/pbqp-058` in the main checkout.
2. In `/tmp/p058`, run
   `cargo build --release -p campion-pbqp --example restore_probe`.
3. Run `probe-058/run.sh <campion>/target/bench-cache <out> all`, where
   `<campion>` is the main checkout. An optional fourth argument is a
   regular expression on instance names.
4. Run `python3 -I probe-058/restore_probe_summary.py <out>`.
5. The instance list is `probe-058/instances.tsv`, and the bench-cache files
   are named by content hash.

**Outcome in pbqp-059.** Sequential HBFS (`pbqp.hbfs_wdeg_edac`) restores by
batched replay from the root, as decided above. On the three compiler
instances flagged here (ecjpake_zkp_write, convertToWithoutRowidTable and
sqlite3GenerateConstraintChecks), neither HBFS nor
`pbqp.dfs_bab_wdeg_edac` proves the optimum within 60 s. Both end with the
same bound and incumbent, so solved count, PAR2 and bounds are unaffected.
HBFS explores 1.4× fewer nodes on ecjpake and 3.8–4.5× fewer on the two
sqlite instances. A 20 s `sample` profile of HBFS on
convertToWithoutRowidTable puts `SearchState::replay` at 0.8 % and `undo_to`
at 2.9 %; dives take 99 %, almost all of it propagation. The replay risk
therefore did not materialise. The slowdown comes from best-first order
picking shallow nodes with large residual problems, which a snapshot cache
would not change.
