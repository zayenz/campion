+++
schema_version = 1
id = "scheduling-030"
key = "machine-cpp"
area = "scheduling"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-028"]
+++
# Reach machine scheduling from C++

## Outcome

Every preview algorithm in `campion-machine-scheduling` is available from `campion/machine_scheduling`, with the same results as Rust.

## Context

Follow the `campion/path_search` bridge in `bindings/cpp`. Run `just ffi-generate` and commit the headers. The JPS and Carlier workspaces are opaque handles, reused across calls.

## Done when

- [ ] Each solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.
- [ ] The generated headers are committed.
- [ ] A JPS workspace is created once and solves several instances through its handle.

## Validation

- Run `just check`.
