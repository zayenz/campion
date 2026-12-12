+++
schema_version = 1
id = "scheduling-059"
key = "job-shop-cpp"
area = "scheduling"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-057", "scheduling-045"]
+++
# Reach the job-shop solvers from C++

## Outcome

`shop.giffler_thompson`, `shop.tabu_search` and `shop.shifting_bottleneck` are available from `campion/shop_scheduling`, with the same results as Rust.

## Context

`scheduling-045` created the `campion/shop_scheduling` bridge for Johnson's rule and NEH; extend it the same way. Run `just ffi-generate` and commit the headers. Giffler-Thompson takes its dispatching rule, and tabu search and shifting bottleneck take a time limit and a node limit; results report feasible or optimal with the lower bound and the node count.

## Done when

- [ ] Each of the three solvers has a ctest on a committed fixture, and a CLI test asserts the same expected result.
- [ ] The generated headers are committed.

## Validation

- Run `just check`.
