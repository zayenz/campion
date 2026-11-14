+++
schema_version = 1
id = "pbqp-108"
key = "per-node-round-2"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
slice = "perf"
blocked_by = []
+++
# Cut the per-node cost of edge projection and full supports

## Outcome

A search node costs measurably less on the pairwise track with node counts unchanged.

## Context

Node counts match toulbar2 at equal consistency, but a node costs about ten times more: 239 µs against 24 µs on CELAR6-SUB1 ([toulbar2-gap.md](../background/toulbar2-gap.md), the profile section). AC* edge projection and full supports take about 70% of that profile, and the file names them the next per-node target. No open task covers it; `pbqp-096` (sparse matrices) is adjacent and later. Follow how `pbqp-047` to `pbqp-049` did the first round: profile, change one thing, keep node counts as the invariant, record the figures. Read the [perf slice](../slices/perf.md). Timings follow the load rule in "Evaluation". Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Boundaries

- No change to propagation strength, ordering or any result.

## Done when

- [x] Node counts on `benchmarks/pbqp-gap.toml` are identical before and after for every configuration.
- [x] The profile section of `toulbar2-gap.md` records per-node time before and after on CELAR6-SUB1 and two further instances, with commit and load average, and shows a reduction or states which attempts failed and why.
- [x] Proof logging still passes its tier 1 tests.

## Validation

- Run `just check`.
- Run the gap manifest before and after.

## Result

Per-node cost of AC* edge projection and full supports fell by 36% in instructions on CELAR6-SUB1, from 2.684 M to 1.724 M per node, with cycles down 34%. regalloc-30-1 fell 21% (0.603 M to 0.478 M) and cap131 18% (3.354 M to 2.742 M). Each figure is the median of three, taken as the difference between node limits N and 2N, because load averages of 495-900 make wall clock meaningless. Four changes were kept. (1) A measured #[inline] on small hot functions across crates: the Cost impls, Bitset, Matrix and the WorkingGraph accessors (-11.8%). (2) ReparametrisedMatrix::line returns a ReparametrisedLine that reads a base row or column directly and drops the ∞-mask test, since a base ∞ stays ∞ through the saturating minus_sum when Δ is finite (-15.8%). (3) The AC* least_cost scan stops at the first live cost ≤ 0, as toulbar2's findSupport does, which changes only which zero-cost support becomes the residue (-12.1%). (4) Edge, directional and existential projection reuse scratch buffers instead of allocating per revision (-1.7%, but -5.5% on cap131 and -8% on regalloc). Hoisting unary-cost reads was neutral or worse and was dropped. Search is unchanged. A node-limited sweep of 13 sequential configurations plus the 1-thread portfolio on the 8 gap instances gave 112 records with no difference in status, cost, bound or nodes, and 146 proof files are byte-identical. The figures, the per-step table and the after-profile are in toulbar2-gap.md. Next per-node targets: subtract Δ(own) once per line instead of once per entry (the cost read is 18.6% of self time), take the matrix view once per revision in is_support (5.6%), then the NC buckets (9.1%). Measured but not changed: in a scratch build, release fat LTO with codegen-units = 1 gives a further -7.3% instructions per node, codegen-units = 1 alone -4.3% and thin LTO -1.5%; changing [profile.release] is left for the user to decide.

Validation:

- cargo fmt check, just check (pytest 523, ctest 6/6) and git diff --check passed. The node-identity sweep against a base build of 79ec649 found 0 mismatches in 112 records, the proof cmp found 146 identical files, and the gap manifest before and after gave the same proved set and node counts. The independent Codex verifier passed on the first round. It reran the campion-pbqp release tests (proof tier 1 included), the campion-core tests, clippy (workspace and no-default-features), fmt and diff check. It checked the 112 records and 146 proofs itself, ran fresh node-limited CELAR6-SUB1 and cap131 comparisons, ran 25,000 comparisons over 5,000 generated f64 instances, and recomputed the recorded tables from the raw results. The change was built and verified in a worktree on branch pbqp-108 and applied to main as an identical diff (sha1 8e7cd519).
