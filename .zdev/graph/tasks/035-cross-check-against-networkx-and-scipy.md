+++
schema_version = 1
id = "graph-035"
key = "tier2-crosscheck"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "low"
blocked_by = ["graph-009", "graph-017", "graph-023", "graph-026"]
+++
# Cross-check against NetworkX and SciPy

## Outcome

An opt-in command compares every graph algorithm with NetworkX or SciPy on generated instances larger than the oracles can reach.

## Context

This is Tier 2 in `docs/architecture.md`: opt-in and not part of ordinary CI. Compare values rather than edge sets, because reference libraries break ties differently. NetworkX's float matching is not exact, so use integer weights. Drive Campion through `campion graph <problem> <file> --json`, so this needs no bindings. Use the instances each manifest materialises in `target/bench-cache`. Use the optional Python dependencies through `uv`, and keep `uv.lock` tracked. See "Test oracles and licences" in [matching.md](../background/matching.md).

## Done when

- [x] A `just` recipe runs the comparison and fails on any mismatch, and a passing run is reported in the task result.
- [x] It covers spanning forest, max flow, global cut, bipartite and general matching, weighted matching, assignment, SCC and arborescence.
- [x] Ordinary `just check` does not need NetworkX or SciPy.

## Validation

- Run the new `just` recipe.
- Run `just check`.

## Result

just crosscheck compares every graph command with NetworkX or SciPy on every instance the graph manifests materialise, through an optional uv dependency group; a run gave 45 checks and 0 mismatches.

Validation:

- just crosscheck passed: 45 checks, 0 mismatches
- just check passed
- just rust passed
- just msrv passed
- zdev check graph passed
- git diff --check passed
- independent verification: full review, one correction pass, a passing focused recheck
