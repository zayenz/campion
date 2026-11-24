# Partial optimality beyond Campion's root

Read this for restricted DEE (pbqp-079), `qpbo-root` (pbqp-099) and
`substitution-pruning` (pbqp-101).

**Provenance.** Measured on 12 November 2026 at campion commit `3f22701`,
whose `campion-pbqp` is identical to `6164ae3`. The solver is the CLI
default, `pbqp.dfs_bab_wdeg_edac` (D17). The machine is an Apple M1 Max on
macOS 27.0.1, with Apple clang 21.0.0 and rustc 1.98.1. toulbar2 is
pytoulbar2 1.4.0.1 from the `toulbar2` dependency group, the same build as
[toulbar2-gap.md](toulbar2-gap.md) (toulbar2 `v1.2.1-446-ge5e9fc74`).
Shekhovtsov's method is part_opt 1.2,
<http://cmp.felk.cvut.cz/~shekhovt/persistency/part_opt.zip> (sha256
`506ebde9fbbb4f24b2883239fb0853496b03027b9479c1eb3e1120e4eeca70c2`), built
natively for arm64 through sse2neon v1.8.0,
<https://raw.githubusercontent.com/DLTcollab/sse2neon/v1.8.0/sse2neon.h>
(sha256 `07723c9f9457dd4316f1fde3dd4eb6f31dd67d9955f6c21f4e609ac1698be48a`).
The instances and their checksums are listed in section 2. Each tool ran
alone, single-threaded, in a fresh process. Background processes (a test
watcher of another project, Spotlight and syspolicyd) held about three of
the ten cores throughout. Another session's builds and tests ran
intermittently, so the runner waited before each run until no compiler was
running. The three instances measured during a load spike (2BE6, cap131,
warehouse) were rerun at load 7. Their counts were identical, and the
tables give the rerun times. *Inference* marks our own reading of the
numbers.

## 1. Question and criteria

Written on 12 November 2026, before any measured run.

The question is how many options Shekhovtsov's improving-substitution method
(part_opt) and toulbar2's dead-end elimination remove beyond what Campion's
root removes after EDAC, at what time, and how many instances are binary
(two options per open node) after Campion's root.

qpbo-root (pbqp-099) is a go only if all three hold:
- Q1: some family has two-option nodes as at least 80% of the open nodes after Campion's root, on at least half of its instances.
- Q2: on that family, the median instance has part_opt reducing at least 20% of Campion's open two-option nodes to one option. On binary problems part_opt's persistency includes the strong persistency of QPBO and MQPBO, so this is an optimistic estimate of QPBO's fixes.
- Q3: on that family, part_opt fixes at least 10 percentage points more of those nodes than the better of toulbar2 DEE=1 and DEE=2.
The LP-bound gain alone does not count, because VAC (pbqp-081) covers it.

substitution-pruning (pbqp-101) is a go only if all three hold:
- S1: in at least two of the four families (CELAR, ProteinDesign, PIC2011 Grid, OpenGM order-2 including protein-folding), the median instance has part_opt removing at least 20% of the options that Campion's root leaves live.
- S2: on those families, part_opt's median share beyond Campion exceeds the median of the better toulbar2 DEE level by at least 10 percentage points. Campion's version would use EDAC or VACε instead of converged TRW-S, so part_opt is an upper estimate, and this margin covers that.
- S3: part_opt's median time on the qualifying instances is at most 10 s.
A verdict needs the soundness check to pass on the instances it relies on. If DEE=2 captures what part_opt finds but DEE=1 does not, say so: that points to extending pbqp-079 with soft neighbourhood substitutability rather than building pbqp-101.

## 2. Method

**Instances.** E is <https://genoweb.toulouse.inrae.fr/~degivry/evalgm>, the
Hurley et al. 2016 collection. T is toulbar2 at commit `e411fc6`, the pinned
URLs of `benchmarks/pbqp-gap.toml`. The sha256 is of the file as
downloaded. Digits are the decimals of the converted `.cfn`.

| Family | Instance | Source | Format read by Campion | Digits | sha256 of download |
|---|---|---|---|---:|---|
| CELAR | CELAR6-SUB0 | T `cover/CELAR6-SUB0.wcsp` | wcsp | 0 | `ac7e295b…3dd7` (manifest) |
| CELAR | CELAR6-SUB1 | T `cover/CELAR6-SUB1.wcsp` | wcsp | 0 | `724ea6ad…35d3` (manifest) |
| CELAR | CELAR7-SUB0 | T `cover/CELAR7-SUB0.wcsp` | wcsp | 0 | `f95940d8…94f0` (manifest) |
| ProteinDesign | 2TRX.11p.8aa | E `CFN/ProteinDesign/2TRX.11p.8aa.usingEref_self_digit2.uai.xz` | UAI | 6 | `860ac970b4286f11708c7e3a7bf5774fe0f136f47c8140aa51f099115f0633d2` |
| ProteinDesign | 1PGB.11p.9aa | E `CFN/ProteinDesign/1PGB.11p.9aa.usingEref_self_digit2.uai.xz` | UAI | 6 | `077334b153115a6ed88e1c492f94413f3079afe3a7b3affd07cab2081e834a9f` |
| ProteinDesign | 1HZ5.12p.9aa | E `CFN/ProteinDesign/1HZ5.12p.9aa.usingEref_self_digit2.uai.xz` | UAI | 6 | `80d504a2e5fa681f16874a52e2c78c8c86b3a947a5a3cf16bbb32220b843d075` |
| PIC2011 Grid | grid20x20.f10 | E `MRF/Grid/grid20x20.f10.wcsp.xz` | wcsp | 0 | `dc8e72a32eb6c38fe9c52b19fd628419b883be9975bb660280720e6320d3c939` |
| PIC2011 Grid | grid40x40.f5 | E `MRF/Grid/grid40x40.f5.wcsp.xz` | wcsp | 0 | `1da2286bc0079c608ac7b06da096a8c4e8ec9e7416abddf006d5a063cf218bad` |
| PIC2011 Grid | grid40x40.f15 | E `MRF/Grid/grid40x40.f15.wcsp.xz` | wcsp | 0 | `48c14dc60f28a35c2236f3be3e074884034c707d107c03de4d6604766875ceec` |
| OpenGM | SceneDecomp 5000194 | E `CVPR/CVPR_uai.tar.xz` | UAI | 6 | archive `07f4ca79d1534f83508b8491f7de7916c588a27a2b70515decbd50b99c353d47` |
| OpenGM | Matching matching3 | same archive | UAI | 6 | same |
| OpenGM | InPainting-4 triplepoint4-plain-ring | same archive | UAI | 6 | same |
| OpenGM | ChineseChars TST_test_0028_48_105 | same archive | UAI | 6 | same |
| OpenGM | ColorSeg-4 snail | same archive | UAI | 6 | same |
| OpenGM | ProteinFolding 2BE6 | E `MRF/ProteinFolding/2BE6.wcsp.xz` | wcsp | 0 | `2cb798791e86ebbca579c491c6a0e6ab1692f21371692a996773347dee9f96cc` |
| extra | cap131 | T `validation/default/cap131.wcsp` | wcsp | 0 | `def7a3ed…6fa1` (manifest) |
| extra | warehouse | T `validation/default/warehouse.wcsp` | wcsp | 0 | `4d821b95…cd4` (manifest) |

