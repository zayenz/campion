# Why the S2 solver trails toulbar2

Read this for S5 (bounds and search), for the variable ordering of exact
search, and before deciding how to order S3–S6.

**Provenance.** Measured on 10 November 2026 at campion commit `86de3e0`
(`pbqp.dfs_bab`), on an Apple M1 Max running macOS. toulbar2 is
pytoulbar2 1.4.0.1 (toulbar2 `v1.2.1-446-ge5e9fc74`), from the `toulbar2`
dependency group. The instances are the five public toulbar2 instances in
`target/bench-cache`. CELAR6-SUB1, cap131 and example are not in
`benchmarks/pbqp-public.toml`, because campion does not prove them. toulbar2
read the `.cfn` files that `just crosscheck-toulbar2` writes. Each run had a
60-second limit, one run per configuration, in a fresh process. The original
scripts were throwaway; `just bench benchmarks/pbqp-gap.toml` and
`just toulbar2-reference` now repeat the study from a fresh checkout and
reproduce the toulbar2 node counts below exactly. *Inference* marks our own
reading of the numbers.

## 1. Method

The question was whether toulbar2 is faster per search node, or needs far
fewer nodes, and which of its features causes the difference. toulbar2 was
run in three ways, every option set through `pytoulbar2.pytb2.option`:

- at its defaults;
- with one feature turned off at a time;
- in a bare configuration, with every search extra off. This is plain
  depth-first branch and bound, the closest match to `pbqp.dfs_bab`.

The features, with the option values that turn them off:

| Feature | Setting that turns it off |
|---|---|
| HBFS, hybrid best-first search | `hbfs = 0` |
| dom/wdeg node ordering with last-conflict | `weightedDegree = 0`, `lastConflict = False` |
| DEE, dead-end elimination | `DEE = 0` |
| Variable elimination in preprocessing and search | `elimDegree = -1`, `elimDegree_preprocessing = -1` |
| Halving large domains instead of branching on one value | `dichotomicBranching = 0` |

The consistency level `LcLevel` has no Python getter, but an integer
assignment works: 1 is AC*, 3 is FDAC* and 4 is EDAC*, the default. Level 2
(DAC*) refuses to run on these instances.

Campion ran its three node orderings, `Selection::Llvm` (the default),
`Ratio` and `MaxDegree`, through a scratch program that sets
`exact::Config::order`.

Node counts are toulbar2's `GetNbNodes` and campion's `statistics.nodes`.
Both count the nodes of binary assign/remove branching, but the two solvers
may count them differently, so per-node figures are approximate.

## 2. Results

**The consistency level, in bare depth-first search:**

| Instance | toulbar2 AC* | toulbar2 FDAC* | toulbar2 EDAC* | campion AC* (LLVM rule) |
|---|---:|---:|---:|---:|
| CELAR6-SUB0 | 1,106,628 nodes, 21.2 s | 3,415 | **154**, 0.016 s | 5,739, 0.51 s |
| CELAR7-SUB0 | 23,650 nodes, 0.69 s | 894 | **424**, 0.026 s | 10,291, 0.98 s |
| example | 170,791 nodes, 2.8 s | | **256** | not proved in 60 s |
| cap131 | not proved in 60 s (LB 6,240,697) | | **139** | not proved in 60 s (LB 6,240,697) |
| CELAR6-SUB1 | not proved in 60 s | | not proved in 60 s | not proved in 60 s |

**toulbar2's other features, at its defaults:**

| Instance | AC* with the defaults | EDAC* with the defaults |
|---|---:|---:|
| CELAR6-SUB0 | 873 nodes | 234 |
| CELAR7-SUB0 | 1,110 | 267 |
| example | 14,326 | 297 |
| cap131 | not proved in 60 s | 87 |
| CELAR6-SUB1 | **87,803 nodes, 3.4 s** | 29,345 nodes, 3.5 s |

**One feature off at a time, from the EDAC* defaults.** On CELAR6-SUB0 and
CELAR7-SUB0 no single feature changes the node count by more than about 2×,
and turning HBFS off even lowers it. With EDAC*, the extras overlap with
the bound.

**Campion's orderings:**

| Instance | LLVM rule | Ratio | Max degree |
|---|---|---|---|
| CELAR6-SUB0 | 5,739 nodes, 0.51 s | 96,471, 5.0 s | 6,069, 0.27 s |
| CELAR7-SUB0 | 10,291, 0.98 s | 257,898, 19.2 s | 12,972, 1.40 s |
| example | not proved in 60 s | 32.3 s | **1.3 s** |
| CELAR6-SUB1 | best 2669, LB 0 at 60 s | best 2669 | best 3254 |
| cap131 | best 8,538,108 | best 8,538,108 | best 8,442,869 |

## 3. Conclusions

1. **The bound is the main cause.** With everything else off, EDAC* instead
   of AC* cuts toulbar2's search on CELAR6-SUB0 from 1.1 million nodes to
   154, and closes cap131 and example. AC* projects edge costs into unary
   costs but cannot move cost from one node to another. DAC and EAC extend a
   unary cost into an edge and project it onward, so cost collects at a node
   and reaches c₀.
2. **Campion's AC* is already a sound baseline.** Its root bound on cap131
   equals toulbar2's AC* bound exactly. With AC* and no extras, campion beats
   toulbar2's bare search on CELAR6-SUB0 by about 190× in nodes. *Inference:*
   the RN seed, value ordering and on-the-fly reductions account for that.
3. **Conflict-weighted search matters when the bound is weak.** Under AC*,
   toulbar2's defaults prove CELAR6-SUB1 in 3.4 s, which neither campion nor
   toulbar2's bare EDAC* search does in 60 s. So on CELAR6-SUB1, search
   features matter as much as the bound. *Inference:* dom/wdeg with
   last-conflict and HBFS contribute most; the ablation did not isolate them
   under AC* on that instance.
4. **The LLVM rule is the wrong default ordering off register allocation.**
   It ranks nodes by the unary cost of option 0, the spill option, which
   means nothing on CELAR or example. Max degree proves example in 1.3 s
   where the LLVM rule does not finish in 60 s. On register-allocation
   instances the LLVM rule may still be right; the generated regalloc
   instances are too small to tell.
5. **Per-node cost is a secondary factor.** At the same consistency,
   toulbar2 spends about 19–24 µs per node and campion 45–95 µs, depending on
   the ordering. That is a factor of about 1.3–4, against node-count factors
   of 10–1000.

## 4. Consequences for the plan

- Conflict-weighted variable ordering (dom/wdeg and last-conflict) is
  missing from the brief and belongs with the S5 bounds. It is cheap and is
  the main lever when EDAC alone does not finish (CELAR6-SUB1).
- FDAC then EDAC remain the first bound steps, as D16 plans. Their moves are
  EPTs, so the D9 certificate and the S6 proof need nothing new for them.
- DEE, dichotomic branching and HBFS each gave at most about 2× here once
  EDAC was on. Their value lies in larger instances and in anytime quality,
  not in closing this gap.
- Repeat this study after each S5 step, with the same instances and
  settings, and add the larger CFN families (ProteinDesign, the rest of
  CELAR) once the solver proves them.

## 5. The default configuration, measured on both tracks (pbqp-045)

**Provenance.** Measured on 10 November 2026 on the working tree over
campion commit `39c7edf`. The tree held only the new benchmark ids, their
dispatch, `benchmarks/pbqp-mid.toml` and the study script, so solver
behaviour is that of `39c7edf`. The machine was an Apple M1 Max with 64 GB
running macOS 27.0.1, plugged in. Two processes outside the study, a Node.js
process and `syspolicyd`, each kept about one of its ten cores busy
throughout. toulbar2 was pytoulbar2 1.4.0.1. Every run had a 60-second
limit, in a fresh process, one run at a time: campion's limit is wall-clock
time and toulbar2's is CPU time. Every configuration, including the ones
measured before, was rerun at this one code state.

### Candidates and the rule

All candidates use binary branching, the value order of D17 and the
`pbqp.rn_llvm` seed. Their ids follow
`pbqp.dfs_bab[_ORDER][_CONSISTENCY][_rii]`, the rule in the rustdoc of
`exact::Config::id`:

| Stage | Configurations | New ids |
|---|---|---|
| 1. Ordering under AC* | LLVM's rule, Ratio, MaxDegree, dom/wdeg with last-conflict | `pbqp.dfs_bab_ratio`, `pbqp.dfs_bab_max_degree` |
| 2. Consistency | FDAC and EDAC (budget 10,000), each with LLVM's rule and with the stage-1 winner, dom/wdeg | `pbqp.dfs_bab_wdeg_fdac`, `pbqp.dfs_bab_wdeg_edac` |
| 3. RII during search | RII off and on for the two stage-2 finalists | `pbqp.dfs_bab_wdeg_fdac_rii`, `pbqp.dfs_bab_wdeg_edac_rii` |

The pairwise track is `pbqp-gap.toml`, `pbqp-dfs-bab.toml` and the new
`pbqp-mid.toml`, 43 instances. The compiler track is `pbqp-compiler.toml`,
30 instances. `benchmarks/pbqp_study.py` applies the rule of D17:

- per track, the fraction of instances proved (optimal or infeasible) and
  PAR2, the mean of each run's seconds when it proved its result and 120 s
  otherwise;
- each score is the mean over the two tracks, so the tracks weigh equally;
- rank by proved score, then by PAR2 score;
- under an equal proved score, a PAR2 score less than 1% above the best is a tie,
  and a tie goes to the configuration with fewer non-default features:
  consistency first (AC*, FDAC, EDAC), then RII (off, on), then ordering
  (LLVM's rule before the others, which rank alike). The 1% margin is our
  reading of "ties" in D17, fixed before stage 1 ran.

The mid-sized manifest's sizes came from a pilot that ran only toulbar2;
its header records the ladders and the rule. All 16 of its instances were
proved by toulbar2 and by at least one campion configuration, with the same
values. One, uniform-32-2, is infeasible.

### Stage results

Stage 1, ordering under AC*:

| Configuration | Pairwise proved | Pairwise PAR2 (s) | Compiler proved | Compiler PAR2 (s) | Proved score | PAR2 score (s) |
|---|---:|---:|---:|---:|---:|---:|
| `pbqp.dfs_bab_wdeg` | 38/43 | 15.83 | 25/30 | 20.12 | 0.8585 | 17.98 |
| `pbqp.dfs_bab_max_degree` | 38/43 | 16.00 | 25/30 | 20.10 | 0.8585 | 18.05 |
| `pbqp.dfs_bab_ratio` | 35/43 | 23.85 | 25/30 | 20.10 | 0.8236 | 21.98 |
| `pbqp.dfs_bab` | 33/43 | 28.47 | 25/30 | 20.11 | 0.8004 | 24.29 |

dom/wdeg and max degree tie within 0.4%, with one non-default feature each,
so the lower PAR2 decides: dom/wdeg goes on.

Stage 2, consistency. The pool also holds the stage-1 runs of LLVM's rule
and dom/wdeg:

| Configuration | Pairwise proved | Pairwise PAR2 (s) | Compiler proved | Compiler PAR2 (s) | Proved score | PAR2 score (s) |
|---|---:|---:|---:|---:|---:|---:|
| `pbqp.dfs_bab_wdeg_edac` | 42/43 | 3.06 | 25/30 | 20.11 | 0.9050 | 11.58 |
| `pbqp.dfs_bab_wdeg_fdac` | 41/43 | 5.88 | 25/30 | 20.12 | 0.8934 | 13.00 |
| `pbqp.dfs_bab_edac` | 41/43 | 7.09 | 25/30 | 20.12 | 0.8934 | 13.61 |
| `pbqp.dfs_bab_fdac` | 40/43 | 9.76 | 25/30 | 20.10 | 0.8818 | 14.93 |
| `pbqp.dfs_bab_wdeg` | 38/43 | 15.83 | 25/30 | 20.12 | 0.8585 | 17.98 |
| `pbqp.dfs_bab` | 33/43 | 28.47 | 25/30 | 20.11 | 0.8004 | 24.29 |

The finalists are `pbqp.dfs_bab_wdeg_edac` and `pbqp.dfs_bab_wdeg_fdac`.

Stage 3, RII:

| Configuration | Pairwise proved | Pairwise PAR2 (s) | Pairwise nodes | Compiler proved | Compiler PAR2 (s) | Compiler nodes | PAR2 score (s) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `pbqp.dfs_bab_wdeg_edac_rii` | 42/43 | 3.02 | 250,876 | 25/30 | 20.11 | 3,359,990 | 11.57 |
| `pbqp.dfs_bab_wdeg_edac` | 42/43 | 3.06 | 328,494 | 25/30 | 20.11 | 4,127,745 | 11.58 |
| `pbqp.dfs_bab_wdeg_fdac_rii` | 41/43 | 5.80 | 408,942 | 25/30 | 20.12 | 3,746,588 | 12.96 |
| `pbqp.dfs_bab_wdeg_fdac` | 41/43 | 5.88 | 575,708 | 25/30 | 20.12 | 4,723,603 | 13.00 |

**The choice is `pbqp.dfs_bab_wdeg_edac`.** It and its RII variant have the
same proved score, 0.9050, and RII on is ahead by 0.2% in PAR2 score (11.57 s
against 11.58 s). Under the 1% margin that is a tie, which goes to RII off.
The next configuration, `pbqp.dfs_bab_wdeg_fdac_rii`, proves one pairwise
instance fewer. Against `pbqp.dfs_bab`, the choice proves 9 more pairwise
instances and cuts the PAR2 score from 24.29 s to 11.58 s.

**The compiler track does not separate the candidates.** Every one of the
ten configurations proves the same 25 compiler instances and leaves the
same five unproved, so compiler PAR2 stays between 20.10 and 20.12 s. The
choice rests on the pairwise track, where each step helped: orderings that
read the graph prove the mid-sized regalloc and grid instances, and EDAC
then proves cap131, example and every mid-sized instance. Unproved by the
choice: CELAR6-SUB1, and the five compiler instances.

One exception: with LLVM's rule, FDAC and EDAC prove CELAR6-SUB1 in 47 s and
56 s, but they then miss both regalloc-30 instances. With dom/wdeg, EDAC
proves the regalloc ones and misses CELAR6-SUB1.

### The gap study rerun

`just toulbar2-reference benchmarks/pbqp-gap.toml --lc-level 1 --lc-level 3
--lc-level 4` reproduces every toulbar2 node count in §2 exactly. Node
counts and seconds, or the best cost and lower bound at 60 s:

| Instance | toulbar2 defaults, EDAC* | toulbar2 bare, AC* | toulbar2 bare, FDAC* | toulbar2 bare, EDAC* | `dfs_bab` | `dfs_bab_fdac` | `dfs_bab_edac` | `dfs_bab_wdeg_edac` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| CELAR6-SUB0 | 234, 0.022 s | 1,106,628, 21.1 s | 3,415, 0.11 s | 154, 0.016 s | 5,739, 0.51 s | 5,785, 0.60 s | 5,847, 0.68 s | 116, 0.050 s |
| CELAR7-SUB0 | 267, 0.024 s | 23,650, 0.69 s | 894, 0.049 s | 424, 0.026 s | 10,291, 1.0 s | 413, 0.13 s | 219, 0.080 s | 320, 0.11 s |
| warehouse | 3 | 128 | 18 | 15 | 7 | 3 | 2 | 3 |
| smallLibfirmGraph | 9 | 12 | 12 | 12 | 1 | 1 | 1 | 1 |
| problematic | 7 | 84 | 84 | 45 | 1 | 1 | 1 | 1 |
| CELAR6-SUB1 | 29,345, 3.4 s | best 2669, LB 0 | best 2669, LB 10 | best 2669, LB 0 | best 2669, LB 0 | 246,194, 47.4 s | 228,198, 56.1 s | best 2669, LB 0 |
| cap131 | 87, 0.033 s | best 8,144,938, LB 6,240,697 | 40,538, 2.5 s | 139, 0.029 s | best 8,538,108, LB 6,240,697 | best 8,055,743, LB 7,455,800 | 645, 0.32 s | 580, 0.28 s |
| example | 297, 0.009 s | 170,791, 2.8 s | 877, 0.022 s | 256, 0.008 s | best 27, LB 5 | 86,078, 2.3 s | 23,596, 0.84 s | 915, 0.041 s |

At the same consistency the gap in nodes has closed: the choice searches
fewer nodes than toulbar2's bare EDAC* search on CELAR6-SUB0 and CELAR7-SUB0
and within about 4× of it on cap131 and example. What is left is CELAR6-SUB1,
which toulbar2 proves only with its search extras on, and per-node cost.

### Per-node cost

Microseconds per node, from each solver's seconds and nodes on the same
runs, for the choice against toulbar2's bare EDAC* search:

| Instance | `pbqp.dfs_bab_wdeg_edac` | toulbar2 bare EDAC* |
|---|---:|---:|
| CELAR6-SUB1 (60 s) | 421 | 24 |
| cap131 | 481 | 209 |
| CELAR6-SUB0 | 433 | 104 |
| CELAR7-SUB0 | 337 | 61 |
| example | 45 | 31 |

On the mid-sized regalloc instances the choice spends 31–73 µs per node, and
on the compiler track, where the five unproved instances take most of the
time, 73 µs. Short runs include
setup, so only the CELAR6-SUB1 row is a clean rate: there campion is about
17× slower per node. Per-node cost is now the larger factor on the
instances where both solvers search at EDAC.

An xctrace Time Profiler run of the choice, built with line tables
(`CARGO_PROFILE_RELEASE_DEBUG=line-tables-only`), with a 30 s limit, gave
self time by phase:

| Phase | CELAR6-SUB1 | ecjpake_zkp_write | regalloc-30-1 and -2 | example, cap131, CELAR6/7-SUB0, mid grids |
|---|---:|---:|---:|---:|
| DAC and EAC full supports | 52.8% | 35.7% | 30.0% | 22.7% |
| AC* edge projection | 22.1% | 17.6% | 16.6% | 7.2% |
| Hard propagation | 9.4% | 23.3% | 14.3% | 5.5% |
| Reductions | 4.4% | 9.0% | 14.7% | 10.7% |
| NC buckets (unary projection) | 4.7% | 2.1% | 8.2% | 3.4% |
| Engine queues and change feed | 3.3% | 5.8% | 9.3% | 3.6% |
| Allocation and copying | 1.4% | 4.4% | 3.7% | 16.5% |
| Trail and undo | 1.0% | 0.6% | 2.5% | 0.9% |
| Node ordering | 0.1% | 1.2% | 0.5% | 0.2% |
| Reading the instance and setup | 0.8% | 0.0% | 0.0% | 28.3% |

The top functions by self time, with inlined helpers folded into the
function that called them, on CELAR6-SUB1: `full_supports::lowest` called
from `full_support_cost` (10.5%), the matrix and unary cost reads inside
`lowest` (22%), `edge_projection::least_cost` (6.1%), `revise_oriented`
(3.5%) and `EdgeTables::view` in hard propagation (2.9%). On the compiler
instance hard propagation's `revise`, with its domain and bitset subset
tests, takes 12%.

*Inference:* `full_support_cost` recomputes P(a), the least of
C̃(a, b) + c̃(b) over the partner's options, on every check, in time linear
in the partner's domain, and nothing caches the support it finds.
toulbar2 keeps residual full supports, as campion already does for AC*.
That is the one phase above 15% everywhere and the first target.

### After the speed-ups (pbqp-049)

**Provenance.** Measured on 11 November 2026 from a clean checkout of
campion commit `42cebf0`, which holds both speed-ups: residual full supports
in DAC and EAC (pbqp-047) and cheaper hard propagation (pbqp-048). Every
record says commit `42cebf0` with `dirty` false. The machine was the same
Apple M1 Max with 64 GB running macOS 27.0.1, plugged in. Every run had a
60-second wall-clock limit, in a fresh process, one run at a time, with no
builds during the runs. Only `pbqp.dfs_bab_wdeg_edac` was rerun; the other
configurations' records above stay as measured. toulbar2 was not rerun: its
figures are those of this section.

| Track | Proved | PAR2 (s) | Nodes |
|---|---:|---:|---:|
| Pairwise | 43/43 | 1.17 | 357,222 |
| Compiler | 25/30 | 20.10 | 7,051,810 |

The proved score is 0.9167 and the PAR2 score 10.64 s, against 0.9050 and
11.58 s at `39c7edf`. The new instance proved is CELAR6-SUB1, in 40.9 s and
171,171 nodes. Node counts are unchanged: on all 68 instances proved both
here and in pbqp-048's after-run, status, cost and nodes are equal, and
neither run records a contradiction.

Microseconds per node on the §5 instances, against toulbar2's bare EDAC*
figures from the table above:

| Instance | Before (pbqp-045) | After (pbqp-049) | toulbar2 bare EDAC* |
|---|---:|---:|---:|
| CELAR6-SUB1 | 421 (60 s) | 239 (proved, 40.9 s) | 24 (60 s) |
| cap131 | 481 | 274 | 209 |
| CELAR6-SUB0 | 433 | 294 | 104 |
| CELAR7-SUB0 | 337 | 211 | 61 |
| example | 45 | 38 | 31 |

On the mid-sized regalloc instances the rate is now 26–57 µs per node and
on the compiler track 43 µs, against 31–73 and 73. On CELAR6-SUB1, still the
one clean rate, campion is about 10× slower per node than toulbar2, against
17× before.

The profile was repeated as above: built with
`CARGO_PROFILE_RELEASE_DEBUG=line-tables-only`, xctrace Time Profiler, the
same four 30 s manifests and phase script. Self time by phase:

| Phase | CELAR6-SUB1 | ecjpake_zkp_write | regalloc-30-1 and -2 | example, cap131, CELAR6/7-SUB0, mid grids |
|---|---:|---:|---:|---:|
| AC* edge projection | 39.4% | 32.8% | 20.0% | 9.3% |
| DAC and EAC full supports | 31.4% | 16.1% | 23.5% | 8.6% |
| Reductions | 10.2% | 20.8% | 22.8% | 14.9% |
| NC buckets (unary projection) | 7.7% | 3.8% | 10.2% | 4.4% |
| Engine queues and change feed | 4.1% | 6.7% | 6.4% | 3.2% |
| Hard propagation | 2.3% | 8.4% | 7.6% | 2.7% |
| Allocation and copying | 2.1% | 7.9% | 5.1% | 20.7% |
| Trail and undo | 1.8% | 1.1% | 3.4% | 1.5% |
| Node ordering | 0.2% | 1.8% | 0.6% | 0.5% |
| Reading the instance and setup | 0.8% | 0.0% | 0.0% | 32.5% |

Hard propagation fell from 9–23% to 2–8%, and the full supports from
23–53% to 9–31%. The top functions on CELAR6-SUB1 are now
`edge_projection::least_cost` (13.5%), `full_support_costs` (7.6%),
`minus_sum` (6.5%) and `revise_oriented` (6.4%).

*Inference:* AC* edge projection is now the largest phase on CELAR6-SUB1
and the compiler instance, and with the full supports it takes 70% of the
CELAR6-SUB1 profile. It is the next per-node target.

### AC* and full supports per node (pbqp-108)

**Provenance.** Measured on 14 November 2026 on the same Apple M1 Max with
64 GB and macOS 27.0.1, rustc 1.98.1, with the workspace's default release
profile (16 codegen units, no LTO). The base is a clean worktree of
`79ec649`, whose records say `dirty` false. The change is that commit plus
the uncommitted pbqp-108 diff, so its records say `79ec649` with `dirty`
true; its binary is byte-identical to the per-step binary `step5b` below.
One run at a time, but the machine was shared: one-minute load averages
were 495–535 during the base series and 494–703 during the step series, far
above the brief's limit of 10, which could not be met. Wall-clock time is
therefore not used.

**Method.** Each run is `pbqp.dfs_bab_wdeg_edac` under `/usr/bin/time -l`
with a node limit, N and then 2N, which stops it by nodes, never by the
clock. The per-node figure is (2N run − N run) / N, which cancels reading,
the sha256 check, setup and the root (about 4.3 G instructions on
CELAR6-SUB1). Each pair runs three times and the median is reported.
Instructions retired are the primary figure: the three differences of a
series agreed within 0.1–0.8%, while a probe during planning saw cycles
vary by about 12% and user CPU by about 10% between identical runs under
this load. Cycles and user CPU time per node are secondary. Every pair's
status, cost, lower bound and node counts equal the base's.

| Instance (N) | Instructions per node | Cycles per node | User µs per node |
|---|---:|---:|---:|
| CELAR6-SUB1 (20,000) | 2.684 M → 1.724 M (−36%) | 569 k → 377 k (−34%) | 252 → 167 (−34%) |
| cap131 (250) | 3.354 M → 2.742 M (−18%) | 795 k → 598 k (−25%) | 360 → 240 |
| regalloc-30-1 (20,000) | 0.603 M → 0.478 M (−21%) | 166 k → 133 k (−20%) | 72 → 57 (−21%) |
| CELAR6-SUB1, `pbqp.dfs_bab` (20,000) | 0.284 M → 0.198 M (−30%) | 59 k → 41 k (−31%) | 25.5 → 17.5 |

cap131 proves at 580 nodes and regalloc-30-1 at 42,134, so their 2N stays
below that and their differences are about 0.1 s and 1 s of CPU, not the
3 s aimed for; cap131's user time is quantised to 40 µs per node by the
10 ms resolution of `time`. `pbqp.dfs_bab` isolates AC*.

Each step was measured on top of the steps kept before it, on CELAR6-SUB1,
and kept if instructions per node fell by more than 2%:

| Step | CELAR6-SUB1 | Other instances | Kept |
|---|---:|---|---|
| 1. `#[inline]` on the cost reads (`Cost` impls, `Bitset::{contains, insert, remove, position}`, the matrix views, `minus_sum`, `WorkingGraph::{reparametrised, unary_cost, domain}`) | 2.684 → 2.367 M (−11.8%) | cap131 −13%, regalloc −10% | yes |
| 2. `ReparametrisedMatrix::line`: one option's costs, read without the redundant ∞-mask test | 2.367 → 1.994 M (−15.8%) | regalloc −3% | yes |
| 3. AC* `least_cost` stops at the first live option at cost ≤ 0, as toulbar2's `findSupport` does | 1.994 → 1.754 M (−12.1%) | regalloc −1%, `dfs_bab` −11% | yes |
| 4. `WorkingGraph::unary_costs`, one node's unary costs hoisted out of the full-support scans | 1.754 → 1.742 M (−0.7%) | cap131 +2%, regalloc +2% | no |
| 5. Scratch space instead of allocation in each AC* revision and DAC/EAC step | 1.754 → 1.724 M (−1.7%) | cap131 −5.5%, regalloc −8%, `dfs_bab` −3% | yes |

Step 4 is the one failed attempt: it gained nothing on CELAR6-SUB1, cost 2%
elsewhere and added a type. Step 5 is below the 2% bar on CELAR6-SUB1 but
was kept for its 5–8% on the other two instances. The inline attributes of
step 1 were then removed one group at a time from the final tree (CELAR6-SUB1;
regalloc-30-1 and cap131 for the last two groups):

| Without | CELAR6-SUB1 | regalloc-30-1 | cap131 |
|---|---:|---:|---:|
| `Bitset` | +3.0% | | |
| the line and `minus_sum` | +1.3% | | |
| the `WorkingGraph` accessors | +1.0% | | |
| `Matrix::cost`, `OrientedMatrix::cost` | −0.6% | +1.0% | +1.9% |
| the `Cost` impls of campion-core | +0.5% | +1.2% | −2.2% |
| both of the last two | +1.3% | +3.5% | −0.5% |

No group can go without a loss on some instance, so all stay.

**Search is unchanged.** Every change keeps each move, removal, event and
blamed edge. Step 3 changes only which zero-cost support becomes an AC*
residue, and a residue only decides which options a revision looks at
again. The checks against the base binary:

- *Node-limited sweep.* The eight instances of `benchmarks/pbqp-gap.toml`
  with `node_limit = 100000` and a 1800 s clock that never fired, under all
  13 sequential named configurations (`dfs_bab`, `dfs_bab_rii`,
  `dfs_bab_ratio`, `dfs_bab_max_degree`, `dfs_bab_wdeg`, `dfs_bab_fdac`,
  `dfs_bab_edac`, `dfs_bab_wdeg_fdac`, `dfs_bab_wdeg_fdac_rii`,
  `dfs_bab_wdeg_edac`, `dfs_bab_wdeg_edac_rii`, `dfs_bab_wdeg_edac_luby`,
  `hbfs_wdeg_edac`) and `pbqp.portfolio` with one thread: 112 records, 85
  proved and 27 stopped at the node limit, with no difference in status,
  cost, lower bound or nodes. The portfolio with more threads sums the
  nodes of workers that share an incumbent, which is not deterministic, so
  it was not part of the sweep.
- *Proofs.* Each instance of `benchmarks/pbqp-proof.toml` under the six
  proof-logging algorithms of `benchmarks/proof_check.py`, with
  `--opb --proof`: the 73 runs that finished in both binaries wrote
  byte-identical models and proofs (146 files, `cmp`) with equal node
  counts. The five runs that the 10 s clock stopped in both depend on load
  and were not compared, and VeriPB was not needed.
- *The gap manifest*, unmodified, on both binaries: the same five instances
  proved with the same node counts. Its three other runs stop at the 60 s
  wall clock, where the node count depends on load.

**Profile.** xctrace Time Profiler on the 2N manifest of CELAR6-SUB1
(40,000 nodes), built with `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only`,
with the phase script in `target/pbqp-108/profile/`. The run took 9,037 ms of samples before and
6,630 ms after, loads 488 and 516. Self time by phase:

| Phase | Before | After |
|---|---:|---:|
| AC* edge projection | 38.0% | 32.4% |
| DAC and EAC full supports | 31.1% | 30.7% |
| NC buckets (unary projection) | 5.2% | 9.1% |
| Reductions | 9.2% | 7.9% |
| Engine queues and change feed | 5.9% | 7.0% |
| Allocation and copying | 3.1% | 3.3% |
| Hard propagation | 2.6% | 3.0% |
| Trail and undo | 1.8% | 2.1% |
| Reading the instance and setup | 2.8% | 3.8% |

Before, the top functions were `least_cost` (13.8%), `full_support_costs`
(8.3%), `minus_sum` (5.8%) and `revise_oriented` (5.4%). After, the cost
read itself, `ReparametrisedLine::cost` with the inlined `minus_sum` and
`Cost::minus`, holds 18.6% of self time: 6.7% from `least_cost`, 5.6% from
`find_full_support`, 2.7% from `least_extensions`, 2.0% from the
reductions and 1.5% from `is_support`. `WorkingGraph::view`, the lookup of
an edge's matrix that each `reparametrised` call makes, takes 5.6%, 2.1%
of it from `is_support`, which looks the matrix up again for every option.

**Build settings, not adopted.** Built from the same tree in scratch target
directories, CELAR6-SUB1 instructions per node against 1.724 M with the
workspace's settings: thin LTO 1.698 M (−1.5%), `codegen-units = 1`
1.650 M (−4.3%), fat LTO with `codegen-units = 1` 1.599 M (−7.3%). Cycles
per node, 417 k, 389 k and 369 k against 377 k, are within this load's
noise. The workspace profile is unchanged.

*Inference:* the remaining per-node cost on CELAR6-SUB1 is the arithmetic
of each cost read rather than the scans around it. Each entry pays a sign
test, two saturating subtractions and two ∞ checks in `minus_sum`, where
toulbar2 subtracts directly, and each option of each revision looks its
edge's matrix up again. The next per-node target is that cost read:
subtracting Δ of the own option once per line, and taking the matrix view
once per revision. NC buckets, at 9.1%, are now the third phase.

### Cost reads, endpoints and NC per node (pbqp-113)

**Provenance.** Measured on 14 November 2026 on the same Apple M1 Max with
64 GB and macOS 27.0.1, rustc 1.98.1, with the workspace's default release
profile (16 codegen units, no LTO). The base is a clean worktree of
`64c43f0`, whose records say `dirty` false. Each step and the final tree are
that commit plus the uncommitted pbqp-113 diff, so their records say
`64c43f0` with `dirty` true; the final binary's code is identical to that of
the ablation binary `no-line` below (`otool -tV`), whose series is the final
one. One run at a time, on a shared machine: one-minute load averages were
476–548 during the base series, 334–507 during the step series and 270–310
during the final series, far above the brief's limit of 10. Wall-clock time
is not used, and cycles and user CPU are only indicative.

**Method.** As for pbqp-108 above: `pbqp.dfs_bab_wdeg_edac` under
`/usr/bin/time -l` at node limits N and 2N, three pairs, the median of
(2N − N)/N, with instructions retired as the primary figure. Each step was
measured on top of the steps kept before it and kept if it cut CELAR6-SUB1
instructions per node by more than 2%, or cut cap131 or regalloc-30-1 by 2%
without a loss on CELAR6-SUB1. Every pair's status, cost, lower bound and
node counts equal the base's.

| Instance (N) | Instructions per node | Cycles per node | User µs per node |
|---|---:|---:|---:|
| CELAR6-SUB1 (20,000) | 1.716 M → 1.218 M (−29%) | 396 k → 274 k (−31%) | 163 → 120 (−26%) |
| cap131 (250) | 2.784 M → 2.153 M (−23%) | 612 k → 425 k (−31%) | 280 → 200 |
| regalloc-30-1 (20,000) | 0.486 M → 0.383 M (−21%) | 145 k → 106 k (−27%) | 62 → 46 (−26%) |
| CELAR6-SUB1, `pbqp.dfs_bab` (20,000) | 0.199 M → 0.153 M (−23%) | 49 k → 31 k (−36%) | 21.5 → 13.5 |

The base is 0.5% below pbqp-108's final figure on CELAR6-SUB1 (1.716 M
against 1.724 M), from the commits between them. cap131's user time is
quantised to 40 µs per node, as before.

