+++
schema_version = 1
id = "graph-049"
key = "cpp-orders"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-047"]
+++
# Reach orders, colouring and decompositions from C++

## Outcome

Degeneracy, the greedy colourings, chordal recognition and the min-fill and min-degree tree decompositions are available from `campion/graph` with the same results as Rust.

## Context

Follow `cpp-directed` (`graph-034`): the Diplomat bridge in `bindings/cpp/src/graph.rs`, ctests in `bindings/cpp/tests/`. Expose core numbers and the degeneracy order; the four colourings with the clique bound; the chordal verdict with its order or cycle, and the chordal clique, colouring and independent set; and the tree decompositions as bags, tree edges and width. Workspaces are opaque handles, so callers can reuse them. Run `just ffi-generate` and commit the generated headers with the bridge.

## Done when

- [ ] Each exposed solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.

## Validation

- Run `just check`.
