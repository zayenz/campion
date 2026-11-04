+++
schema_version = 1
id = "pbqp-002"
key = "model"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
blocked_by = ["pbqp-001"]
+++
# Add the PBQP model and builder in campion-pbqp

## Outcome

A new `crates/campion-pbqp` crate lets a caller build a PBQP instance generic over `Cost`, with nodes, cost vectors, edges, interned matrices, optional labels and normalised negative costs.

## Context

Read D3 and D4 in `.zdev/pbqp/brief.md` and "Family crates" in `docs/architecture.md`. This is the original model that solvers and the checker read. S2 adds the Δ vectors and trailing that D4 describes, so leave room for them in the edge type without building them. Add the crate to the workspace members in `Cargo.toml`.

## Boundaries

- Do not add Δ vectors, trailing, reductions or sparse matrix storage.
- Do not copy LLVM's data structures.

## Done when

- [x] A test builds an instance with shared matrices, labels, infinite costs and negative costs through the public builder.
- [x] Identical matrices and cost vectors are stored once.
- [x] Negative finite costs are normalised to non-negative costs plus an offset, and the caller's original cost is recoverable.
- [x] The builder rejects mismatched matrix dimensions and invalid node references with typed errors.
- [x] The builder enforces D2's finite-range rule, including normalisation offsets, and returns a typed error for an unsafe instance.
- [x] Original cost tables stay available to a checker after normalisation.
- [x] Parallel edges are supported, separately or by equivalent aggregation, and reversing an edge's endpoints transposes its matrix.

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

Added crates/campion-pbqp with an immutable Instance and a fallible builder: shared vectors and matrices, labels, normalisation with original tables kept, typed build errors and the D2 finite-range check.

Validation:

- just check; just msrv; zdev check pbqp; git diff --check; independent verifier pass on snapshot Wdf37dccbdcb52bfd
