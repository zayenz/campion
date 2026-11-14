+++
schema_version = 1
id = "graph-046"
key = "mcs-m"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-044"]
+++
# Add MCS-M minimal elimination orders

## Outcome

MCS-M gives a minimal elimination order that `tree-decomposition`'s bag construction accepts.

## Context

Stage G9 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). MCS-M (Berry, Blair, Heggernes and Peyton, Algorithmica 39, 2004) gives a minimal triangulation. Reuse `EliminationGraph` from `tree-decomposition`. It is a library order with no registry entry, command or manifest ("Registered or not" in the brief's Classical toolbox).

## Done when

- [x] The fill graph of an MCS-M order is chordal and is a minimal triangulation: on small generated graphs, removing any single fill edge leaves a graph that is not chordal.
- [x] On chordal input the order adds no fill.
- [x] The bag construction accepts the order and the validator accepts the decomposition on generated graphs.

## Validation

- Run `just rust`.

## Result

Add public mcs_m, which computes an MCS-M minimal elimination order and builds its tree decomposition by reusing EliminationGraph and the shared EliminationRecord bag construction.

Validation:

- cargo fmt --all -- --check passed
- cargo clippy -D warnings passed (via just rust)
- cargo test --workspace --locked passed (169 test results ok)
- RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked passed
