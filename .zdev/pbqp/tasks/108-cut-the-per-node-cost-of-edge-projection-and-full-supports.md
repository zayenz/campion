+++
schema_version = 1
id = "pbqp-108"
key = "per-node-round-2"
area = "pbqp"
status = "open"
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

- [ ] Node counts on `benchmarks/pbqp-gap.toml` are identical before and after for every configuration.
- [ ] The profile section of `toulbar2-gap.md` records per-node time before and after on CELAR6-SUB1 and two further instances, with commit and load average, and shows a reduction or states which attempts failed and why.
- [ ] Proof logging still passes its tier 1 tests.

## Validation

- Run `just check`.
- Run the gap manifest before and after.
