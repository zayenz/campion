+++
schema_version = 1
id = "pbqp-027"
key = "exact-harness"
area = "pbqp"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
slice = "exact"
blocked_by = ["pbqp-026", "pbqp-020"]
+++
# Run the exact solver from the harness and CLI

## Outcome

The exact solver runs from `campion-bench` and the CLI under the id `pbqp.dfs_bab`, and manifests of generated instances record its results.

## Context

Follow the adapters, `campion-bench` mapping, CLI `--algorithm` option and manifests from the heuristic-harness task. ADR 0009: one manifest per solver id. The S2 exit criterion in `.zdev/pbqp/brief.md` needs results on the register-allocation-like, grid and instruction-selection-like generators.

## Boundaries

- Do not commit benchmark result files.
- Do not register the solver in `algorithms.toml`; the promote-exact task does that.

## Done when

- [ ] `campion-bench` and `campion pbqp solve --algorithm` accept `pbqp.dfs_bab`.
- [ ] Manifests over each generator's instances, with known optima where brute force reaches, run without contradiction.

## Validation

- Run `just check`.
- Run the new manifests with `campion-bench`.
