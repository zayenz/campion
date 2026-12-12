+++
schema_version = 1
id = "scheduling-058"
key = "job-shop-python"
area = "scheduling"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-057", "scheduling-044"]
+++
# Reach the job-shop solvers from Python

## Outcome

`shop.giffler_thompson`, `shop.tabu_search` and `shop.shifting_bottleneck` are available from `campion.shop_scheduling`, with the same results as Rust.

## Context

`scheduling-044` created `campion.shop_scheduling` for Johnson's rule and NEH; extend it the same way. Keep the `.pyi` stubs in step with the extension. Giffler-Thompson takes its dispatching rule, and tabu search and shifting bottleneck take a time limit and a node limit; results report feasible or optimal with the lower bound and the node count.

## Done when

- [ ] Each of the three solvers has a pytest on a committed fixture, and a CLI test asserts the same expected result.
- [ ] Tabu search from Python with the same node limit and no time limit gives the same schedule and node count as the CLI.

## Validation

- Run `just check`.