| Step | CELAR6-SUB1 | Other instances | Kept |
|---|---:|---|---|
| 1. The line read inlined: `ReparametrisedLine` drops its ∞ mask, whose bounds-checked lookup only fed a debug check (the check now reads the base cost), and its `cost` and `minus_sum` are forced inline | 1.716 → 1.532 M (−10.7%) | cap131 −9.7%, regalloc −5.4%, `dfs_bab` −5.7% | yes |
| 2. `Cost::minus_sum` in campion-core: the provided method is the old sign-split `minus_sum`, which f64 keeps, and i64 overrides it with a checked subtraction and a cold 128-bit fallback, exact and equal to the old result | 1.532 → 1.424 M (−7.1%) | cap131 −4.0%, regalloc −2.1%, `dfs_bab` −2.3% | yes |
| 3. `WorkingGraph::endpoints` reads the edge record only, without resolving its matrix and metadata | 1.424 → 1.309 M (−8.1%) | cap131 −9.0%, regalloc −11.7%, `dfs_bab` −7.6% | yes |
| 4. One matrix view per AC* revision: read every option's support, then write in option order; the same in the last projection loop of the full-support repair | 1.309 → 1.252 M (−4.3%) | cap131 +0.1%, regalloc −2.8%, `dfs_bab` −5.9% | yes |
| 5a. NC subtracts a node's projected amount once, from the least and the largest raw unary cost, instead of once per option | 1.252 → 1.256 M (+0.3%) | cap131 +2.0%, regalloc +3.2%, `dfs_bab` +0.9% | no |
| 5a with `#[inline]` on its accessors, with 5b | 1.212 M, against 1.214 M for 5b alone | cap131 +1.1%, regalloc +2.7% against 5b alone | no |
| 5b. NC's prune returns at once when the node's largest unary cost is finite and does not reach `top` from c₀, on step 4 | 1.252 → 1.214 M (−3.1%) | cap131 −1.5%, regalloc −1.0%, `dfs_bab` −3.8% | yes |
| 5c. A scratch set for the nodes that the buckets name, instead of a new one per bucket scan | 1.214 → 1.220 M (+0.5%) | cap131 +0.1%, regalloc +1.2%, `dfs_bab` +0.8% | no |
| Subtracting Δ of the own option once per line | not attempted | | — |

Step 5a computes the same costs with fewer subtractions, but the iterator
over a node's raw unary slice was not inlined, and `reduce` steps the
bitset iterator one option at a time where the old fold ran inside it; it
cost more than the subtractions it saved. Step 5b alone keeps the old
per-option fold for the largest cost. Clearing a node-sized scratch set in
step 5c cost more than allocating a zeroed one. The literal hoist of Δ(own)
out of each line's minimum was considered and not attempted: on f64,
C − Δ(b) compared against Δ(a) rounds differently from C − Δ(a) − Δ(b), so
results would change (D2); on i64 it would need an overflow fallback per
entry in every consumer and save only one subtraction over step 2's checked
path. The kept steps with their final names and docs measured 0.4% above
step 5b's binary on CELAR6-SUB1, though the code differs only in names:
about what moving functions between the 16 codegen units does.

The new inline attributes were then removed one group at a time from the
final tree, with the line read still forced inline:

| Without | CELAR6-SUB1 | cap131 | regalloc-30-1 | `dfs_bab` |
|---|---:|---:|---:|---:|
| `#[inline(always)]` on the line read (`#[inline]` instead) | −0.1% | 0.0% | −0.3% | −0.6% |
| `#[inline]` on `Cost::minus_sum` | +9.7% | +3.4% | +2.7% | +2.6% |
| `#[inline]` on the endpoint and view lookups | +1.7% | +3.7% | +4.7% | +2.4% |

Forcing the line read inline gains nothing once `minus_sum` is small, so the
final tree uses plain `#[inline]` there, as before, and LLVM still inlines it
everywhere. Without `#[inline]` the i64 `minus_sum` of campion-core is not
inlined across crates.

**Search is unchanged.** Every change keeps each move, removal, event and
blamed edge in the same order with the same values; i64 cost reads are
exact as before, and f64 keeps the same arithmetic. The checks against the
base binary:

- The node-limited gap sweep (100,000 nodes, `target/pbqp-113/sweep.sh`)
  ran the 13 sequential named configurations, the portfolio and
  `pbqp.phbfs_wdeg_edac` at one thread on the 8 gap instances: 120 records
  per binary, 92 proved and 28 stopped at the node limit. Status, cost,
  lower bound and nodes differ in none of them (`compare.py`). The clock
  never fired, and no unproved run stopped below the node limit.
  Multi-threaded runs were left out.
- Every N and 2N pair of the measured series, for each step, the final tree
  and the ablation binaries, matches the base pair: 0 mismatches.
- Proof logs from finished solves (`proofs.py`, then `proofcmp.py`) are
  byte-identical in all 146 files. The 5 runs that the clock stopped under
  both binaries were skipped.
- `benchmarks/pbqp-gap.toml` (default `pbqp.dfs_bab`, 60 s) proved the same 5
  of 8 instances on each binary, with equal nodes and bounds. Its three clock
  stops are not comparable under loads of 480–560.

**Profile.** xctrace Time Profiler on the 2N manifest of CELAR6-SUB1, as
for pbqp-108, with the scripts in `target/pbqp-113/profile/`. The run took
7,144 ms of samples before and 4,796 ms after, loads 390–420 and 730–800.
Self time by phase:

| Phase | Before | After |
|---|---:|---:|
| DAC and EAC full supports | 32.1% | 31.9% |
| AC* edge projection | 30.6% | 24.8% |
| NC buckets (unary projection) | 9.8% | 10.1% |
| Engine queues and change feed | 7.2% | 8.6% |
| Reductions | 7.7% | 7.9% |
| Reading the instance and setup | 3.7% | 5.0% |
| Allocation and copying | 3.2% | 4.9% |
| Hard propagation | 2.8% | 3.5% |
| Trail and undo | 2.2% | 2.5% |

Before, `ReparametrisedLine::cost` with the inlined `minus_sum` and
`Cost::minus` held 19.5% of self time and `WorkingGraph::view` 5.2%. After,
neither is a frame of its own: the cost read is inlined into each scan,
and the top functions are `full_support_costs` (6.2%), `least_cost`
(6.1%) and `Worklist::push` (5.4%). Of NC's 10.1%, the largest unary cost,
which a revision computes twice, in the prune test and in `refile`, takes
3.9%, the prune scan itself 1.9%, and the buckets 1.1%. The reparametrised
unary cost read takes 6.4% overall: 4.0% in NC and 2.1% in
`find_full_support`.

*Inference:* the cost read is no longer the target; AC* fell from 31% to
25% of the profile, and the full supports, at 32%, are now the largest
phase. The next per-node target is the full-support scan of DAC and EAC,
`full_support_costs` and `find_full_support`, which reads a unary cost per
entry through `unary_cost`'s per-option subtraction, together with NC's two
scans for the largest unary cost per revision and the engine's worklist
pushes. The build-profile figures of pbqp-108 (up to −7.3% instructions
with fat LTO and `codegen-units = 1`) remain the user's decision.

### Full supports, NC and worklist per node (pbqp-114)

**Provenance.** Measured on 14 and 15 November 2026 on the same Apple M1 Max
with 64 GB and macOS 27.0.1, rustc 1.98.1, with the workspace's default
release profile (16 codegen units, no LTO). The base binary was built from a
clean tree at `c96043e` and run from a clean detached worktree of that
commit, so its records say `dirty` false. Each step and the final tree are
that commit plus the uncommitted pbqp-114 diff, so their records say
`c96043e` with `dirty` true. One run at a time, on a shared machine:
one-minute load averages were 652–717 during the base series, 539–696
during the step and ablation series and 601–620 during the final series,
far above the brief's limit of 10, which could not be met. Instructions
retired are the primary figure; wall-clock time is not used, and cycles and
user CPU are only indicative.

**Method.** As for pbqp-108 and pbqp-113 above: `pbqp.dfs_bab_wdeg_edac`
under `/usr/bin/time -l` at node limits N and 2N, three pairs, the median of
(2N − N)/N. Each step was measured on top of the steps kept before it and
kept if it cut CELAR6-SUB1 instructions per node by more than 2%, or cut
cap131 or regalloc-30-1 by 2% without a loss on CELAR6-SUB1. Every pair of
every series, the dropped steps and the ablation binaries included, equals
the base's pair in status, cost, lower bound and node counts.

| Instance (N) | Instructions per node | Cycles per node | User µs per node |
|---|---:|---:|---:|
| CELAR6-SUB1 (20,000) | 1.222 M → 1.091 M (−10.8%) | 275 k → 248 k (−10%) | 113.5 → 107.0 (−6%) |
| cap131 (250) | 2.162 M → 1.825 M (−15.6%) | 504 k → 330 k | 200 → 160 |
| regalloc-30-1 (20,000) | 0.388 M → 0.339 M (−12.6%) | 112 k → 92 k (−18%) | 46.0 → 40.5 (−12%) |
| CELAR6-SUB1, `pbqp.dfs_bab` (20,000) | 0.155 M → 0.137 M (−11.7%) | 32 k → 28 k (−12%) | 13.0 → 12.0 |

The base is 0.4% above pbqp-113's final figure on CELAR6-SUB1 (1.222 M
against 1.218 M), from the commits between them. cap131's cycles varied
between 228 k and 504 k per node from one series to the next under this
load, and its user time is quantised to 40 µs per node.

| Step | CELAR6-SUB1 | Other instances | Kept |
|---|---:|---|---|
| 1. `Worklist::push` and `pop` inlined, with the growth of the queued marks in a cold function of its own | 1.222 → 1.154 M (−5.6%) | cap131 −13.6%, regalloc −8.5%, `dfs_bab` −10.1% | yes |
| 2. NC finds a node's least and largest unary cost in one scan, `unary_cost_range`, rescans only after a removal, and files the node from that largest cost when it projects nothing (`refile_with_largest`) | 1.154 → 1.127 M (−2.4%) | cap131 −0.3%, regalloc −2.0%, `dfs_bab` −1.9% | yes |
| 3. The partner's unary costs read through one view, `WorkingGraph::unary_costs`, in the full-support scans, with `unary_cost` delegating to it (pbqp-108's step 4 again) | 1.127 → 1.221 M (+8.4%) | cap131 +2.5%, regalloc +4.5%, `dfs_bab` +6.5% | no |
| 3b. As 3, with `unary_cost` keeping its direct index, and `find_full_support` taking the line, the partner's domain and the view | 1.127 → 1.167 M (+3.6%) | cap131 −1.0%, regalloc +1.3%, `dfs_bab` −1.0% | no |
| 3b with `#[inline]` on `find_full_support` | 1.168 M (+3.7%) | cap131 −0.4%, regalloc +1.8%, `dfs_bab` +0.1% | no |
| 3c. As 3b, with `find_full_support` still generic over the orientation | 1.171 M (+3.9%) | cap131 −0.3%, regalloc +1.9%, `dfs_bab` +0.3% | no |
| 4. `#[inline]` on `find_full_support`, on step 2 | 1.127 M (0.0%) | cap131 −1.5%, regalloc 0.0%, `dfs_bab` +0.4% | no |
| 4b. `#[inline(always)]` on `find_full_support`, on step 2 | 1.127 → 1.123 M (−0.3%) | cap131 −2.8%, regalloc −1.9%, `dfs_bab` −0.3% | yes |
| 5. `Bitset::iter` returns a named iterator, `bitset::Iter`, instead of a `flat_map` over `from_fn` | 1.123 → 1.097 M (−2.3%) | cap131 +2.8%, regalloc +1.8%, `dfs_bab` +2.7% | replaced by 5b |
| 5b. As 5, with a `fold` of its own that runs over each word's bits in an inner loop | 1.123 → 1.091 M (−2.8%) | cap131 +1.6%, regalloc +1.3%, `dfs_bab` +1.8% | yes |

Step 3 was tried again because pbqp-108's attempt measured the view while
the line read was still an out-of-line call; with the line inlined, a
disassembly of c96043e made while planning showed `unary_starts` and `projected` of the partner
reloaded, with their bounds checks, for every entry of the scan. The view
cost instructions in every form. Delegating `unary_cost` to it adds the
slice's two bounds checks to every single read, which NC's folds and AC*
make per option: `dfs_bab`, which runs no full supports, rose 6.5%. Without
the delegation, `find_full_support` taking a prebuilt line was no longer
generic over the orientation, so the line's stride was no longer a known
constant, and its cost closure became a function of its own; `#[inline]`
did not change that. *Inference:* keeping the orientation generic (3c) still costs 3.9%
because EAC's `is_supported_oriented` builds the view for each option and
edge, two loads and two checks, where most calls end at the residue check
after one unary read. Step 4's `#[inline]` was ignored, and both copies of
`find_full_support` stayed out of line; `#[inline(always)]` removes them.
Step 5 sped up the external scans of the full supports but slowed the
folds, which the `flat_map` had run inside its own loop; 5b's `fold` wins
most of that back. Step 5b met the rule on CELAR6-SUB1 with small losses
elsewhere; in the final tree, without the iterator's inline attributes (see
below), the change from step 4b is −2.9% on CELAR6-SUB1, +0.8% on cap131,
−0.6% on regalloc-30-1 and +0.4% for `dfs_bab`. Every step reuses a value
the code already computes with the same expression, or changes only code
layout, so i64 and f64 results are the same without a rounding argument.

The new attributes were then removed one group at a time from the step 5b
tree:

| Without | CELAR6-SUB1 | cap131 | regalloc-30-1 | `dfs_bab` |
|---|---:|---:|---:|---:|
| `#[inline]` on `Worklist::push` and `pop` | +1.7% | +6.7% | +2.3% | +2.6% |
| `#[cold]` and `#[inline(never)]` on the growth of the queued marks | −0.4% | 0.0% | −0.3% | +0.1% |
| `#[inline(always)]` on `find_full_support` | +1.1% | +1.5% | +2.2% | +0.8% |
| `#[inline]` on `Bitset::iter` and its iterator's `next` and `fold` | −0.6% | 0.0% | −2.2% | −1.5% |

The final tree keeps the first and third groups. It drops the cold growth
function, so `push` resizes inline as before, and the iterator's
attributes. Its figures are those in the table above, 0.0%, −0.8%, −1.9%
and −1.4% from step 5b.

**Search is unchanged.** The checks against the base binary:

- The node-limited gap sweep (100,000 nodes, `target/pbqp-114/sweep.sh`)
  ran the 15 sequential named configurations, those of pbqp-113 plus
  `dfs_bab_wdeg_fdac_alt` and `dfs_bab_wdeg_edac_alt`, and the portfolio and
  `pbqp.phbfs_wdeg_edac` at one thread, on the 8 gap instances: 136
  records per binary, 105 proved and 31 stopped at the node limit. Status,
  cost, lower bound and nodes differ in none of them (`compare.py`). The
  clock never fired, and no unproved run stopped below the node limit.
  Multi-threaded runs, whose node counts are not deterministic, were left
  out.
- Every N and 2N pair of every measured series, 168 pairs over the steps,
  the dropped attempts and the ablation binaries and 12 of the final tree,
  matches the base pair (`seriescmp.py`): 0 mismatches.
- Proof logs from finished solves of `benchmarks/pbqp-proof.toml` under the
  seven proof-logging algorithms of `benchmarks/proof_check.py`, now with
  `dfs-bab-wdeg-edac-alt` (`proofs.py`, then `proofcmp.py`): the 86 runs
  that finished under both binaries wrote byte-identical models and proofs
  (172 files) with equal node counts. The 5 runs that the 10 s clock
  stopped under both were skipped, and VeriPB was not needed.
- `benchmarks/pbqp-gap.toml` (default `pbqp.dfs_bab`, 60 s): the same 5 of 8
  instances proved on each binary, with equal nodes and bounds. Its three
  clock stops are not comparable under loads of 520–580.

**Profile.** xctrace Time Profiler on the 2N manifest of CELAR6-SUB1, as
before, with the scripts in `target/pbqp-114/profile/`; `fssplit.py` splits
the full-support phase by the full-support function nearest each sample.
The run took 4,885 ms of samples before and 4,645 ms after, loads 813–637
and 726–634. Self time by phase:

| Phase | Before | After |
|---|---:|---:|
| DAC and EAC full supports | 30.7% | 31.8% |
| AC* edge projection | 25.1% | 26.4% |
| Reductions | 12.8% | 12.0% |
| NC buckets (unary projection) | 9.5% | 10.2% |
| Reading the instance and setup | 5.0% | 5.7% |
| Allocation and copying | 4.6% | 4.7% |
| Engine queues and change feed | 5.8% | 4.5% |
| Trail and undo | 1.9% | 2.8% |
| Hard propagation | 3.7% | 0.9% |

Shares follow the frames the line tables name, and more code is inlined
into the search loop after the change, so small phases such as hard
propagation move between rows. Before, `Worklist::push` and `pop` took 5.3%
and 1.6% of self time; after, neither is a frame. The top functions after
are AC*'s `least_cost` (9.3%) and `find_full_support` (8.8%), and NC's
one-scan fold takes 2.9%. The full-support phase by function:

| Function | Before | After |
|---|---:|---:|
| `find_full_support` | 17.5% | 16.8% |
| `least_extensions` | 4.8% | 5.8% |
| `give_oriented`, `full_support_costs` | 2.5% | 5.9% |
| `directional_projection`, `existential_projection` | 4.8% | 2.2% |
| `is_supported_oriented`, `is_existentially_supported` | 1.1% | 1.0% |

Before, the scan was out of line, so its callers held only their own code;
after, it is inlined into them.

*Inference:* the worklist is no longer a target, and NC holds about a tenth
of the profile. The full supports, at 32%, are still the largest phase. The
scan in `find_full_support` is half of it, and `least_extensions`, which
builds a line for each pair of own and partner option through
`matrix.cost`, and `give_oriented`, which allocates three vectors per
repair, hold most of the rest. The next per-node target is that repair
outside the scan: `least_extensions`'s per-entry line and the allocations
of `give_oriented`, whose scratch space would make `FullSupports` generic
over the cost; then AC*'s `least_cost`. The build-profile figures of
pbqp-108 (thin LTO −1.5%, `codegen-units = 1` −4.3%, fat LTO with
`codegen-units = 1` −7.3%) were not measured again and remain the user's
decision; some of what the inline attributes here buy is what LTO and one
codegen unit would also give.

### Full-support repairs and AC* least costs per node (pbqp-117)

**Provenance.** Measured on 15 November 2026 on the same Apple M1 Max with
64 GB and macOS 27.0.1, rustc 1.98.1, with the workspace's default release
profile (16 codegen units, no LTO). The base binary was built and run from
a clean detached worktree of `ee828c4` at `target/pbqp-117/base`, so its
records say `dirty` false. Each step and the final tree are that commit
plus the uncommitted pbqp-117 diff, so their records say `ee828c4` with
`dirty` true; the final binary is byte-identical to that of step 4, whose
tree differs only in a doc comment. One run at a time, on a shared machine:
one-minute load averages were 563–681 during the base series, 507–632
during the step and ablation series and 506–533 during the final series,
far above the brief's limit of 10, which could not be met. Instructions
retired are the primary figure; wall-clock time is not used, and cycles and
user CPU are only indicative.

**Method.** As for pbqp-113 and pbqp-114 above: `pbqp.dfs_bab_wdeg_edac`
under `/usr/bin/time -l` at node limits N and 2N, three pairs, the median of
(2N − N)/N. Each step was measured on top of the steps kept before it and
kept if it cut CELAR6-SUB1 instructions per node by more than 2%, or cut
cap131 or regalloc-30-1 by 2% without a loss on CELAR6-SUB1. Every pair of
every series, the dropped steps and the ablation binary included, equals
the base's pair in status, cost, lower bound and node counts.

| Instance (N) | Instructions per node | Cycles per node | User µs per node |
|---|---:|---:|---:|
| CELAR6-SUB1 (20,000) | 1.102 M → 1.024 M (−7.1%) | 253 k → 227 k (−10%) | 112.0 → 97.0 (−13%) |
| cap131 (250) | 1.869 M → 1.774 M (−5.1%) | 403 k → 380 k | 200 → 160 |
| regalloc-30-1 (20,000) | 0.349 M → 0.319 M (−8.7%) | 96 k → 90 k (−6%) | 38.0 → 39.0 |
| CELAR6-SUB1, `pbqp.dfs_bab` (20,000) | 0.141 M → 0.134 M (−5.6%) | 28 k → 27 k | 11.5 → 11.5 |

The base is 1.0% above pbqp-114's final figure on CELAR6-SUB1 (1.102 M
against 1.091 M), from the commits between them. cap131's user time is
quantised to 40 µs per node, as before.

| Step | CELAR6-SUB1 | Other instances | Kept |
|---|---:|---|---|
| 1. `least_extensions` loops over the lacking own options outside, one line each, folding each need into a per-partner entry, with `for_each` over the partner's domain | 1.102 → 1.100 M (−0.2%) | cap131 +1.3%, regalloc +0.6%, `dfs_bab` −0.9% | no |
| 1b. As 1, with a plain `for` | 1.102 → 1.082 M (−1.8%) | cap131 +1.1%, regalloc +0.4%, `dfs_bab` −0.2% | no |
| 2 on 1b. The repair's three vectors replaced by scratch space in `FullSupports<C>` | 1.082 → 1.061 M (−1.9%) | cap131 −2.9%, regalloc −5.1%, `dfs_bab` −2.2% | no, 0.8% above 2 alone |
| 2. On the base: `FullSupports` becomes generic over the cost and keeps the options lacking a full support and the extensions as scratch space, the least projected costs overwriting P(a), and the repair reads its first matrix view once | 1.102 → 1.052 M (−4.5%) | cap131 −5.1%, regalloc −8.9%, `dfs_bab` −5.5% | yes |
| 3. `#[inline(always)]` on AC*'s `least_cost` and `is_support`, on step 2 | 1.052 → 1.038 M (−1.3%) | cap131 −0.3%, regalloc −1.1%, `dfs_bab` −2.9% | no |
| 4. `find_full_support` reads the partner's unary costs through one view, `WorkingGraph::unary_costs`, built only after the residue check fails, on step 2 | 1.052 → 1.027 M (−2.4%) | cap131 −0.5%, regalloc 0.0%, `dfs_bab` −0.5% | yes |

