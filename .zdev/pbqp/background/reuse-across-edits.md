# Reuse across graph edits: consumers and re-solve cost

Read this before proposing a change journal, listeners or any other state
that outlives one solve. It holds the measurement behind D7's decision
(pbqp-094, 2026-12-30): **do not build reuse across edits.**

## 1. Who would use it

No caller has asked for it. The records name four candidates.

| Candidate | Status | What the records say |
|---|---|---|
| Layout selection in a transformer-model compiler (Loom) | Real user, no such request | As the records summarise them, its two reports ask for wider costs, bounded runs, a checker and a component split (pbqp-123, pbqp-130, pbqp-131, [decomposition-during-search.md](decomposition-during-search.md) §1). Neither mentions editing an instance and solving again |
| Register allocation in a compiler | Hypothetical | Campion has graphs dumped from LLVM, not an integration. LLVM itself does not reuse: its `RegAllocPBQP.cpp` builds a new graph in every allocation round. Its listeners keep reduction metadata current inside one solve |
| vallmo propagators | Hypothetical | `docs/conventions.md` names PBQP bounds inside propagators as an intended use. vallmo's recorded requests are for other families. A propagator mostly removes options and backtracks, which is closer to assumptions than to a journal of edits |
| LNS inside this crate | Real, does not edit | It fixes nodes with assumptions on one immutable instance (D10) |

## 2. What was measured

