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
