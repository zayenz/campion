+++
schema_version = 1
id = "pbqp-118"
key = "orientation-typed-lines"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
priority = "high"
slice = "perf"
blocked_by = ["pbqp-117"]
+++
# Give reparametrised lines their orientation as a type

## Outcome

AC*'s least-cost scan and the full-support repair read matrix lines with a stride known at compile time, so a search node costs measurably fewer instructions on the pairwise track, with node counts and proofs unchanged.

## Context

pbqp-117's after-profile, in its subsection of [toulbar2-gap.md](../background/toulbar2-gap.md), makes AC* edge projection the largest phase (29.1%) and its `least_cost` the top function (10.4%). `least_cost` and `is_support` take a `ReparametrisedLine` that hides the orientation, so out of line its stride is a runtime value with a multiply and bounds checks per entry. pbqp-114 fixed the same effect for `find_full_support` with `#[inline(always)]`, but pbqp-117 found that forcing `least_cost` inline gains only 1.3%. A line type whose orientation, and so its stride, is a type parameter would let these scans stay out of line with a constant stride, and could also serve `least_extensions`'s per-pair `matrix.cost` reads (5.4%), which pbqp-117's own-major loop did not cut. Keep the views simple: one line type generic over the existing orientation marker is preferred to parallel row and column types. Follow the method of pbqp-113, pbqp-114 and pbqp-117: a base build from a clean worktree, instructions retired per node from the difference between node limits N and 2N (median of three), one change at a time, kept only if it helps, an inline ablation where attributes are added, a node-limited identity sweep and a proof cmp. Read the [perf slice](../slices/perf.md).

## Boundaries

- No change to propagation strength, ordering or any result; f64 expressions keep their rounding order (D2).
- No change to the workspace `[profile.release]` without a user decision.
- No unsafe code.

## Done when

- [ ] A node-limited sweep of every sequential named configuration and the 1-thread portfolio and phbfs on the `benchmarks/pbqp-gap.toml` instances finds no difference in status, cost, lower bound or nodes against the base, and proofs from finished solves of `benchmarks/pbqp-proof.toml` are byte-identical.
- [ ] `toulbar2-gap.md` records instructions, cycles and user CPU per node before and after on CELAR6-SUB1, cap131 and regalloc-30-1, with commit and load average, a per-change table including dropped attempts and the reasons, and the after-profile's next target.
- [ ] Proof logging still passes its tier 1 tests.

## Validation

- Run `just check`.
- Run the identity sweep and proof cmp against a base build.
