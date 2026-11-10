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
