+++
schema_version = 1
id = "path-search-008"
key = "cpp"
area = "path-search"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["path-search-006", "graph-030"]
+++
# Reach path search from C++

## Outcome

Every preview algorithm in `campion-path-search` is available from `campion/path_search`, on the same opaque graphs, with the same results as Rust.

## Context

Follow the `campion/graph` bridge. Workspaces and the hierarchy are opaque handles. Run `just ffi-generate` and commit the headers.

## Done when

- [ ] Each solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.
- [ ] A hierarchy is built once and queried many times through its handle, and the generated headers are committed.

## Validation

- Run `just check`.
