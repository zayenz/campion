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
# Reach shop scheduling from C++

## Outcome

Every preview algorithm in `campion-shop-scheduling` is available from `campion/shop_scheduling`, with the same results as Rust.

## Context

Follow the `campion/path_search` bridge in `bindings/cpp`. Run `just ffi-generate` and commit the headers. Instances are opaque handles, and solutions return machine orders and start times.

## Done when

- [ ] Each solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.
- [ ] The generated headers are committed.

## Validation

- Run `just check`.