Step 1 builds each line once, but it stores every need into the
per-partner entries, with a bounds check, where the old fold over own
options kept the running maximum in a register; on top of step 2 it lost
0.8–4.6% against step 2 alone, so the partner-major fold stays. Step 2
removes up to three allocations per repair, and the allocator's share of
the profile fell from 5.3% to 3.9% (below). `dfs_bab`, which runs no full
supports, also fell 5.5% with step 2; *inference:* part of step 2's gain on
the other instances is code layout across the 16 codegen units, from the
engine's projection fields changing type, not the repair itself. Step 3
helped AC* alone (`dfs_bab` −2.9%) but missed the rule on the three
instances, and plain `#[inline]` was not tried after it. Step 4 is
pbqp-114's dropped unary view (attempts 3 to 3c) with the view built
lazily, the orientation still generic and `unary_cost` untouched, and it
pays: pbqp-114's inference that EAC built the view for calls that end at
the residue check holds. Every step reuses the expressions the code
already computes in the same order, so i64 and f64 results are the same
without a rounding argument.

The new attributes were then removed from the final tree:

| Without | CELAR6-SUB1 | cap131 | regalloc-30-1 | `dfs_bab` |
|---|---:|---:|---:|---:|
| `#[inline]` on `WorkingGraph::unary_costs` and `UnaryCosts::cost` | +3.5% | +4.3% | +7.0% | +4.9% |

Without them the view is a call of its own in every scan, and the binary
is slower than step 2 alone, so the final tree keeps both.

**Search is unchanged.** The checks against the base binary:

- The node-limited gap sweep (100,000 nodes, `target/pbqp-117/sweep.sh`)
  ran the 17 sequential named configurations, those of pbqp-114 plus
  `dfs_bab_wdeg_edac_dee` and `dfs_bab_wdeg_edac_dee_sns`, and the
  portfolio and `pbqp.phbfs_wdeg_edac` at one thread, on the 8 gap
  instances: 152 records per binary, 119 proved and 33 stopped at the node
  limit. Status, cost, lower bound and nodes differ in none of them
  (`compare.py`). The clock never fired, and no unproved run stopped below
  the node limit. Multi-threaded runs were left out.
- Every N and 2N pair of every measured series, 84 pairs over the steps,
  the dropped attempts and the ablation binary and 12 of the final tree,
  matches the base pair (`seriescmp.py`): 0 mismatches.
- Proof logs from finished solves of `benchmarks/pbqp-proof.toml` under the
  seven proof-logging algorithms (`proofs.py`, then `proofcmp.py`): the 86
  runs that finished under both binaries wrote byte-identical models and
  proofs (172 files) with equal node counts. The 5 runs that the 10 s clock
  stopped under both were skipped, and VeriPB was not needed.

**Profile.** xctrace Time Profiler on the 2N manifest of CELAR6-SUB1, as
before, with the scripts in `target/pbqp-117/profile/`. The run took
4,636 ms of samples before and 4,575 ms after, loads 644–685 and 680–700.
Self time by phase:

| Phase | Before | After |
|---|---:|---:|
| DAC and EAC full supports | 31.3% | 28.9% |
| AC* edge projection | 27.6% | 29.1% |
| Reductions | 10.3% | 11.8% |
| NC buckets (unary projection) | 9.1% | 9.7% |
| Reading the instance and setup | 5.6% | 6.3% |
| Allocation and copying | 5.3% | 3.9% |
| Engine queues and change feed | 4.5% | 3.3% |
| Hard propagation | 2.6% | 3.1% |
| Trail and undo | 2.7% | 2.9% |

The full-support phase by function:

| Function | Before | After |
|---|---:|---:|
| `find_full_support` | 16.9% | 14.8% |
| `least_extensions` | 5.4% | 5.4% |
| `give_oriented`, `full_support_costs` | 5.3% | 5.5% |
| `directional_projection`, `existential_projection` | 2.7% | 1.8% |
| `is_supported_oriented`, `is_existentially_supported` | 0.9% | 1.4% |

After the change `full_support_costs` is `find_lacking`, inlined into
`give_oriented`. The top functions after are AC*'s `least_cost` (10.4%),
`find_full_support` (8.6%) and `propagate` (7.0%).

*Inference:* AC* is now the largest phase, and its `least_cost` the
largest single function. Its scan takes an orientation-erased line, so
out of line the stride is a runtime value; forcing it inline (step 3) gave
2.9% on `dfs_bab` but little with full supports on. The next per-node
target is that scan: a line whose orientation, and so its stride, is a
type parameter would let `least_cost` stay out of line and still read
rows with a constant stride, and the same line type would serve the
`matrix.cost` reads of `least_extensions` (5.4%), which an own-major loop
did not cut. The build-profile figures of pbqp-108 remain the user's
decision.

### Orientation-typed lines per node (pbqp-118)

**Provenance.** Measured on 15 November 2026 on the same Apple M1 Max with
64 GB and macOS 27.0.1, rustc 1.98.1, with the workspace's default release
profile (16 codegen units, no LTO). The base binary was built and run from
a clean detached worktree of `7f434ed` at `target/pbqp-118/base`, so its
records say `dirty` false. Each step and the final tree are that commit
plus the uncommitted pbqp-118 diff, so they say `7f434ed` with `dirty`
true. A build of the unchanged tree in the main worktree is byte-identical
to the base binary. One run at a time, on a shared machine: one-minute
load averages were 546–566 during the base series, 368–655 during the step
and ablation series and 513–531 during the final series, far above the
brief's limit of 10, which could not be met. Instructions retired are the
primary figure; cycles and user CPU are only indicative.

**Method.** As for pbqp-117 above: `pbqp.dfs_bab_wdeg_edac` at node limits
N and 2N, three pairs, the median of (2N − N)/N, and `pbqp.dfs_bab` on
CELAR6-SUB1. Each step was measured on top of the steps kept before it and
kept if it cut CELAR6-SUB1 by more than 2%, or cap131 or regalloc-30-1 by
2% without a loss on CELAR6-SUB1. The typed line alone could also stay as
a design change if CELAR6-SUB1 moved by no more than ±1% and no series lost
more than 1%. Before each series, the disassembly (`objdump -d`, the LLVM
tool behind `otool -tV`) confirmed that the step changed the loop it meant
to change.

| Instance (N) | Instructions per node | Cycles per node | User µs per node |
|---|---:|---:|---:|
| CELAR6-SUB1 (20,000) | 1.026 M → 1.001 M (−2.4%) | 217 k → 212 k | 91.5 → 94.0 |
| cap131 (250) | 1.769 M → 1.696 M (−4.2%) | 302 k → 319 k | 120 → 120 |
| regalloc-30-1 (20,000) | 0.318 M → 0.312 M (−1.9%) | 85 k → 84 k | 37.5 → 34.5 |
| CELAR6-SUB1, `pbqp.dfs_bab` (20,000) | 0.135 M → 0.131 M (−3.0%) | 30 k → 27 k | 13.0 → 12.0 |

The base equals pbqp-117's final figure (1.026 M against 1.024 M on
CELAR6-SUB1). Under this load the cycle and user-time figures move both
ways and carry no weight.

| Step | CELAR6-SUB1 | Other instances | Kept |
|---|---:|---|---|
| 1. `ReparametrisedLine<'g, C, O>`: the line takes the orientation marker, so a row reads its entries at stride 1 and only a column multiplies | 1.026 → 1.037 M (+1.1%) | cap131 +3.3%, regalloc +5.6%, `dfs_bab` +2.1% | no |
| 1b. As 1, with `#[inline(never)]` on `least_cost` and `is_support` | 1.026 → 1.053 M (+2.6%) | cap131 +5.0%, regalloc +7.1%, `dfs_bab` +3.6% | no |
| 2. Rows carry the partner Δ cut to the row's length, so an inlined row scan bounds-checks both slices at once | 1.026 → 1.048 M (+2.1%) | cap131 +5.6%, regalloc +6.7%, `dfs_bab` +3.9% | no |
| 3. `least_cost` keeps its running minimum as `find_full_support` does, with ∞ falling through both tests instead of an `Option` and an explicit ∞ test | 1.026 → 1.008 M (−1.8%) | cap131 −0.5%, regalloc −0.1%, `dfs_bab` −1.6% | no |
| 4. `ReparametrisedMatrix::cost` indexes the flat matrix instead of building a line per call; line and matrix reads share one private `reparametrised_entry` | 1.026 → 1.018 M (−0.8%) | cap131 −3.2%, regalloc −0.6%, `dfs_bab` −1.1% | yes |
| 1 on 4. The typed line of step 1, on step 4 | 1.018 → 1.002 M (−1.6%) | cap131 −0.7%, regalloc −1.4%, `dfs_bab` −2.4% | yes, as a design change |
| 2 on 1 and 4 | 1.002 → 0.994 M (−0.7%) | cap131 +0.8%, regalloc +0.7%, `dfs_bab` +1.2% | no |
| 3 on 1 and 4 | 1.002 → 0.984 M (−1.7%) | cap131 +1.6%, regalloc +1.3%, `dfs_bab` +0.1% | no |

Steps 1, 1b and 2 lost on every series, `dfs_bab` included, though step 2
touches no code that `dfs_bab` runs. In each of those binaries the crate's
16 codegen units are partitioned differently from the base: the hard
propagation and reduction steps leave `Engine::run`, the degree-two
reductions merge into `Reductions::step`, and many functions that the
change does not touch are laid out anew. A build of the unchanged tree
reproduces the base byte for byte, so this is not noise between builds:
the edits to `working.rs` move the crate across a partition boundary.
Steps 3 and 4 kept the base partition, and so did step 1 once step 4 was
in. Steps 2 and 3 on top of steps 1 and 4 flipped it again, and lost on
cap131 and regalloc-30-1. Step 3 cut CELAR6-SUB1 by 1.7–1.8% in both
contexts but never met the rule.

To separate the code from the partition, the base, step 1 and the final
tree were also built with `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1`, set in
the environment, which leaves the workspace profile unchanged. This was a
diagnostic only; the keep rule used the default profile:

| One codegen unit | CELAR6-SUB1 | cap131 | regalloc-30-1 | `dfs_bab` |
|---|---:|---:|---:|---:|
| Base | 1.005 M | 1.748 M | 0.311 M | 0.132 M |
| Step 1 on the base | −0.8% | −0.2% | −1.2% | −0.7% |
| Final tree | −1.9% | −3.5% | −1.9% | −1.7% |

With one unit the typed line helps on its own, and the final tree gains
about what it gains under the default profile, so the kept gain is not a
partition accident. The base itself runs 2.1% fewer instructions per node
on CELAR6-SUB1 with one unit than with 16.

The disassembly shows what each step changed. Step 1 removes the `mul` of
the runtime stride from row scans, one of about 30 instructions per entry;
column scans keep it, as the stride of a column is the matrix's column
count. Because each orientation now has one caller, LLVM inlines both
copies of `least_cost` and `is_support` into `EdgeProjection::step`. That
is the effect pbqp-117's step 3 forced with `#[inline(always)]`, and 1b,
which kept them out of line, was worse. Step 4 takes the per-pair loop in
`least_extensions` from 21 to 18 instructions and one bounds check fewer,
because it no longer builds a line slice per read. Step 3 takes the
running-minimum loop from 30 to 22 instructions. Every step reads the same
entries in the same order through the same `minus_sum(Δ(own),
Δ(partner))`, so i64 and f64 results are the same without a rounding
argument (D2).

`find_full_support`'s `#[inline(always)]` from pbqp-114 was removed from
the final tree as an ablation:

| Without | CELAR6-SUB1 | cap131 | regalloc-30-1 | `dfs_bab` |
|---|---:|---:|---:|---:|
| `#[inline(always)]` on `find_full_support` | +2.2% | +2.0% | +2.4% | −0.2% |

So the attribute stays. No kept step adds an attribute.

**Search is unchanged.** The checks against the base binary:

- The node-limited gap sweep (100,000 nodes, `target/pbqp-118/sweep.sh`)
  ran the 17 sequential named configurations and the portfolio and
  `pbqp.phbfs_wdeg_edac` at one thread on the 8 gap instances: 152 records
  per binary, 119 proved and 33 stopped at the node limit. Status, cost,
  lower bound and nodes differ in none of them (`compare.py`). The clock
  never fired, and no unproved run stopped below the node limit.
- Every N and 2N pair of every measured series matches the base pair
  (`seriescmp.py`): 156 pairs over the steps, the dropped attempts, the
  ablation, the final tree and the one-unit diagnostics, 0 mismatches.
- Proof logs from finished solves of `benchmarks/pbqp-proof.toml` under the
  seven proof-logging algorithms (`proofs.py`, then `proofcmp.py`): the 87
  runs that finished under both binaries wrote byte-identical models and
  proofs (174 files) with equal node counts. The 4 runs that the 10 s clock
  stopped under both were skipped, and VeriPB was not needed.

**Profile.** xctrace Time Profiler on the 2N manifest of CELAR6-SUB1, as
before, with the scripts in `target/pbqp-118/profile/`; the record script
now builds both profile binaries. The run took 4,723 ms of samples before
and 4,681 ms after, loads 456–523 and 509–587. Self time by phase:

| Phase | Before | After |
|---|---:|---:|
| DAC and EAC full supports | 30.0% | 31.4% |
| AC* edge projection | 28.5% | 26.1% |
| Reductions | 11.4% | 12.3% |
| NC buckets (unary projection) | 10.1% | 9.2% |
| Reading the instance and setup | 5.5% | 5.5% |
| Allocation and copying | 3.8% | 4.0% |
| Engine queues and change feed | 3.5% | 4.1% |
| Hard propagation | 3.0% | 3.5% |
| Trail and undo | 2.8% | 2.8% |

`least_cost`, with the helpers inlined into it, took 14.4% of the samples
before, in one copy for both orientations. After, the row copy takes 6.2%
and the column copy 6.5%, 12.7% together. In the full-support phase,
`find_full_support` has 16.6% (row scans 12.0%, column scans 4.6%),
`give_oriented` 5.7% and `least_extensions` 5.1%. The top functions after,
with inlined helpers folded into their callers, are `find_full_support`
(8.0%), `least_cost` (7.8%), `propagate` (7.5%), the reparametrised
`cost` (6.2%) and `overflowing_sub` (5.7%).

*Inference:* the typed line was worth about 1% on its own, as the
disassembly predicted: the stride was one instruction per row entry. The
gain the task asks for comes mostly from step 4, a cheaper matrix read.
Two targets remain, and both need a decision. First, the reparametrised
cost itself: `cost` and `overflowing_sub` together take 11.9% of self time
in the scans of AC* and the full supports. Each entry pays two overflow
branches and the i64 `minus_sum` release assert that both Δ are finite.
Relaxing that assert changes campion-core's panic contract, so it needs
the user. Second, the codegen-unit partition: edits to `working.rs` move
the crate between partitions worth 2–7% per node, which hides changes of
1–2% such as step 3. One codegen unit, or a per-package override for
`campion-pbqp`, would remove the effect and cut 1.5–2% more. That is a
build-profile change and, like pbqp-108's figures, the user's decision.
Until it is made, step 3 is worth retrying after any change that moves
the partition.

*Decisions (2026-11-15):* the user approved relaxing the i64 `minus_sum`
finiteness assert to a `debug_assert!`, which pbqp-119 measures, and chose
to keep the default release profile. Keep decisions stay on the default
profile; a one-codegen-unit build set by environment variable serves only
as a diagnostic for partition flips.

### Finite subtrahends checked in debug builds (pbqp-119)

**Provenance.** Measured on 15 November 2026 on the same machine and
toolchain as pbqp-118, with the default release profile. The base binary
was built and run from a clean detached worktree of `9160c15` at
`target/pbqp-119/base`, so its records say `dirty` false; the final tree
is `9160c15` plus the uncommitted pbqp-119 diff. One run at a time, on a
shared machine: one-minute load averages were 469–499 during the base
series, 406–502 during the final series, 449–481 during the one-unit
diagnostic and 421–718 during the identity sweeps, far above the brief's
limit of 10, which could not be met. Instructions retired are the primary
figure; cycles and user CPU are only indicative.

**Decision.** On 15 November 2026 the user approved relaxing the i64
`Cost::minus_sum` check that neither subtrahend is ∞ from `assert!` to
`debug_assert!`. The override's documentation now states finiteness as a
precondition that only debug builds check; in a release build an ∞
subtrahend is subtracted as the number `i64::MAX`. `Cost::minus`, the
provided `minus_sum` and f64 keep their release checks, and the test that
expects the panic runs only with debug assertions. The release profile
stays at its defaults.

**Method.** As for pbqp-118: `pbqp.dfs_bab_wdeg_edac` at node limits N and
2N, three pairs, the median of (2N − N)/N, and `pbqp.dfs_bab` on
CELAR6-SUB1. The keep rule was a cut in instructions per node on the
default profile; the one-codegen-unit builds below serve only as a
diagnostic for partition flips.

| Instance (N) | Instructions per node | Cycles per node | User µs per node |
|---|---:|---:|---:|
| CELAR6-SUB1 (20,000) | 1.002 M → 0.976 M (−2.6%) | 232 k → 228 k | 100 → 101 |
| cap131 (250) | 1.708 M → 1.662 M (−2.7%) | 371 k → 354 k | 160 → 160 |
| regalloc-30-1 (20,000) | 0.312 M → 0.307 M (−1.4%) | 90 k → 90 k | 38.5 → 39.5 |
| CELAR6-SUB1, `pbqp.dfs_bab` (20,000) | 0.129 M → 0.128 M (−0.7%) | 30 k → 27 k | 12.5 → 11.0 |

The base matches pbqp-118's final figure (1.002 M against 1.001 M on
CELAR6-SUB1). The final binary has the base's set of `campion-pbqp`
functions, apart from one certificate helper that is now inlined, but
blocks of those functions are laid out in a different order, and a 2.6%
gain lies inside the 2–7% that pbqp-118 saw from partition flips. So the
base and the final tree were also built with
`CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1`, set in the environment, as a
diagnostic:

| One codegen unit | CELAR6-SUB1 | cap131 | regalloc-30-1 | `dfs_bab` |
|---|---:|---:|---:|---:|
| Base | 0.979 M | 1.692 M | 0.306 M | 0.128 M |
| Final tree | 0.928 M (−5.2%) | 1.494 M (−11.7%) | 0.292 M (−4.5%) | 0.124 M (−3.7%) |

The gain is real, and larger with one unit. The change is kept.

The disassembly of the release `campion-bench` shows where it comes from.
In `find_full_support`, inlined into `FullSupports::give`, and in the
per-entry support scan inlined into `EdgeProjection::step`, each entry
read lost the two compare-and-branch pairs on Δ, own and partner, and the
partner Δ is now loaded only after the base cost has passed its ∞ test.
Compares against ∞ fell from 37 to 24 in `step` and from 72 to 54 in
`give`, and the functions shrank from 1,154 to 1,048 and from 1,706 to
1,569 instructions. In the bitset-driven least-cost scan of `step` the Δ
test is gone too, but LLVM now rematerialises the ∞ constant twice inside
the loop, so that loop stays at 31 instructions on its common path.

**Search is unchanged.** The checks against the base binary:

- The node-limited gap sweep (100,000 nodes) ran the 17 sequential named
  configurations and the portfolio and `pbqp.phbfs_wdeg_edac` at one
  thread on the 8 gap instances: 152 records per binary, 119 proved and 33
  stopped at the node limit. Status, cost, lower bound and nodes differ in
  none of them. No unproved run stopped below the node limit.
- Every N and 2N pair of every measured series, the one-unit diagnostic
  included, matches the base pair: 48 pairs, 0 mismatches.
- Proof logs from finished solves of `benchmarks/pbqp-proof.toml` under
  the seven proof-logging algorithms: the 86 runs that finished under both
  binaries wrote byte-identical models and proofs (172 files) with equal
  node counts. The 10 s clock stopped 5 runs under both binaries, one more
  than in pbqp-118; they were skipped, and VeriPB was not needed. A
  second run of the same comparison with the retained `bin/base` and
  `bin/final` binaries gave the same counts.

**Profile and next target.** The profile was not rerun for this small
change; pbqp-118's after-profile above stands. Each reparametrised entry
still pays the two overflow branches of `checked_sub` and the ∞ test of
the base cost, and the least-cost scan in `step` rematerialises the ∞
constant on each entry. *Inference:* one codegen unit gains about twice
what the default profile gains from this change, so the 16-unit partition
still costs a few percent per node; with the default profile kept, that
gap stays. pbqp-118's step 3, the running minimum in `least_cost`, is
again worth retrying now that the layout has moved.

**Reproducing.** The scripts are copies of pbqp-118's in
`target/pbqp-119/`, with their paths changed; `disasm.py` counts the
instructions, ∞ compares and panic calls of the hot i64 functions. The
base is a clean detached worktree of `9160c15` at `target/pbqp-119/base`,
and the one-unit binaries were built with
`CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1` in their own target directories:

```sh
P=target/pbqp-119
$P/build.sh final
python3 $P/disasm.py $P/bin/final/campion-bench 'FullSupports<i64>>::give' --dump
$P/queue.sh $P/results/base.jsonl base
$P/queue.sh $P/results/final.jsonl final
$P/series.sh cgu1-base $P/bin/cgu1-base $P/results/cgu1.jsonl $PWD/$P/base   # after the one-unit builds
$P/series.sh cgu1-final $P/bin/cgu1-final $P/results/cgu1.jsonl
$P/queue-final.sh
python3 $P/summarize.py $P/results/base.jsonl $P/results/final.jsonl $P/results/cgu1.jsonl
python3 $P/seriescmp.py base $P/results/base.jsonl $P/results/final.jsonl $P/results/cgu1.jsonl
python3 $P/compare.py $P/results/sweep-base $P/results/sweep-final
python3 $P/proofcmp.py $P/results/proofs-base $P/results/proofs-final
```

### Evidence for open questions 13 and 15

**RII during search (question 13).** Stage 3, per family, with
`pbqp.dfs_bab_wdeg_edac` against its RII variant:

| Family | Proved | PAR2 (s) | Nodes | Nodes per second |
|---|---|---|---|---|
| mid regalloc | 4/4 and 4/4 | 2.75 and 2.31 | 181,884 and 114,551 | 16,540 and 12,414 |
| mid grid | 4/4 and 4/4 | 0.04 and 0.02 | 1,870 and 577 | 11,984 and 8,122 |
| compiler | 25/30 and 25/30 | 20.11 and 20.11 | 4,127,745 and 3,359,990 | 13,616 and 11,078 |

RII cuts nodes by 37–69% on the mid-sized families and 19% on the compiler
track, but the node rate falls by 19–32%, so time drops a little on regalloc
and grid and not at all on the compiler track. The incumbents at the limit
on the five unproved compiler instances are the same with and without RII.
The FDAC finalists show the same pattern.

**Flat-cost register allocation (question 15).**

- *Search behaviour.* On the five unproved compiler instances every one of
  the ten configurations ends with the same lower bound, the root bound:
  12 against a best of 21.0 on ecjpake_zkp_write, 24 against 78.0 on
  mpi_miller_rabin, 25 against 59.1 on convertToWithoutRowidTable, 151
  against 1060.5 on sqlite3GenerateConstraintChecks and 23 against 26 or 27
  on BZ2_compressBlock.2. FDAC and EDAC do not raise the root bound there,
  and depth-first search does not raise the global bound within the limit.
  Configurations differ only in nodes searched, 55,000 to 28 million, and
  dom/wdeg finds 26 instead of 27 on BZ2_compressBlock.2.
- *Flatness.* Over the 30 compiler instances, every edge holds only 0 and
  ∞: interference, with no finite costs. Unary costs carry the spill cost
  in option 0 and at most two levels over the registers, 0 or 1 (a
  callee-saved register); 15% of nodes with two or more register options
  have equal costs on all of them.
- *Interchangeability.* Colour refinement on the microstructure, one vertex
  per node and option coloured by node and unary cost and refined by edge
  costs to partner colours, bounds every value symmetry that fixes the
  nodes, such as renaming registers. Every node with at least two live
  options has a candidate class of two or more options, on all 30 instances
  and on the unproved five. The largest class holds 15.1 options on average
  over all nodes, and 12.5 on the unproved five.

*Inference:* the candidates are an upper bound, but with interference-only
edges and two cost levels most registers in a class are interchangeable in
fact. ∞ propagation and the reductions do not exploit this, and the soft
consistencies cannot raise the bound on a colouring core. Both symmetry
and the bound block these instances.

### Reproducing

```sh
just pbqp-study run target/release/campion-bench target/pbqp-045/study \
  pbqp.dfs_bab pbqp.dfs_bab_ratio pbqp.dfs_bab_max_degree pbqp.dfs_bab_wdeg \
  pbqp.dfs_bab_fdac pbqp.dfs_bab_edac pbqp.dfs_bab_wdeg_fdac pbqp.dfs_bab_wdeg_edac \
  pbqp.dfs_bab_wdeg_fdac_rii pbqp.dfs_bab_wdeg_edac_rii
just pbqp-study summarize target/pbqp-045/study pbqp.dfs_bab_wdeg_fdac \
  pbqp.dfs_bab_wdeg_edac pbqp.dfs_bab_wdeg_fdac_rii pbqp.dfs_bab_wdeg_edac_rii
just toulbar2-reference benchmarks/pbqp-gap.toml --lc-level 1 --lc-level 3 --lc-level 4
just crosscheck-toulbar2 benchmarks/pbqp-mid.toml \
  target/pbqp-045/study/manifests/pbqp.dfs_bab_wdeg_edac/pbqp-mid.toml
```

The JSON lines, summaries, pilot, profiles and probe output of this run are
in `target/pbqp-045/`, which is not tracked. The pbqp-049 rerun is
`just pbqp-study run target/release/campion-bench target/pbqp-049/study
pbqp.dfs_bab_wdeg_edac`, with its output and profiles in `target/pbqp-049/`.
Both toulbar2 cross-checks of
the mid-sized manifest found no mismatch; with the choice all 16 agree.

The pbqp-108 measurements use the scripts in `target/pbqp-108/`, which is
not tracked. The base is a clean worktree of `79ec649` at
`target/pbqp-108/base`, built in its own target directory and run from that
worktree so that its records stay clean:

```sh
P=target/pbqp-108
$P/series.sh base $P/bin/base $P/results/base.jsonl $PWD/$P/base
$P/series.sh final $P/bin/final $P/results/final.jsonl
$P/sweep.sh base $P/bin/base $PWD/$P/base
$P/sweep.sh final $P/bin/final $PWD
python3 $P/compare.py $P/results/sweep-base $P/results/sweep-final
(cd $P/base && python3 ../proofs.py base ../bin/base/campion)
python3 $P/proofs.py final $P/bin/final/campion
python3 $P/proofcmp.py $P/results/proofs-base $P/results/proofs-final
xcrun xctrace record --template 'Time Profiler' --output $P/profile/final.trace \
  --launch -- $PWD/$P/bin/final-profile/campion-bench \
  $PWD/$P/manifests/CELAR6-SUB1-pbqp.dfs_bab_wdeg_edac-40000.toml \
  --cache $PWD/target/bench-cache
xcrun xctrace export --input $P/profile/final.trace \
  --xpath '/trace-toc/run/data/table[@schema="time-profile"]' > $P/profile/final.xml
python3 $P/profile/phases.py $P/profile/final.xml
```