The ProteinDesign `.wcsp` files on E are refused by Campion's reader, because
their upper bound equals the cost sum, so the UAI files were used. 2BE6 is
the protein-folding set of Yanover et al., the source of the paper's 55.7%;
E files it under PIC2011 and OpenGM2 under its order-2 sets, and here it
counts as OpenGM. The extra instances do not count for the verdicts. No
family needed OpenGM HDF5, so Campion's root is measured on every instance.

**One cost representation.** Every file was converted once with
`campion pbqp convert SRC NAME.cfn`, and every tool read that `.cfn`:

- Campion reads it with 6 digits, so its integer costs are the `.cfn`
  costs × 10⁶. The UAI reader had already rounded −ln p to 6 decimals per
  entry during the conversion.
- toulbar2 reads the decimals at the precision of `mustbe`, so 0 decimals
  for the wcsp-derived files and 6 for the UAI-derived ones.
- part_opt reads the text that `cfn2dense.py` writes: the same integers
  (`.cfn` cost × 10^decimals), with `inf` replaced by the `mustbe` bound, as
  toulbar2 does. part_opt computes in double.

**Tools and settings.** Limits: 300 s per tool per instance under
`timeout 330`. No run reached the limit.

- *Campion's root after EDAC.* The instrumentation patch (appendix) times
  the first `propagate(Stop::AtFixpoint)` in `Dfs::explore`, the root
  propagation, which includes the CLI's RN upper bound. It prints the root
  counts and writes each node's live options. `since start` is the time from
  the start of the solver's budget to the end of the root.
- *toulbar2*, through pytoulbar2, with `LcLevel = 4` (EDAC),
  `elimDegree = elimDegree_preprocessing = -1`, `DEE` ∈ {0, 1, 2} and
  everything else at the defaults. It ran `UpdateUB(UB)`, then `SolveFirst()`,
  which runs the preprocessing and the root propagation, and then read
  `Domain(i)`. The time covers `UpdateUB` and `SolveFirst`, not reading. UB
  is Campion's root upper bound in the `.cfn` scale,
  (upper_bound + offset) / 10^digits, plus one unit of the `.cfn` precision.
  toulbar2's bound is strict, so the extra unit keeps the incumbent's labels
  and makes the soundness check meaningful. The probe script omitted the
  offset, which is nonzero on the UAI instances (−783.32 on 5000194). DEE=0
  is the control. DEE=1 is restricted DEE, roughly what pbqp-079 would
  build. DEE=2 adds soft neighbourhood substitutability in preprocessing.
- *part_opt* (`alg_po_trws`, strong persistency) at its defaults
  (`max_it = 1000`, `po_max_it = 50`, `rel_conv_tol = 0.01`), with
  `max_CPU = 1`. Its time is `time_total`, TRW-S initialisation plus the
  persistency iterations. Where TRW-S reached its 1000-iteration cap
  (ChineseChars and 2BE6), a second run used `max_it = 10000`.

**Measures.** Removed % is 1 − live / options. *Beyond* is
|options live after Campion's root but dead for the tool| / |Campion's live
options|. Open nodes are those that Campion neither eliminated nor fixed.
Open two-option % is the share of open nodes with exactly two live options.
An instance is binary after the root when all its open nodes have two. For
two-option fixes, the nodes are those with exactly two live options in
Campion's masks. These also include nodes that a reduction eliminated: 2 on
2BE6 against 1 open, and 7 on warehouse against 3. A node counts as fixed
when the tool leaves at most one of its two options.

**Soundness check.** Each instance was solved with the same campion binary
for 60 s. Then it was solved again, restricted to part_opt's live options
and to toulbar2 DEE=2's, by adding unary `inf` costs to the `.cfn` text, so
that the costs stay exact. The restricted optimum must equal the original.
Where Campion proved neither within 60 s, toulbar2 at its defaults solved
both for 120 s. toulbar2 segfaults while reading the restricted ColorSeg
files, which hold about 150,000 extra unary functions, under the default
8 MB stack. With `ulimit -s 65520` it reads them.

## 3. Results

**Per instance.** Under DEE=1, DEE=2 and part_opt, each cell gives removed %
/ beyond % / seconds. The last column compares Campion's root c₀ + offset
with toulbar2's DEE=0 lower bound, both in the `.cfn` scale.

