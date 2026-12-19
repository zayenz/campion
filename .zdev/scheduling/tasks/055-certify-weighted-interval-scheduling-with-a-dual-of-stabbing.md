+++
schema_version = 1
id = "scheduling-055"
key = "interval-dual"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Certify weighted interval scheduling with a dual of stabbing points

## Outcome

`weighted_intervals` returns, beside its selection, a dual certificate of non-negative weights on time points, and a check on the interval instance confirms from the instance alone that the selection is optimal.

## Context

`weighted_intervals::solve` (`crates/campion-machine-scheduling/src/weighted_intervals.rs:43-74`) runs a dynamic program over intervals ordered by end: best[k+1] = max(best[k], best[compatible[k]] + w_k). Its value is trusted today. Intervals are half-open integer [start, end) (`intervals.rs`), so the last point an interval holds is end - 1. A certificate: for each distinct end e in the order, give the point e - 1 the weight y = F(e) - F(previous distinct end), the increase of the best weight over all intervals ending by e; group equal ends into one point. Each y is non-negative. For interval j = [s, e), the points of ends in (s, e] lie inside [s, e) and their weights sum to F(e) - F(s), which is at least w_j by the recurrence. Pairwise disjoint intervals contain disjoint points, so the total point weight bounds every selection, and it equals the selected weight. The check needs only the instance: non-negative weights, each interval's contained weight at least its own weight, and a total equal to the selection's recomputed weight. Get touching intervals right: [0, 3) and [3, 5) are disjoint, and the point 2 lies only in the first. Name the check by the convention `model.check_<certificate>()` (`docs/conventions.md`), and record the certificate as the runner adapter's witness, as activity selection records its stabbing points. This is a cheap first evidence step; a VeriPB proof follows in scheduling-056.

## Done when

- [x] On random instances, including equal ends and touching intervals, the certificate passes the check and its total equals the dynamic program's value and the brute-force optimum.
- [x] The check rejects a negative weight, an interval whose contained weight is below its own weight, and a total that differs from the selection's weight, each with a typed violation.
- [x] `campion machine intervals --algorithm weighted-intervals --json` records the certificate as the witness, and the page describes it.

## Validation

- Run `just rust`.

## Result

weighted_intervals::solve returns WeightedSelection.points (for each distinct end e, point e-1 weighted by the DP's gain), IntervalInstance::check_weighted_points proves optimality from the instance by weak LP duality (NegativePointWeight, PointTotal, Undercovered); the runner witness, CLI --json and bench manifest test carry the points; docs explain the certificate.

Validation:

- Worktree verifier: just rust exit 0; soundness and overflow argument checked; on main after the auto-merge with scheduling-050, changed lines identical and cargo test -p campion-cli --test machine passes (24).
