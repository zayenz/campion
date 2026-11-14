+++
schema_version = 1
id = "network-021"
key = "network-cpp"
area = "network"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["network-017", "network-023", "network-024"]
+++
# Reach network measures from C++

## Outcome

Every preview algorithm in `campion-network` is available from `campion/network`, on the same opaque graphs, with the same results as Rust.

## Context

Follow `path-search-008`: workspaces are opaque handles, and errors are result types. Add `bindings/cpp/src/network.rs`, run `just ffi-generate`, and commit the generated headers with the bridge.

## Done when

- [ ] Each solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.
- [ ] A workspace is reused across solves through its handle, and the generated headers are committed.
- [ ] The betweenness overflow error and an unconverged PageRank are distinct outcomes.
- [ ] The pages gain C++ sections.

## Validation

- Run `just check`.
