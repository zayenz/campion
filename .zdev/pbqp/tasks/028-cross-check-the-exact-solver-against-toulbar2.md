+++
schema_version = 1
id = "pbqp-028"
key = "toulbar2-crosscheck"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
slice = "exact"
blocked_by = ["pbqp-027"]
+++
# Cross-check the exact solver against toulbar2

## Outcome

A `campion pbqp convert` command writes `.wcsp` and `.cfn`, and an opt-in cross-check confirms that the exact solver and toulbar2 agree on generated and small public pairwise instances, recording the first gap baseline.

## Context

D9 and the S2 exit criterion in `.zdev/pbqp/brief.md` ask for agreement with toulbar2 and a first gap baseline; open question 12 asks whether toulbar2 can run in CI. toulbar2 is not installed on this machine. Try the `pytoulbar2` package from PyPI as an optional uv dependency group, following the opt-in cross-check in `benchmarks/crosscheck.py` and `just crosscheck`. The crate already writes `.wcsp` and `.cfn`; the new CLI command exposes them. Feed toulbar2 `.cfn`, which accepts negative costs. Compare costs at the same scale: `.cfn` writes 6 decimal digits by default, so convert f64 instances at a scale both solvers read exactly, or compare i64 instances. Pick small CELAR and other pairwise instances from [instances and formats](../background/instances-and-formats.md) whose licences allow fetching, and list them in a manifest with checksums (never committed, D11).

## Boundaries

- Keep the cross-check opt-in; do not make `just check` depend on toulbar2.
- If `pytoulbar2` cannot be installed on this platform, stop and report it as a blocker instead of building toulbar2 from source.

## Done when

- [x] `campion pbqp convert` reads every format the crate reads and writes `.cfn` for every instance the `.cfn` writer accepts and `.wcsp` where the `.wcsp` writer accepts it (it refuses negative costs, scaled instances and non-integer f64 costs); a refusal reports the writer's error, and a test reads written output back with the same costs.
- [x] The cross-check passes only when both solvers report the same optimum on every generated and chosen public instance, and it does on this setup.
- [x] The task result records the gap baseline (solve times of both solvers per instance under the same time limit) and answers open question 12: whether `pytoulbar2` installs unattended and could run in CI.

## Validation

- Run `just check`.
- Run the new cross-check.

## Result

Added 'campion pbqp convert' (.cfn, falling back to .wcsp for duplicate isel labels) and the opt-in Tier 2 'just crosscheck-toulbar2' (benchmarks/toulbar2_crosscheck.py, toulbar2 uv group) comparing proven optima from campion-bench and pytoulbar2 under the same limit; float results are compared only when exact at the instance's decimal places, otherwise INEXACT. benchmarks/pbqp-public.toml adds CELAR6-SUB0, CELAR7-SUB0, warehouse, smallLibfirmGraph and problematic; all 24 instances agree. Gap baseline (Apple Silicon, 60 s): generated instances ~0.001 s each for both; CELAR6-SUB0 campion 0.471 s vs toulbar2 0.023 s (159); CELAR7-SUB0 0.935 s vs 0.024 s (10310). Excluded as unproven by campion at 60 s, kept as gap data: CELAR6-SUB1 (toulbar2 3.4 s, 2669), cap131 (incumbent 8538108 vs 7934385), example (27). OQ12: pytoulbar2 1.4.0.1 installs unattended from wheels (macOS arm64, Linux x86_64/aarch64), so a nightly or opt-in CI job is feasible; the passing set takes about 6 s.

Validation:

- just crosscheck-toulbar2: 24 ok, 0 failures
- just check Rust recipe; just rust and just python cpp after a uv sandbox block (491 Python tests, 6 C++ tests)
- ruff format/check on the script; zdev check; git diff --check
- verifier gpt-6.1-sol pass after one correction (float exactness guard)
