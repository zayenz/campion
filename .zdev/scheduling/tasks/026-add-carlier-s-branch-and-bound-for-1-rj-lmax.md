+++
schema_version = 1
id = "scheduling-026"
key = "carlier"
area = "scheduling"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["scheduling-025"]
+++
# Add Carlier's branch and bound for 1|rj|Lmax

## Outcome

Carlier's branch and bound solves 1|rj|Lmax in the `unary` module, with a reusable workspace, Schrage's schedule as its upper bound and JPS as its lower bound, honouring limits. It ships as `machine.carlier`, with a command, a manifest and a page.

## Context

Read Carlier 1982 in the brief's sources. Shifting bottleneck in `campion-shop-scheduling` will call this per machine with heads and tails, so give the slice API the heads, processing times and tails form, with Lmax as its due-date transform. On a node or time limit it returns `Feasible` with its best schedule and lower bound, never `Optimal` (as in `pbqp-003`). Results are deterministic.

## Boundaries

- Do not add domain-narrowing rules; those are vallmo's.

## Done when

- [x] The result agrees with the oracle on small generated instances, including ones where Schrage's schedule is not optimal.
- [x] A node limit stops the search with `Feasible` and a lower bound that never exceeds the oracle's optimum.
- [x] A counting-allocator test shows that the warm workspace repeats a solve without allocating.
- [x] Precedences, parallel machines and other objectives are refused with typed errors.
- [x] It runs from `campion machine`, `benchmarks/machine-carlier.toml` runs through `campion-bench` and says where its optima come from, and it has a page.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/machine-carlier.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-machine`.

## Result

Add Carlier's branch and bound for 1|r_j|Lmax: an embeddable unary workspace using Jackson's preemptive schedule bounds and Schrage's schedule, a model solver, CLI carlier algorithm, runner adapter, bench dispatch, experimental algorithms.toml entry, benchmark manifest and algorithm page.

Validation:

- just rust passed (fmt, clippy, workspace tests including carlier, carlier_allocation, runner, CLI and bench-manifest tests, docs with -D warnings)
- just bench benchmarks/machine-carlier.toml: all 4 entries Optimal, no contradiction
- git diff --check clean
- independent verification pass against snapshot W9a12dfd76ba0e800
