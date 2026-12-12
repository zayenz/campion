+++
schema_version = 1
id = "scheduling-038"
key = "giffler-thompson"
area = "scheduling"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-035"]
+++
# Add Giffler-Thompson with dispatching rules

## Outcome

Giffler and Thompson's algorithm builds active job-shop schedules under a choice of dispatching rules, as `shop.giffler_thompson`, with a command, a manifest and a page.

## Context

Offer at least SPT, LPT, MWKR and LWKR as rules, with `--rule` and a stated default. The algorithm is a heuristic: it reports `Feasible` with the lower bound max(largest job length, largest machine load). It also gives `tabu-search` its start.

## Done when

- [ ] Every schedule from every rule passes the checker, and on small generated job shops none is shorter than the oracle's optimum.
- [ ] The reported lower bound never exceeds the oracle's optimum.
- [ ] Open shops are refused with a typed error.
- [ ] It runs from `campion shop`, `benchmarks/shop-giffler-thompson.toml` holds generated instances and runs through `campion-bench`, and it has a page.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/shop-giffler-thompson.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-job-shop`.
