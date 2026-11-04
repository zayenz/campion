+++
schema_version = 1
id = "pbqp-003"
key = "brute-force"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["pbqp-002"]
+++
# Add the brute-force solver and independent checker

## Outcome

`campion-pbqp` has a brute-force solver, an independent checker that recomputes cost and feasibility, seeded instance generators behind the `generators` feature, and property and metamorphic tests.

## Context

Read D9 and the Testing section in `.zdev/pbqp/brief.md`. The brute-force solver is both the family's oracle and the first solver the `structure` area carries end to end. The checker must recompute from the original model and share no evaluation code with the solver, or it checks nothing. Report the result through the `campion-core` outcome types, in the caller's original cost scale. The architecture requires an oracle in every family crate, so the solver stays at its oracle module path and not under `experimental::`; the registry entry that the `structure` area adds carries its maturity level. Update `docs/architecture.md` and ADR 0006 to exempt a family's brute-force oracle from the experimental module and feature placement. Its maturity stays recorded in `algorithms.toml`, and the binding restrictions and promotion gates still apply.

## Boundaries

- Do not add reductions or heuristics.
- Skip toulbar2 differential tests, which are tier 2 work and need the converters.

## Done when

- [x] The solver returns the optimum for fixtures with hand-computed optima, including negative costs and infinite costs.
- [x] An instance where every assignment costs infinity returns `Infeasible`.
- [x] The solver refuses instances above a stated enumeration limit rather than running without end, and it honours the core limits.
- [x] Property tests show the checker agrees with the solver on generated instances for `i64` and `f64`.
- [x] Metamorphic tests cover relabelling, adding a constant, splitting an edge and transposing an edge.
- [x] Checker tests reject incomplete and out-of-domain assignments, forbidden selections and wrong claimed costs.
- [x] Stopping on a limit never reports `Optimal` or `Infeasible` unless the search established that result.

## Validation

- Run `just check`.
- Run `cargo test -p campion-pbqp --features generators`.
- Run `just msrv`.

## Result

Added the brute-force solver and an independent checker in campion-pbqp, with an enumeration limit, core limits, seeded generators and property and metamorphic tests. Exempted the oracle from experimental placement in the architecture and ADR 0006.

Validation:

- just check; just msrv; cargo test -p campion-pbqp --features generators --locked; zdev check pbqp; git diff --check; independent verifier pass on snapshot W30a99f35b5516ff8