The pbqp-113 measurements use the same scripts, copied to
`target/pbqp-113/` with their paths changed; `sweep.sh` also runs
`pbqp.phbfs_wdeg_edac` with one thread, `seriescmp.py` compares the
status, cost, lower bound and nodes of every series pair, and
`profile/ncsplit.py` splits the NC phase. The base is a clean worktree of
`64c43f0` at `target/pbqp-113/base`; `queue-final.sh` runs the final and
ablation series, both sweeps, both proof sets and both gap runs in turn:

```sh
P=target/pbqp-113
$P/series.sh base $P/bin/base $P/results/base.jsonl $PWD/$P/base
$P/queue.sh step1 step2 step3 step4 step5a step5b step5b-only step5ab-inline step5c
$P/queue-final.sh
python3 $P/summarize.py $P/results/base.jsonl $P/results/steps.jsonl $P/results/final.jsonl $P/results/ablation.jsonl
python3 $P/seriescmp.py base $P/results/*.jsonl
python3 $P/compare.py $P/results/sweep-base $P/results/sweep-final
python3 $P/proofcmp.py $P/results/proofs-base $P/results/proofs-final
(cd $P/profile && python3 phases.py final.xml && python3 ncsplit.py final.xml)
```

The pbqp-114 measurements copy the same scripts to `target/pbqp-114/`, with
their paths changed: `sweep.sh` runs the 15 sequential named configurations
and the portfolio and `pbqp.phbfs_wdeg_edac` at one thread, `proofs.py` the
seven proof-logging algorithms, and `seriescmp.py` is rewritten. The base
binary is built from the clean tree at `c96043e` and run from a clean
detached worktree at `target/pbqp-114/base`. `step.sh` builds the current
tree into `bin/LABEL` and runs its series, `ablation.sh` rebuilds the step 5b
tree without one attribute group at a time, and `queue-final.sh` runs both
sweeps, both proof sets and both gap runs in turn:

```sh
P=target/pbqp-114
$P/series.sh base $P/bin/base $P/results/base.jsonl $PWD/$P/base
$P/step.sh step1 $P/results/steps.jsonl   # and so on for each step
$P/ablation.sh no-worklist-inline no-worklist-cold no-ffs-inline no-members-inline
$P/step.sh final $P/results/final.jsonl
$P/queue-final.sh
python3 $P/summarize.py $P/results/base.jsonl $P/results/steps.jsonl $P/results/ablation.jsonl $P/results/final.jsonl
python3 $P/seriescmp.py base $P/results/base.jsonl $P/results/steps.jsonl $P/results/ablation.jsonl $P/results/final.jsonl
python3 $P/compare.py $P/results/sweep-base $P/results/sweep-final
python3 $P/proofcmp.py $P/results/proofs-base $P/results/proofs-final
(cd $P/profile && python3 phases.py base.xml final.xml && python3 fssplit.py base.xml final.xml)
```

The pbqp-117 measurements copy the same scripts to `target/pbqp-117/`,
with their paths changed: `sweep.sh` also runs the two DEE configurations,
`build.sh` builds the current tree into `bin/LABEL`, `queue.sh` runs the
series of built binaries one at a time, `ablation.sh` rebuilds the final
tree without one attribute group, `queue-final.sh` runs both sweeps and
both proof sets, and `profile/record.sh` builds the final profile binary
and records both profiles. The base is a clean detached worktree of
`ee828c4` at `target/pbqp-117/base`, built in its own target directory:

```sh
P=target/pbqp-117
$P/queue.sh $P/results/base.jsonl base
$P/build.sh step2 && $P/queue.sh $P/results/steps.jsonl step2   # and so on for each step
$P/ablation.sh no-unary-inline
$P/queue.sh $P/results/final.jsonl final
$P/queue-final.sh
python3 $P/summarize.py $P/results/base.jsonl $P/results/steps.jsonl $P/results/ablation.jsonl $P/results/final.jsonl
python3 $P/seriescmp.py base $P/results/base.jsonl $P/results/steps.jsonl $P/results/ablation.jsonl $P/results/final.jsonl
python3 $P/compare.py $P/results/sweep-base $P/results/sweep-final
python3 $P/proofcmp.py $P/results/proofs-base $P/results/proofs-final
(cd $P/profile && python3 phases.py base.xml final.xml && python3 fssplit.py base.xml final.xml)
```

The pbqp-118 measurements copy the same scripts to `target/pbqp-118/`,
with their paths changed. `ablate.py` has the `no-ffs-inline` variant, and
`profile/record.sh` builds both the base and the final profile binary
before it records. The base is a clean detached worktree of `7f434ed` at
`target/pbqp-118/base`. Step labels are `step1`, `step1b`, `step2`,
`step3`, `step4`, `step1on4`, `step2on14` and `step3on14`, each built from
its own tree; each `bin/LABEL/diff.patch` holds that tree's diff. The
one-codegen-unit diagnostics were built with
`CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1` in their own target directories and
run with `series.sh` into `results/cgu1.jsonl`:

```sh
P=target/pbqp-118
$P/queue.sh $P/results/base.jsonl base
$P/build.sh step4 && $P/queue.sh $P/results/steps.jsonl step4   # and so on for each step
$P/build.sh final
$P/ablation.sh no-ffs-inline
$P/queue.sh $P/results/final.jsonl final
$P/queue-final.sh
$P/series.sh cgu1-final $P/bin/cgu1-final $P/results/cgu1.jsonl   # after a one-unit build
python3 $P/summarize.py $P/results/base.jsonl $P/results/steps.jsonl $P/results/ablation.jsonl $P/results/final.jsonl $P/results/cgu1.jsonl
python3 $P/seriescmp.py base $P/results/base.jsonl $P/results/steps.jsonl $P/results/ablation.jsonl $P/results/final.jsonl $P/results/cgu1.jsonl
python3 $P/compare.py $P/results/sweep-base $P/results/sweep-final
python3 $P/proofcmp.py $P/results/proofs-base $P/results/proofs-final
$P/profile/record.sh
(cd $P/profile && python3 phases.py base.xml final.xml && python3 fssplit.py base.xml final.xml)
```

## 6. Why toulbar2's EDAC root is stronger (pbqp-110)

**Provenance.** Measured on 14 November 2026 on the same Apple M1 Max,
campion at `628782f` plus the uncommitted pbqp-110 diff. Root bounds come
from a scratch build of that diff with an environment hook that prints c₀
and the live options after the root and exits; the hook was never
committed. toulbar2 is pytoulbar2 1.4.0.1 (toulbar2 `e5e9fc74`). The
instances are the 15 of the
[persistency study](persistency-measure.md) §2 plus cap131 and warehouse,
from that study's `.cfn` files and with its UB rule: toulbar2 gets
Campion's root upper bound plus one unit of the `.cfn` precision, so both
prune with the same incumbent. toulbar2 ran with `DEE = 0`, no variable
elimination, `LcLevel = 3` (FDAC) or `4` (EDAC), and `SolveFirst()`. The
one-minute load average was 350–540 throughout. Bounds and option counts do
not depend on load.

**Question.** The persistency study found toulbar2's plain EDAC root above
Campion's on every instance with a nonzero bound except warehouse, and
removing options Campion keeps (27.2% of them on 5000194). Both claim
EDAC*, so the difference had to be in order or scheduling. The task named
two suspects: Campion runs existential repairs only after the FDAC fixpoint,
and its DAC order is plain node id.

### Cause

toulbar2's `Solver::preprocessing` (`tb2solver.cpp`, about lines
3331–3352) always runs this loop after the first propagation:

```text
do {
    previouslb = lb
    setDACOrder(reversed elimination order); propagate
    setDACOrder(elimination order);          propagate
} while (lb > previouslb && 100 * (lb - previouslb) / lb > 0.5)
```

Each `setDACOrder` queues every cost function again. No option turns the
loop off; its rounds print `Reverse original DAC dual bound`. FDAC* and
EDAC* fixpoints depend on the order of the cost moves (D16), and a pass in
the reverse order leaves cost where the next pass in the original order
can collect more of it. toulbar2's default elimination order is file
order, which is Campion's ascending node id, so the DAC order itself is
not the cause. The study's toulbar2 bounds include the loop.

`exact::RootDac::Alternating` adds the same rounds to Campion's root:
descending then ascending, while a round raises c₀ by more than 0.5% of
the raised c₀. The search below the root keeps ascending order. It is
gated behind two new ids, `pbqp.dfs_bab_wdeg_fdac_alt` and
`pbqp.dfs_bab_wdeg_edac_alt`.

### Root bounds

Bounds are in the `.cfn` scale, (c₀ + offset) / 10^digits. "First pass" is
toulbar2's bound before the loop. It is computed from the first `Reverse
original DAC dual bound` line, whose percentage is of toulbar2's internal
lower bound (which excludes the costs it shifts out while reading), so it
is approximate in the last digits. Gaining rounds count the rounds that
raised the bound, Campion's and toulbar2's alike. Removed % is
1 − live / options after the root.

| Instance | Options | AC* | FDAC | EDAC | FDAC alt | EDAC alt (gaining rounds) | tb2 FDAC | tb2 EDAC first pass | tb2 EDAC (gaining rounds) | Removed %: EDAC / alt / tb2 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| CELAR6-SUB0 | 640 | 0 | 0 | 0 | 0 | 0 (0) | 0 | 0 | 0 (0) | 7.5 / 7.5 / 8.4 |
| CELAR6-SUB1 | 616 | 0 | 0 | 0 | 0 | 0 (0) | 0 | 0 | 0 (0) | 0.0 / 0.0 / 0.0 |
| CELAR7-SUB0 | 666 | 0 | 0 | 0 | 0 | 0 (0) | 0 | 0 | 0 (0) | 0.0 / 0.0 / 0.0 |
| grid20x20.f10 | 800 | 0 | 18,136 | 18,136 | 19,911 | 19,911 (3) | 19,570 | 19,075.05 | 19,886 (1) | 0.0 / 0.0 / 0.0 |
| grid40x40.f5 | 3,200 | 0 | 74,409 | 74,409 | 78,555 | 78,555 (2) | 78,801 | 77,383.01 | 79,335 (2) | 0.0 / 0.0 / 0.0 |
| grid40x40.f15 | 3,200 | 0 | 76,040 | 76,040 | 79,247 | 79,247 (2) | 78,524 | 78,482.27 | 79,247 (1) | 0.0 / 0.0 / 0.0 |
| 1HZ5.12p.9aa | 588 | 0.347024 | 0.349459 | 0.349789 | 0.350444 | 0.350681 (1) | 0.350649 | 0.350737 | 0.350955 (2) | 50.5 / 53.7 / 54.6 |
| 1PGB.11p.9aa | 539 | 0.291568 | 0.293546 | 0.294068 | 0.293897 | 0.294682 (1) | 0.294576 | 0.294593 | 0.294926 (2) | 28.9 / 28.9 / 29.1 |
| 2TRX.11p.8aa | 528 | 0.656382 | 0.658548 | 0.659624 | 0.659056 | 0.659903 (1) | 0.659525 | 0.659892 | 0.659941 (1) | 38.3 / 38.3 / 38.3 |
| 5000194 | 1,200 | -714.637 | -683.273 | -679.947 | -679.044 | -677.522 (1) | -679.044 | -678.409 | -677.882 (1) | 16.6 / 42.4 / 39.2 |
| matching3 | 361 | 8.0230 | 8.5875 | 9.0613 | 9.1970 | 9.4075 (4) | 9.1852 | 9.1676 | 9.5427 (6) | 0.0 / 0.0 / 0.0 |
| ChineseChars (TST_0028) | 10,080 | -29,078.90 | -26,476.54 | -26,263.88 | -26,232.57 | -26,225.50 (2) | -26,229.70 | -26,252.06 | -26,233.26 (1) | 0.0 / 0.0 / 0.0 |
| InPainting | 57,600 | 0 | 466.887 | 466.887 | 477.024 | 477.024 (1) | 484.591 | 467.312 | 484.591 (3) | 0.0 / 0.0 / 0.0 |
| 2BE6 | 3,836 | 471,833 | 748,859 | 815,378 | 816,875 | 850,107 (2) | 838,984 | 836,424.34 | 850,345 (2) | 0.0 / 0.0 / 0.0 |
| ColorSeg | 230,400 | 12,988.43 | 13,086.96 | 13,090.92 | 13,096.35 | 13,096.73 (1) | 13,104.69 | 13,097.32 | 13,104.71 (2) | 0.0 / 0.0 / 0.0 |
| cap131 | 2,600 | 6,240,697 | 7,455,800 | 7,901,515 | 7,475,072 | 7,911,467 (1) | 7,475,072 | 7,901,509.21 | 7,911,467 (1) | 3.2 / 3.4 / 3.4 |
| warehouse | 60 | 229 | 317 | 328 | 317 | 328 (0) | 317 | 328 | 328 (0) | 40.0 / 41.7 / 46.7 |

**Findings.**

1. **The alternating rounds are the main cause.** Of the gap between
   Campion's EDAC root and toulbar2's, the rounds close 42% on ColorSeg,
   57% on InPainting, 72–88% on 1HZ5, 1PGB, matching3, grid40x40.f5 and
   2TRX, 99–100% on 2BE6, cap131 and grid40x40.f15, and more than all of it
   on grid20x20.f10, 5000194 and ChineseChars. With them, Campion's EDAC
   root equals toulbar2's on cap131, grid40x40.f15 and warehouse, is above
   it on grid20x20.f10 (19,911 against 19,886), 5000194 and ChineseChars,
   and is below it by 0.006–0.08% on 2TRX, 2BE6, ColorSeg, 1HZ5 and 1PGB,
   1.0% on grid40x40.f5, 1.4% on matching3 and 1.6% on InPainting. FDAC alt
   equals toulbar2's FDAC on cap131 and 5000194.
2. **Options.** With the rounds Campion removes the same options as
   toulbar2 on cap131 and 2TRX and more on 5000194 (42.4% against 39.2%).
   It still keeps a few more on 1HZ5 (53.7% against 54.6% removed), 1PGB,
   warehouse (41.7% against 46.7%) and CELAR6-SUB0.
3. **The single pass is also weaker.** The persistency study's inference,
   that Campion's EDAC fixpoint is weaker than toulbar2's, holds for one
   pass: Campion's single pass is below toulbar2's first pass on 12 of the
   14 instances with a nonzero bound, by 0.04% (2TRX) to 4.9%
   (grid20x20.f10), and level with it on cap131 and warehouse. The rounds
   absorb most of that difference, because Campion's rounds gain more than
   toulbar2's. *Inference:* toulbar2 makes
   existential repairs within each round of its propagation loop, while
   Campion waits for the FDAC* fixpoint. During planning, a throwaway build
   that made existential repairs before directional projection lifted the
   single pass to 19,232 on grid20x20.f10, 0.351222 on 1HZ5, −677.655 on
   5000194 and 9.355 on matching3, but dropped cap131 from 7,901,515 to
   7,483,577, about the FDAC level. Combined with the rounds it beat
   toulbar2 on 8 instances and stayed 4.3% low on cap131 (7,570,209). It is
   measured and not built: the cap131 loss and a second schedule outweigh
   the gains.
4. **The stopping rule is not the rest.** toulbar2's 0.5% is of its
   internal lower bound, which is far smaller than Campion's c₀ on the
   shifted instances, so toulbar2 runs more rounds there (three gaining
   rounds on InPainting against Campion's one). Running Campion's rounds
   until c₀ stops rising changes little: matching3 9.4075 → 9.4375, 1HZ5
   0.350681 → 0.350729, 1PGB 0.294682 → 0.294715, 2TRX 0.659903 → 0.659921,
   grid40x40.f5 78,555 → 78,556, ColorSeg 13,096.73 → 13,096.75 over 11
   rounds, and nothing on InPainting or 2BE6. The rule stays
   as toulbar2 writes it, on c₀.
5. **Cost.** The rounds cost the root's propagation again per order. During
   planning, instructions retired for the whole process rose 1.6% on cap131
   (one round), 7% on grid40x40.f5, 14% on 2BE6 (two rounds each) and 15% on
   matching3 (four rounds).

A different DAC order, such as min-fill or maximum cardinality search, may
raise the bound further; it is a possible follow-up, not measured here.

### The default decision

**`pbqp.dfs_bab_wdeg_edac` stays the default (pbqp-115).** The alternating
root proves the same instances on both tracks, but its median pairwise PAR2
over three rounds is 1.07% above the default's. The promotion rule asks that
it not rise, and the study's 1% tie margin does not cover 1.07%. The
timings were measured under load, and round 3 reverses the comparison, so
the timing alone does not settle it. The load-free counts point the same
way: the alternating root retires 1.04% more instructions over the pairwise
track, and on CELAR6-SUB1, the instance that makes up three quarters of
pairwise PAR2, it searches more nodes and retires 1.63% more instructions.
`pbqp.dfs_bab_wdeg_edac_alt` stays at preview under its id, and the CLI,
Python and C++ still offer it by name.

**Provenance.** Measured on 30 November 2026, 04:13–04:47 UTC, on the Apple
M1 Max with 64 GB and 10 cores running macOS 27.0.1. The code is commit
`68a5258`, run from a clean worktree of the local branch
`pbqp-115-measure` at that commit, so every record says `dirty: false`.
campion-bench and the CLI were built in release with the default profile.
The tracks are those of §5 and §7: pairwise is `pbqp-gap.toml`,
`pbqp-dfs-bab.toml` and `pbqp-mid.toml` (43 instances), compiler is
`pbqp-compiler.toml` (30). Every run had a 60-second wall-clock limit, in a
fresh process, one at a time. A driver ran three rounds over both tracks.
In each round it ran each manifest under both ids back to back, which id
went first alternating by manifest and round, and it recorded the one-minute
load before and after every run. `benchmarks/pbqp_study.py summarize` scored
each round.

**Load.** Under the brief's Evaluation rule (relaxed 2026-11-22), load
rejects no run. A reading above 10 marks the figure as measured under load.

| Round | Track | Load before → after, `pbqp.dfs_bab_wdeg_edac` | Load before → after, `_alt` | Under load |
|---:|---|---|---|---|
| 1 | pairwise (gap, dfs-bab, mid) | 85.61 → 62.82, 62.82 → 62.82, 58.03 → 53.95 | 114.93 → 85.61, 62.82 → 62.82, 62.82 → 58.03 | yes |
| 1 | compiler | 53.95 → 7.76 | 7.76 → 10.77 | yes |
| 2 | pairwise | 10.77 → 9.94, 8.28 → 8.28, 8.28 → 8.42 | 9.94 → 8.28, 8.28 → 8.28, 8.42 → 8.47 | the default's gap run |
| 2 | compiler | 10.16 → 13.03 | 8.47 → 10.16 | yes |
| 3 | pairwise | 11.12 → 10.84, 10.84 → 10.84, 10.43 → 10.48 | 13.03 → 11.12, 10.84 → 10.84, 10.84 → 10.43 | yes |
| 3 | compiler | 10.48 → 7.78 | 7.78 → 17.08 | yes |

So every figure below is measured under load except round 2's pairwise
figure for `_alt`; round 2's pairwise figure for the default includes its
gap run, which started at 10.77. The
driver also sampled the load every 15 s during each run. The highest
readings were 91.3, during round 1's `_alt` compiler run, and 24.3, during
round 2's default compiler run.

**Proved sets and PAR2.**

| Round | Configuration | Pairwise proved | Pairwise PAR2 (s) | Compiler proved | Compiler PAR2 (s) | PAR2 score (s) |
|---:|---|---:|---:|---:|---:|---:|
| 1 | `pbqp.dfs_bab_wdeg_edac` | 43/43 | 0.5269 | 25/30 | 20.0753 | 10.3011 |
| 1 | `pbqp.dfs_bab_wdeg_edac_alt` | 43/43 | 0.5324 | 25/30 | 20.0580 | 10.2952 |
| 2 | `pbqp.dfs_bab_wdeg_edac` | 43/43 | 0.5281 | 25/30 | 20.0701 | 10.2991 |
| 2 | `pbqp.dfs_bab_wdeg_edac_alt` | 43/43 | 0.5337 | 25/30 | 20.0713 | 10.3025 |
| 3 | `pbqp.dfs_bab_wdeg_edac` | 43/43 | 0.5806 | 25/30 | 20.0592 | 10.3199 |
| 3 | `pbqp.dfs_bab_wdeg_edac_alt` | 43/43 | 0.5791 | 25/30 | 20.0827 | 10.3309 |
| median | `pbqp.dfs_bab_wdeg_edac` | | 0.5281 | | 20.0701 | 10.3011 |
| median | `pbqp.dfs_bab_wdeg_edac_alt` | | 0.5337 | | 20.0713 | 10.3025 |

- Both ids prove all 43 pairwise instances in every round, and the same 25
  compiler instances in every round. The five compiler instances left
  unproved are those of §7: BZ2_compressBlock.2,
  convertToWithoutRowidTable, ecjpake_zkp_write, mpi_miller_rabin and
  sqlite3GenerateConstraintChecks. Both ids end each of them with the same
  lower bound and the same incumbent.
- The `_alt` pairwise PAR2 is 1.05% above the default's in round 1 and 1.07%
  in round 2, and 0.26% below it in round 3. The medians differ by 1.07%. On the compiler
  track the medians differ by 0.006%.
- In every round, the selector in `benchmarks/pbqp_study.py` puts the two
  ids within 1% on PAR2 score, a tie that goes to `pbqp.dfs_bab_wdeg_edac`,
  which has fewer features. With equal weights the compiler track hides the
  pairwise difference, so the promotion rule reads the pairwise PAR2 on its
  own.

**Load-independent evidence.**

- Nodes. On the 43 pairwise instances, which both prove, `_alt` searches
  356,149 nodes against 357,222 (−0.30%), the same count in every round. It
  searches fewer on 15 instances and more on three: CELAR6-SUB1 (171,680
  against 171,171), CELAR7-SUB0 (362 against 320) and isel-64-2 (14 against
  12). The grids gain most: grid-9x9-1 takes 135 nodes instead of 1,053, and
  example 481 instead of 915. Every proved compiler instance takes one node
  under both. Compiler node totals include the unproved runs, so they depend
  on load and are not compared.
- Instructions retired. These come from `/usr/bin/time -l` on a separate
  `campion pbqp solve` run of every pairwise instance under both ids, back
  to back (load 16.0–16.9). `_alt` retires 270.53 G instructions against
  267.76 G, 1.04% more. CELAR6-SUB1 alone goes from 208.94 G to 212.34 G
  (+1.63%), more than the whole net rise. The largest falls are on grids:
  −82% on grid-9x9-1, −42% on example and −6% on cap131. The CLI runs
  searched the same node counts as the study's runs.
- Root bounds. The first lower bound each run reports comes after the root
  and its first branching step. On the 42 pairwise instances that report
  one, `_alt`'s is higher on 17 and equal on 25. It is higher on grid-4x3-2,
  the four mid grids, the seven feasible uniform instances of 16 nodes or more, cap131
  (7,911,467 against 7,901,515), example (20 against 15), isel-48-2 and both
  isel-64 instances. It is equal on the rest, among them every regalloc and
  CELAR instance. It is equal on all 30 compiler instances. The stronger bound
  does not pay off on CELAR6-SUB1, where both ids start from 0. There the
  rounds lead to a slightly different search, with 0.3% more nodes and 1.6%
  more instructions.

`pbqp.dfs_bab_wdeg_edac` keeps its id and behaviour. `pbqp.portfolio` keeps
it as its first worker.

#### Earlier runs (pbqp-110)

The runs were on 14 November 2026, each track manifest with both ids back to
back and the order alternating per manifest, at a load of 540–600, which the
load rule of that time did not accept for choosing a default. Instructions
retired come from
`/usr/bin/time -l` on separate `campion pbqp solve` runs of each instance
both ids proved, also back to back; they depend little on load.

| Track | Configuration | Proved | PAR2 under load (s) |
|---|---|---:|---:|
| Pairwise | `pbqp.dfs_bab_wdeg_edac` | 42/43 | 3.691 |
| Pairwise | `pbqp.dfs_bab_wdeg_edac_alt` | 42/43 | 3.690 |
| Compiler | `pbqp.dfs_bab_wdeg_edac` | 25/30 | 20.570 |
| Compiler | `pbqp.dfs_bab_wdeg_edac_alt` | 25/30 | 20.484 |

The evidence gathered then:

- Root bound. c₀ never falls in a round. The root table above shows the
  alternating root at or above the single pass on all 17 instances.
- Proved set. Both ids prove the same 42 pairwise and 25 compiler
  instances. Neither proved CELAR6-SUB1 under this load.
- Cost. On the 67 instances both proved, instructions fell 0.63% (140.31 G
  to 139.43 G) and nodes fell 0.85% (186,076 to 184,494). The median
  instance changed by −0.4% and the geometric mean by −5.6%.
  - Three runs dominate the total and barely change: the largest compiler
    instance (sqlite, 54.7 G, one node, mostly reading), and regalloc-30-2
    and regalloc-30-1 (same node counts).
  - The largest rises are on small instances: +7.0% on isel-64-2, and +4.5%
    on CELAR7-SUB0 (320 to 362 nodes).
  - The largest falls are on grids: −84% on grid-9x9-1 (1,053 to 135
    nodes), −45% on example (915 to 481 nodes) and −44% on grid-8x8-1.
- PAR2. The two ids differ by less than 0.5% on both tracks, within the
  noise of this load. The study's selector in `benchmarks/pbqp_study.py`
  counts a PAR2 margin under 1% as a tie, and ranks `_alt` just after the
  same consistency without it, so on these figures it would pick
  `pbqp.dfs_bab_wdeg_edac`.

At that load neither id proved CELAR6-SUB1, so these runs could not show its
extra cost under `_alt`.

### Reproducing

pbqp-115's driver, analysis, run records, summaries, load log and
instruction counts are in `target/pbqp-115/`, which is not tracked. The
driver runs from a clean worktree of the snapshot at
`target/pbqp-115/measure`, with the binaries copied to
`target/pbqp-115/bin`.

```sh
P=target/pbqp-115
python3 $P/driver.py        # three interleaved rounds, records in $P/results/round-N, loads in load.jsonl
python3 $P/analyse.py       # per-round summaries, medians, proved sets, nodes, bounds, decision
python3 $P/instructions.py  # instructions retired per pairwise instance, both ids back to back
```

The scratch scripts are in `target/pbqp-110/`, which is not tracked. The
root reporter was a throwaway worktree with an environment hook in
`Dfs::propagate_root`; the persistency study's appendix shows the same
method.

```sh
P=target/pbqp-110
python3 $P/decide.py $P/results/decide     # back-to-back track runs and instructions
python3 $P/analyse.py                      # proved, PAR2, nodes, instructions
just crosscheck-toulbar2 benchmarks/pbqp-gap-edac-alt.toml benchmarks/pbqp-gap-fdac-alt.toml
```

The cross-check found no mismatch. It reported three UNPROVEN runs, where
Campion reached the 60 s limit under load: CELAR6-SUB1 under both ids and
cap131 under `pbqp.dfs_bab_wdeg_fdac_alt`.

The existing ids kept their node counts, and their proofs stayed
byte-identical. A sweep of the 13 named sequential ids and the one-thread
portfolio on the 8 gap instances, with a 100,000-node limit, matched on all
112 records. All 146 proof files written by both binaries were identical.
VeriPB accepted every proof `benchmarks/proof_check.py` wrote on
`benchmarks/pbqp-proof.toml`, including all 13 of
`pbqp.dfs_bab_wdeg_edac_alt`. The only exception was a 600 s timeout under
load on `hbfs-wdeg-edac` CELAR6-SUB0, whose proof is identical to the base;
rerun with a 3,600 s limit, VeriPB accepted it in 877 s.

## 7. HBFS and restarts across orderings (pbqp-062)

**Question.** pbqp-045 found the search sensitive to the ordering: with
LLVM's rule EDAC proves CELAR6-SUB1 but misses both regalloc-30 instances,
and with dom/wdeg the reverse (§5). toulbar2 proves CELAR6-SUB1 only with
its search extras, which include HBFS. Does HBFS, or DFS with restarts,
make the result robust to the ordering, and which sequential configuration
should S3 keep as its default?

### Candidates

Fixed before the first run. Every candidate uses EDAC with a budget of
10,000 repairs and the single DAC pass at the root, RII and dead-end
elimination off, binary branching, the value order of D17 and the
`pbqp.rn_llvm` seed. Restarts use the Luby schedule with a unit of 100
failed search nodes, as `pbqp.dfs_bab_wdeg_edac_luby` does (pbqp-061). New
ids are benchmark-only named configurations, like those of pbqp-045: they
are in `exact::Config::NAMED`, the runner and campion-bench, and listed in
`PBQP_CONFIGURATION_IDS` of `crates/campion/tests/registry.rs` rather than
`algorithms.toml`.

| Strategy | LLVM's rule | Max degree | dom/wdeg with last-conflict |
|---|---|---|---|
| DFS | `pbqp.dfs_bab_edac` | `pbqp.dfs_bab_max_degree_edac` (new) | `pbqp.dfs_bab_wdeg_edac` |
| DFS with Luby restarts | `pbqp.dfs_bab_edac_luby` (new) | `pbqp.dfs_bab_max_degree_edac_luby` (new) | `pbqp.dfs_bab_wdeg_edac_luby` |
| HBFS | `pbqp.hbfs_edac` (new) | `pbqp.hbfs_max_degree_edac` (new) | `pbqp.hbfs_wdeg_edac` |

The rule is D17's, applied by `benchmarks/pbqp_study.py` as in §5: instances
proved, then PAR2 at 60 s, per track and averaged with the tracks weighted
equally; an equal proved score with a PAR2 score less than 1% above the best
is a tie, which goes to fewer non-default features. The script now reads
each id's features from explicit metadata (`CONFIGURATIONS`) instead of
parsing the id. The tie-break key is consistency, dead-end elimination,
RII, ordering (LLVM's rule before the others, which rank alike), search
strategy (DFS before HBFS) and restart policy (none before Luby), so every
earlier id keeps its key and only gains two trailing zeros.

### Provenance

Measured on 20–21 November 2026 between 22:35 and 00:53 UTC, on the Apple
M1 Max with 64 GB and 10 cores running macOS 27.0.1, on AC power. The code
is a local snapshot commit, `388f73b`, of `0f6b7d5` plus the pbqp-062
diff (the five ids, their dispatch and the study script), run from a clean
detached worktree, so every record says `dirty: false`. Solver behaviour of
the existing ids is that of `0f6b7d5`. campion-bench was built in release
from that worktree with the default profile. Every run had a 60-second
wall-clock limit, in a fresh process, one run at a time. The pairwise track
is 43 instances (`pbqp-gap.toml`, `pbqp-dfs-bab.toml`, `pbqp-mid.toml`), the
compiler track 30 (`pbqp-compiler.toml`).

**Load.** Each configuration was one segment, `pbqp_study.py run` over all
four manifests, about 6–9 minutes. A driver started a segment only when the
one-minute load average was at most 6 and recorded it before and after, as
the brief's Evaluation requires, plus the highest reading sampled once a
minute during the run. A segment was repeated when the reading before or
after exceeded 10, the core count. Five segments met that rule but peaked
above 10 during the run; they were run again, and the tables use only
segments whose before, after and peak readings were all at most 10. The
first-pass results of those five give the same choice. Only the third and
fourth places swap: there `pbqp.hbfs_max_degree_edac` (PAR2 score 10.52 s)
comes before `pbqp.dfs_bab_max_degree_edac` (10.54 s, against 10.49 s on
the rerun).

| Segment | UTC | Load before | Load after | Peak during | Used |
|---|---|---:|---:|---:|---|
| `pbqp.dfs_bab_wdeg_edac` | 22:35–22:40 | 5.80 | 7.31 | 18.63 | no, peak |
| `pbqp.hbfs_wdeg_edac` | 22:42–22:48 | 5.24 | 5.10 | 5.81 | yes |
| `pbqp.dfs_bab_wdeg_edac_luby` | 22:48–22:55 | 5.10 | 6.66 | 7.19 | yes |
| `pbqp.dfs_bab_edac` | 22:57–23:04 | 5.51 | 5.03 | 6.82 | yes |
| `pbqp.hbfs_edac` | 23:04–23:12 | 5.03 | 5.02 | 8.03 | yes |
| `pbqp.dfs_bab_edac_luby` | 23:12–23:21 | 5.02 | 4.72 | 14.05 | no, peak |
| `pbqp.dfs_bab_max_degree_edac` | 23:21–23:26 | 4.72 | 6.14 | 38.93 | no, peak |
| `pbqp.hbfs_max_degree_edac` | 23:30–23:36 | 5.29 | 17.01 | 51.99 | no, rule |
| `pbqp.hbfs_max_degree_edac` | 23:40–23:46 | 5.02 | 6.26 | 19.96 | no, peak |
| `pbqp.dfs_bab_max_degree_edac_luby` | 23:52–23:59 | 3.91 | 12.35 | 28.37 | no, rule |
| `pbqp.dfs_bab_max_degree_edac_luby` | 00:09–00:17 | 4.87 | 7.31 | 35.84 | no, peak |
| `pbqp.dfs_bab_wdeg_edac` | 00:19–00:25 | 4.16 | 4.16 | 5.10 | yes |
| `pbqp.dfs_bab_edac_luby` | 00:25–00:34 | 4.16 | 5.01 | 5.78 | yes |
| `pbqp.dfs_bab_max_degree_edac` | 00:34–00:40 | 5.01 | 5.60 | 7.63 | yes |
| `pbqp.hbfs_max_degree_edac` | 00:40–00:45 | 5.60 | 5.75 | 8.81 | yes |
| `pbqp.dfs_bab_max_degree_edac_luby` | 00:45–00:53 | 5.75 | 8.44 | 9.45 | yes |

### Results

Per track:

| Configuration | Pairwise proved | Pairwise PAR2 (s) | Pairwise nodes | Compiler proved | Compiler PAR2 (s) | Compiler nodes |
|---|---:|---:|---:|---:|---:|---:|
| `pbqp.dfs_bab_wdeg_edac` | 43/43 | 0.52 | 357,222 | 25/30 | 20.06 | 14,372,007 |
| `pbqp.hbfs_wdeg_edac` | 43/43 | 0.70 | 429,541 | 25/30 | 20.06 | 11,030,536 |
| `pbqp.dfs_bab_max_degree_edac` | 43/43 | 0.92 | 1,464,636 | 25/30 | 20.06 | 94,913,263 |
| `pbqp.hbfs_max_degree_edac` | 43/43 | 0.97 | 1,356,960 | 25/30 | 20.06 | 36,049,774 |
| `pbqp.dfs_bab_wdeg_edac_luby` | 42/43 | 3.56 | 2,092,996 | 25/30 | 20.06 | 12,006,542 |
| `pbqp.dfs_bab_max_degree_edac_luby` | 42/43 | 4.50 | 7,038,259 | 25/30 | 20.05 | 48,854,062 |
| `pbqp.hbfs_edac` | 41/43 | 5.98 | 6,877,630 | 25/30 | 20.05 | 60,241,080 |
| `pbqp.dfs_bab_edac` | 41/43 | 6.00 | 8,233,307 | 25/30 | 20.06 | 84,133,152 |
| `pbqp.dfs_bab_edac_luby` | 40/43 | 9.43 | 13,273,206 | 25/30 | 20.06 | 48,835,529 |

Aggregated, with the tracks weighted equally:

| Rank | Configuration | Proved score | PAR2 score (s) | PAR2 above the best |
|---:|---|---:|---:|---:|
| 1 | `pbqp.dfs_bab_wdeg_edac` | 0.9167 | 10.29 | 0.0% |
| 2 | `pbqp.hbfs_wdeg_edac` | 0.9167 | 10.38 | 0.9% |
| 3 | `pbqp.dfs_bab_max_degree_edac` | 0.9167 | 10.49 | 2.0% |
| 4 | `pbqp.hbfs_max_degree_edac` | 0.9167 | 10.51 | 2.2% |
| 5 | `pbqp.dfs_bab_wdeg_edac_luby` | 0.9050 | 11.81 | 14.8% |
| 6 | `pbqp.dfs_bab_max_degree_edac_luby` | 0.9050 | 12.28 | 19.4% |
| 7 | `pbqp.hbfs_edac` | 0.8934 | 13.02 | 26.6% |
| 8 | `pbqp.dfs_bab_edac` | 0.8934 | 13.03 | 26.7% |
| 9 | `pbqp.dfs_bab_edac_luby` | 0.8818 | 14.74 | 43.4% |

Spread of each strategy across the three orderings, least to greatest:

| Strategy | Pairwise proved | Pairwise PAR2 (s) | Compiler proved | Compiler PAR2 (s) | Proved score | PAR2 score (s) |
|---|---:|---:|---:|---:|---:|---:|
| DFS | 41–43 | 0.52–6.00 | 25 | 20.06 | 0.8934–0.9167 | 10.29–13.03 |
| DFS with Luby restarts | 40–42 | 3.56–9.43 | 25 | 20.05–20.06 | 0.8818–0.9050 | 11.81–14.74 |
| HBFS | 41–43 | 0.70–5.98 | 25 | 20.05–20.06 | 0.8934–0.9167 | 10.38–13.02 |

The instances that separate them, as seconds and nodes when proved, or the
best cost and lower bound at 60 s:

| Configuration | CELAR6-SUB1 | regalloc-30-1 | regalloc-30-2 | example | CELAR6-SUB0 |
|---|---:|---:|---:|---:|---:|
| `pbqp.dfs_bab_edac` | 13.87 s, 228,198 | best −673, LB −1417 | best −846, LB −1640 | 0.39 s, 23,596 | 0.20 s, 5,847 |
| `pbqp.dfs_bab_max_degree_edac` | 33.89 s, 1,210,179 | 3.49 s, 161,707 | 1.80 s, 84,600 | 0.01 s, 443 | 0.04 s, 271 |
| `pbqp.dfs_bab_wdeg_edac` | 17.00 s, 171,171 | 1.33 s, 42,134 | 3.57 s, 137,217 | 0.02 s, 915 | 0.02 s, 116 |
| `pbqp.dfs_bab_edac_luby` | best 2669, LB 0 | best −646, LB −1417 | best −846, LB −1640 | 2.88 s, 180,127 | 1.26 s, 37,885 |
| `pbqp.dfs_bab_max_degree_edac_luby` | best 2669, LB 0 | 50.38 s, 2,186,336 | 22.29 s, 1,009,259 | 0.02 s, 765 | 0.09 s, 663 |
| `pbqp.dfs_bab_wdeg_edac_luby` | best 2669, LB 0 | 6.48 s, 205,626 | 26.14 s, 1,029,451 | 0.05 s, 2,363 | 0.02 s, 116 |
| `pbqp.hbfs_edac` | 13.78 s, 217,326 | best −749, LB −1120 | best −846, LB −1392 | 0.29 s, 14,919 | 0.21 s, 5,899 |
| `pbqp.hbfs_max_degree_edac` | 35.83 s, 1,105,980 | 3.54 s, 154,041 | 1.98 s, 88,988 | 0.01 s, 638 | 0.04 s, 286 |
| `pbqp.hbfs_wdeg_edac` | 24.49 s, 232,675 | 1.36 s, 41,158 | 4.06 s, 149,810 | 0.02 s, 763 | 0.03 s, 227 |

All nine leave the same five compiler instances unproved (§5, question 15)
with the same incumbents, except that dom/wdeg, and HBFS with max degree,
find 26 instead of 27 on BZ2_compressBlock.2. The final lower bound is the
root bound everywhere except `pbqp.hbfs_max_degree_edac` on
convertToWithoutRowidTable, where HBFS raises it from 25 to 34.04 against an
incumbent of 59.06.

### Findings

1. **The ordering matters more than the strategy.** Under each strategy
   LLVM's rule is the outlier, and max degree and dom/wdeg prove the same
   instances. The spread of proved instances across orderings is two
   pairwise instances for every strategy (41–43, 40–42, 41–43), so neither
   HBFS nor restarts narrows it. HBFS narrows the PAR2 spread only a little
   (pairwise 0.70–5.98 s against DFS's 0.52–6.00 s), because it is slower
   with the good orderings, not faster with the bad one.
2. **CELAR6-SUB1 and regalloc-30 no longer trade places.** Since pbqp-045,
   the per-node speed-ups let every DFS and HBFS candidate prove
   CELAR6-SUB1 within 14–36 s; `pbqp.dfs_bab_wdeg_edac` now proves all 43
   pairwise instances, against 42 in pbqp-045, and its pairwise PAR2 fell
   from 3.06 s to 0.52 s. What LLVM's rule still misses are the two
   regalloc-30 instances, under DFS and HBFS alike. HBFS raises their
   lower bounds (−1120 and −1392 against the root's −1417 and −1640) and
   finds a better incumbent on regalloc-30-1, but proves neither.
3. **Restarts hurt at this unit.** Luby restarts with a unit of 100 failed
   nodes lose CELAR6-SUB1 under every ordering, slow the regalloc-30
   instances 5–14×, and are no faster than plain DFS on any instance of the
   table above. They do not rescue LLVM's rule either: it also loses
   CELAR6-SUB1. The unit is untuned (pbqp-061), so this says nothing about
   restarts with a larger unit.
4. **HBFS costs little on the good orderings.** With dom/wdeg it searches
   20% more pairwise nodes and is 0.9% behind DFS in PAR2 score, and with
   max degree it is within 0.2%. On the compiler track it searches fewer
   nodes (11.0 M against 14.4 M with dom/wdeg, 36 M against 95 M with max
   degree) without proving more.

### The default decision

`pbqp.dfs_bab_wdeg_edac` stays the sequential default. It leads on proved
score and PAR2 score; `pbqp.hbfs_wdeg_edac` has the same proved score and a
PAR2 score 0.9% higher, a tie under the 1% margin, and the tie goes to DFS
(fewer non-default features). Every other candidate is more than 1% behind
or proves fewer instances. The first-pass runs give the same choice.

### Reproducing

The driver, the analysis script, the JSON lines, the summaries and the load
log are in `target/pbqp-062/`, which is not tracked. `driver.py` runs from a
clean worktree of the snapshot and calls `pbqp_study.py run` once per
configuration; `analyse.py` prints the instance table above. The same
study, without the load gating:

```sh
just pbqp-study run target/release/campion-bench target/pbqp-062/study \
  pbqp.dfs_bab_edac pbqp.dfs_bab_max_degree_edac pbqp.dfs_bab_wdeg_edac \
  pbqp.dfs_bab_edac_luby pbqp.dfs_bab_max_degree_edac_luby pbqp.dfs_bab_wdeg_edac_luby \
  pbqp.hbfs_edac pbqp.hbfs_max_degree_edac pbqp.hbfs_wdeg_edac
