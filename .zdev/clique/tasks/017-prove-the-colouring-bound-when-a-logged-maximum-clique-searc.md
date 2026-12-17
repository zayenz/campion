+++
schema_version = 1
id = "clique-017"
key = "interrupted-colour-bound-proof"
area = "clique"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Prove the colouring bound when a logged maximum-clique search stops

## Outcome

When a limit stops a proof-logged maximum-clique solve and the initial colouring uses fewer colours than the graph has nodes, the VeriPB proof concludes with the lower bound −(number of colours) instead of −n, and VeriPB accepts it.

## Context

`crates/campion-clique/src/max_clique.rs` (around lines 180–195) reports a stopped solve as `Feasible` with the initial DSATUR colouring's colour count as its bound (`clique-013`). The proof does not follow: `Log::finish` in `crates/campion-clique/src/proof/log.rs` (around lines 81–85) concludes a `Feasible` outcome with `BOUNDS -n : id -k`, using `node_count_bound`. The module docs in `crates/campion-clique/src/proof.rs` (lines 13–16) still say the stopped bound is "no stronger than the solver reports, which is none", which is stale since `clique-013`, and the `--proof` help in `crates/campion-cli/src/clique.rs` repeats the −n wording.

The OPB objective minimises −(clique size), so a colouring with c colour classes proves objective ≥ −c. `refute_by_colouring` in `proof/log.rs` (around line 120) derives the colour-class bound but assumes it equals the incumbent and records it as the contradiction. Extract only the class-bound derivation and use it as the hint of the `Feasible` conclusion. Do not log a contradiction for a merely feasible solve.

## Boundaries

- Finished solves keep their current proof.
- Independent set and vertex cover still refuse proof requests.

## Done when

- [x] A stopped logged solve whose colouring uses fewer colours than nodes concludes `BOUNDS -c : id -k` with c the colour count, and otherwise keeps −n.
- [x] A VeriPB test accepts the proof on a graph and limit where clique size < colours < n.
- [x] `proof.rs`, the CLI help and `docs/algorithms/clique-max-clique.md` describe the new stopped bound.

## Validation

- `just rust`
- `just veripb`

## Result

A stopped proof-logged maximum-clique solve now concludes BOUNDS -c : id -k, with c the initial colouring's colour count, derived from the colour classes' at-most-ones without a contradiction. The CLI help, module docs and the algorithm page describe it.

Validation:

- just rust passed
- just veripb passed, including VeriPB accepting stopped solves with clique < colours < n
- Independent verifier passed with snapshot W7a2bce1416d47665