| Family | Instance | Options | Campion live | Campion removed % | Campion root s / since start s | DEE=0 beyond % | DEE=1 removed % / beyond % / s | DEE=2 removed % / beyond % / s | part_opt removed % / beyond % / s | Open two-option % | Campion c₀ / toulbar2 DEE=0 lb |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| CELAR | CELAR6-SUB0 | 640 | 592 | 7.5 | 0.001 / 0.012 | 1.0 | 9.5 / 2.2 / 0.003 | 16.1 / 9.3 / 0.034 | 0.0 / 0.0 / 0.050 | 0.0 | 0 / 0 |
| CELAR | CELAR6-SUB1 | 616 | 616 | 0.0 | 0.003 / 0.008 | 0.0 | 0.0 / 0.0 / 0.005 | 0.0 / 0.0 / 0.043 | 0.0 / 0.0 / 0.091 | 0.0 | 0 / 0 |
| CELAR | CELAR7-SUB0 | 666 | 666 | 0.0 | 0.002 / 0.014 | 0.0 | 0.0 / 0.0 / 0.004 | 2.0 / 2.0 / 0.054 | 0.0 / 0.0 / 0.099 | 0.0 | 0 / 0 |
| ProteinDesign | 2TRX.11p.8aa | 528 | 326 | 38.3 | 0.006 / 0.009 | 0.0 | 43.6 / 8.6 / 0.006 | 74.4 / 58.6 / 0.008 | 97.9 / 96.6 / 0.009 | 0.0 | 0.659624 / 0.659941 |
| ProteinDesign | 1PGB.11p.9aa | 539 | 383 | 28.9 | 0.008 / 0.011 | 0.3 | 39.9 / 15.4 / 0.007 | 58.8 / 42.0 / 0.020 | 98.0 / 97.1 / 0.005 | 0.0 | 0.294068 / 0.294926 |
| ProteinDesign | 1HZ5.12p.9aa | 588 | 291 | 50.5 | 0.007 / 0.010 | 8.2 | 57.7 / 14.4 / 0.006 | 69.9 / 39.2 / 0.013 | 33.0 / 3.1 / 0.102 | 0.0 | 0.349789 / 0.350955 |
| Grid | grid20x20.f10 | 800 | 800 | 0.0 | 0.001 / 0.004 | 0.0 | 0.0 / 0.0 / 0.003 | 0.0 / 0.0 / 0.002 | 0.0 / 0.0 / 0.006 | 100.0 | 18136 / 19886 |
| Grid | grid40x40.f5 | 3,200 | 3,200 | 0.0 | 0.004 / 0.040 | 0.0 | 0.0 / 0.0 / 0.010 | 0.0 / 0.0 / 0.010 | 0.0 / 0.0 / 0.021 | 100.0 | 74409 / 79335 |
| Grid | grid40x40.f15 | 3,200 | 3,200 | 0.0 | 0.004 / 0.040 | 0.0 | 0.0 / 0.0 / 0.010 | 0.0 / 0.0 / 0.010 | 0.0 / 0.0 / 0.020 | 100.0 | 76040 / 79247 |
| OpenGM | SceneDecomp 5000194 | 1,200 | 1,001 | 16.6 | 0.004 / 0.006 | 27.2 | 81.7 / 78.0 / 0.002 | 82.2 / 78.6 / 0.002 | 87.5 / 85.0 / 0.002 | 0.7 | −679.947 / −677.882 |
| OpenGM | matching3 | 361 | 361 | 0.0 | 0.003 / 0.004 | 0.0 | 0.0 / 0.0 / 0.005 | 0.0 / 0.0 / 0.031 | 0.0 / 0.0 / 0.016 | 0.0 | 9.06135 / 9.54274 |
| OpenGM | InPainting-4 triplepoint4 | 57,600 | 57,600 | 0.0 | 0.066 / 2.814 | 0.0 | 38.9 / 38.9 / 0.188 | 38.9 / 38.9 / 0.226 | 64.1 / 64.1 / 0.170 | 0.0 | 466.887 / 484.591 |
| OpenGM | ChineseChars TST_0028 | 10,080 | 10,080 | 0.0 | 0.267 / 4.187 | 0.0 | 42.3 / 42.3 / 0.193 | 42.3 / 42.3 / 0.199 | 42.4 / 42.4 / 4.542 (10k: 42.4, 5.699 s) | 100.0 | −26263.9 / −26233.3 |
| OpenGM | ColorSeg-4 snail | 230,400 | 230,400 | 0.0 | 0.383 / 83.0 | 0.0 | 59.7 / 59.7 / 0.487 | 59.8 / 59.8 / 0.590 | 66.7 / 66.7 / 0.633 | 0.0 | 13090.9 / 13104.7 |
| OpenGM | ProteinFolding 2BE6 | 3,836 | 3,836 | 0.0 | 1.260 / 1.290 | 0.0 | 12.4 / 12.4 / 0.917 | 41.0 / 41.0 / 29.5 | 15.0 / 15.0 / 23.2 (10k: 15.0, 31.2 s) | 2.6 | 815378 / 850345 |
| extra | cap131 | 2,600 | 2,516 | 3.2 | 0.015 / 0.022 | 0.2 | 17.0 / 14.2 / 0.024 | 78.2 / 77.4 / 0.056 | 96.2 / 96.0 / 0.684 | 50.0 | 7,901,515 / 7,911,467 |
| extra | warehouse | 60 | 36 | 40.0 | 0.000 / 0.000 | 11.1 | 61.7 / 36.1 / 0.000 | 58.3 / 30.6 / 0.000 | 75.0 / 58.3 / 0.000 | 33.3 | 328 / 328 |

**Family medians.** The better DEE level is the larger of DEE=1 and DEE=2 on
each instance.

| Family | n | Campion removed % | DEE=1 beyond % | DEE=2 beyond % | Better DEE beyond % | part_opt beyond % | part_opt s | Binary after root | Open two-option % |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| CELAR | 3 | 0.0 | 0.0 | 2.0 | 2.0 | 0.0 | 0.091 | 0 of 3 | 0.0 |
| ProteinDesign | 3 | 38.3 | 14.4 | 42.0 | 42.0 | 96.6 | 0.009 | 0 of 3 | 0.0 |
| PIC2011 Grid | 3 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.020 | 3 of 3 | 100.0 |
| OpenGM | 6 | 0.0 | 40.6 | 41.7 | 41.7 | 53.2 | 0.401 | 1 of 6 | 0.3 |
| extra | 2 | 21.6 | 25.2 | 54.0 | 56.8 | 77.2 | 0.342 | 0 of 2 | 41.7 |

**Exact counts.** Options removed by each tool, then those of them that
Campion's root leaves live (beyond), from the same masks and logs as the
shares above. DEE=0 is toulbar2's EDAC alone; its column also gives its
removed share of all options and its root time in seconds.

| Family | Instance | Options | Campion removed | DEE=0 removed (%) / beyond / s | DEE=1 removed / beyond | DEE=2 removed / beyond | part_opt removed / beyond |
|---|---|---:|---:|---:|---:|---:|---:|
| CELAR | CELAR6-SUB0 | 640 | 48 | 54 (8.4%) / 6 / 0.003 | 61 / 13 | 103 / 55 | 0 / 0 |
| CELAR | CELAR6-SUB1 | 616 | 0 | 0 (0.0%) / 0 / 0.004 | 0 / 0 | 0 / 0 | 0 / 0 |
| CELAR | CELAR7-SUB0 | 666 | 0 | 0 (0.0%) / 0 / 0.004 | 0 / 0 | 13 / 13 | 0 / 0 |
| ProteinDesign | 2TRX.11p.8aa | 528 | 202 | 202 (38.3%) / 0 / 0.006 | 230 / 28 | 393 / 191 | 517 / 315 |
| ProteinDesign | 1PGB.11p.9aa | 539 | 156 | 157 (29.1%) / 1 / 0.008 | 215 / 59 | 317 / 161 | 528 / 372 |
| ProteinDesign | 1HZ5.12p.9aa | 588 | 297 | 321 (54.6%) / 24 / 0.006 | 339 / 42 | 411 / 114 | 194 / 9 |
| Grid | grid20x20.f10 | 800 | 0 | 0 (0.0%) / 0 / 0.002 | 0 / 0 | 0 / 0 | 0 / 0 |
| Grid | grid40x40.f5 | 3,200 | 0 | 0 (0.0%) / 0 / 0.009 | 0 / 0 | 0 / 0 | 0 / 0 |
| Grid | grid40x40.f15 | 3,200 | 0 | 0 (0.0%) / 0 / 0.009 | 0 / 0 | 0 / 0 | 0 / 0 |
| OpenGM | SceneDecomp 5000194 | 1,200 | 199 | 471 (39.2%) / 272 / 0.003 | 980 / 781 | 986 / 787 | 1,050 / 851 |
| OpenGM | matching3 | 361 | 0 | 0 (0.0%) / 0 / 0.005 | 0 / 0 | 0 / 0 | 0 / 0 |
| OpenGM | InPainting-4 triplepoint4 | 57,600 | 0 | 0 (0.0%) / 0 / 0.251 | 22,380 / 22,380 | 22,380 / 22,380 | 36,906 / 36,906 |
| OpenGM | ChineseChars TST_0028 | 10,080 | 0 | 0 (0.0%) / 0 / 0.486 | 4,267 / 4,267 | 4,267 / 4,267 | 4,269 / 4,269 |
| OpenGM | ColorSeg-4 snail | 230,400 | 0 | 0 (0.0%) / 0 / 1.507 | 137,526 / 137,526 | 137,718 / 137,718 | 153,584 / 153,584 |
| OpenGM | ProteinFolding 2BE6 | 3,836 | 0 | 0 (0.0%) / 0 / 1.050 | 476 / 476 | 1,572 / 1,572 | 574 / 574 |
| extra | cap131 | 2,600 | 84 | 88 (3.4%) / 4 / 0.026 | 442 / 358 | 2,032 / 1,948 | 2,500 / 2,416 |
| extra | warehouse | 60 | 24 | 28 (46.7%) / 4 / 0.000 | 37 / 13 | 35 / 11 | 45 / 21 |