just pbqp-study summarize target/pbqp-062/study pbqp.dfs_bab_edac \
  pbqp.dfs_bab_max_degree_edac pbqp.dfs_bab_wdeg_edac pbqp.dfs_bab_edac_luby \
  pbqp.dfs_bab_max_degree_edac_luby pbqp.dfs_bab_wdeg_edac_luby pbqp.hbfs_edac \
  pbqp.hbfs_max_degree_edac pbqp.hbfs_wdeg_edac
```

## 8. VAC-integrality ordering and RASPS (pbqp-084)

**Question.** toulbar2 reuses VAC's information for branching (`-vacint`)
and for upper bounds (RASPS, Trösser, de Givry & Katsirelos, CPAIOR 2020).
Does either improve the gap or the compiler track over
`pbqp.dfs_bab_wdeg_vac`?

### Candidates

Two benchmark-only ids, each one change from `pbqp.dfs_bab_wdeg_vac`
(dom/wdeg with last-conflict, EDAC with a budget of 10,000, VACε with
K = 1000 to depth 2, binary branching, the `pbqp.rn_llvm` seed):

- `pbqp.dfs_bab_wdeg_vac_int`, with `order: Order::VacIntegrality`. At each
  selection it enforces arc consistency on Bool(P), the live options and
  pairs of zero reparametrised cost, without changing the state. It takes
  the last conflict first, then the least dom/wdeg among candidates whose
  Bool(P) domain has more than one option, and falls back to dom/wdeg over
  all candidates when Bool(P) wipes out or every candidate is integral.
  toulbar2's `greedy()` completion, when every node is integral, was left
  out.
- `pbqp.dfs_bab_wdeg_vac_rasps`, with `rasps: Some(Rasps { failures: 1000 })`,
  toulbar2's `raspsbacktracks`. Before the main search, a probe propagates
  the root with VAC. For each VAC threshold θ of that root, from the lowest
  up, a fresh search without VAC dives with removal assumptions for every
  option outside the arc-consistent Bool_θ(P), until 1,000 failures over all
  dives are used. Only its solutions reach the incumbent, and its nodes are
  added to the reported nodes. It walks every threshold rather than
  toulbar2's single θ chosen by angle.

### Provenance

Measured on 23 November 2026, 07:21–07:40 UTC, on the Apple M1 Max with
64 GB and 10 cores, macOS 27.0.1, rustc 1.98.1, default release profile.
The code was a local detached snapshot commit, `5e34a6b`, of `628f5c9` plus
both techniques, built and run from a clean worktree, so every record says
`dirty: false`. Each run was one campion-bench process over a whole
manifest, one at a time, with the 60-second wall-clock limit of
`pbqp-gap-vac.toml` (8 instances) and `pbqp-compiler-vac.toml` (30), each
copied with its `solver` line changed. toulbar2 was not compared:
`toulbar2_reference.py` exposes neither `-vacint` nor RASPS.

**Load.** The one-minute load average was between 26 and 107 throughout,
above the 10 cores, so **every time and every node count of a time-limited
run below was measured under load**. Proved optima and node counts of proved
runs do not depend on load.

| Run | Local time | Load before | Load after |
|---|---|---:|---:|
| gap, `vac` | 08:21 | 107.28 | 79.88 |
| gap, `vac_int` | 08:21 | 79.88 | 66.82 |
| gap, `vac_rasps` | 08:21 | 66.82 | 51.26 |
| compiler, `vac` | 08:22–08:27 | 51.26 | 26.12 |
| compiler, `vac_int` | 08:27–08:32 | 26.12 | 32.22 |
| compiler, `vac_rasps` | 08:32–08:37 | 32.22 | 57.92 |
| gap repeats, 3 rounds of the three | 08:38–08:40 | 36.89–56.74 | 28.83–56.74 |

### Results

| Track | Configuration | Proved | PAR2 (s) | Nodes on proved | Against the baseline |
|---|---|---:|---:|---:|---|
| gap | `pbqp.dfs_bab_wdeg_vac` | 8/8 | 2.15 | 143,799 | baseline |
| gap | `pbqp.dfs_bab_wdeg_vac_int` | 8/8 | 2.14 | 143,801 | −0.3%, tie |
| gap | `pbqp.dfs_bab_wdeg_vac_rasps` | 8/8 | 2.12 | 148,190 | −1.3% |
| compiler | `pbqp.dfs_bab_wdeg_vac` | 25/30 | 20.06 | 25 | baseline |
| compiler | `pbqp.dfs_bab_wdeg_vac_int` | 25/30 | 20.06 | 25 | +0.0%, tie |
| compiler | `pbqp.dfs_bab_wdeg_vac_rasps` | 25/30 | 20.06 | 50 | +0.0%, tie |

All three prove the same instances with the known optima. On the five
unproved compiler instances they end with the same incumbents and the root
bound. The rule (instances proved, then PAR2 with a margin under 1% a tie,
ties to the baseline) puts RASPS ahead on the gap track in this first pass,
so the gap runs were repeated three times, interleaved:

| Gap PAR2 (s) | First pass | Round 1 | Round 2 | Round 3 | Mean of four |
|---|---:|---:|---:|---:|---:|
| `pbqp.dfs_bab_wdeg_vac` | 2.151 | 2.127 | 2.140 | 2.141 | 2.140 |
| `pbqp.dfs_bab_wdeg_vac_int` | 2.144 | 2.140 | 2.148 | 2.141 | 2.143 |
| `pbqp.dfs_bab_wdeg_vac_rasps` | 2.122 | 2.117 | 2.120 | 2.123 | 2.120 |

RASPS is 0.5%, 0.9% and 0.9% ahead in the repeats and 0.9% ahead on the
mean of the four runs: a tie each time. Node counts were identical in every
run. Per instance, as seconds and nodes, stable to a few milliseconds over
the four runs except CELAR6-SUB1, which varies by 0.2 s under the baseline:

| Instance | `vac` | `vac_int` | `vac_rasps` |
|---|---:|---:|---:|
| CELAR6-SUB0 | 0.13 s, 101 | 0.13 s, 106 | 0.24 s, 862 |
| CELAR7-SUB0 | 0.88 s, 323 | 0.88 s, 321 | 0.41 s, 430 |
| CELAR6-SUB1 | 15.89–16.07 s, 142,751 | 15.97–16.03 s, 142,750 | 16.07–16.12 s, 144,757 |
| cap131 | 0.11 s, 548 | 0.13 s, 548 | 0.15 s, 87 |
| example | 0.015 s, 71 | 0.015 s, 71 | 0.057 s, 2,040 |

### Findings

1. **VAC-integrality ordering almost never applies.** A scratch counter on
   the gap manifest found Bool(P) wiped out at 8,001 of the 8,141 selections
   it counted that did not take the last conflict (98%); every candidate was
   integral at 79, and the filter chose among non-integral nodes at only 61.
   Below the VAC depth the residual costs are EDAC's, whose Bool(P) almost
   always wipes out. So the ordering is dom/wdeg with an extra
   arc-consistency pass per selection: the same trees (±5 nodes), and on the
   unproved compiler instances 12–60% fewer nodes in the same 60 s.
2. **RASPS helps where the first incumbent is poor and costs elsewhere.** On
   CELAR7-SUB0 its dives find the optimum region early and halve the time,
   0.88 s to 0.41 s. On cap131 they find the optimum, and the main search
   then takes 87 nodes instead of 548 but more time, 0.15 s against
   0.11 s, because the probe repeats the root's VAC. On CELAR6-SUB0, example and CELAR6-SUB1 the 1,000
   failures cost more than the better bound saves. On the compiler track
   every proved instance is decided at the root and the unproved ones keep
   the same incumbent, so RASPS changes nothing there but one probe node.
3. **The first-pass margin was noise.** RASPS's own times are stable to a
   few milliseconds; the baseline's CELAR6-SUB1 varies by about 0.2 s, 1% of
   the gap's summed time, which moved the margin across the 1% line once in
   four runs.

### The default decision

Neither technique improves a track: VAC-integrality ordering ties on both,
and RASPS ties on the compiler track and, over four runs, on the gap track.
The default is unchanged, and neither id was kept. The open steps from the
plan are toulbar2's angle-chosen single threshold for RASPS and a budget
below 1,000 failures, which would keep its gain on CELAR7-SUB0 at a lower
cost on the easy instances.

### Reproducing

The code is `target/pbqp-084/vac-int-rasps.patch` in the task checkout
`/Users/zayenz/projects/campion-pbqp-108`, the
diff from `628f5c9` to the snapshot `5e34a6b`, which the local branch
`pbqp-084-measure` holds. Both techniques share the configuration wiring,
so they are one patch. The drivers `run.sh` and `repeats.sh`, the
analysis scripts `analyse.py` and `mean.py`, the copied manifests, the JSON lines, the load log and the
repeats are in `target/pbqp-084/`, which is not tracked. To repeat:

```sh
git worktree add --detach target/pbqp-084/tree 628f5c9
git -C target/pbqp-084/tree apply ../vac-int-rasps.patch   # path relative to the new worktree
(cd target/pbqp-084/tree && cargo build --release -p campion-bench)
for id in vac vac_int vac_rasps; do for t in gap compiler; do
  sed "s/^solver = .*/solver = \"pbqp.dfs_bab_wdeg_$id\"/" benchmarks/pbqp-$t-vac.toml \
    > target/pbqp-084/manifests/$t-$id.toml
