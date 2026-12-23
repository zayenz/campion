+++
schema_version = 1
id = "scheduling-041"
key = "shifting-bottleneck"
area = "scheduling"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["scheduling-026", "scheduling-032", "scheduling-038"]
+++
# Add shifting bottleneck with Carlier's algorithm

## Outcome

Shifting bottleneck solves job shops by sequencing one machine at a time with Carlier's algorithm on heads and tails from the disjunctive-graph evaluator, with reoptimisation, as `shop.shifting_bottleneck`, with a command, a generated manifest and a page.

## Context

Read Adams, Balas and Zawack 1988 in the brief's sources, whose details the brief marks *Unverified*, so document each choice on the page. `campion-shop-scheduling` now depends on `campion-machine-scheduling` for `unary`'s Carlier, as the brief settles. A Giffler-Thompson schedule is the first incumbent, so every limit ends with `Feasible`. The basic method ignores delayed precedences, so a machine's sequence can close a cycle in the selection. Such a sequence is rejected, and that machine takes its order from the Giffler-Thompson schedule instead. That order can itself conflict with orders already accepted (jobs A(M1)→B(M2) and C(M2)→D(M1) with M1: D,A accepted and M2: B,C from the reference close A→B→C→D→A), so it is checked too; if it also closes a cycle, the attempt is abandoned and the incumbent returned. Each Carlier call gets the remaining node budget of `Limits`. The result carries the Giffler-Thompson lower bound. Benchmarks on the public sets belong to `shifting-bottleneck-benchmarks`.

## Done when

- [x] Results pass the checker, are no longer than the Giffler-Thompson incumbent, and on small generated job shops are never shorter than the oracle's optimum.
- [x] A hand-worked fixture follows the documented bottleneck selection and reoptimisation steps.
- [x] A fixture where a machine's Carlier sequence would close a cycle shows that sequence rejected and the machine given its Giffler-Thompson order.
- [x] A run with an immediate limit, such as a node budget of zero, returns `Feasible` with the Giffler-Thompson schedule.
- [x] It runs from `campion shop`, `benchmarks/shop-shifting-bottleneck.toml` holds generated instances and runs through `campion-bench`, and it has a page.
- [x] A fixture where the Giffler-Thompson fallback order also closes a cycle abandons the attempt and returns the incumbent.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/shop-shifting-bottleneck.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to scheduling-057.

## Result

shop.shifting_bottleneck runs from the crate, runner, CLI and manifest, with a step log, a lower bound and a documentation page.

Validation:

- cargo clippy and 668 tests passed for the shop crate, facade, CLI and bench
- Independent verifier: PASS; 88,200 instances agreed with a separate exact solver at every node budget