Pooled over each family, the options beyond Campion's root, with their share
of Campion's live options. The verdicts use the per-instance medians above;
pooled shares weight each instance by its number of Campion-live options.

| Family | n | Options | Campion live | DEE=0 beyond | DEE=1 beyond | DEE=2 beyond | part_opt beyond |
|---|---:|---:|---:|---:|---:|---:|---:|
| CELAR | 3 | 1,922 | 1,874 | 6 (0.3%) | 13 (0.7%) | 68 (3.6%) | 0 (0.0%) |
| ProteinDesign | 3 | 1,655 | 1,000 | 25 (2.5%) | 129 (12.9%) | 466 (46.6%) | 696 (69.6%) |
| Grid | 3 | 7,200 | 7,200 | 0 (0.0%) | 0 (0.0%) | 0 (0.0%) | 0 (0.0%) |
| OpenGM | 6 | 303,477 | 303,278 | 272 (0.1%) | 165,430 (54.5%) | 166,724 (55.0%) | 196,184 (64.7%) |
| extra | 2 | 2,660 | 2,552 | 8 (0.3%) | 371 (14.5%) | 1,959 (76.8%) | 2,437 (95.5%) |

**Two-option nodes after Campion's root.** Four of the 15 counted instances
are binary after the root: the three Grid instances and ChineseChars. Pooled
over each family, two-option nodes are 3,600 of 3,600 open nodes on Grid,
5,042 of 96,443 on OpenGM (5.2%, almost all from ChineseChars), and none on
CELAR (45 open nodes) or ProteinDesign (34). The tools fix these shares of
the nodes with two live options:

| Instance | Two-option nodes | DEE=1 fixes % | DEE=2 fixes % | part_opt fixes % |
|---|---:|---:|---:|---:|
| grid20x20.f10 | 400 | 0.0 | 0.0 | 0.0 |
| grid40x40.f5 | 1,600 | 0.0 | 0.0 | 0.0 |
| grid40x40.f15 | 1,600 | 0.0 | 0.0 | 0.0 |
| ChineseChars TST_0028 | 5,040 | 84.7 | 84.7 | 84.7 |
| SceneDecomp 5000194 | 1 | 100.0 | 100.0 | 100.0 |
| ProteinFolding 2BE6 | 2 | 50.0 | 50.0 | 0.0 |
| cap131 (extra) | 50 | 2.0 | 2.0 | 100.0 |
| warehouse (extra) | 7 | 57.1 | 42.9 | 100.0 |

**Soundness.** Each cell gives the optimum, original and then restricted.
Every check that reached an optimum passed. ChineseChars stays
unchecked: neither Campion in 60 s nor toulbar2 in 120 s closes its gap.
Both restricted runs found better solutions than the unrestricted one,
which is consistent with soundness but does not prove it.

| Instance | Original optimum | Restricted to part_opt | Restricted to DEE=2 |
|---|---|---|---|
| CELAR6-SUB0 | 159 (Campion, proved) | 159 | 159 |
| CELAR7-SUB0 | 10310 | 10310 | 10310 |
| 2TRX.11p.8aa | 0.660111 | 0.660111 | 0.660111 |
| 1PGB.11p.9aa | 0.295453 | 0.295453 | 0.295453 |
| 1HZ5.12p.9aa | 0.352099 | 0.352099 | 0.352099 |
| SceneDecomp 5000194 | −677.367803 | −677.367803 | −677.367803 |
| ProteinFolding 2BE6 | 902979 | 902979 (also the 10k mask) | 902979 |
| cap131 | 7934385 | 7934385 | 7934385 |
| warehouse | 328 | 328 | 328 |
| InPainting-4 triplepoint4 | 484.590566 (toulbar2, proved in 0.2 s) | 484.590566 | 484.590566 |
| ColorSeg-4 snail | 13104.909354 (toulbar2, proved in 4.7 s) | 13104.909354 | 13104.909354 |
| ChineseChars TST_0028 | not proved: best −25,373.79, bound −26,146.69 (toulbar2, 120 s) | not proved: best −25,418.20 | not proved: best −25,395.78 |

CELAR6-SUB1, the grids and matching3 need no check, because neither tool
removes anything there.

**Observations.**

1. CELAR and Grid gain nothing. part_opt removes no option on any of the six.
   DEE=2 removes 9.3% beyond Campion on CELAR6-SUB0 and 2.0% on CELAR7-SUB0.
   On CELAR6-SUB0 Campion's UB pruning removes 48 options that part_opt,
   which uses no upper bound, keeps.
2. On ProteinDesign part_opt solves 2TRX and 1PGB outright, one label per
   node, in under 0.01 s. On 1HZ5 its TRW-S stops at message precision with
   a duality gap (LB 351,796 against E 352,525 in its scale), and part_opt
   removes only 33.0% of the options, less than Campion's root. DEE=2
   removes about three to seven times as much as DEE=1 beyond Campion on
   this family.
3. On OpenGM, DEE=1 and DEE=2 agree except on 2BE6 (12.4% against 41.0%).
   part_opt beats the better DEE level by 25 points on InPainting and by
   about 7 on 5000194 and ColorSeg. It ties on ChineseChars and matching3
   and trails by 26 on 2BE6. On 2BE6 part_opt removes 15.0% even with
   10,000 TRW-S iterations, where TRW-S converged after 3,330. That is far
   below the paper's 55.7% for the ProteinFolding set. *Inference:* one
   instance cannot show whether the gap comes from the instance or from the
   setup.
