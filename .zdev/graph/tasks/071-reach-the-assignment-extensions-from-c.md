+++
schema_version = 1
id = "graph-071"
key = "cpp-assignment"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["graph-069"]
+++
# Reach the assignment extensions from C++

## Outcome

The assignment workspace with re-solving and forced-pair costs, bottleneck assignment and k-best assignment are available from `campion/graph` with the same results as Rust.

## Context

Follow `cpp-directed` (`graph-034`): the Diplomat bridge in `bindings/cpp/src/graph.rs`, ctests in `bindings/cpp/tests/`. What to expose (decided 2026-12-12 after the external review): results on the existing `Graph` and `Sides` representations, not internal state. Forced-pair costs must distinguish a pair with no completion, which Rust reports as infinite cost, from a finite but very expensive pair; return `None` in Python or a separate flag in C++ rather than a large sentinel number. k-best assignments come back as a list of assignments with their costs; do not expose Murty's partition queue. Bottleneck assignment returns its certificate, the Hall set of nodes whose pairs strictly below the bottleneck cannot cover them. C++ callers embed assignment in propagation loops, so also expose the dense workspace (`DenseAssignmentWorkspace`, `crates/campion-graph/src/assignment/workspace.rs:387`) as an opaque handle with its re-solve after cost changes and forbidden pairs and its forced-pair costs, so repeated calls keep their buffers instead of rebuilding state. Expose the sparse workspace only if it needs no more than the same bridge pattern. Run `just ffi-generate` and commit the generated headers with the bridge.

## Boundaries

- Expose results and workspaces that Rust already has; do not add solver features.

## Done when

- [x] Each exposed solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.
- [x] A ctest reuses one dense workspace across several re-solves and checks each result, and shows a forced pair with no completion reported apart from a finite expensive pair.

## Validation

- Run `just check`.

## Result

Bottleneck assignment, k-best assignments and the sparse and dense assignment workspaces are reachable from C++ for int64 and double costs; warmed workspaces allocate nothing

Validation:

- just cpp and just rust passed; ffi-check clean; counting-allocator test passes; full review then focused recheck passed