done; done
target/pbqp-084/run.sh
uv run target/pbqp-084/analyse.py target/pbqp-084/runs
target/pbqp-084/repeats.sh
uv run target/pbqp-084/mean.py target/pbqp-084
```

Both drivers hard-code the task checkout's path; edit `cd` and `out` to
run elsewhere.

`run.sh` runs, from the snapshot worktree, for each track (gap, then
compiler) and id (`vac`, `vac_int`, `vac_rasps`) in turn,
`target/release/campion-bench manifests/TRACK-ID.toml > runs/TRACK-ID.jsonl`,
logging `uptime` before and after. `analyse.py` ranks the first pass,
which puts RASPS 1.3% ahead on the gap track. `repeats.sh` then runs the
gap manifest three more rounds, the three ids interleaved within each
round, into `repeats/`, and `mean.py` prints the repeat table above and
ranks each candidate on the mean of the four runs, the figure the decision
uses. `pbqp_study.py` was not used, because its
tracks are the 43-instance pairwise set and the compiler set rather than the
gap manifest; `analyse.py` applies the same rule per track.

## 9. Interchangeable registers (pbqp-085)

**Question.** pbqp-045 found a class of candidate-interchangeable register
options at every node with two live options on the compiler track (brief
question 15, §5 above). Is that interchangeability exact, and which way of
breaking it, if any, should the engine implement on top of
`pbqp.dfs_bab_wdeg_edac`?

### Candidates

Both are one change from `pbqp.dfs_bab_wdeg_edac` and share one class
finder, `RegisterClasses` in a scratch `symmetry.rs`:

- **Fragments.** A union-find joins options (i, a) and (j, b) when
  C_e(a, b) = ∞ is the only ∞ in its row and its column. A component that
  holds at most one option per node is a register *fragment*. Unlike the
  planning script, the finder has no notion of a spill option, so option 0
  and single-node fragments take part too; every swap is checked exactly, so
  this only adds classes.
- **Classes.** Fragments are grouped by node set, and each fragment is
  checked against one representative per class already found: a swap of
  fragments X and Y is accepted when the unary costs agree at every node and
  every edge entry in a moved row or column maps to an entry of the same
  cost. Because (r X) and (r Y) give (X Y), one representative suffices.
  Fragments that an assumption mentions are left out, so every swap fixes the
  assumptions.
- **A, dynamic unused-register symmetry**
  (`pbqp.dfs_bab_wdeg_edac_sym`, `Symmetry::Dynamic`). In DFS with binary
  branching, when the `Assign(n, r)` branch closes cleanly (no part
  abandoned to a partial outcome or a limit cut, tracked by a counter of
  abandons), the `Remove(n, r)` branch also removes, at n, every option whose
  fragment lies in r's class, provided no `Assign` on the path uses r's
  fragment or the partner's. Soundness: every removal on the path holds for
  every solution below the upper bound that satisfies the path's assignments;
  swapping r with an unused partner maps such a solution to one in the closed
  `Assign(n, r)` region, which held none. DFS only, DEE off; other strategies
  are refused with `SolveError::UnsupportedSymmetry`.
- **B1, static root value precedence**
  (`pbqp.dfs_bab_wdeg_edac_prec`, `Symmetry::Precedence`). For each class, a
  greedy ∞-clique q₁, q₂, … over its nodes, largest degree first, and the
  class's fragments ordered by first use along the clique in the incumbent
  after seeding (the RN seed or the warm start). For each j, fragment F_m's
  option at q_j is removed for every m > j. The removals are added to the
  search's assumptions; the seed check sees only the real ones. Any strategy.
- **C, component-local A**, was not built. Its gain comes when the graph
  splits during search, so that classes broken on one side stay whole on the
  other. That is decomposition during search (pbqp-132,
  [decomposition-during-search.md](decomposition-during-search.md)): once
  DDS solves components separately, A restricted to a component's nodes is
  C, so C belongs after DDS rather than beside A.

Proof mode refuses both prototypes.

### Symmetry finding

The interchangeability is exact. With the planning script (`swaps.py`) on
29 of the 30 compiler instances, no ∞ entry aliases two fragments, every
node with two or more live options lies in a swap class, and the mean
largest class equals pbqp-045's colour-refinement bound on every instance.
The Rust finder, run on all 30, finds 2–1,694 classes per instance with a
largest class of 6–24 registers. On the five unproved instances:

| Instance | Classes | Fragments | Largest class |
|---|---:|---:|---:|
| ecjpake_zkp_write | 9 | 154 | 19 |
| mpi_miller_rabin | 27 | 496 | 19 |
| convertToWithoutRowidTable | 32 | 267 | 16 |
| sqlite3GenerateConstraintChecks | 245 | 4,136 | 24 |
| BZ2_compressBlock.2 | 361 | 3,272 | 16 |

The pairwise track has almost no such structure. CELAR6-SUB0, CELAR7-SUB0,
CELAR6-SUB1, cap131, example and warehouse have no fragment at all;
smallLibfirmGraph has 31 classes (largest 15), problematic 64 (largest 5),
and the generated regalloc and isel instances at most three classes of two.
The finder took at most 0.008 s on a pairwise instance. On the compiler track
it took 2.99 s summed per run, 0.8% of A's summed PAR2, but 1.0–1.3 s each on
the two 4,000-node sqlite instances, one of which (`sqlite3VdbeExec.1`) the
root decides: 1.92 s under the baseline, 3.69 s under A and 2.97 s under B1.

### Proof-step probes

The probes (`target/pbqp-085/probe/`, VeriPB 3.0.2) use K_{k+1} with k
interchangeable registers, spill cost 3 and costlier registers at N0, whose
lower bound needs a pigeonhole argument.

- **B1 checks.** At the root, under `strengthening_to_core on`,
  `red 1 ~x_{q_j,R_m} >= 1 : swap(R_j,R_m)` for each j and m > j, then
  `rup >= 1`, gives `s VERIFIED BOUNDS 3 <= obj <= 3` for k = 3, 4, 6, 8, 10
  and 12.
- **A has no checkable step in any form tried.**
  1. Keeping each frame's symmetry clauses in the core fails from k = 4:
     "Proofgoal 56 could not be autoproven" at `k4-keep.pbp:11`. An
     ancestor's swap moves the closed child's register, so the goals include
     the σ-image of every symmetry clause derived inside the child.
  2. Checked `delc` without a witness stops with "Proof by contradiction
     should be able to show contradiction by RUP" (`k4-delete.pbp:12`), an
     error that does not fall back to unchecked deletion.
  3. `delc id : σ ;` is refused: "Checked deletion with a witness cannot be
     used while strengthening to core is activated."
  4. Unchecked deletion under strengthening to core moves every derived
     closure clause into the core, and the next `red` fails on a closure goal
     (`k*-delete.pbp:9` with `-u`); switching strengthening off and on again
     does the same (`k*-toggle.pbp`).
  5. Without strengthening to core, the live closure ¬(P ∧ x_{n,r}) is a
     goal whose σ-image is the clause being derived
     (`k*-keep-derived.pbp:7`).

  Routes left open: replaying the σ-image of the closed subtree's RUP steps
  (about as large as unbroken search, and it needs σ to fix the path's
  removals), `dom` with a loaded lex order (which fights dynamic ordering),
  or a VeriPB release that allows witnessed core deletion under
  strengthening to core.

### Provenance

Measured on 23 November 2026, 11:28–12:16 local time (UTC+1), on the
Apple M1 Max with 64 GB and 10 cores, macOS 27.0.1, rustc 1.98.1, default
release profile. The code was a local detached snapshot commit, `1d5b4b7`,
of `95debee` plus both candidates, built and run from a clean worktree, so
all 240 records say `dirty: false`. Each run was one campion-bench process
over a whole manifest, one at a time, with the 60-second limit:
`pbqp-gap.toml`, `pbqp-dfs-bab.toml` and `pbqp-mid.toml` (the pairwise
track, 43 instances) and `pbqp-compiler.toml` (30), each copied with its
`solver` line changed. The ranking rule now adds a generated layout track as
a third track once its manifest exists; pbqp-123 had not landed, so the
layout track did not exist yet and the ranking uses the two tracks.

Before the timed runs, `cargo test -p campion-pbqp` passed in the snapshot,
including scratch properties that check both candidates (and B1 under HBFS
and Luby DFS) against brute force on every generator and on flat
register-allocation instances with random assumptions and warm starts, and
against the default on larger flat instances, also run with 400 cases each
in release (those runs' counters were not kept; `test.log` holds the debug
run). The toulbar2 cross-check (`just crosscheck-toulbar2`) agreed on all 88 runs of
both ids over the dfs-bab manifest and the 25 proved compiler instances.

**Load.** Readings above 10 mark a run **measured under load**: its times,
its proved counts within the 60 s limit and the node counts of its
time-limited instances depend on load. ecjpake shows it: unproved at 60 s
under the baseline, proved in 66.1 s in the long run. Optima and the node
counts of completed proofs and of node-limited runs do not.

| Run | Local time | Load before | Load after | Under load |
|---|---|---:|---:|---|
| gap, baseline | 11:28 | 15.54 | 11.91 | yes |
| gap, A | 11:28 | 11.91 | 10.08 | yes |
| gap, B1 | 11:28–11:29 | 10.08 | 8.20 | yes |
| dfs-bab, baseline | 11:29 | 8.20 | 8.20 | no |
| dfs-bab, A | 11:29 | 8.20 | 8.20 | no |
| dfs-bab, B1 | 11:29 | 8.20 | 8.20 | no |
| mid, baseline | 11:29 | 8.20 | 8.51 | no |
| mid, A | 11:29 | 8.51 | 9.43 | no |
| mid, B1 | 11:29 | 9.43 | 9.87 | no |
| compiler, baseline | 11:29–11:34 | 9.87 | 4.31 | no |
| compiler, A | 11:34–11:37 | 4.31 | 7.96 | no |
| compiler, B1 | 11:37–11:42 | 7.96 | 12.79 | yes |
| node limit, baseline | 11:42–11:43 | 12.79 | 16.94 | yes |
| node limit, A | 11:43–11:44 | 16.94 | 30.65 | yes |
| node limit, B1 | 11:44–11:45 | 30.65 | 13.12 | yes |
| 600 s, baseline | 11:45–11:56 | 13.12 | 8.45 | yes |
| 600 s, A | 11:56–12:06 | 8.45 | 10.02 | yes |
| 600 s, B1 | 12:06–12:16 | 10.02 | 87.73 | yes |

### Results by track

| Track | Configuration | Proved | PAR2 (s) | Nodes on common proved | Against the baseline |
|---|---|---:|---:|---:|---|
| pairwise | `pbqp.dfs_bab_wdeg_edac` | 43/43 | 0.52 | 357,222 | baseline |
| pairwise | `pbqp.dfs_bab_wdeg_edac_sym` | 43/43 | 0.53 | 357,208 | +0.4%, tie |
| pairwise | `pbqp.dfs_bab_wdeg_edac_prec` | 43/43 | 0.53 | 357,214 | +0.6%, tie |
| compiler | `pbqp.dfs_bab_wdeg_edac` | 25/30 | 20.06 | 25 | baseline |
| compiler | `pbqp.dfs_bab_wdeg_edac_sym` | 27/30 | 12.20 | 25 | proves more |
| compiler | `pbqp.dfs_bab_wdeg_edac_prec` | 26/30 | 16.10 | 25 | proves more |

Averaged with equal weight, the proved score is 0.917 for the baseline,
0.950 for A and 0.933 for B1 (PAR2 10.29 s, 6.36 s and 8.32 s). The order
comes from proved instances, not from a PAR2 margin, so no repeats were run.
The three gap runs and B1's compiler run were measured under load, so their
PAR2 and proved counts carry that mark; the order is kept as observed, and
the relaxed load rule asks no rerun.
Every instance that any configuration proves has the same optimum under all
three. On the pairwise track only regalloc-12-1 changes: 23 nodes under the
baseline, 9 under A (3 removals) and 15 under B1. The compiler track's
instances that the baseline proves are all decided at the root. The five it
leaves open, at 60 s (seconds and nodes when proved, otherwise incumbent,
lower bound and nodes, in the source's units):

| Instance | Baseline | A | B1 |
|---|---|---|---|
| ecjpake_zkp_write | 21.00157, LB 12, 9,012,577 | 0.005 s, 19 | 0.006 s, 1 |
| mpi_miller_rabin | 78.00062, LB 24, 583,142 | 2.10 s, 18,835 | 78.00062, LB 24, 538,670 |
| convertToWithoutRowidTable | 59.06431, LB 25, 3,424,042 | 59.06431, LB 25, 3,663,924 | 59.06431, LB 25, 2,698,426 |
| sqlite3GenerateConstraintChecks | 1060.46903, LB 151, 396,904 | 1060.46903, LB 151, 381,375 | 1060.46903, LB 151, 589,925 |
| BZ2_compressBlock.2 | 26, LB 23, 570,567 | 26, LB 23, 476,937 | 26, LB 23, 412,103 |

A made 45 removals on ecjpake, 18,188 on mpi_miller_rabin, 4.77M on
convertToWithoutRowidTable, 99,846 on sqlite3GenerateConstraintChecks and
168,087 on BZ2_compressBlock.2, nearly all at a path depth of 16 or more
(the path counts A's own removals). B1 removed 21 to
45,243 options at the root per compiler instance.

### Diagnostics

With a node limit of 200,000, the five open instances give the same picture
independent of load: A proves ecjpake in 19 nodes and mpi_miller_rabin in
18,835, B1 proves ecjpake in one node, and every other run ends at the
baseline's incumbent and root bound.

With a 600 s limit, measured under load:

| Instance | Baseline | A | B1 |
|---|---|---|---|
| ecjpake_zkp_write | 66.09 s, 9,946,027 | 0.005 s, 19 | 0.005 s, 1 |
| BZ2_compressBlock.2 | 26, LB 23, 7,420,639 | 26, LB 23, 4,462,703 | 26, LB 23, 3,584,632 |

No candidate proves BZ2_compressBlock.2 in 600 s; A made 1.25M removals on
it. The baseline proves ecjpake just past the 60 s limit, so the 600 s run
shows no proof that only a candidate reaches.

### Findings

1. **The symmetry is real and large on compiler instances, absent on the
   rest.** Every compiler instance has classes of 6–24 interchangeable
   registers; CELAR, cap131 and example have none, so there the candidates
   cost only the finder.
2. **Both candidates break the pigeonhole core of ecjpake.** With 12 nodes
   whose registers all cost 1 and pressure on 18 zero-cost registers, the
   baseline searches 9M nodes in 60 s (it proves the optimum after 66 s
   with 9.9M). B1's root removals let EDAC reach the optimum without
   branching; A needs 19 nodes.
3. **Only A reaches deeper symmetry.** B1 fixes one clique's order per class
   at the root. A also prunes the symmetric siblings of every cleanly closed
   register choice in the tree, which proves mpi_miller_rabin in 18,835
   nodes where both others stay at the root bound of 24 after 0.5M.
4. **The other three open instances need a bound, not symmetry.** A prunes
   millions of symmetric values on them, but the lower bound stays at the
   root bound under every configuration, so their gap is the colouring-core
   bound of question 15 (pbqp-100), not the search space.
5. **The finder's cost is visible only on the largest instances.** It is
   0.8% of A's compiler PAR2, but it adds about 1.3 s to the root-decided
   `sqlite3VdbeExec.1`, which the implementation should avoid by building
   the classes only when search branches.

### Decision

A ranks first under D17: two more compiler instances proved, and a tie on
the pairwise track. B1 is not within the tie, since it proves one instance
fewer, so the tie-break toward B1 does not apply. A is chosen, as
`pbqp.dfs_bab_wdeg_edac_sym` at experimental; proof mode refuses it with a
typed error, as D9 allows. B1's `red` step checks and stays the documented
route if proof-logged symmetry breaking is wanted later. The two do not
combine as built: B1's removals are not closed under the swaps A uses, so A
would have to leave B1's fragments out of its classes. That combination
was not measured. Whether symmetry breaking joins the default is pbqp-089's
decision, after pbqp-100's bound lands.

### As built (pbqp-134)

The search runs A as `pbqp.dfs_bab_wdeg_edac_sym`, with the classes found
when the rule first applies, so `sqlite3VdbeExec.1` and every other
root-decided instance pay nothing. It repeats the prototype's node counts: 19
on ecjpake and 18,835 on mpi_miller_rabin. The LAP clique bound (pbqp-100)
proves these two and the other three open instances too, so beside it the rule
only saves CPU time. Three interleaved rounds at 60 s on 30 December 2026,
under a load of 110 to 194, gave these medians on the compiler track:

| Configuration | Proved | PAR2 | CPU | sqlite3GenerateConstraintChecks |
|---|---:|---:|---:|---|
| default | 25 | 20.5 | 77 s | open |
| A | 27 | 13.0 | 45 s | open |
| LAP clique bound | 29–30 | 4.9 | 22 s | 3,809 nodes, 15.5 s CPU |
| LAP clique bound and A | 30 | 1.2 | 14 s | 3,377 nodes, 6.4 s CPU |

LAP's 15.5 s on sqlite3GenerateConstraintChecks is from the one round of
three in which it finished. The pairwise track shows no difference beyond the
spread of the rounds. The records are kept outside git, in the evidence directory of pbqp-134.

### Reproducing

The code is `target/pbqp-085/symmetry.patch` in the task checkout
`/Users/zayenz/projects/campion-pbqp-108`, the diff from `95debee` to the
snapshot `1d5b4b7`, which the local branch `pbqp-085-measure` holds. The
drivers `run.sh` and `repeats.sh`, `analyse.py`, `swaps.py`, the copied
manifests, the probes, the JSON lines, the scratch stderr counters and the
load log are in `target/pbqp-085/`, which is not tracked. To repeat:

```sh
git worktree add --detach target/pbqp-085/tree pbqp-085-measure   # 1d5b4b7
# Without that branch: check out 95debee, apply ../symmetry.patch and commit,
# so the run metadata names a clean snapshot as the retained runs do.
(cd target/pbqp-085/tree && cargo build --release -p campion-bench)
for id in sym prec; do for t in gap dfs-bab mid compiler; do
  sed "s/^solver = .*/solver = \"pbqp.dfs_bab_wdeg_edac_$id\"/" benchmarks/pbqp-$t.toml \
    > target/pbqp-085/manifests/$t-$id.toml
