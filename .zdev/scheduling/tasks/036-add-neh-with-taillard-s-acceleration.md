+++
schema_version = 1
id = "scheduling-036"
key = "neh"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-035"]
+++
# Add NEH with Taillard's acceleration

## Outcome

NEH builds permutation flow-shop schedules, with Taillard's acceleration of the insertion step, as `shop.neh`, with a command, a manifest and a page.

## Context

Read the brief's source, Nawaz, Enscore and Ham 1983 with Taillard's 1990 acceleration. NEH is a heuristic, so it reports `Feasible` with a simple lower bound (the largest machine load or job length) and its manifests record `best_bound`. Ties in insertion take the first best position, unless the source says otherwise.

## Done when

- [x] Schedules pass the checker, and on small generated flow shops none is shorter than the oracle's optimum.
- [x] The accelerated insertion picks the same positions as a direct evaluation of every insertion on generated instances.
- [x] Shops other than flow shops are refused with a typed error.
- [x] It runs from `campion shop`, `benchmarks/shop-neh.toml` holds generated instances and runs through `campion-bench`, and it has a page.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/shop-neh.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-shop`.

## Result

Added shop.neh at experimental: NEH with Taillard's O(n^2 m) insertion, the shop-wide makespan_lower_bound, the CLI command, a manifest and a page. A schedule is reported optimal only when it meets the bound.

Validation:

- 637 tests of the shop, CLI, bench and facade crates and workspace clippy on main de419480; just check passed before the rebase
- independent verifier PASS: identical to a direct-evaluation NEH on 30,004 flow shops, bound <= optimum <= makespan on 8,968 against the oracle
