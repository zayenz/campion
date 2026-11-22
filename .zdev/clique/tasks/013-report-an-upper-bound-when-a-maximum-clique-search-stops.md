+++
schema_version = 1
id = "clique-013"
key = "neutral-bound"
area = "clique"
status = "done"
complexity = "standard"
priority = "low"
blocked_by = ["structure-023"]
+++
# Report an upper bound when a maximum clique search stops

## Outcome

A maximum clique solve stopped by a limit reports the colour bound it has already computed as its `bound`, with the colouring as a dual witness that a check verifies.

## Context

`crates/campion-clique/src/max_clique.rs` computes a DSATUR colouring at the root, whose colour count is an upper bound on the clique size, yet a stopped solve reports no bound. User decisions of 2026-11-22: the shape of core's outcome (a direction-neutral `bound`, an objective `Direction` and a dual-witness type parameter) moved to the core redesign `structure-023`, which this task follows; this task fills the bound and witness in for max clique. The colouring is the witness: a proper colouring with k colours proves no clique exceeds k. Reuse graph's colouring check rather than writing a new one. Leave proof logging as it is. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Done when

- [x] A max clique solve stopped by a node limit reports a bound at least the size of its best clique, with a colouring witness that a check accepts and that rejects a tampered colouring.
- [x] On small generated graphs the bound is at least the oracle's maximum clique.
- [x] The run record and the Python and C++ results carry the bound.

## Validation

- Run `just rust`, and `just check` if the bindings change.

## Result

A maximum clique solve stopped by a limit reports the root DSATUR colour count as its bound, with the colouring as a dual witness that graph's colouring check verifies; the run record and Python and C++ results carry the bound.

Validation:

- just check (rust, python, cpp, including ffi-check, clang-tidy and the archive test) passed