done; done
target/pbqp-085/run.sh
uv run target/pbqp-085/analyse.py target/pbqp-085
```

The `base` manifests are the same copies with `pbqp.dfs_bab_wdeg_edac`; the
`nodes-*` manifests hold the five open compiler instances with
`node_limit = 200000`, and the `long-*` manifests ecjpake and
BZ2_compressBlock.2 with a 600 s limit. Both drivers hard-code the task
checkout's path; edit `cd` and `out` to run elsewhere. Each solve prints its
class counts and finder time, and under A its removals by depth, to stderr
as `pbqp-085 …` lines, which `run.sh` keeps in `runs/*.err`. The probes check
with `veripb probe/kK.opb probe/kK-b1.pbp` (B1) and
`veripb probe/k4.opb probe/k4-keep.pbp` (A's first failure); `gen.py` and
`genb1.py` regenerate them.

## 10. Colouring-core bounds (pbqp-086)

**Question.** On the five compiler instances that every configuration
leaves at the root bound (§5, §9), which lower bound on the colouring core
raises the root, what does it cost per node, and how does it fit the Δ
state of D16 and its proof step?

### Candidates

Notation: c̃ are the residual unary costs over live options that the Δ state
leaves and c₀ is its bound; residual edge costs are non-negative and ∞
entries stay ∞. Every edge of these instances holds only 0 and ∞ (§5).

- **Resources.** Register fragments as in §9: options joined by an ∞ entry
  that is the only ∞ in its row and its column, by union-find. Within a
  clique Q, a fragment's live options form a resource of Q when they lie at
  distinct nodes, number at least two and every two are an ∞ pair. Every
  other live option is unbounded spill for Q.
- **C0, the current root and VAC.** VAC's root equals EDAC's on all 30
  compiler instances (propagation-and-bounds.md §6), so it gains nothing;
  not rerun.
- **C1, LAP, maximum over cliques** (pbqp-100 as written,
  `pbqp.dfs_bab_wdeg_edac_lapmax`). LAP_Q assigns each node of Q to one
  resource (capacity 1) or to its private spill column, at cost c̃; the
  root bound is the largest LAP_Q. The measured search variant keeps only
  the clique chosen at the root and evaluates it alone below the root; a
  maximum recomputed over all candidate cliques at every node was not
  measured.
- **C2, spill count.** At least k − R nodes of a k-clique with R resources
  take a non-resource option, so add the k − R smallest spill premiums;
  maximum over cliques, or summed over the disjoint cover of C3.
- **C3, LAP summed over node-disjoint cliques**
  (`pbqp.dfs_bab_wdeg_edac_lapsum`). Candidates are one greedy clique per
  live seed node over the ∞-edge graph, grown through live neighbours by
  decreasing ∞ degree. At the root, take the candidate restricted to the
  nodes not yet taken with the largest positive gain, LAP_Q less its nodes'
  least live residuals, until none gains. The family stays fixed; below the
  root an eliminated node keeps only its spill column at cost 0. The slot
  is the sum of the cliques' LAP values. Disjoint nodes have disjoint
  residuals, so the bounds add; pbqp-100's objection to sums concerns
  cliques that share nodes, which C3 never sums.
- **C4, the clique cut of de Givry and Katsirelos** (CP 2017): the
  single-resource at-most-one cut that toulbar2 implements. pytoulbar2
  1.4.0.1 exposes a `clique` constraint but no detection, so the cut was
  computed directly (`cut.py`).
- **C5, the clique LP**: every maximal clique (networkx's enumeration) with
  an at-most-one row per resource, the ceiling of clique reasoning. Its
  integral version, the clique ILP, and the pairwise ILP over all ∞ pairs
  give the optimum.

C1 and C3 are one change from `pbqp.dfs_bab_wdeg_edac`: after the root's
EDAC and VAC block, select the cliques once, then at every stable node fail
it if c₀ plus the slot reaches the pruning top, and otherwise raise the
floor of its branches to that sum. The slot reads c̃ and moves no cost.
Proof mode refuses both prototypes. HiGHS (through scipy) and networkx are
scratch oracles only, run with `uv run --with … python -I`; they are not
dependencies.

### Provenance

Measured on 23 November 2026, 12:51–13:42 local time (UTC+1), on the Apple
M1 Max with 64 GB and 10 cores, macOS 27.0.1, rustc 1.98.1, default release
profile. The Rust code was a local detached snapshot commit, `da03b10`, of
`ce0f330` plus both candidates, built and run from a clean worktree, so
every record says `dirty: false`. Each run was one campion-bench process
over a whole manifest, one at a time: `pbqp-gap.toml`, `pbqp-dfs-bab.toml`,
`pbqp-mid.toml` and `pbqp-compiler.toml` at 60 s, each copied with its
`solver` line changed, and the five open instances with `node_limit =
200000`, both LAP modes, under `CAMPION_PBQP_086_LAP=reoptimise` (the
default) and `=solve`. The Python oracles ran under Python 3.14.5, scipy
1.18.1 (HiGHS), networkx 3.7 and numpy 2.5.4.

Before the timed runs, `cargo test -p campion-pbqp` passed in the snapshot,
including scratch tests that check both ids, seeded and unseeded, against
brute force on every generator and on flat register-allocation instances,
check the partial claims of a root-only solve, and show a slot root of 3
where EDAC's is 0 on K_{k+1} with k = 2, 4 and 8 registers. A debug build,
where every `reoptimise` asserts equality with a fresh `solve`, ran both ids
on the five open instances for 2,000 nodes without a failed assertion. The
toulbar2 cross-check (`just crosscheck-toulbar2`) agreed on all 88 runs of
both ids over the dfs-bab manifest and the 25 proved compiler instances. The
253 proved records among the 284 timed ones agree per instance on status and
optimum, and with every manifest optimum.

**Load.** The machine was shared with other runs, and every run read above
10, so every time, every nodes-per-second figure and every proved count
within a time limit below is **measured under load**. Root bounds, optima
and the node counts of completed proofs and of node-limited runs do not
depend on load. One-minute load averages:

| Run | Local time | Load before | Load after |
|---|---|---:|---:|
| Python oracles | 12:51–13:02 | 75.51–254.65 | 148.11 |
| node limit, baseline | 13:12–13:15 | 53.47 | 42.86 |
| node limit, C1 | 13:15–13:19 | 42.86 | 76.09 |
| node limit, C3 | 13:19–13:20 | 76.09 | 76.68 |
| node limit, C1, `solve` | 13:20–13:22 | 76.68 | 34.02 |
| node limit, C3, `solve` | 13:22–13:23 | 34.02 | 40.01 |
| gap, baseline / C1 / C3 | 13:23–13:24 | 40.01 | 154.21 |
| dfs-bab and mid, all three | 13:24 | 154.21 | 150.85 |
| compiler, baseline | 13:24–13:29 | 150.85 | 29.54 |
| compiler, C1 | 13:29–13:32 | 29.54 | 27.39 |
| compiler, C3 | 13:32–13:33 | 27.39 | 24.27 |
| node limit, repeat r2, C1 and C3, both modes | 13:33–13:37 | 23.05 | 34.84 |
| node limit, repeat r3, C1 and C3, both modes | 13:37–13:42 | 34.84 | 67.63 |

### Root bounds

In the source's units. The current root is EDAC's (= VAC's). C1 and C3
are the Rust roots (c₀ + slot, or the optimum when the slot closes the
root) and equal the Python values; the other columns are Python
(`bounds.py`, `exact.py`, `cut.py`).

| Instance | Current root | C2, max | C2, sum | C1 | **C3** | C4 gain | C5 (clique LP) | Optimum | Best known |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| ecjpake_zkp_write | 12 | 21.00157 | 21.00157 | 21.00157 | **21.00157** | 0 | 21.00157 | 21.00157 | 21.00157 |
| mpi_miller_rabin | 24 | 78.00062 | 78.00062 | 78.00062 | **78.00062** | 0 | 78.00062 | 78.00062 | 78.00062 |
| convertToWithoutRowidTable | 25 | 52.04024 | 52.04024 | 52.04024 | **59.04024** | 0 | 59.06431 | 59.06431 | 59.06431 |
| sqlite3GenerateConstraintChecks | 151 | 799.26186 | 1006.33942 | 799.26186 | **1006.33942** | 0 | 1009.06472 | 1009.06472 | 1060.46903 |
| BZ2_compressBlock.2 | 23 | 23 | 23 | 24 | **26** | 0 | 26 | 26 | 26 |

The optima come from the pairwise ILP over all ∞ pairs (`exact.py`,
`verify.py`, with an independent ∞ check of the assignment), which
campion's builder accepts as a warm start, and the C3 runs below prove all
five. The C3 cover holds 1–4 cliques: (k, R) = (11, 10); (16, 10); (9, 6),
(14, 15), (11, 15), (11, 15); (83, 10), (30, 10), (17, 30); and (15, 15),
(11, 14), (13, 15). One greedy clique per seed gives the same C1, C3 and C5
as networkx's maximal-clique enumeration on all five (`bounds_greedy.py`).
On the 25 compiler instances with a known optimum, C3's root never exceeds
it and equals the current root on every one (`py/proved.log`).

### Search

With a node limit of 200,000 (incumbent, lower bound and nodes when
unproved; seconds and nodes when proved):

| Instance | Baseline | C1 | C3 |
|---|---|---|---|
| ecjpake_zkp_write | 21.00157, LB 12, 200,000 | 0.00 s, 1 | 0.00 s, 1 |
| mpi_miller_rabin | 78.00062, LB 24, 200,000 | 0.12 s, 1 | 0.02 s, 1 |
| convertToWithoutRowidTable | 59.06431, LB 25, 200,000 | 59.06431, LB 52.04024, 200,000 | 0.04 s, 73 |
| sqlite3GenerateConstraintChecks | 1060.46903, LB 151, 200,000 | 1060.46903, LB 799.26186, 200,000 | 24.93 s, 4,428 |
| BZ2_compressBlock.2 | 26, LB 23, 200,000 | 26, LB 24, 200,000 | 0.48 s, 408 |

C3 proves sqlite3GenerateConstraintChecks at 1009.06472: its root bound
lands at 1.83 s, the incumbent falls from 1060.46903 to the optimum at
13.63 s, and the proof closes at 24.91 s.

By track at 60 s:

| Track | Configuration | Proved | PAR2 (s) | Nodes on common proved |
|---|---|---:|---:|---:|
| pairwise | `pbqp.dfs_bab_wdeg_edac` | 43/43 | 0.55 | 357,222 |
| pairwise | `pbqp.dfs_bab_wdeg_edac_lapmax` | 43/43 | 0.66 | 357,207 |
| pairwise | `pbqp.dfs_bab_wdeg_edac_lapsum` | 43/43 | 0.81 | 357,207 |
| compiler | `pbqp.dfs_bab_wdeg_edac` | 25/30 | 20.07 | 25 |
| compiler | `pbqp.dfs_bab_wdeg_edac_lapmax` | 27/30 | 12.07 | 25 |
| compiler | `pbqp.dfs_bab_wdeg_edac_lapsum` | 30/30 | 0.68 | 25 |

On the compiler track C3 proves all 30, sqlite3GenerateConstraintChecks in
17.89 s and 4,428 nodes. C1, searching with its one root-selected clique, proves ecjpake and
mpi_miller_rabin at the root and leaves the other three at its root bound. On the pairwise track only
five generated dfs-bab instances have a clique with resources, (k, R) at
most (6, 6), and there the slot prunes 15 of 150 nodes; every other slot
was empty. The slot's evaluations took at most 3 ms per run, and the other
trees are the baseline's. The pairwise PAR2 differences come
from CELAR6-SUB1, whose 171,171-node tree is identical under all three
(17.62 s, 22.74 s and 29.46 s) while the load rose from 40 to 154.

### Cost per node

The Rust cost of the slot, from each search's stderr counters (`pbqp-086
evals=… ns=… max_ns=…`), at 200,000 nodes. An evaluation happens at every
stable node, about half the nodes. Share is the slot's time over the run's
elapsed time.

| Instance | Slot | Evaluations | Mean µs, `reoptimise` (r1, r2, r3) | Mean µs, `solve` (r1, r2, r3) | Share, `reoptimise` | Share, `solve` |
|---|---|---:|---|---|---:|---:|
| convertToWithoutRowidTable | C3 | 73 | 13.4, 9.3, 9.1 | 19.6, 14.1, 13.2 | 2.0–2.3% | 2.9–3.5% |
| sqlite3GenerateConstraintChecks | C3 | 4,420 | 29.2, 23.5, 23.2 | 40.4, 32.3, 32.6 | 0.5–0.6% | 0.7–0.8% |
| BZ2_compressBlock.2 | C3 | 408 | 2.4, 2.0, 2.3 | 4.7, 3.3, 3.5 | 0.2% | 0.3–0.4% |
| convertToWithoutRowidTable | C1 | 100,019 | 2.3, 0.3, 0.3 | 0.6, 0.5, 0.8 | 1.0–1.2% | 1.4–1.7% |
| sqlite3GenerateConstraintChecks | C1 | 100,062 | 21.1, 8.3, 8.4 | 18.2, 15.0, 14.3 | 1.8–2.4% | 3.6–4.2% |
| BZ2_compressBlock.2 | C1 | 199,259 | 2.5, 1.2, 1.6 | 2.2, 1.4, 1.3 | 0.4–0.5% | 0.4–0.5% |

r1 is `run.sh`'s run and r2 and r3 are `repeats.sh`'s, which alternate the
modes so that both see similar load. Every repeat and both modes give the
same trees: the same nodes, evaluations and slot fails. On ecjpake_zkp_write
and mpi_miller_rabin the single root evaluation takes 3–8 µs under C3. The
largest single C3 evaluation was 1.48 ms with `reoptimise` and 1.68 ms with
`solve`, on sqlite3GenerateConstraintChecks; these maxima include the cold
first evaluation and preemption under load. For C3, `reoptimise` takes
0.51–0.73 of `solve`'s mean in every repeat on the three instances with
more than one evaluation; on ecjpake_zkp_write and mpi_miller_rabin the
single root evaluation is a cold solve either way (ratios 1.26 and 1.01). For C1, r1 ran
`reoptimise` under heavier load than `solve`; in r2 and r3 `reoptimise` is
cheaper on sqlite3GenerateConstraintChecks and the two are within 0.5 µs
elsewhere.

Selection at the root took 0.5–1,040 ms in the C3 runs, most on
sqlite3GenerateConstraintChecks (622–1,040 ms) with 883 nodes and 40,809
edges; it runs only when the root does not decide the instance, so the
4,118-node `sqlite3VdbeExec.1`, decided at the root, is unaffected. C1's
selection evaluates every candidate's LAP and took 0.58–0.73 s there, and
3.28 s in its first run, which ran under the heaviest load. The
baseline's own nodes per second are not comparable, because C3 explores
other trees: on sqlite3GenerateConstraintChecks its 4,428 nodes take
5.6 ms each against the baseline's 0.25 ms, while the slot's share of that
run stays at 0.5–0.6%.

### Findings

1. **Summing over node-disjoint cliques is what closes the gap.** C3 raises
   the root to the optimum on three instances and within 0.024 and 2.725
   of it on the other two, and proves all five, the largest in 4,428 nodes.
   C1, the maximum over cliques that pbqp-100 specified, stops at 52.04 and
   799.26 on convertToWithoutRowidTable and sqlite3GenerateConstraintChecks
   and at 24 on BZ2_compressBlock.2, which then stay open under its
   measured variant, one root-selected clique; a maximum recomputed over
   all cliques during search was not measured, but its root bound is
   already below C3's.
2. **LAP is needed over spill counting, and the clique cut adds nothing.**
   The spill count summed over the same cover gives 52.04 and 23 where LAP
   gives 59.04 and 26, because LAP also sees costlier registers and
   register-class subsets. The single-resource cut gains 0 on all five.
3. **Little room is left above C3.** The clique LP, which needs
   fractional duals over overlapping cliques and so goes beyond the decided
   slot, is at most 0.27% higher and equals the optimum on these five.
4. **sqlite3GenerateConstraintChecks's optimum is 1009.06472**, by the
   pairwise ILP with an explicit ∞ check, campion's warm-start acceptance
   and C3's proof. The manifest's best known, 1060.46903, is 51.4 higher;
   by the manifest's rule that is listed, not a contradiction, and this
   record carries the correction.
5. **The cost per node is small enough for every node.** C3 costs a mean of
   2.0–29 µs per evaluation with `reoptimise`, at most 2.3% of a run, so no
   depth limit is needed. `reoptimise` with declared falls gives the same
   trees as `solve` and takes 0.51–0.73 of its time per evaluation for C3 on
   the three instances that search. All times are measured under load.
6. **Selection once at the root suffices here.** The greedy cover is fixed
   for the search; re-selection after decisions, as in de Givry and
   Katsirelos, was not needed on these five and was not measured elsewhere.
7. **Symmetry is no longer needed on these instances.** C3 proves
   mpi_miller_rabin at the root, where §9's dynamic symmetry needed 18,835
   nodes. Whether symmetry breaking still pays once the bound lands is
   pbqp-089's decision.

### Decision

C3 is chosen: the LAP bound summed over a node-disjoint greedy clique
cover, one redundant global slot under D16 (user decision, 2026-11-11),
evaluated at every stable node with `reoptimise` and declared falls. Its
certificate is the Δ state plus each clique's integral LAP duals, with
disjointness checked. Its proof derives each clique-resource at-most-one
constraint once at the root from the D19 binary clauses, by the cutting-
planes induction of Dold, Katsirelos et al. (CP 2026, §4.1–4.2), then adds a
`pol` per node. It stays within D16 and the pairwise-only boundary, so no
user decision is needed. pbqp-100, amended from a maximum over cliques to
this sum, implements it as `pbqp.dfs_bab_wdeg_edac_lap`.

### Reproducing

The code is `target/pbqp-086/clique-slot.patch` in the task checkout
`/Users/zayenz/projects/campion-pbqp-108`, the diff from `ce0f330` to the
snapshot `da03b10`, which the local branch `pbqp-086-measure` holds. The
drivers `run.sh` and `repeats.sh`, `analyse.py`, `make_manifests.py`, the
Python oracles (`bounds.py`, `exact.py`, `cut.py`, `bounds_greedy.py`,
`verify.py`, driven by `pyroots.sh`), the copied manifests, the JSON lines,
the stderr counters, `test.log`, `crosscheck.log` and the load log are in
`target/pbqp-086/`, which is not tracked. To repeat:

```sh
git worktree add --detach target/pbqp-086/tree pbqp-086-measure   # da03b10
# Without that branch: check out ce0f330, apply ../clique-slot.patch and
# commit, so the run metadata names a clean snapshot as the retained runs do.
(cd target/pbqp-086/tree && cargo build --release -p campion-bench)
uv run target/pbqp-086/make_manifests.py target/pbqp-086/tree target/pbqp-086/manifests
target/pbqp-086/run.sh && target/pbqp-086/repeats.sh
uv run target/pbqp-086/analyse.py target/pbqp-086
(cd target/pbqp-086 && ./pyroots.sh all)
```

`pyroots.sh` writes the Python root bounds to `py/*.log`; run it from
`target/pbqp-086`, since `verify.py` writes its assignments to the current
directory and uses the checkout's Python extension. The drivers hard-code
the task checkout's path; edit `cd` and `out` to run elsewhere. Each slot
search prints `pbqp-086 root …` (c₀, c₀ + slot, clique shapes, selection
time) and `pbqp-086 evals=…` to stderr, which the drivers keep in
`runs/*.err`.

## 11. The LAP clique bound in search (pbqp-100)

**Question.** Does `pbqp.dfs_bab_wdeg_edac_lap`, the C3 slot of §10 built
as a redundant global slot under D16 with forced-pair pruning, a root
certificate and a typed proof refusal, reach §10's roots and proofs, and
what does it cost against `pbqp.dfs_bab_wdeg_edac`?

### Provenance

Measured on 24 November 2026, 00:36–00:54 local time (UTC+1), on the Apple
M1 Max with 64 GB and 10 cores, macOS 27.0.1, rustc 1.98.1, default release
profile. The code was the local snapshot commit `b4f563a` (branch
`pbqp-100-measure`) of `9a3cbbc` plus this task's changes before the
`best_bound` correction below, built and run from a detached worktree, so
every record says `dirty: false`. Each run was one `just bench` process
over a whole manifest, one at a time: `pbqp-roots.toml` and
`pbqp-roots-lap.toml` (`node_limit = 1`), then `pbqp-compiler.toml`,
`pbqp-compiler-lap.toml`, `pbqp-gap.toml` and `pbqp-gap-lap.toml` at 60 s,
then scratch copies of the two tracks for `pbqp.dfs_bab_wdeg_edac`, the
like-for-like default, since both tracked manifests name `pbqp.dfs_bab`.
`just crosscheck-toulbar2` (pytoulbar2 1.4.0.1) then ran from the same
snapshot. The per-evaluation counters came from a separate pass of both lap
manifests on `f6379a5` (branch `pbqp-100-instrumented`), `b4f563a` plus a
scratch commit that times each slot evaluation, forced-pair pass and root
selection; its trees and optima equal the clean runs'.

**Load.** Every reading was above 10, so every time, every ms per node and
every proved count within the limit below is **measured under load**. Root
bounds, optima and the node counts of completed proofs do not depend on
load. One-minute load averages (`sysctl -n vm.loadavg`):

| Run | Local time | Load before | Load after |
|---|---|---:|---:|
| roots, default | 00:36–00:37 | 169.82 | 162.17 |
| roots, lap | 00:37 | 162.17 | 151.91 |
| compiler, `pbqp.dfs_bab` | 00:37–00:42 | 151.91 | 53.87 |
| compiler, lap | 00:42 | 53.87 | 41.90 |
| gap, `pbqp.dfs_bab` | 00:42–00:45 | 41.90 | 30.51 |
| gap, lap | 00:45 | 30.51 | 34.01 |
| compiler, `pbqp.dfs_bab_wdeg_edac` | 00:46–00:51 | 40.10 | 51.96 |
| gap, `pbqp.dfs_bab_wdeg_edac` | 00:51–00:52 | 51.96 | 71.34 |
| toulbar2 cross-check | 00:52–00:53 | 71.34 | 52.31 |
| counters, compiler, lap | 00:53 | 75.98 | 68.06 |
| counters, gap, lap | 00:53–00:54 | 68.06 | 59.11 |

### Results

Root bounds (`node_limit = 1`; `pbqp-roots*.jsonl`), in source units:

| Instance | Default root | lap root | Target (§10 C3) | Optimum | Best known before |
|---|---:|---:|---:|---:|---:|
| ecjpake_zkp_write | 12 | **21.00157** (proved) | 21.00157 | 21.00157 | 21.00157 |
| mpi_miller_rabin | 24 | **78.00062** (proved) | 78.00062 | 78.00062 | 78.00062 |
| convertToWithoutRowidTable | 25 | **59.04024** | 59.04024 | 59.06431 | 59.06431 |
| sqlite3GenerateConstraintChecks | 151 | **1006.33942** | 1006.33942 | 1009.06472 | 1060.46903 |
| BZ2_compressBlock.2 | 23 | **26** | 26 | 26 | 26 |

All five reach §10's targets. On the compiler track at 60 s, lap proves
30/30 (PAR2 0.40 s) where `pbqp.dfs_bab_wdeg_edac` and `pbqp.dfs_bab` each
prove 25/30 (PAR2 20.06 s). On the five (default: incumbent, bound and
nodes at the limit; lap: nodes and seconds to the proof):

| Instance | `pbqp.dfs_bab_wdeg_edac` | lap | lap ms/node |
|---|---|---|---:|
| ecjpake_zkp_write | 21.00157, LB 12, 9,185,659 | 1, 0.00 s | 1.7 |
| mpi_miller_rabin | 78.00062, LB 24, 594,603 | 1, 0.01 s | 12.2 |
| convertToWithoutRowidTable | 59.06431, LB 25, 3,465,838 | 59, 0.03 s | 0.47 |
| sqlite3GenerateConstraintChecks | 1060.46903, LB 151, 359,771 | 3,809, 9.61 s | 2.5 |
| BZ2_compressBlock.2 | 26, LB 23, 538,977 | 408, 0.40 s | 0.97 |

The default's own cost per node on these five is 0.007–0.17 ms, but its
trees are not lap's. On the 25 other compiler instances, which the root
decides before the slot is selected, both take 25 nodes in all, in 1.78 s
and 1.86 s. On the gap track `pbqp.dfs_bab_wdeg_edac` and lap both prove
8/8 with identical trees (173,107 nodes on the six that search, 17.20 s and
17.26 s): no clique gains there, so the slot is empty. (`pbqp.dfs_bab`
proves 6/8 there.) The cross-check agreed on all 52 runs: the 25 compiler
instances with a known optimum, the 8 gap instances and the 19 dfs-bab
instances, 0 failures.

The run proves sqlite3GenerateConstraintChecks optimal at 1009.06472, §10's
ILP optimum, so its `best_bound` in `pbqp-compiler.toml` and every variant
that lists it is now 1009.06472 (amendment 5 of the task's plan).

Slot cost (counter pass): per evaluation (every clique's LAP), per
forced-pair pass, root selection, and each one's share of the run.

| Instance | Cliques (k, R) | Evaluations, mean µs | Forced passes, mean µs | Pruned | Selection | Slot share | Forced share | Forced / slot |
|---|---|---|---|---:|---:|---:|---:|---:|
| ecjpake_zkp_write | (11,10) | 1, 3.0 | 0 | 0 | 0.4 ms | 0.2% | 0% | 0% |
| mpi_miller_rabin | (17,10) | 1, 8.1 | 0 | 0 | 4.3 ms | 0.1% | 0% | 0% |
| convertToWithoutRowidTable | (9,6), (14,15), (11,15), (11,15) | 61, 6.8 | 31, 41.1 | 57 | 3.1 ms | 6.0% | 4.5% | 75% |
| sqlite3GenerateConstraintChecks | (83,10), (30,10), (15,10) | 3,858, 23.2 | 3,590, 112.2 | 8,347 | 659 ms | 5.0% | 4.1% | 82% |
| BZ2_compressBlock.2 | (15,15), (13,15), (11,14) | 409, 2.7 | 408, 7.4 | 14 | 59 ms | 1.0% | 0.7% | 73% |

Shares exclude selection. The forced-pair pass is 73–82% of the slot's
time, but at most 4.5% of a run, far below the 50% at which the plan would
revisit running it at every node. The largest single evaluation took
128 µs and the largest forced pass 918 µs, both on
sqlite3GenerateConstraintChecks.

### Findings

1. The built slot matches §10's C3 roots exactly and proves all five open
   compiler instances. It proves sqlite3GenerateConstraintChecks in 3,809
   nodes against the prototype's 4,428, with 8,347 forced-pair removals.
2. Where no clique gains, the search is `pbqp.dfs_bab_wdeg_edac`'s, node
   for node, at the same speed.
3. Forced-pair pruning dominates the slot's time but not the run's, so it
   stays at every stable node.
4. The proof gap remains: proof mode refuses the slot
   (`ProofError::CliqueBound`), outcome (b) of the task. No VeriPB check
   failed, because no proof of the slot was written. The failure is that
   the current proof log cannot produce three of the derivations the slot
   needs:
   - **The at-most-one constraints.** Dold et al.'s induction builds each
     AMO_{Q,r} from one binary clause x_ia + x_jb ≤ 1 per ∞ pair. Only
     clause-encoded pairs carry that clause under D19. A tuple-encoded pair
     omits the y of an ∞ entry but has no such clause, and nothing in the
     log derives one from its marginals and the exactly-one constraints.
   - **The forced-pair removals.** Each needs the duals of the LAP with its
     row restricted to the removed option, but `compute_forced_costs`
     returns only the forced costs.
   - **The search steps.** The log keeps no slot-raised objective per frame
     and has no hints for a slot failure or a node closed by the slot's
     floor.

   These are the follow-up's scope. pbqp-137 closed them; see [Proofs of
   the slot](#proofs-of-the-slot-pbqp-137).

### Reproducing

Everything is in `target/pbqp-100/` of the task checkout
`/Users/zayenz/projects/campion-pbqp-108`, which is not tracked:
`snapshot.patch` (`9a3cbbc` → `b4f563a`), `instrument.patch` and
`instrument.py` (`b4f563a` → `f6379a5`), the drivers `run.sh` and
`chain2.sh`, `make_manifests.py` and the scratch manifests in `manifests/`,
the run records `runs/clean/*.jsonl` and `runs/instr/*.{jsonl,err}`,
`crosscheck.log`, `load.log`, `check.log`, and `analyse.py`, which writes
`analysis.md` from them. To repeat:

```sh
git worktree add --detach target/pbqp-100/tree pbqp-100-measure   # b4f563a
# Without that branch: check out 9a3cbbc, apply ../snapshot.patch and commit.
mkdir -p target/pbqp-100/tree/target && ln -s "$PWD/target/bench-cache" target/pbqp-100/tree/target/
python3 target/pbqp-100/make_manifests.py target/pbqp-100/tree target/pbqp-100/manifests
target/pbqp-100/run.sh "$PWD/target/pbqp-100/tree" clean benchmarks/pbqp-roots.toml \
  benchmarks/pbqp-roots-lap.toml benchmarks/pbqp-compiler.toml benchmarks/pbqp-compiler-lap.toml \
  benchmarks/pbqp-gap.toml benchmarks/pbqp-gap-lap.toml
target/pbqp-100/chain2.sh    # wdeg_edac copies, cross-check, counter pass
python3 target/pbqp-100/analyse.py target/pbqp-100 > target/pbqp-100/analysis.md
```

The drivers hard-code the task checkout's path; edit `out` to run
elsewhere.

### Proofs of the slot (pbqp-137)

Proof mode now accepts `pbqp.dfs_bab_wdeg_edac_lap` under DFS and Luby
restarts. It still refuses the slot with HBFS, dead-end elimination, VAC,
RII or RM (`ProofError::CliqueBound`). The log derives each resource's
at-most-one from the pairwise clauses, and for a tuple-encoded pair it
first derives the clause by RUP from the marginals. It writes a slot failure
or a floor-pruned close as one `pol` over D, the duals' terms and K·S. A
forced-pair removal uses the duals of the clique with the row held to the
removed option, and an infeasible clique uses a Hall set. Logged and plain
runs search the same nodes.

**Provenance.** Run on 23 December 2026, 21:45–21:50 local time (UTC+1), on
the Apple M1 Max with 64 GB and 10 cores, macOS 27.0.1, rustc 1.98.1,
default release profile. The code was the change that added clique-bound
proofs, on top of commit `db6013ff`. The command was `just proof-check
benchmarks/pbqp-proof-lap.toml 1200 dfs-bab-wdeg-edac-lap`: a 120 s solve
limit and a 1200 s VeriPB timeout. One-minute load averages were 330 before and 368 after, so the
seconds are **measured under load**. Verdicts, node counts and proof sizes
do not depend on load.

| Instance | Verdict | Plain nodes | Logged nodes | Proof MB | Plain s | Logged s | VeriPB s |
|---|---|---:|---:|---:|---:|---:|---:|
| ecjpake_zkp_write | accepted | 1 | 1 | 0.0 | 0.52 | 0.03 | 0.01 |
| mpi_miller_rabin | accepted | 1 | 1 | 0.0 | 0.11 | 0.15 | 0.03 |
| convertToWithoutRowidTable | accepted | 59 | 59 | 0.8 | 0.10 | 0.13 | 0.06 |
| sqlite3GenerateConstraintChecks | accepted | 3,809 | 3,809 | 390.8 | 35.66 | 93.97 | 69.37 |
| BZ2_compressBlock.2 | accepted | 408 | 408 | 63.5 | 4.80 | 8.75 | 10.05 |

Every proof concludes with equal lower and upper bounds at the optimum of
§11's table, scaled by 10⁶. None timed out. `just proof-check` on
`benchmarks/pbqp-proof.toml`, which now includes the configuration, gave 156
accepted, 0 rejected, 0 timeout and 0 error.

**Evidence.** The proof-check output of both manifests, the `just veripb`
output and the proofs of the small fixtures are in
`~/projects/campion-evidence/campion/pbqp-137/runs/`. The VeriPB-checked
hand proofs of the plan's examples are in `hand/` next to it.

## 12. RII at the root only, on the three ranking tracks (pbqp-133)

**Question.** Question 13 was reopened on 2026-11-23, because RII proves a
12,024-node chain component from an outside layout report at the root while
the default stops at 60 s with a 45% gap
([decomposition-during-search.md](decomposition-during-search.md) §1). §5
kept RII out of the default because it slows the node rate during search.
Does RII run once at the root, `pbqp.dfs_bab_wdeg_edac_rii_root`, keep the
chain win without that cost? How does it rank against the default, RII at
every node and VAC to depth 2 on the pairwise, compiler and generated layout
tracks?

### The configuration

`pbqp.dfs_bab_wdeg_edac_rii_root` is `pbqp.dfs_bab_wdeg_edac` with
`Config::rii = Rii::Root`. RII runs in the root's first propagation, to its
fixpoint after the assumptions. After that the reductions class stops
running RII, so the root's later passes and every search node apply RI and
RII is never tried again. A fork keeps the setting, so component searches
and parallel strategies see the same rule. Certificates and proofs follow
the `-rii` configurations: an edge that RII creates leaves an i64 result
without a Δ-certificate, and proof mode logs RII through `red` steps and
refuses it beside DEE or VAC. A unit test on a soft K4 with a degree-two
node counts RII eliminations through the kernel event observer. It finds
them before the root drops its history and none after, while
`pbqp.dfs_bab_wdeg_edac_rii` also eliminates below the root.

### Provenance

Measured on 23 and 24 December 2026, 23:44–00:09 local time (UTC+1), on the
Apple M1 Max with 10 cores, rustc 1.98.1, default release profile. The code
was the change that added `pbqp.dfs_bab_wdeg_edac_rii_root`, on top of
commit `5e5824e8`, built from a clean tree, so every record says
`dirty: false`. Each solve was its own `campion-bench` process on a
one-entry manifest. The four configurations ran back to back on each entry,
with the order rotated by one per entry, one solve at a time, under the
shared measurement lock in three sessions of 2, 8 and 13 minutes. The limit
was 60 s, with no node limit. The comparison rule was written down before
the first run.

**Load.** Every reading was far above 10, so every time and every node count
at the limit below is **measured under load**. One-minute load averages:

| Session | Local time | Load before | Load after |
|---|---|---:|---:|
| pairwise (43 entries) | 23:44–23:46 | 288.20 | 109.89 |
| compiler entries 0–24 | 23:46–23:55 | 90.41 | 273.76 |
| compiler entries 25–29, layout | 23:56–00:09 | 292.57 | 326.02 |

The five open compiler runs used about half a core each: 149–166 CPU
seconds against about 304 wall seconds for the track. Proved counts, optima
and the node counts of completed proofs do not depend on load. The default's
pairwise node count, 357,222, equals pbqp-067's, so its search is unchanged.

**Range refusals.** `pbqp.dfs_bab_wdeg_vac` refuses `layout-3153-full` and
`layout-17473-feasible`: their costs times K = 1000 leave the range of
finite i64 costs. It writes no record for them. The primary ranking
therefore computes the layout track over the three entries every
configuration ran. A sensitivity ranking counts the two refusals as
unproved at 120 s.

### Results

Per track. The compiler column "Seconds on the 25" sums over the instances
that every configuration proved. The layout columns cover all five entries,
as in the sensitivity ranking: VAC's PAR2 counts its two refusals at 120 s,
and its nodes are those of the three entries it ran:

| Configuration | Pairwise proved | PAR2 (s) | Nodes | Compiler proved | PAR2 (s) | Seconds on the 25 | Nodes | Layout proved | PAR2 (s) | Nodes |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `pbqp.dfs_bab_wdeg_edac` | 43/43 | 0.521 | 357,222 | 25/30 | 20.13 | 4.02 | 8,291,261 | 5/5 | 0.222 | 164 |
| `pbqp.dfs_bab_wdeg_edac_rii_root` | 43/43 | 0.526 | 356,975 | 25/30 | 20.17 | 5.22 | 7,699,654 | 5/5 | 0.381 | 5 |
| `pbqp.dfs_bab_wdeg_edac_rii` | 43/43 | 0.647 | 293,635 | 25/30 | 20.18 | 5.30 | 2,276,994 | 5/5 | 0.386 | 5 |
| `pbqp.dfs_bab_wdeg_vac` | 43/43 | 0.530 | 329,036 | 25/30 | 20.13 | 3.76 | 6,555,899 | 3/5 | 48.08 | 3 |

CPU seconds per track (user and system time of the process, which includes
reading the instance):

| Configuration | Pairwise | Compiler | Layout |
|---|---:|---:|---:|
| `pbqp.dfs_bab_wdeg_edac` | 25.0 | 165.8 | 1.7 |
| `pbqp.dfs_bab_wdeg_edac_rii_root` | 25.2 | 154.9 | 2.3 |
| `pbqp.dfs_bab_wdeg_edac_rii` | 29.6 | 149.2 | 2.2 |
| `pbqp.dfs_bab_wdeg_vac` | 25.3 | 160.9 | 1.0 (3 entries) |

Ranking, primary rule (layout over its three common entries):

| Rank | Configuration | Proved score | PAR2 score (s) | Above the best |
|---:|---|---:|---:|---:|
| 1 | `pbqp.dfs_bab_wdeg_edac` | 0.9444 | 6.91 | 0.0% |
| 2 | `pbqp.dfs_bab_wdeg_vac` | 0.9444 | 6.93 | 0.2% |
| 3 | `pbqp.dfs_bab_wdeg_edac_rii_root` | 0.9444 | 6.95 | 0.5% |
| 4 | `pbqp.dfs_bab_wdeg_edac_rii` | 0.9444 | 6.99 | 1.1% |

Sensitivity, all five layout entries, a refusal counted as unproved:

| Rank | Configuration | Proved score | PAR2 score (s) | Above the best |
|---:|---|---:|---:|---:|
| 1 | `pbqp.dfs_bab_wdeg_edac` | 0.9444 | 6.96 | 0.00% |
| 2 | `pbqp.dfs_bab_wdeg_edac_rii_root` | 0.9444 | 7.03 | 0.98% |
| 3 | `pbqp.dfs_bab_wdeg_edac_rii` | 0.9444 | 7.07 | 1.60% |
| 4 | `pbqp.dfs_bab_wdeg_vac` | 0.8111 | 22.91 | 229% |

Per entry, where the configurations differ:

- **Layout.** All four prove every entry they run, at the root except one:
  the default needs 160 nodes and 0.33 s on `layout-3153-full`, against one
  node and 0.78 s with RII at the root. On every layout entry RII at the
  root costs time without saving any: 0.02–0.03 s against 0.01–0.02 s
  at 470 variables, 0.38 s against 0.23 s on `layout-3153-feasible` and 0.70 s
  against 0.51 s on `layout-17473-feasible`. The generated layout track does
  not reproduce the chain component that reopened question 13. The default
  proves all five entries in under a second.
- **Compiler.** The same 25 instances are proved. The whole difference in
  their seconds is `sqlite3VdbeExec.1`, proved at the root by all four: 3.99 s
  for the default, 5.19 s with RII at the root, 5.27 s with RII throughout and
  3.72 s with VAC. On the five open instances every configuration ends with
  the same incumbent and the same root bound (12, 24, 25, 151 and 23). RII at
  the root changes neither, and its node count at the limit (7.7 million
  against 8.3 million) depends on load.
- **Pairwise.** RII at the root changes the pairwise search hardly at all
  (356,975 nodes against 357,222) and costs 1.0% in PAR2. RII at every node
  cuts nodes by 18% and costs 24% in time, as in §5.

### Conclusions

- **First place.** The default, `pbqp.dfs_bab_wdeg_edac`, ranks first under
  both rules. Under the primary rule VAC to depth 2 is 0.2% behind and RII at
  the root 0.5% behind. Both are ties under the 1% margin, and the tie goes
  to the default, which has fewer features. RII at every node is 1.1%
  behind, just outside the margin. In the sensitivity ranking RII at the
  root is second at 0.98%, at the edge of a tie. VAC falls to last, because
  it cannot run two of the five layout entries.
- **Noise.** All four have the same proved score, and the PAR2 margins are
  0.2–1.1%. That is well inside the 7% that identical work varied under load
  in pbqp-067, and this run had loads of 90–326 on 10 cores. Two
  differences repeat across entries and the two RII variants, so they are
  probably real: RII adds 0.01–0.44 s at the root on the layout entries and
  about 1.2 s on `sqlite3VdbeExec.1`, and RII at every node costs about a
  quarter more time on the pairwise track. The order of the first three is
  not settled, and no task yet reruns them on a quiet machine: pbqp-140 lists
  other close calls. pbqp-089 ranks them again among its contenders.
- **Gains and losses of RII at the root.** It keeps the default's search: it
  proves the same instances, has the same incumbents and almost the same
  pairwise tree. It also avoids RII's 24% pairwise slowdown during search.
  It removes the 160-node search on `layout-3153-full`. It costs time at the
  root on every layout entry and on `sqlite3VdbeExec.1`, and on these tracks
  it proves nothing the default does not. On the evidence here, its only
  case is the outside chain component, which these tracks do not contain.
- **The default stays `pbqp.dfs_bab_wdeg_edac`.** pbqp-089 decides the
  default with RII at the root as one of its contenders. VAC to depth 2
  needs a fix for its scaling range before it can run the whole layout
  track.

### Reproducing

The comparison rule, the drivers, the run records, the session and load
log and the `just check` log are in `campion/pbqp-133/` of the evidence
archive (`~/projects/campion-evidence`), which is not tracked.
`session.sh LABEL MANIFEST START END …` takes the measurement lock, logs
`uptime`, and runs `interleave.py`. `interleave.py` runs one-entry manifests
for the four configurations with the order rotated by entry, and records
CPU seconds and peak RSS. `summarize.py WORKTREE EVIDENCE` applies
`benchmarks/pbqp_study.py`'s summary with the layout track added and writes
`summary.md`. From a checkout of the change, with the instance cache in
`target/bench-cache`:

```sh
cargo build --release -p campion-bench
E=~/projects/campion-evidence/campion/pbqp-133
$E/session.sh pairwise benchmarks/pbqp-gap.toml 0 99 benchmarks/pbqp-dfs-bab.toml 0 99 benchmarks/pbqp-mid.toml 0 99
$E/session.sh compiler-a benchmarks/pbqp-compiler.toml 0 25
$E/session.sh compiler-b-layout benchmarks/pbqp-compiler.toml 25 30 benchmarks/pbqp-layout.toml 0 99
python3 $E/summarize.py "$PWD" $E
```

The scripts hard-code the worktree and evidence paths at their top. Edit
them to run elsewhere.

## 13. The S5b contenders against the default and toulbar2 (pbqp-089)

**Question.** Which exact configuration should pbqp-090 promote after S5b, by
the brief's ranking rule (D17) on the pairwise, compiler and layout tracks,
and how much of the gap to toulbar2 does it close?

**Answer.** `pbqp.dfs_bab_wdeg_edac_lap` wins under the rule. It is the only
contender that proves all 30 compiler instances; the others and toulbar2
prove 25. Its win rests on the compiler track alone, and it does not run on
lexicographic costs.

### Contenders and settings

All are sequential, use dom/wdeg and take RN's solution as their seed.

| Configuration | Adds to the default | Option values |
|---|---|---|
| `pbqp.dfs_bab_wdeg_edac` | – (the default) | EDAC, at most 10,000 existential repairs per run |
| `pbqp.dfs_bab_wdeg_edac_lap` | The LAP clique bound (§11) | – |
| `pbqp.dfs_bab_wdeg_edac_rii_root` | RII in the root's first propagation (§12) | `rii=root` |
| `pbqp.dfs_bab_wdeg_edac_rii` | RII at every node | `rii=on` |
| `pbqp.dfs_bab_wdeg_vac` | VACε at the root and to a depth | `vac=depth:2:1000`: depth 2, costs scaled by 1000 |
| `pbqp.dfs_bab_wdeg_edac_dds` | Splits components during search (pbqp-132) | – |

toulbar2 is pytoulbar2 1.4.0.1 with `LcLevel = 4` and every other option at
its default, as in [hard-track.md](hard-track.md) §1. It is a reference and
is not ranked.

### Provenance

Measured on 29 December 2026, 18:50–22:58 local time (UTC+1), on the Apple M1
Max with 64 GB and 10 cores, rustc 1.98.1, default release profile. Every
record names commit `e8b6886d` with `dirty: false`; it is this task's change to
the study script, which reached main as part of the pbqp-089 commit. The binary
was built at `020a8b4a`; the commit between them changes no Rust code. The comparison rule
was written down before the first timed run and did not change.

Each solve was its own `campion-bench --solver` process on a one-entry
manifest. The six contenders and toulbar2 ran back to back on each entry, one
solve at a time, with the order rotated by one per entry, under the shared
measurement lock. There was one round. The limit was 60 s: wall clock for
Campion, CPU time for toulbar2, which has no other limit. Load therefore costs
Campion search time and does not cost toulbar2 any, so their proved counts
at the limit are not a like-for-like comparison.

**Load.** Every figure below is **measured under load**. One-minute load
averages of the sessions; the loads read before the individual Campion runs
of the three tracks were 53–156:

| Session | Local time | Load before | Load after |
|---|---|---:|---:|
| ranking tracks, first part | 18:50–19:15 | 97.19 | 103.71 |
| ranking tracks, rest | 19:17–19:36 | 77.16 | 159.77 |
| i128 and lexicographic layout | 19:37–19:38 | 161.89 | 170.03 |
| CPU check of the misses, first part | 19:39–20:06 | 158.75 | 56.89 |
| CPU check of the misses, rest | 20:06–20:16 | 57.40 | 30.77 |
| hard track, first part | 20:59–21:24 | 159.74 | 130.50 |
| hard track, second part | 21:24–21:52 | 139.49 | 130.92 |
| hard track, third part | 21:52–22:19 | 142.21 | 197.39 |
| hard track, fourth part | 22:20–22:45 | 199.73 | 180.51 |
| hard track, last run | 22:57–22:58 | 158.33 | 156.46 |

An earlier hard-track session was thrown away and the track rerun in full,
because an edit to the brief during it made the records say `dirty: true`.

### Per track

Over every entry of each track. A refused entry counts as unproved at 120 s in
PAR2 and has no nodes or root gap. The root gap is the mean of
|best known − root bound| / max(|best known|, |root bound|). It leaves out the
infeasible `uniform-32-2`. toulbar2's root bound is the one it reports after
preprocessing. CPU is user and system time of the process, reading included.

**Pairwise, 43 entries**

| Configuration | Proved | PAR2 (s) | Root gap | Nodes | CPU (s) |
|---|---:|---:|---:|---:|---:|
| `pbqp.dfs_bab_wdeg_edac` | 43 | 1.13 | 25.34% | 357,222 | 27.8 |
| `pbqp.dfs_bab_wdeg_edac_lap` | 43 | 1.22 | 24.94% | 357,193 | 27.4 |
| `pbqp.dfs_bab_wdeg_edac_rii_root` | 42 | 3.09 | 22.29% | 356,833 | 27.3 |
| `pbqp.dfs_bab_wdeg_edac_rii` | 43 | 1.17 | 22.29% | 293,635 | 32.3 |
| `pbqp.dfs_bab_wdeg_vac` | 43 | 1.37 | 19.24% | 329,036 | 27.3 |
| `pbqp.dfs_bab_wdeg_edac_dds` | 43 | 1.19 | 25.34% | 327,962 | 26.2 |
| toulbar2 | 43 | 0.45 | 20.00% | 128,337 | 10.9 |

**Compiler, 30 entries**

| Configuration | Proved | PAR2 (s) | Root gap | Nodes | CPU (s) |
|---|---:|---:|---:|---:|---:|
| `pbqp.dfs_bab_wdeg_edac` | 25 | 20.17 | 8.88% | 7,305,642 | 190.3 |
| `pbqp.dfs_bab_wdeg_edac_lap` | **30** | **0.74** | **0.01%** | 4,303 | 22.3 |
| `pbqp.dfs_bab_wdeg_edac_rii_root` | 25 | 20.13 | 8.88% | 10,408,367 | 206.5 |
| `pbqp.dfs_bab_wdeg_edac_rii` | 25 | 20.09 | 8.88% | 4,282,037 | 209.5 |
| `pbqp.dfs_bab_wdeg_vac` | 25 | 20.16 | 8.88% | 4,687,115 | 175.6 |
| `pbqp.dfs_bab_wdeg_edac_dds` | 25 | 20.22 | 8.88% | 7,963,344 | 163.7 |
| toulbar2 | 25 | 20.09 | 8.88% | 6,243,863 | 313.1 |

**Layout, 5 entries (i64)**

| Configuration | Proved | PAR2 (s) | Root gap | Nodes | CPU (s) |
|---|---:|---:|---:|---:|---:|
| `pbqp.dfs_bab_wdeg_edac` | 5 | 0.52 | 0.00% | 164 | 1.6 |
| `pbqp.dfs_bab_wdeg_edac_lap` | 5 | 0.45 | 0.00% | 216 | 1.6 |
| `pbqp.dfs_bab_wdeg_edac_rii_root` | 5 | 0.76 | 0.00% | 5 | 2.1 |
| `pbqp.dfs_bab_wdeg_edac_rii` | 5 | 0.69 | 0.00% | 5 | 2.0 |
| `pbqp.dfs_bab_wdeg_vac` | 3, 2 refused | 48.16 | 0.00% | 3 | 0.9 |
| `pbqp.dfs_bab_wdeg_edac_dds` | 5 | 0.48 | 0.00% | 151 | 1.6 |
| toulbar2 | 3, 2 refused | 48.04 | 0.00% | 0 | 0.7 |

VAC refuses `layout-3153-full` and `layout-17473-feasible`, because their costs
times 1000 leave the finite i64 range. toulbar2 refuses the same two, because
their bound overflows its costs.

**The five original compiler failures.** Wall seconds and nodes of a proof, or
the CPU seconds of a run stopped at 60 s of wall time. Every miss still had
its root bound when it stopped (12, 24, 25, 151 and 23).

| Instance | default | lap | rii_root | rii | vac | dds | toulbar2 |
|---|---:|---:|---:|---:|---:|---:|---:|
| ecjpake_zkp_write | miss, 37.1 | 0.00 s, 1 | miss, 55.1 | miss, 50.5 | miss, 15.3 | miss, 19.1 | miss, 60.4 |
| mpi_miller_rabin | miss, 37.9 | 0.02 s, 1 | miss, 41.7 | miss, 44.1 | miss, 34.9 | miss, 35.4 | miss, 60.3 |
| convertToWithoutRowidTable | miss, 27.8 | 0.04 s, 59 | miss, 30.9 | miss, 28.3 | miss, 35.7 | miss, 39.4 | miss, 60.4 |
| sqlite3GenerateConstraintChecks | miss, 39.2 | 15.85 s, 3,809 | miss, 45.5 | miss, 35.0 | miss, 26.9 | miss, 20.2 | miss, 63.8 |
| BZ2_compressBlock.2 | miss, 42.4 | 0.95 s, 408 | miss, 27.3 | miss, 45.7 | miss, 56.8 | miss, 43.7 | miss, 61.0 |

The only other miss is CELAR6-SUB1 with RII at the root, at 18.7 CPU seconds.

### Ranking

Primary rule: the layout track is its three entries that every contender runs.

| Rank | Configuration | Proved score | PAR2 score (s) |
|---:|---|---:|---:|
| 1 | `pbqp.dfs_bab_wdeg_edac_lap` | 1.0000 | 0.75 |
| 2 | `pbqp.dfs_bab_wdeg_edac` | 0.9444 | 7.16 |
| 3 | `pbqp.dfs_bab_wdeg_edac_rii` | 0.9444 | 7.17 |
| 4 | `pbqp.dfs_bab_wdeg_edac_dds` | 0.9444 | 7.17 |
| 5 | `pbqp.dfs_bab_wdeg_vac` | 0.9444 | 7.27 |
| 6 | `pbqp.dfs_bab_wdeg_edac_rii_root` | 0.9367 | 7.81 |

Sensitivity: all five layout entries, a refusal unproved at 120 s.

| Rank | Configuration | Proved score | PAR2 score (s) |
|---:|---|---:|---:|
| 1 | `pbqp.dfs_bab_wdeg_edac_lap` | 1.0000 | 0.81 |
| 2 | `pbqp.dfs_bab_wdeg_edac` | 0.9444 | 7.28 |
| 3 | `pbqp.dfs_bab_wdeg_edac_dds` | 0.9444 | 7.30 |
| 4 | `pbqp.dfs_bab_wdeg_edac_rii` | 0.9444 | 7.32 |
| 5 | `pbqp.dfs_bab_wdeg_edac_rii_root` | 0.9367 | 7.99 |
| 6 | `pbqp.dfs_bab_wdeg_vac` | 0.8111 | 23.23 |

Both rules pick LAP, with no contender tied with it.

### How much load and single tracks matter

- **The misses.** The stopped Campion runs got only 15–57 CPU seconds, so by
  the rule written beforehand all five compiler failures and CELAR6-SUB1 are
  load-dependent. A check added after the ranking reran each of the 26 misses
  once with 62 CPU seconds and no effective wall limit. All 25 compiler runs
  still missed. RII at the root proved CELAR6-SUB1 in 18.6 CPU seconds, so
  that miss is an artefact of load, and with it the last place of RII at the root
  is too. The ranking keeps the miss, because the rule does not rerun.
- **CELAR6-SUB1** took the other five 36–44 s of wall time for 18–24 CPU
  seconds. Under a slightly higher load any of them could have missed it.
  Had LAP alone missed it, LAP would still lead by proved score.
- **LAP's own proofs.** Four of the five take at most 1.2 CPU seconds, so load
  hardly threatens them. sqlite3GenerateConstraintChecks needs 15 and took
  15.9 s of wall time. A later trial of the study script, not part of the
  ranking, ran LAP under loads of 187–218 while tests were building. There it
  missed sqlite3GenerateConstraintChecks after 8.1 CPU seconds and CELAR6-SUB1
  after 6.7. A later rerun for the review, at loads of 151–168, stopped at the
  60 s limit after 3,656 of the 3,809 nodes. So load can turn 30 of 30 into
  29, which would still lead the others' 25.
- **CPU seconds in place of wall seconds** keep LAP first, 0.52 s against
  6.99 s for the next.
- **Without the six load-dependent entries** all contenders prove
  everything, five of them lie within 0.03 s of each other (0.22–0.25 s) and
  the rule picks RII at the root over LAP. Those six include all five
  compiler failures, so this shows that they carry the whole result.
- **Without one track.** Without the pairwise or the layout track, LAP stays
  first. Without the compiler track, all but RII at the root prove
  everything and the default wins its tie; LAP is fourth, 0.10 s behind.

The order from second place down is noise. The default, RII, DDS and VAC are
within 1.6% under the primary rule, and §12's four configurations changed places.

### Cost types and proofs

The i128 and lexicographic layout manifests do not enter the ranking. Seconds
are wall time under loads of 162–176, one run each:

| Configuration | i128 proved | Seconds at 470, 3153 and 17473 variables | `Lex<8>` proved | Seconds |
|---|---:|---|---:|---|
| `pbqp.dfs_bab_wdeg_edac` | 3/3 | 0.02, 1.09, 1.43 | 3/3 | 0.08, 3.08, 6.98 |
| `pbqp.dfs_bab_wdeg_edac_lap` | 3/3 | 0.03, 1.66, 1.93 | refused | – |
| `pbqp.dfs_bab_wdeg_edac_rii_root` | 3/3 | 0.03, 2.82, 3.77 | 3/3 | 0.09, 6.74, 7.67 |
| `pbqp.dfs_bab_wdeg_edac_rii` | 3/3 | 0.04, 2.48, 2.40 | 3/3 | 0.22, 8.43, 8.84 |
| `pbqp.dfs_bab_wdeg_vac` | 3/3 | 0.05, 2.09, 1.36 | refused | – |
| `pbqp.dfs_bab_wdeg_edac_dds` | 3/3 | 0.04, 0.93, 0.90 | 3/3 | 0.05, 2.19, 5.74 |

All proved optima agree. VAC runs in i128 on the full encoding of
`layout-3153`, which it refuses in i64.

Whether each contender solves, and whether proof mode covers it. "Checked"
means that VeriPB has accepted proofs of that configuration on that type.
"Written" means that proof mode completes and writes a proof, which this task
tried on the 470-variable layout instance without running VeriPB.

| Configuration | i64 | i128 | `Lex<K>` |
|---|---|---|---|
| `pbqp.dfs_bab_wdeg_edac` | solves; checked (a) | solves; written (d) | solves; written (d) |
| `pbqp.dfs_bab_wdeg_edac_lap` | solves; checked (b) | solves; written | refuses to solve (e) |
| `pbqp.dfs_bab_wdeg_edac_rii_root` | solves; written (c) | solves; written | solves; written |
| `pbqp.dfs_bab_wdeg_edac_rii` | solves; checked (a) | solves; written (d) | solves; written (d) |
| `pbqp.dfs_bab_wdeg_vac` | solves unless the scaled costs leave i64; checked (a) | solves; written | refuses to solve (e) |
| `pbqp.dfs_bab_wdeg_edac_dds` | solves; written, but the search does not split (f) | as i64 (f) | as i64 (f) |

Sources. Solving is shown by the runs above. The rest:

- (a) `just proof-check` on `benchmarks/pbqp-proof.toml`, 156 proofs accepted
  (pbqp-138).
- (b) pbqp-137: all five compiler failures (§11) and
  `veripb_accepts_the_proofs_of_the_lap_clique_slot`.
- (c) The tests in `tests/proof_logging.rs` cover it and `just proof-check` has
  included it since `fa493f5c`, but no retained VeriPB run of it was found.
- (d) `veripb_accepts_the_proofs_of_i128_solves` and
  `veripb_accepts_the_proofs_of_lex_solves` check relatives on these types:
  `pbqp.dfs_bab`, HBFS with EDAC, and RII with RM. Neither runs this exact
  configuration.
- (e) `SolveError::CliqueBoundNeedsScalarCosts` and
  `SolveError::VacNeedsIntegerCosts`, tested in
  `crates/campion-pbqp/tests/lex_costs.rs`.
- (f) Proof mode ignores `dds` and writes the default's proof byte for byte
  (`src/exact/tests/nested_components.rs`).

RII's proofs are large: 167 MB in i64 and 301 MB in i128 on that instance,
against 2.9 MB and 1.5 MB for the default. toulbar2 writes no VeriPB proof in
this setup and was run on i64 instances only.

### The hard track

`benchmarks/pbqp-hard.toml` is a stress test that the ranking never reads. It
also ran `pbqp.dfs_bab_wdeg_vac_root`. **Only 10 of its 20 entries ran.** The
host of the other ten, `genoweb.toulouse.inrae.fr` (seven ProteinFolding, two
ProteinDesign and grid20x20.f10), timed out on every attempt from 18:50 to
23:10, and no local copy was found. The question that brought root VAC here, its
root gap on ProteinFolding and 1UBI.13p.19aa, is therefore still open. The
ten that ran are six CELAR subproblems, graph06, had14, chr15a and scr15.

| Configuration | Proved of 10 | PAR2 (s) | Root gap | Nodes | CPU (s) |
|---|---:|---:|---:|---:|---:|
| `pbqp.dfs_bab_wdeg_edac` | 2 | 105.2 | 78.76% | 1,305,071 | 104.4 |
| `pbqp.dfs_bab_wdeg_edac_lap` | 1 | 108.5 | 75.64% | 981,872 | 96.0 |
| `pbqp.dfs_bab_wdeg_edac_rii_root` | 1 | 112.9 | 78.04% | 1,229,116 | 91.6 |
| `pbqp.dfs_bab_wdeg_edac_rii` | 1 | 113.2 | 78.04% | 1,025,088 | 88.0 |
| `pbqp.dfs_bab_wdeg_vac` | 1 | 110.9 | 78.74% | 926,291 | 84.3 |
| `pbqp.dfs_bab_wdeg_edac_dds` | 1 | 111.1 | 78.76% | 1,062,660 | 82.4 |
| `pbqp.dfs_bab_wdeg_vac_root` | 1 | 111.4 | 78.74% | 1,193,857 | 91.9 |
| toulbar2 | 9 | 145.0 | 78.04% | 2,899,810 | 230.7 |

These proved counts depend on load and say little. The loads before the runs
were 105–247, and a Campion run that stopped at 60 s of wall time had received
only 4–19 CPU seconds. toulbar2 always got its 60, over as much as 11 minutes
of wall time, which is why its PAR2 passes 120 s. The one difference between
contenders, CELAR6-SUB2, is load too: the default proved it after 43.6 s with
18.5 CPU seconds, and LAP stopped at 60 s with 18.8 CPU seconds, on almost
the same number of nodes.

Two results do not depend on load. On chr15a LAP lowers the root gap from
87.21% to 61.52% and proves the optimum in 3,705 nodes against 132,134. On
graph06 VAC lowers the root gap from 0.29% to 0.02%. On the CELAR entries every contender's root gap is 96–100%.

### Limits

- **The layout track** has five entries from three generator settings, all
  with seed 3. Hub degree varies (two hubs of 17, three of 64, one of 1,572),
  but only together with the size and the number of hubs. Domain width does not
  vary: every entry draws 2 to 64 options with median 8 and 10% singletons.
  Matrix fill does not vary either: 36% violations and 6% for each priority.
  The track cannot show how a contender responds to domain width or fill, and
  it does not contain the chain component on which RII wins
  ([decomposition-during-search.md](decomposition-during-search.md) §1).
- **The compiler failures were LAP's design target.** §10 and §11 developed
  the bound on the same five graphs, so 30 of 30 is not evidence on unseen
  graphs. On the other 25 LAP changes nothing.
- **One round under heavy load.** It settles first place, not the rest.

### Conclusions

- **The choice is `pbqp.dfs_bab_wdeg_edac_lap` as the new global default** for
  i64 and i128 costs. LAP also runs on f64, where results carry no
  certificate, but this study measured no f64 run, so the f64 default stays
  until pbqp-090 compares the two there (§14). Nothing here argues for only a compiler-specific
  preview: where no clique gains, LAP searches almost the default's tree, with
  27.4 against 27.8 CPU seconds on the pairwise track, and it proves every
  layout entry.
- **Lexicographic costs need a fallback.** LAP refuses `Lex<K>`, and
  `HeapLex`, which landed after the runs. Making it the
  default without one would turn a lexicographic solve that names no
  algorithm from a proof into an error. On those costs the default should stay
  `pbqp.dfs_bab_wdeg_edac`, which proves all three lexicographic entries.
  pbqp-090 decides how to express that.
- **The gap to toulbar2.** On the compiler track LAP turns a tie at 25 into
  30 against 25. On the layout track Campion runs two entries that toulbar2
  refuses. On the pairwise track no contender closes the gap: toulbar2 needs
  10.9 CPU seconds, the contenders 26–32. VAC reaches toulbar2's mean root
  gap there but saves no time.

### Reproducing

The rule, scripts, records, session log and tables are in `campion/pbqp-089/`
of the evidence archive (`~/projects/campion-evidence`), which is not tracked.
`session.sh PHASE [MINUTES]` takes the lock and resumes where it stopped;
`report.py` prints every table here. From a checkout with the instances in
`target/bench-cache`, the first step below gives the ranking without toulbar2
and without interleaving:

```sh
just pbqp-study run target/release/campion-bench target/s5b \
  pbqp.dfs_bab_wdeg_edac pbqp.dfs_bab_wdeg_edac_lap pbqp.dfs_bab_wdeg_edac_rii_root \
  pbqp.dfs_bab_wdeg_edac_rii pbqp.dfs_bab_wdeg_vac pbqp.dfs_bab_wdeg_edac_dds
just pbqp-study summarize target/s5b \
  pbqp.dfs_bab_wdeg_edac pbqp.dfs_bab_wdeg_edac_lap pbqp.dfs_bab_wdeg_edac_rii_root \
  pbqp.dfs_bab_wdeg_edac_rii pbqp.dfs_bab_wdeg_vac pbqp.dfs_bab_wdeg_edac_dds
```

`run --hard` and `stress` do the same for the hard track. The scripts name the
worktree and evidence paths at their top; edit them to run elsewhere.

## 14. The LAP clique bound against the old default on f64 costs (pbqp-090)

**Question.** §13 measured no f64 run. Should `pbqp.dfs_bab_wdeg_edac_lap` be
the default on f64 costs too?

**Answer.** No. The two tie under D17's rule, and a tie goes to the
configuration with fewer features, `pbqp.dfs_bab_wdeg_edac`.

### Method

As in §13, with `campion-bench --cost-type f64`, which this task added: one
process per solve, one solve at a time under the shared measurement lock, a
limit of 60 s of wall time, both ids back to back on each entry, the first
alternating, one round. The tracks are the pairwise and the compiler one,
with equal weight. The layout track is left out, because its folded costs
stand for exact integers. An f64 result counts as proved if it agrees with the
known value within campion-bench's relative tolerance of 1e-9; none
disagreed. The rule was written down before the first timed run and did not
change.

Measured on 30 December 2026, 01:53–02:22 local time (UTC+1), on the machine
of §13, rustc 1.98.1, default release profile. Every record names commit
`d21c4639` with `dirty: false`, and the binary was built from the same clean
clone. The figures are **measured under load**: the one-minute load averages
before the runs were 124–173.

### Results

| Track | Configuration | Proved | PAR2 (s) | Root gap | Nodes | CPU (s) |
|---|---|---:|---:|---:|---:|---:|
| Pairwise, 43 | `pbqp.dfs_bab_wdeg_edac` | 42 | 3.77 | 25.34% | 1,049,548 | 24.0 |
| Pairwise, 43 | `pbqp.dfs_bab_wdeg_edac_lap` | 42 | 3.91 | 24.94% | 1,037,203 | 22.7 |
| Compiler, 30 | `pbqp.dfs_bab_wdeg_edac` | 19 | 45.10 | 8.88% | 17,880,308 | 130.2 |
| Compiler, 30 | `pbqp.dfs_bab_wdeg_edac_lap` | 19 | 45.02 | 0.01% | 16,252,542 | 136.0 |

| Rank | Configuration | Proved score | PAR2 score (s) |
|---:|---|---:|---:|
| 1 | `pbqp.dfs_bab_wdeg_edac` | 0.8050 | 24.44 |
| 1, tied | `pbqp.dfs_bab_wdeg_edac_lap` | 0.8050 | 24.47 |

The margin is 0.13%. With CPU seconds in place of wall seconds it is 0.01% the
other way, still a tie. Both prove the same 61 entries and miss the same 12:
CELAR6-SUB1 and 11 compiler instances.

**The misses.** Each miss ran once more with 62 CPU seconds and a wall limit of
900 s, which does not enter the ranking. Both ids then proved the same two,
CELAR6-SUB1 in 22 CPU seconds and utf8_width_print in 58–60. The other ten
missed again for both, so they do not come from the load, and the two stay
level at 63 of 73. These reruns, 02:22–03:18, ran four at a time from the
seventh on, to hold the shared lock for less time.

### Findings

- **f64 loses the compiler track for both.** Under i64 (§13) the old default
  proves 25 of its 30 entries and LAP all 30; under f64 both prove 19. Six of
  the 11 misses are entries that i64 proves without the bound.
- **LAP raises the root on f64 as well**, but the search does not turn it into
  proofs. On 8 of its 11 compiler misses the bound that the record reports
  equals the cost of the incumbent, as with 78.00062 on mpi_miller_rabin, and
  the search still went on until the limit. The old default does the same on 6
  of its 11. The cause is the f64 tolerance (D2,
  [question 8](settled-questions.md#question-8-f64-bound-tolerance)): a bound
  prunes only from UB + ε·max(1, |UB|), with ε = 1e-9, so one equal to the
  incumbent never does. In a scratch build with ε = 0, LAP proved all six of
  the 11 misses that were tried: four of those 8, mpi_core_uint_le_mpi,
  ecjpake_zkp_write, pragmaVtabConnect and load_mats, in 1 node each, and two
  whose bound was still below the incumbent, convertToWithoutRowidTable in 59
  nodes and BZ2_compressBlock.2 in 408.
- **The default on f64 depends on ε.** The tie is measured at ε = 1e-9, which
  keeps the rounding of cost moves from pruning an optimum. A smaller ε, or
  closing ties when every cost is a whole number, would favour LAP, and is a
  decision about D2. Integer costs are the better choice where the costs allow
  them.

### Reproducing

The rule, scripts, records and logs are in `campion/pbqp-090/` of the evidence
archive. Any track manifest runs on f64 with

```sh
just bench benchmarks/pbqp-compiler.toml --solver pbqp.dfs_bab_wdeg_edac_lap --cost-type f64
```
