+++
schema_version = 1
id = "pbqp-020"
key = "heuristic-harness"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
slice = "core"
blocked_by = ["pbqp-019", "pbqp-009", "pbqp-010", "pbqp-011"]
+++
# Run the heuristic configurations from the harness and CLI

## Outcome

The three named heuristic configurations run from `campion-bench` and the CLI, with one manifest per configuration over the same generated instances.

## Context

Add runner adapters beside `BruteForce` in `crates/campion-pbqp/src/runner.rs`, reading every format as it does after the runner-formats task; map the ids in the `match` in `crates/campion-bench/src/main.rs`; and add an `--algorithm` option to `pbqp solve` in `crates/campion-cli/src/main.rs`, like the spanning-forest command's, defaulting to brute force. ADR 0009 needs one manifest per solver id. The S1 exit criterion in `.zdev/pbqp/brief.md` measures quality on generated instances only (open question 5).

## Boundaries

- Do not commit benchmark result files.
- Do not register the ids in `algorithms.toml`; the promote-heuristic task does that.

## Done when

- [x] `pbqp.rn_llvm`, `pbqp.rn_early_llvm` and `pbqp.rn_early_ratio` are accepted by `campion-bench` and by `campion pbqp solve --algorithm`, and a CLI test runs one.
- [x] One manifest per id lists the same register-allocation-like, uniform and grid instances, small enough that brute force gives `known` optima for most, and each runs without contradiction.

## Validation

- Run `just check`.
- Run each new manifest with `campion-bench`.

## Result

Expose the RN_LLVM, RN_EARLY_LLVM and RN_EARLY_RATIO heuristic configurations through campion-bench and the CLI --algorithm option (default brute-force), with three generated-instance manifests carrying 15 known optima.

Validation:

- just check passed; campion-bench ran each new manifest (17 records, no contradiction, no cost below a known optimum); independent Codex verifier PASS.