4. toulbar2 with DEE=0, which is plain EDAC under the same UB, already
   removes options beyond Campion's root: 27.2% on 5000194, 8.2% on 1HZ5 and
   11.1% on warehouse. Its lower bound is above Campion's c₀ on every
   instance with a nonzero bound except warehouse, where both are 328. On
   grid20x20.f10, for example, the bounds are 19,886 against 18,136. This
   is a gap in the root propagation, not in DEE. *Inference, corrected by
   pbqp-110:* EDAC is order dependent (D16). Campion's single EDAC pass is
   below toulbar2's first pass on 12 of the 14 instances with a nonzero
   bound, by 0.04–4.9%, but most of the difference comes from toulbar2's
   preprocessing, which always propagates the root again in the reverse and
   then the original DAC order, in rounds. With the same rounds,
   `pbqp.dfs_bab_wdeg_edac_alt` reaches 19,911 on grid20x20.f10 and removes
   42.4% of the options of 5000194 against toulbar2's 39.2%
   ([toulbar2-gap.md §6](toulbar2-gap.md#6-why-toulbar2s-edac-root-is-stronger-pbqp-110)).
5. Campion reaches its root on ColorSeg only after 83 s, although the root
   propagation takes 0.38 s. On InPainting the root comes after 2.8 s and on
   ChineseChars after 4.2 s. Setup and the RN heuristic dominate on large
   vision instances.

## 4. Verdicts

**qpbo-root: no-go.** Q1 holds for PIC2011 Grid alone: all three instances
are binary after Campion's root. Q2 fails there: part_opt, whose
persistency includes QPBO's and MQPBO's strong persistency, fixes none of
the 3,600 two-option nodes, and neither does DEE. On ChineseChars, the only
other binary instance, part_opt fixes 84.7% of the nodes, exactly as DEE=1
does, so Q3 fails there too. QPBO's remaining benefit would be the LP bound,
which VAC (pbqp-081) covers.

**substitution-pruning: go, as the criteria are written; the margin is
narrow on OpenGM.**
- S1 holds for ProteinDesign (median 96.6% beyond Campion) and OpenGM
  (53.2%). CELAR and Grid are 0%.
- S2: on ProteinDesign part_opt exceeds the better DEE level by 54.6 points
  (96.6 against 42.0). On OpenGM it does so by 11.6 points (53.2 against
  41.7), which only just clears the 10-point margin. Per instance, part_opt
  leads by more than 10 points only on InPainting, and it trails on 2BE6.
- S3: the median part_opt time on the nine instances of the two families is
  0.10 s. The maximum is 23 s, on 2BE6.
- Soundness passed on every instance the verdict relies on, except
  ChineseChars, where no optimum could be proved. Leaving ChineseChars out
  does not change the verdict: OpenGM's medians become 64.1% for part_opt
  against 41.0% for the better DEE level, a margin of 23.1 points.

*What this leaves uncertain.* Each family has three to six instances, so one
instance moves a median. ProteinDesign's lead rests on two instances that
part_opt solves outright; on the third, TRW-S converged poorly and part_opt
removed less than Campion. part_opt runs converged TRW-S, so a version built
on Campion's EDAC or VACε (pbqp-101) would remove less, as S2 anticipates.

**DEE=1 against DEE=2.** DEE=2 captures much of part_opt's gain where DEE=1
does not, but not all of it. On ProteinDesign DEE=2 removes 42.0% beyond
Campion against 14.4% for DEE=1. On 2BE6 the figures are 41.0% against
12.4%, and DEE=2 beats part_opt there. On cap131 they are 77.4% against
14.2%. *Inference:* pbqp-079 should include soft neighbourhood
substitutability in preprocessing, whatever is decided about pbqp-101.
Separately, Campion's EDAC fixpoint trails toulbar2's (observation 4).

## 5. Reproducing

Work in a scratch directory W outside the tree. Keep each download in its
own directory.

1. Fetch the instances in section 2, check their sha256 and unpack the `.xz`
   files with `xz -dk`. From `CVPR_uai.tar.xz` extract only
   `SceneDecomp/5000194.uai`, `Matching/matching3.uai`,
   `InPainting-4/InPainting-4-triplepoint4-plain-ring.uai`,
   `ChineseChars/TST_test_0028_48_105.uai` and
   `ColorSeg-4/ColorSeg-4-snail.uai`. The toulbar2 files are also in
   `target/bench-cache` after `just bench benchmarks/pbqp-gap.toml`.
2. `git worktree add -b tmp/pbqp-097-measure W/wt 3f22701`, apply the patch in
   the appendix with `git -C W/wt apply`, and build with
   `CARGO_TARGET_DIR=W/target cargo build --release --locked -p campion-cli`
   from `W/wt`.
3. Convert each instance: `W/target/release/campion pbqp convert SRC W/cfn/NAME.cfn`.
4. Campion's root: `PBQP097_EXIT=1 PBQP097_MASKS=W/res/NAME.campion.json
   timeout 330 W/target/release/campion pbqp solve W/cfn/NAME.cfn --time-limit 300`.
   The `PBQP097` line on stderr holds the root figures.
5. toulbar2, from `W/wt`, for DEE in 0, 1 and 2:
   `timeout 330 uv run --locked --isolated --only-group toulbar2 python -I tb2_root.py W/cfn/NAME.cfn DEE W/res/NAME.tbDEE.json UB`,
   where UB is (upper_bound + offset) / 10^digits from step 4, plus one unit
   of the `.cfn` precision.
6. part_opt: unpack `part_opt.zip`, build it as in the appendix, then run
   `python3 -I cfn2dense.py W/cfn/NAME.cfn W/dense/NAME.txt` and
   `PO_MASKS=W/res/NAME.po.json timeout 330 po_driver W/dense/NAME.txt`. If its
   JSON line shows `"iter_init_trws": 1000`, run it again with `max_it=10000`.
7. Soundness: `python3 -I restrict.py W/cfn/NAME.cfn MASKS OUT.cfn`, then solve
   the original and `OUT.cfn` with `campion pbqp solve --time-limit 60`. Where
   neither is proved, solve both with toulbar2 at its defaults
   (`pytoulbar2.CFN().Read(path)`, `Solve(timeLimit=120)`, optimal when
   `option.limited` is false), under `ulimit -s 65520`.
8. Compare the masks as section 2 defines: per node, the options live in
   Campion's mask and absent from the tool's mask.

## 6. Improving substitutions in Campion (pbqp-101)

**Provenance.** Measured on 24 November 2026, 04:50–05:29 local time
(UTC+1), on the same M1 Max (macOS 27.0.1, rustc 1.98.1, default release
profile). The code was the local snapshot commit `6c877a4` (branch
`pbqp-101-measure`) of `2277be7` plus pbqp-101's changes, run from a
detached worktree, so every record says `dirty: false`. Each run was one
`just bench` over a whole manifest at 60 s, one at a time:
`pbqp-{gap,mid,compiler}-dee.toml` and `pbqp-{gap,mid,compiler}-subst.toml`.
Then `just crosscheck-toulbar2` ran on each `_subst` manifest, and the CLI
solved section 2's 2TRX, 1PGB, 1HZ5 and 2BE6 `.cfn` files (downloads
re-fetched, sha256 as in section 2) under both ids. Labels removed and the
pass's time come from a second pass of the same runs on `997810f` (branch
`pbqp-101-instrumented`), the snapshot plus a scratch commit that prints the
root's live options before and after the pass. Its statuses, costs and
proved trees equal the clean runs'. Every one-minute load reading was
between 12.9 and 153.6, so every time below is **measured under load**.
Live counts, nodes of completed proofs and optima do not depend on load.

**Labels.** "EDAC root" is what the root leaves before the pass, as
`pbqp.dfs_bab_wdeg_edac` does. Removed counts are beyond that root.

| Track | n | Options | EDAC root live | _dee removes | pass removes | Pass ms, total / max |
|---|---:|---:|---:|---:|---:|---:|
| gap | 8 | 5,784 | 5,004 | 206 | 288 | 379 / 164 (CELAR6-SUB1) |
| mid | 16 | 2,836 | 2,699 | 43 | 126 | 33 / 5 |
| compiler | 30 | 198,311 | 192,631 | 8,235 | 3,518 | 704 / 528 (sqlite3GenerateConstraintChecks) |

Per instance, the pass removes more than restricted DEE on cap131 (281
against 197) and on most regalloc, uniform and isel instances (isel-64-2: 59
against 13). It removes the same on warehouse, regalloc-30-2 and uniform-40-1
and less on grid-9x9-1 (0 against 3). On the five compiler instances that
search, restricted DEE removes 2.3 times as much. Where the pass runs, it
ends within 2–8 rounds, except for 24–29 rounds on the three CELAR
instances, where it removes nothing.

**Search.** Nodes and seconds on the instances both ids prove:

| Track | Proved _dee / _subst | Nodes _dee / _subst | s _dee / _subst |
|---|---|---:|---:|
| gap | 8 / 8 | 165,730 / 173,031 | 18.01 / 23.13 |
| mid | 15 / 15 (+1 infeasible each) | 183,263 / 166,269 | 7.58 / 6.52 |
| compiler | 25 / 26 | 25 / 25 | 4.07 / 4.21 |

The 26th compiler proof, ecjpake_zkp_write, came at 59.1 s of the 60 s
limit with 10.2 M nodes. *Inference:* that is load and the limit, not the
pass, whose removal there is 33 options in 1.7 ms. The cross-check agreed
with toulbar2 on every instance both solve: 8/8 gap, 16/16 mid and 25/30
compiler. The other 5 compiler instances are the unproven ones the manifest
warns of, with no disagreement.

**The section 2 instances.** Removed beyond the EDAC root, against section
3's part_opt *beyond* counts:

| Instance | EDAC root live | _dee removes | pass removes | part_opt beyond | Pass ms (rounds) | _dee nodes / s | _subst nodes / s |
|---|---:|---:|---:|---:|---:|---|---|
| 2TRX.11p.8aa | 326 | 57 | 0 | 315 | 9 (2) | 40 / 0.012 | 69 / 0.022 |
| 1PGB.11p.9aa | 383 | 93 | 51 | 372 | 105 (34) | 35 / 0.014 | 65 / 0.122 |
| 1HZ5.12p.9aa | 291 | 66 | 22 | 9 | 58 (28) | 69 / 0.021 | 208 / 0.088 |
| ProteinFolding 2BE6 | 3,836 | 313 | 0 | 574 | 59,818 (218) | 1,046 / 12.98 | stopped at 60.19 s at the root |

The EDAC root counts equal section 3's Campion live counts. On 2BE6 the
pass spends the whole budget in 218 rounds. A first measurement from
`40882e3` (branch `pbqp-101-measure-first`), before the pass checked the
budget between rounds, overran the 60 s limit to 111 s and then removed 639
options. That overrun was fixed before these runs.

**Findings.**

1. With VACε duals, the pass is not the part_opt result that section 4's go
   relied on. On ProteinDesign it removes less than restricted DEE, and far
   less than part_opt on 2TRX and 1PGB. *Inference:* section 4 anticipated
   this, since part_opt runs converged TRW-S; the rule needs a stronger dual
   to approach it.
2. On the gap and mid tracks it removes more than restricted DEE, at a root
   cost of milliseconds to 0.16 s. The search trees change by a few percent
   either way.
3. On large instances its cost is the rounds: each round rebuilds ḡ and its
   duals from scratch. The 218 rounds on 2BE6 are what warm-started duals
   would address.

**Retained files.** Everything is in `target/pbqp-101/` of the task checkout
`/Users/zayenz/projects/campion-pbqp-108`, which is not tracked:
`snapshot.patch` (`2277be7` → `6c877a4`), `instrument.py` and
`instrument.patch` (`6c877a4` → `997810f`), `stop-check.patch` (`40882e3` →
`6c877a4`), the drivers `chain.sh`, `chain-instr.sh` and `run.sh`, the run
records `runs/clean/*.{jsonl,json,err}` and `runs/instr/*.{jsonl,json,err}`,
`crosscheck-pbqp-*-subst.log`, `load.log`, `check.log`, `cfn/sha256.txt`,
`analyse.py` and `analysis.md`, which it writes. The first measurement is in
`first-run/`.

## Appendix: instrumentation and scripts

These are documentation only. None of them is in the tree.

**Instrumentation patch** (against `3f22701`, applied in the throwaway
worktree only):

```diff
--- a/crates/campion-pbqp/src/search/dfs.rs
+++ b/crates/campion-pbqp/src/search/dfs.rs
@@ -280,11 +280,13 @@
         }
         // The root always reaches its fixpoint, so it can be checkpointed and
         // gives the strongest root bound and certificate.
+        let root_start = Instant::now();
         let root = match self.propagate(Stop::AtFixpoint) {
             Outcome::Stable => RootOutcome::Stable,
             Outcome::Failed { .. } => RootOutcome::Failed,
             Outcome::Partial => unreachable!("propagation to the fixpoint is never partial"),
         };
+        self.pbqp097_report(root_start.elapsed().as_secs_f64(), root);
         self.observer.observe_root(root);
         let certificate = C::root_certificate(self.state.graph());
         match root {
@@ -312,6 +314,47 @@
         (End::Exhausted, certificate)
     }

+    /// pbqp-097 instrumentation, never committed: prints the root after its
+    /// propagation as one JSON line on stderr, and writes the live options of
+    /// each node to the file that PBQP097_MASKS names, if set.
+    fn pbqp097_report(&self, root_seconds: f64, root: RootOutcome) {
+        let graph = self.state.graph();
+        let nodes = (0..graph.node_count()).map(NodeId::new);
+        let (mut options, mut live, mut eliminated, mut fixed, mut two, mut open) = (0, 0, 0, 0, 0, 0);
+        let mut masks = Vec::new();
+        for node in nodes {
+            let domain = graph.domain(node);
+            options += domain.len();
+            live += domain.count();
+            masks.push(format!("{:?}", domain.iter().collect::<Vec<_>>()));
+            if graph.is_eliminated(node) {
+                eliminated += 1;
+            } else if domain.count() == 1 {
+                fixed += 1;
+            } else {
+                open += 1;
+                two += usize::from(domain.count() == 2);
+            }
+        }
+        let offset = self.state.graph().instance().offset();
+        eprintln!(
+            "PBQP097 {{\"root\": \"{:?}\", \"root_seconds\": {root_seconds:.6}, \"since_start_seconds\": {:.6}, \"nodes\": {}, \"options\": {options}, \"live\": {live}, \"eliminated_nodes\": {eliminated}, \"fixed_nodes\": {fixed}, \"open_nodes\": {open}, \"open_two\": {two}, \"constant\": \"{:?}\", \"offset\": \"{:?}\", \"upper_bound\": \"{:?}\", \"digits\": {}}}",
+            root,
+            self.budget.start.elapsed().as_secs_f64(),
+            graph.node_count(),
+            graph.constant(),
+            offset,
+            self.view.upper_bound(),
+            graph.instance().digits(),
+        );
+        if let Ok(path) = std::env::var("PBQP097_MASKS") {
+            std::fs::write(path, format!("[{}]\n", masks.join(", "))).expect("PBQP097_MASKS is writable");
+        }
+        if std::env::var_os("PBQP097_EXIT").is_some() {
+            std::process::exit(0);
+        }
+    }
+
     /// Pops the frames on top of the stack that have no branch left, and
     /// returns whether a frame remains.
     fn close_exhausted_frames(&mut self) -> bool {
```

**Building part_opt** on arm64. Its CMake project lacks `cmake_cpp11/` and
defaults to MATLAB, and the GitLab mirror refused connections, so the
sources from the zip are compiled directly. There is no Rosetta on this
machine, so SSE is mapped to NEON. Without `SSE2NEON_PRECISE_MINMAX`, NEON
min/max on the ∞ padding gives NaN and trips the assert at
`trws_machine.cpp:227`. There is no OpenMP, so it runs single-threaded.
The shim directory holds `xmmintrin.h`, `emmintrin.h` and `immintrin.h`,
each containing only `#include "PATH/sse2neon.h"`. It also holds
`instances.inc` for BK maxflow:

```cpp
template class Graph<int,int,int>;
template class Graph<float,float,double>;
template class Graph<double,double,double>;
```

```bash
C=part_opt/code
for f in dynamic/block_allocator.cpp data/dataset.cpp exttype/pvect.cpp geom/vectn.cpp \
    files/xfs.cpp debug/logs.cpp debug/performance.cpp streams/xstringstream.cpp \
    streams/file_stream.cpp streams/binary_stream.cpp streams/text_stream.cpp maxflow/graph.cpp \
    maxflow/maxflow.cpp optim/graph/mgraph.cpp optim/trws/stream_graph.cpp optim/part_opt/dee.cpp \
    optim/part_opt/dee2.cpp optim/part_opt/energy.cpp optim/part_opt/part_opt_TRWS.cpp \
    optim/part_opt/part_opt_interface.cpp optim/part_opt/msg_alg.cpp \
    optim/part_opt/trws_machine.cpp optim/part_opt/vectorizers.cpp; do
  clang++ -std=gnu++14 -O3 -w -DSSE2NEON_PRECISE_MINMAX=1 -Ishim -I$C -c $C/$f -o $(echo $f | tr / _).o
done
clang++ -std=gnu++14 -O3 -w -DSSE2NEON_PRECISE_MINMAX=1 -Ishim -I$C -I$C/optim/part_opt -c po_driver.cpp -o po_driver.obj
clang++ -O3 *.o po_driver.obj -o po_driver
```

**po_driver.cpp**, which feeds part_opt through its C++ API, because its only
file reader is OpenGM HDF5:

```cpp
// Runs Shekhovtsov's part_opt (alg_po_trws) on the text from cfn2dense.py and prints one JSON line:
// labels before, labels alive after, nodes with exactly two alive labels, and the times.
// Usage: po_driver FILE [option=value]...
#include <cstdio>
#include <cstdlib>
#include <fstream>
#include <iostream>
#include <sstream>
#include <vector>
#include "dynamic/options.h"
#include "energy.h"
#include "part_opt_TRWS.h"
#include "part_opt_interface.h"

struct Driver : part_opt_interface<double> {
	int run(const char *path, int argc, char **argv) {
		std::ifstream in(path);
		int n, m; long long top; in >> n >> m >> top;
		std::vector<int> d(n);
		for (auto &k : d) in >> k;
		std::vector<std::vector<double>> un(n);
		std::vector<int> eu(m), ev(m);
		std::vector<std::vector<double>> ec(m);
		for (int i = 0; i < n + m; ++i) {
			std::string tag; in >> tag;
			if (tag == "u") { int v; in >> v; un[v].resize(d[v]); for (auto &c : un[v]) in >> c; }
			else { int j = i - n; in >> eu[j] >> ev[j]; ec[j].resize(d[eu[j]] * d[ev[j]]); for (auto &c : ec[j]) in >> c; }
		}
		energy_read_start(n);
		for (int v = 0; v < n; ++v) energy_read_vertex(v, d[v]);
		for (int j = 0; j < m; ++j) energy_read_edge(eu[j], ev[j]);
		energy_init0();
		for (int v = 0; v < n; ++v) energy_read_f1(v, d[v], un[v].data());
		// part_opt indexes f2(k1, k2) column-major (num_array): transpose our row-major table.
		for (int j = 0; j < m; ++j) {
			int a = d[eu[j]], b = d[ev[j]];
			std::vector<double> t(a * b);
			for (int x = 0; x < a; ++x) for (int y = 0; y < b; ++y) t[x + a * y] = ec[j][x * b + y];
			energy_read_f2(eu[j], ev[j], a, b, t.data());
		}
		energy_init1();
		(*ops)["max_CPU"] = 1;
		for (int i = 0; i < argc; ++i) {
			std::stringstream o(argv[i]); std::string k, v;
			std::getline(o, k, '='); std::getline(o, v, '=');
			(*ops)[k] = atof(v.c_str());
		}
		alg_run();
		long long total = 0, alive = 0; int two = 0;
		FILE *masks = getenv("PO_MASKS") ? fopen(getenv("PO_MASKS"), "w") : 0;
		if (masks) fputs("[", masks);
		for (int v = 0; v < n; ++v) {
			int a = 0;
			if (masks) fputs(v ? ", [" : "[", masks);
			for (int k = 0; k < d[v]; ++k) if (is_alive(v, k)) { if (masks) fprintf(masks, a ? ", %d" : "%d", k); ++a; }
			if (masks) fputs("]", masks);
			total += d[v]; alive += a; two += (a == 2);
		}
		if (masks) { fputs("]\n", masks); fclose(masks); }
		printf("{\"nodes\": %d, \"edges\": %d, \"labels\": %lld, \"alive\": %lld, \"two\": %d, "
		       "\"time_init\": %.4f, \"time_po\": %.4f, \"time_total\": %.4f, \"iter_init_trws\": %d, \"iter_po\": %d}\n",
		       n, m, total, alive, two, time_init, time_po, time_total, iter_init_trws, iter_po);
		return 0;
	}
};

int main(int argc, char **argv) {
	if (argc < 2) { fprintf(stderr, "usage: po_driver FILE [option=value]...\n"); return 2; }
	Driver drv; drv.instance_name = argv[1];
	return drv.run(argv[1], argc - 2, argv + 2);
}
```

**cfn2dense.py:**

```python
"""Converts a dense pairwise .cfn written by `campion pbqp convert` to the plain text that po_driver reads.

Output: N, the N domain sizes, then one line per unary `u v c...` and per pair `e u v c...` (row-major,
first scope variable is the row), duplicate scopes summed. `inf` and costs >= the mustbe bound become the
bound itself (toulbar2's top). Nullary functions are dropped; their sum is printed to stderr.
Usage: python -I cfn2dense.py IN.cfn OUT.txt
"""
import json, sys
from decimal import Decimal
src, dst = sys.argv[1], sys.argv[2]
cfn = json.load(open(src), parse_float=Decimal)
bound = cfn["problem"]["mustbe"].lstrip("<")
digits = len(bound.split(".")[1]) if "." in bound else 0
scale = lambda c: int(Decimal(c).scaleb(digits))
top = scale(bound)
doms = cfn["variables"]
if isinstance(doms, dict):
    raise SystemExit("named variables not supported")
n = len(doms)
cap = lambda c: top if c == "inf" or scale(c) >= top else scale(c)
un = [[0] * d for d in doms]
pairs, const = {}, 0
for f in cfn["functions"].values():
    s, cs = f["scope"], [cap(c) for c in f["costs"]]
    if len(s) == 0: const += cs[0]
    elif len(s) == 1:
        un[s[0]] = [min(top, a + b) for a, b in zip(un[s[0]], cs)]
    elif len(s) == 2:
        u, v = s
        if u > v:  # transpose to (min, max)
            du, dv = doms[u], doms[v]
            cs = [cs[a * dv + b] for b in range(dv) for a in range(du)]
            u, v = v, u
        old = pairs.get((u, v))
        pairs[(u, v)] = cs if old is None else [min(top, a + b) for a, b in zip(old, cs)]
    else:
        raise SystemExit(f"arity {len(s)}")
with open(dst, "w") as out:
    out.write(f"{n} {len(pairs)} {top}\n{' '.join(map(str, doms))}\n")
    for i, c in enumerate(un): out.write(f"u {i} {' '.join(map(str, c))}\n")
    for (u, v), c in sorted(pairs.items()): out.write(f"e {u} {v} {' '.join(map(str, c))}\n")
print(json.dumps({"nodes": n, "edges": len(pairs), "top": top, "digits": digits, "constant": const}), file=sys.stderr)
```

**tb2_root.py:**

```python
"""Reads a .cfn with pytoulbar2, runs toulbar2's preprocessing and root propagation (SolveFirst) with
EDAC (LcLevel 4), variable elimination off and the given DEE level, under an optional upper bound, and
prints one JSON line. Writes each variable's live values as JSON to MASKS.
Usage: python -I tb2_root.py IN.cfn DEE MASKS [UB_DECIMAL]
"""
import json, sys, time
import pytoulbar2
path, dee, masks = sys.argv[1], int(sys.argv[2]), sys.argv[3]
ub = sys.argv[4] if len(sys.argv) > 4 else None
o = pytoulbar2.pytb2.option
o.DEE, o.LcLevel, o.elimDegree, o.elimDegree_preprocessing, o.verbose = dee, 4, -1, -1, 0
p = pytoulbar2.CFN()
t0 = time.perf_counter()
p.Read(path)
read = time.perf_counter() - t0
n = p.GetNbVars()
options = sum(p.GetDomainInitSize(i) for i in range(n))
t = time.perf_counter()
if ub is not None:
    p.UpdateUB(float(ub))
r = p.SolveFirst()
sec = time.perf_counter() - t
doms = [p.Domain(i) for i in range(n)] if r is not None else None
if doms is not None:
    json.dump(doms, open(masks, "w"))
sizes = [len(d) for d in doms] if doms else []
print(json.dumps({"tool": "toulbar2", "dee": dee, "ub_in": ub, "vars": n, "options": options,
                  "live": sum(sizes), "open_two": sum(1 for s in sizes if s == 2), "fixed": sum(1 for s in sizes if s == 1),
                  "lb": p.CFN.wcsp.getDLb(), "nb_dee": p.CFN.wcsp.getNbDEE(), "failed": r is None,
                  "read_seconds": round(read, 4), "root_seconds": round(sec, 4)}))
```

**The UB given to toulbar2**, from Campion's `PBQP097` line and the `.cfn`
header:

```python
ub = (Decimal(upper_bound) + Decimal(offset)).scaleb(-digits) + Decimal(1).scaleb(-decimals_of_mustbe)
```

**restrict.py:**

```python
"""Writes a copy of a .cfn written by `campion pbqp convert` in which every value that MASKS does not
keep alive gets an extra unary cost of inf, so that solving it checks that the eliminations kept an optimum.
The original text is kept byte for byte; the extra functions go first in "functions".
Usage: python -I restrict.py IN.cfn MASKS OUT.cfn
"""
import json, sys
text = open(sys.argv[1]).read(); masks = json.load(open(sys.argv[2]))
domains = json.loads(text, parse_float=str)["variables"]
extra = []
for v, (d, alive) in enumerate(zip(domains, masks)):
    keep = set(alive)
    if len(keep) < d:
        costs = ", ".join("0" if k in keep else '"inf"' for k in range(d))
        extra.append(f'    "restrict{v}": {{"scope": [{v}], "costs": [{costs}]}},\n')
marker = '"functions": {\n'
assert text.count(marker) == 1
open(sys.argv[3], "w").write(text.replace(marker, marker + "".join(extra)))
```
