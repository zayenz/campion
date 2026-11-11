+++
schema_version = 1
id = "flow-008"
key = "tier2-crosscheck"
area = "flow"
status = "open"
complexity = "standard"
afk = true
priority = "low"
blocked_by = ["flow-005"]
+++
# Cross-check min-cost flow against NetworkX and OR-tools

## Outcome

An opt-in `just` recipe compares SSP and network simplex with NetworkX `network_simplex` and OR-tools' min-cost flow on the flow manifests' instances.

## Context

This is Tier 2 in `docs/architecture.md`, opt-in and outside ordinary CI, and the brief's "Testing" asks for it. `benchmarks/crosscheck.py` reads only `benchmarks/graph-*.toml` and drives `campion graph`, so extend it or add a sibling script and recipe, whichever stays simpler. Compare costs, not flows, because the libraries break ties differently. Drive Campion through `campion flow min-cost <file> --json`. NetworkX's `network_simplex` takes node demands, the negatives of supplies, and has no lower bounds, so transform lower bounds before handing it a network; check what OR-tools accepts the same way. Add the Python dependencies to the `crosscheck` group in `pyproject.toml` and keep `uv.lock` tracked.

## Done when

- [ ] A `just` recipe runs the comparison and fails on any mismatch, and a passing run is reported in the task result.
- [ ] It covers every instance of `benchmarks/flow-ssp.toml` and `benchmarks/flow-network-simplex.toml` with both solvers.
- [ ] Ordinary `just check` does not need NetworkX or OR-tools.

## Validation

- Run the new `just` recipe.
- Run `just check`.
