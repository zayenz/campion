+++
schema_version = 1
id = "pbqp-097"
key = "persistency-measure"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
blocked_by = []
+++
# Measure partial-optimality potential before restricted DEE

## Outcome

A recorded measurement on the pairwise track compares the labels that Shekhovtsov's improving-substitution code and toulbar2's DEE eliminate, and their time, with Campion's root after EDAC, counts the instances with two options per node, and records in `brief.md` a go or no-go for `qpbo-root` and for `substitution-pruning`.

## Context

The brief's Adjacent algorithms section (2026-11-11) puts this measurement before restricted DEE. Shekhovtsov, Swoboda and Savchynskyy (https://arxiv.org/abs/1508.07902) show that DEE is a special case of improving substitutions and report far more labels eliminated on OpenGM than other methods, while D16 (Measured after S2) found DEE worth at most about 2× once EDAC was on. QPBO adds only speed and persistent fixes, and only where d = 2. Run the external tools outside the tree: Shekhovtsov's public code (cmp.felk.cvut.cz/~shekhovt/persistency) and toulbar2 with `-dee` from the `toulbar2` uv dependency group that `just crosscheck-toulbar2` uses. For Campion, record the options removed and the lower bound at the root of the default `pbqp.dfs_bab_wdeg_edac` (D17). The root domains (`Certificate::domains` in `crates/campion-pbqp/src/certificate.rs`) and the kernel observers are crate-private, so read them through disposable instrumentation: a `git worktree` on a throwaway branch at the measured commit, outside the authoritative checkout, with a temporary accessor or in-crate test that prints the root domains, bound and timings. Keep the instrumentation patch with the background record so the measurement reproduces, and delete the worktree and branch afterwards. Take instances from the pairwise families in [instances-and-formats.md](../background/instances-and-formats.md): OpenGM order-2, ProteinDesign, CELAR and PIC2011 Grid, in formats Campion reads (D8). The UAI reader turns −ln p into i64 costs by scaling by 10^digits and rounding each entry (`crates/campion-pbqp/src/formats/uai.rs`), and other tools may read the same file as floats, so give every tool one common cost representation where it accepts one, for example the scaled integer costs that `campion pbqp convert` writes, and record what each tool consumed. OpenGM HDF5 input is pbqp-093, so where a family exists only as HDF5, measure the external tools and record Campion's root as missing. This task should run before pbqp-079 (restricted DEE), whose value it informs; the coordinator adds that ordering.

## Boundaries

- Investigation: no committed solver change. Instrumentation stays in the disposable worktree, never on a real branch, and scripts and builds of external code stay out of the tree; the record says how to reproduce them.
- No new format reader for this measurement.
- If Shekhovtsov's code cannot be obtained or built, record why and decide from toulbar2's DEE and Campion's root, stating what that leaves uncertain.

## Done when

- [x] The go/no-go criteria for `qpbo-root` and `substitution-pruning` are written down before the runs.
- [x] A background record gives, per family and instance, the labels eliminated (count and share of live options) and the time of Shekhovtsov's method, toulbar2 `-dee` and Campion's root after EDAC, with commit, machine, tool versions, settings, the cost representation each tool consumed, the instrumentation patch and how to reproduce it.
- [x] The record counts the instances with two options per node after Campion's root reductions, and the share of such nodes per family.
- [x] `brief.md`'s Adjacent algorithms section records the result and, with its evidence, a go or no-go for `qpbo-root` and for `substitution-pruning`, and the task result states each verdict so the coordinator can close a task on no-go.

## Validation

- Run `git diff --check` and `zdev check pbqp --format json`.
- Measure from a clean checkout, on the M1 Max with one run at a time.

## Result

Measured on 15 pairwise instances (CELAR, ProteinDesign, PIC2011 Grid, OpenGM order-2 incl. ProteinFolding) plus two extras: Shekhovtsov's part_opt, toulbar2 DEE 0/1/2 and Campion's root after EDAC, with criteria written before the runs. qpbo-root: no-go (only Grid is binary after the root and no tool fixes any of its 3,600 two-option nodes; on ChineseChars part_opt equals DEE). substitution-pruning: go (part_opt median beyond Campion 96.6% on ProteinDesign and 53.2% on OpenGM, leading the better DEE level by 54.6 and 11.6 points; median 0.10 s). toulbar2 DEE=2 removes far more than DEE=1, so pbqp-079 should include soft neighbourhood substitutability.

Validation:

- git diff --check and zdev check pbqp passed; soundness check passed on every instance with a proved optimum (ChineseChars unproved; excluding it raises the OpenGM margin to 23.1 points); independent Codex verifier PASS after two record fixes (exact counts, DEE=0 shares).
