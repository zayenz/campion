+++
schema_version = 1
id = "scheduling-045"
key = "shop-cpp"
area = "scheduling"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-043"]
+++
# Reach the flow-shop solvers from C++

## Outcome

The flow-shop solvers that `scheduling-043` promoted, `shop.johnson` and `shop.neh`, are available from `campion/shop_scheduling`, with the same results as Rust.

## Context

Follow the `campion/path_search` bridge in `bindings/cpp`. Bindings expose preview algorithms only. The job-shop solvers join after their own promotion, in `job-shop-cpp`; shape the instance and solution handles so that job and open shops fit without a breaking change. Run `just ffi-generate` and commit the headers. Instances are opaque handles, and solutions return machine orders and start times.

## Done when

- [ ] Each solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.
- [ ] The generated headers are committed.

## Validation

- Run `just check`.