- **Sample.** 16 of the 30 graphs of `benchmarks/pbqp-compiler.toml`: every
  graph with at least 16 nodes whose first solve takes at most 1 s of CPU
  time. That is 16 to 1,900 nodes. It leaves out the 12 graphs with fewer
  than 16 nodes, and the two slowest, sqlite3VdbeExec and
  sqlite3GenerateConstraintChecks. The second is the track's search-heavy
  graph (about 3,600 search nodes in pbqp-143's runs), so the sample leans
  towards graphs that finish at the root. It has no layout instance.
- **Edits.** Seeded, one edit at a time from the original graph: a changed
  cost of one option, the optimum's option at one node forbidden, an edge
  added, an edge removed, an edge's matrix replaced. Three of each per graph,
  one of each on the 1,900-node graph: 230 edits. They are synthetic; no
  compiler trace says which edits are typical.
- **Solves.** `pbqp.dfs_bab_wdeg_edac_lap` on i64 costs, one thread, at most
  1,000 search nodes. A cold re-solve builds the edited instance and solves
  it. A warm one also passes the old optimum as the warm start, where the
  edit left its cost finite.
- **Split.** Reuse could at most remove the build, the RN seed and the root's
  propagation and clique bound. The root part is a second solve stopped after
  one search node. Everything after it counts as search.
- **Conditions.** Commit 70403622, rustc 1.98.1, Apple M1 Max, process CPU
  time, medians of three passes (two on the largest graph) over interleaved
  first solves and re-solves. The one-minute load was 66 before and 125
  after, so **these are readings under load**; repeated solves differed by
  14% in the median and by up to 2.9 times. The final run took 32 s of CPU time.

## 3. Results

224 of the 230 edits were solved to optimality, cold and warm, within the
node limit. Brackets give the least and greatest value.

| Quantity | Median [range] |
|---|---|
| Cold re-solve / first solve | 1.00 [0.84, 2.50] |
| Cold re-solve | 0.93 ms [0.20, 470] |
| Share of a cold re-solve before search, the most that reuse could save | 100% [14%, 100%] |
| Build alone, share of a cold re-solve | 4.6% [0.2%, 19%] |
| Warm re-solve / cold re-solve, build included (169 edits) | 0.30 [0.07, 1.08] |
| Whole warm re-solve, search included (169 edits): more than reuse could still save | 0.20 ms [0.08, 98] |
| Build and root of a cold re-solve on the 55 edits without a warm start, the most that reuse could save there | about 0.9 ms [up to about 420] |

| Graph (nodes/edges) | First solve | Cold re-solve | Before search | Warm / cold |
|---|---:|---:|---:|---:|
| quickscan (18/68) | 0.56 ms | 0.65 ms | 100% | 0.16 |
| utf8_width_print (25/172) | 0.41 ms | 0.40 ms | 100% | 0.48 |
| pragmaVtabConnect (56/321) | 1.25 ms | 1.33 ms | 100% | 0.32 |
| mpi_miller_rabin (116/1321) | 13.7 ms | 12.4 ms | 100% | 0.56 |
| convertToWithoutRowidTable (167/1238) | 33.2 ms | 35.1 ms | 31% | 0.80 |
| generateSortTail (361/1382) | 10.1 ms | 8.9 ms | 99% | 0.13 |
| BZ2_compressBlock (1900/13662) | 456 ms | 463 ms | 90% | 0.20 |

- **Most re-solves are all root.** 208 of the 224 end at the root node, so in
  relative terms the bound on the gain is the whole re-solve. In absolute
  terms it is under 1 ms on the median edit.
- **Where the old optimum stays feasible, the warm start already takes most of
  it.** It replaces the RN seed, which is the largest part of the time before
  search on most graphs. After it, reuse could save at most 98 ms on any of
  these 169 edits.
- **The other 55 edits get no warm start.** They make the old optimum
  infinite: all 46 that forbid its option at one node, and 9 of the 44 that
  add an edge. Reuse could save their whole build and root, about 0.9 ms in
  the median and at most about 420 ms (on BZ2_compressBlock). Assumptions are no cheaper
  way to forbid an option, as below.
- **When search dominates, reuse does not reach the larger part.** On
  convertToWithoutRowidTable everything before search took about 10 of 35 ms.
  The six edits that hit the node limit are on it (5) and on
  BZ2_compressBlock (1).
- **Some edits need no solve.** An edit that lowers no cost, and leaves the
  old optimum's cost as it was, leaves that optimum optimal. A caller can
  check this alone: it held for 85 of the 178 solved edits that did not forbid
  the optimum's option.
- **The heuristic.** For a compiler that runs `pbqp.rn_llvm` alone, build and
  heuristic took 0.88 ms [0.16, 349]. Reuse could at most save all of it.
- **Assumptions are slower than a rebuild here.** Forbidding the optimum's
  option by an assumption took 2.06 [1.11, 3.05] times the rebuild and cold
  solve on the 39 of 46 edits that finished; the other 7 hit the node limit.
  The RN seed ignores assumptions, and the solve drops its solution if it
  breaks one, so the search starts without an upper bound: 12 search nodes in
  the median against 1.
  Since pbqp-146 the seed keeps to the assumptions: the solve takes as many
  search nodes as the rebuild on all 46 edits, none hits the limit, and it
  takes 0.96 [0.80, 1.04] times the rebuild's time, measured under load.

The bounds assume that repairing kept state costs nothing. They also count
all search as lost: keeping the results of root components that an edit does
not touch could save some, and was not measured.

sqlite3VdbeExec (4,118 nodes) was left out for its time, but its time is
nearly all heuristic: in pbqp-143's runs (wall clock, under load) the RN seed
ended after 5.04 of 5.07 s, and the solve took one search node. A 5 s profile
of it is mainly the reduction engine and the LLVM rule, which tests every
remaining node again before each RN step. That time is inside one solve, so a
faster RN would help first solves as well as re-solves. LLVM's listeners
address that case, not reuse across edits.

## 4. When to reopen

Reopen when a named caller edits and re-solves its own graphs, and on them
the build and root of a re-solve, warm-started where the old optimum survives,
take more time than the caller can spend. Measure those graphs and edits first, with the harness below.

The harness, its instance files, raw records and report are in
`~/projects/campion-evidence/campion/pbqp-094/`, which is not tracked;
`run.sh` repeats the run and `analyse.py` prints the tables.
