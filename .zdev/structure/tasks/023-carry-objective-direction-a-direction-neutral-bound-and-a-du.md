+++
schema_version = 1
id = "structure-023"
key = "outcome-bound-direction-witness"
area = "structure"
status = "open"
complexity = "advanced"
afk = true
priority = "high"
blocked_by = []
+++
# Carry objective direction, a direction-neutral bound and a dual witness in core's outcome

## Outcome

Core's `Outcome` reports a proven `bound` on the optimum in the problem's direction, with an optional dual witness of a type the solver chooses; core knows each problem's objective direction; and the run record, bench, testkit, CLI and both bindings use them.

## Context

User decisions of 2026-11-22, which replace the plain rename first recorded in `clique-013`: (1) rename `lower_bound` to `bound`, the proven bound on the optimum in the problem's direction, a lower bound when minimising and an upper bound when maximising; (2) core gets an objective `Direction` (minimise or maximise) that every runnable solver declares, so shared code stops assuming minimisation; (3) `Outcome` gains a generic dual-witness type parameter (chosen over keeping witnesses only in family types), so a solver can return the evidence for its bound, such as a colouring, potentials, duals, a cut or PBQP's Δ-certificate; a default of `()` may limit churn. Dual bounds serve uses beyond the optimal value: a guaranteed gap for heuristic and limit-stopped results, pruning when a solver runs inside an outer search, and checkable evidence.

The 2026-11-22 inventory found minimisation assumed in `crates/campion-pbqp/src/exact/portfolio.rs` (`combine` clamps with `>`), `crates/campion-graph/src/runner/mod.rs` (`bounded_report`), `crates/campion-testkit/src/lib.rs` (`assert_claims_hold`, which also never checks a `Feasible` or `Unknown` bound) and the `Outcome` docs; only the bench manifests (`objective`) knew the direction, and `crates/campion-bench/src/known.rs` already reads the record's bound as direction-neutral. The run record (`crates/campion-runner/src/record.rs`) serializes `lower_bound`; follow its versioning rule. Readers include the CLI (`--json`, and a text summary that omits the bound), `benchmarks/crosscheck.py`, `benchmarks/toulbar2_reference.py`, the PBQP Python and C++ results and `on_bound` callbacks, and the Python and C++ clique bindings, which discard the bound. Regenerate the C++ headers with `just ffi-generate` and update the `.pyi` stubs. Do not rename flow's arc lower bounds (`campion-flow` network and SSP, `campion-graph` formats `min.rs`, the flow bindings); PBQP's internal names may stay.

## Boundaries

- Produce no new dual witnesses or bounds in the families: adapters pass the witness type `()` or none, and follow-up tasks (`clique-013` and the clique and PBQP bound tasks) fill them in.
- Keep family-specific certificate types; this task only makes room for them in `Outcome` and the record.

## Done when

- [ ] `Outcome` has `bound` and a dual-witness type parameter, and its documentation says which side the bound is on for a minimising and a maximising problem.
- [ ] Core has a `Direction`; every runnable solver declares one, and the run record carries direction, bound and witness, with `SCHEMA_VERSION` changed as the record's rule requires.
- [ ] The PBQP portfolio, graph's bounded report, the testkit and the bench handle maximisation, and the testkit checks every reported bound, including `Feasible` and `Unknown` ones, against its oracle.
- [ ] The CLI text summary prints the bound; Python and C++ expose `bound` and the direction for PBQP and clique, with updated stubs and regenerated headers.
- [ ] Flow's arc lower bounds are unchanged.

## Validation

- `just check`
