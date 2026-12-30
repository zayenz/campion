+++
schema_version = 1
id = "pbqp-134"
key = "register-symmetry-dfs"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "low"
slice = "search"
blocked_by = []
+++
# Break interchangeable-register symmetry during DFS

Unparked by the user on 2026-12-29 (pbqp-142), knowing that the rule missed its early gate, so the gate no longer stops this task. Together with the LAP clique bound it needs 3,377 nodes on sqlite3GenerateConstraintChecks against LAP's 3,809 (the gate asked for at most 3,047), and its median CPU time is 59% lower (6.5 s against 15.9 s, measured under load). Alone it removed nothing on the layout and hard instances. The unreviewed prototype, with its tests, is branch `zdev/parallel/pbqp-134` (a64cae5d, on 2c82be86, so it predates `Cost: Clone` and pbqp-106's text form); start from it. The measurements are in `~/projects/campion-evidence/campion/pbqp-134/gate/pbqp-134-outcome.txt`.

## Outcome

The engine can break interchangeable-register symmetry during depth-first search as benchmark configuration `pbqp.dfs_bab_wdeg_edac_sym` at experimental in `algorithms.toml`: after an `Assign(n, r)` branch closes cleanly, the `Remove(n, r)` branch also removes at n every option whose register fragment is interchangeable with r's and unused by the path's assignments.

## Context

pbqp-085 chose this candidate (A) by the D17 rule: on the compiler track it proves 27 of 30 instances against the default's 25 and cuts PAR2 from 20.06 s to 12.20 s, and it ties on the pairwise track; static root value precedence (B1) proved 26 ([toulbar2-gap.md](../background/toulbar2-gap.md) §9, brief question 15). The prototype is `target/pbqp-085/symmetry.patch` in the pbqp-085 checkout, on 95debee: a class finder (`RegisterClasses`) that builds fragments with a union-find over one-to-one ∞ entries, groups them by node set and accepts a swap only when unary costs and every edge entry in the moved rows and columns agree; `Config::symmetry`; and the removal rule in `search/dfs.rs`, which counts abandoned parts (partial outcomes and limit cuts) so that only clean closures trigger removals. Use it as a starting point, not as reviewed code. The finder took 1.0-1.3 s on the two 4,000-node sqlite instances, which nearly doubled the root-decided `sqlite3VdbeExec.1`. No VeriPB 3.0.2 step checks A's removals (§9 lists the five forms tried), so proof mode refuses it, as D9 allows. Read the [search slice](../slices/search.md). This is an optional experiment (decided 2026-12-12 after the external review): it no longer blocks the S5b study (pbqp-089), which includes its id only if it has landed by then. It earns a place only if it improves on the LAP clique bound (`pbqp.dfs_bab_wdeg_edac_lap`, which proves 30 of 30 compiler instances, [toulbar2-gap.md](../background/toulbar2-gap.md) §11) or helps another corpus; its prototype proved 27 of 30 and has no checked proof step.

## Boundaries

- Exact automorphisms only: fragments from one-to-one ∞ entries, and swaps checked against unary costs and every edge entry; no classes from colour refinement alone.
- Fragments that an assumption mentions are left out of their classes.
- DFS with binary branching and DEE off only; other strategies and DEE are refused with a typed error.
- No change to defaults; promotion is a later task's decision.
- Not in the Python and C++ bindings, which never expose experimental algorithms (ADR 0006 and "Bindings" in `docs/architecture.md`). This task first asked for both; the coordinator corrected that on 2026-12-30. The binding commit, e2a37b78 of the source branch, is kept as a patch in the task's evidence directory for a later promotion.
- One new id only. Symmetry with the LAP clique bound is reached through the configuration text (pbqp-106), not through a second id.
- Unsplit DFS only: component-local symmetry and decomposition during search stay with pbqp-132 and later work; a component's completion or budget cutoff must not count as a clean closure of a whole branch.

## Done when

- [x] `pbqp.dfs_bab_wdeg_edac_sym` exists in the runner, the CLI and the bench tool, with an experimental entry in `algorithms.toml`, and its documentation states the fragment and swap rules, the clean-closure condition and the refusals.
- [x] Property tests show that the configuration's optimum equals brute force on every instance generator and on flat register-allocation instances with random assumptions and warm starts, that a focused example removes symmetric registers after a clean closure and none after a limit cut, and that other strategies and DEE are refused.
- [x] Proof mode refuses the configuration with a typed `ProofError` variant, and a test shows the refusal.
- [x] The class finder runs only when search branches below the root, so instances the root decides pay nothing for it.
- [x] Its bench runs through `--solver` on the pairwise and compiler manifests from a clean checkout, one run at a time under the load rule, and the task result reports proved counts, PAR2 and the finder time against `pbqp.dfs_bab_wdeg_edac`, `pbqp.dfs_bab_wdeg_edac_lap` and LAP with symmetry over the full tracks. Every instance it proves has the default's optimum, and the toulbar2 cross-check passes on the instances that both solvers prove.

## Validation

- Run `just check`.
- Run `just bench` with `--solver` on the pairwise and compiler manifests from a clean checkout, on the M1 Max with one run at a time, and `just crosscheck-toulbar2` on manifests restricted to the instances that both solvers prove.

## Result

pbqp.dfs_bab_wdeg_edac_sym removes interchangeable registers after a cleanly closed branch. Over three interleaved rounds under load 110 to 194 it proves 27 of 30 compiler instances against the default's 25, and LAP with symmetry, reached as pbqp.dfs_bab_wdeg_edac_lap(sym=on), proves 30 in a median 14.0 s of CPU against LAP's 29 to 30 in 21.9 s; the pairwise track shows no difference beyond the spread. It is not in the bindings, because ADR 0006 keeps experimental algorithms out of them.

Validation:

- Independent review PASS: about 4 million solves against brute force without a failure, unchanged searches elsewhere on 6,000 instances, table recomputed from the raw records
- just rust 4,713 passed, just python 934 passed, just cpp 19 of 19, on the reviewed head
- toulbar2 agrees on all 68 instances that both solvers prove
- After small naming and prose edits: clippy and the symmetry tests
