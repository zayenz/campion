+++
schema_version = 1
id = "pbqp-027"
key = "exact-harness"
area = "pbqp"
status = "done"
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

- [x] `campion-bench` and `campion pbqp solve --algorithm` accept `pbqp.dfs_bab`.
- [x] Manifests over each generator's instances, with known optima where brute force reaches, run without contradiction.

## Validation

- Run `just check`.
- Run the new manifests with `campion-bench`.

## Result

Added an Exact<C> runner adapter (Exact::DFS_BAB) beside Heuristic. It reads every format and passes the run's limits to exact::solve. campion-bench maps pbqp.dfs_bab, and the CLI accepts --algorithm dfs-bab, the kebab-case convention from pbqp-020; run records report solver id pbqp.dfs_bab. A CLI test runs it. The new manifest benchmarks/pbqp-dfs-bab.toml (ADR 0009) has 19 instances over the uniform, regalloc, grid and isel generators, all with brute-force optima, including three new isel instances (optima 136, 179, 193). It runs in about 0.2 s, all Optimal, with no contradictions. regalloc-60-1 and grid-10x10-1 are left out because DFS_BAB stays Feasible at 60 s; medium-sized coverage belongs to the toulbar2 cross-check (pbqp-028). Other manifests changed only in checksum cross-reference comments. Nothing was added to algorithms.toml and no result files were written.

Validation:

- just check (just rust plus just python cpp in the verifier after a uv sandbox block); campion-bench benchmarks/pbqp-dfs-bab.toml gave 19 Optimal and 0 contradictions; pbqp-rn-llvm.toml unchanged with 0 contradictions; the verifier independently confirmed the isel optima and all 19 checksums; verifier gpt-6.1-sol pass with no findings
