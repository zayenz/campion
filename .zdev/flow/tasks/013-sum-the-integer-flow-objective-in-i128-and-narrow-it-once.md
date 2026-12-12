+++
schema_version = 1
id = "flow-013"
key = "objective-once"
area = "flow"
status = "open"
complexity = "standard"
afk = true
priority = "high"
blocked_by = []
+++
# Sum the integer flow objective in i128 and narrow it once

## Outcome

The total cost of an i64 flow is a checked i128 dot product of flows and costs, narrowed to a finite i64 once at the end, so a flow whose arc products overflow i64 but whose total fits is accepted with its exact cost.

## Context

The network range rules (`crates/campion-flow/src/network.rs:40-65`) bound amounts and costs separately and leave the total cost to the check. The check narrows each product instead: `Network::flow_cost` (`network/check.rs:251-255`) calls `FlowCost::times` and `checked_plus` per arc, and the `i64` impls (`cost.rs:39-57`) compute each in i128 and narrow it to a finite i64 through `finite_i64`, which also rejects `i64::MAX`, the infinity of `Cost`.

Counterexample: two nodes, zero supplies, an arc each way, both with lower bound and capacity 10^10, costs +10^9 and -10^9. `Network::new` accepts it (B = 2·10^10, kC = 8·10^9), the only feasible flow costs 0, but the first product is 10^19 > i64::MAX, so `check_flow` returns `Violation::CostOverflow`. The runner adapter (`runner.rs:247-255`) calls `check_flow` on every optimum, so the run fails instead of recording cost 0. Reordering the arcs does not help here, and in general the refusal depends on arc order. This is a conservative refusal, not a wrong optimum.

Compute the i64 total as a checked i128 sum of i128 products, and narrow once with `finite_i64`. A product of two i64 always fits i128; the sum can in principle overflow i128 only with astronomically many arcs, which stays a documented `CostOverflow`. Keep the f64 path exactly as it is: products and sums in ascending edge id order, refusing a non-finite partial result, because changing it would change rounded results. If the trait needs a new method, add one small method to `FlowCost` with the per-arc fold as its default and override it for i64.

The same per-product fold appears in `bipartite.rs` `total_cost` (line ~351) and in `chinese_postman.rs` `walk_weight` (line ~449); route both through the new total so the builders and the postman accept the same range. Update the "Overflow and numbers" wording in the network module docs (`network.rs:62-64`) and the `FlowCost` docs.

## Boundaries

- Do not change the f64 summation order or its refusal of non-finite partial sums.
- Never return `i64::MAX` as a finite total.
- Do not widen the network range rules or the solvers' internal arithmetic.

## Done when

- [ ] `check_flow` on the two-arc counterexample returns cost 0, and the SSP and network simplex runner adapters record it.
- [ ] A flow whose exact total exceeds the finite i64 range, including a total of exactly `i64::MAX`, is still refused as `CostOverflow`.
- [ ] A property test shows the i64 total is the same for every permutation of the arc list.
- [ ] The bipartite builders and the Chinese postman compute their totals through the same i128 path.
- [ ] The network module and `FlowCost` documentation describe the once-only narrowing and the remaining i128 refusal.

## Validation

- cargo test -p campion-flow --locked
- just rust
