+++
schema_version = 1
id = "structure-007"
key = "preview-gate"
area = "structure"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["structure-006", "structure-005", "structure-004", "structure-003"]
+++
# Promote the brute-force solver to preview

## Outcome

The brute-force solver meets the preview gate and is marked preview in `algorithms.toml`, so the bindings may expose it.

## Context

The architecture's maturity table sets the gate: property and cross-check tests, recorded results on the family's benchmark set, a documentation page, and a command-line path. The checker and fixtures with known optima are the cross-check for this solver. Record results under `benchmarks/results/`, unless ADR 0009 says otherwise, and write the page at `docs/algorithms/pbqp-brute-force.md`. The brute-force solver's module path does not change. Nothing is published.

## Boundaries

- Do not lower the gate in the architecture document.

## Done when

- [x] Recorded results for the first manifest are committed.
- [x] The documentation page covers what the solver does, its limit and when to use it.
- [x] `algorithms.toml` says preview and the consistency test passes.
- [x] `campion-pbqp` is enabled in the facade's default features.

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

Promoted the brute-force solver to preview: recorded results for the first manifest in benchmarks/results, wrote docs/algorithms/pbqp-brute-force.md, set the registry entry to preview and put pbqp in the facade's default features. The gate in the architecture is unchanged.

Validation:

- just check, just msrv, zdev check structure and git diff --check passed; all six recorded lines are optimal with dirty false at 344d7dc9; independent recheck passed on snapshot Wa8b28fa2c45defab after one docs correction.
