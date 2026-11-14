+++
schema_version = 1
id = "pbqp-114"
key = "per-node-round-4"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
priority = "high"
slice = "perf"
blocked_by = ["pbqp-110"]
+++
# Cut the per-node cost of full supports, NC scans and worklist pushes

## Outcome

A search node costs measurably fewer instructions on the pairwise track, with node counts and proofs unchanged.

## Context

pbqp-113 cut instructions per node by 29% on CELAR6-SUB1 (1.716 M to 1.218 M). Its after-profile, in the pbqp-113 section of [toulbar2-gap.md](../background/toulbar2-gap.md), names the next targets. First, DAC/EAC full supports are now the largest phase at 31.9% of self time: `full_support_costs` (6.2%) and `find_full_support` read each unary cost through `unary_cost`, which subtracts per entry inside the scan. Second, NC computes the largest unary cost twice per revision (3.9%). Third, `Worklist::push` takes 5.4%. The pbqp-113 step table also records changes that did not help (NC single subtraction, a scratch bitset for the NC buckets), so do not repeat them without a new reason. pbqp-110 may change root propagation, so take the base after it lands. Changing the workspace `[profile.release]` (fat LTO with codegen-units = 1 gave -7.3% in pbqp-108) stays a user decision. Follow the method of pbqp-108 and pbqp-113: a base build from a clean worktree, instructions retired per node from the difference between node limits N and 2N (median of three), one change at a time, kept only if it helps, a node-limited identity sweep and a proof cmp. Read the [perf slice](../slices/perf.md).

## Boundaries

- No change to propagation strength, ordering or any result.
- No change to the workspace `[profile.release]` without a user decision.

## Done when

- [ ] A node-limited sweep of every sequential named configuration and the 1-thread portfolio and phbfs on the `benchmarks/pbqp-gap.toml` instances finds no difference in status, cost, lower bound or nodes against the base, and proofs from finished solves of `benchmarks/pbqp-proof.toml` are byte-identical.
- [ ] `toulbar2-gap.md` records instructions, cycles and user CPU per node before and after on CELAR6-SUB1, cap131 and regalloc-30-1, with commit and load average, a per-change table including dropped attempts and the reasons, and the after-profile's next target.
- [ ] Proof logging still passes its tier 1 tests.

## Validation

- Run `just check`.
- Run the identity sweep and proof cmp against a base build.
