+++
schema_version = 1
id = "graph-031"
key = "python-matching"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-023", "graph-027"]
+++
# Reach matching from Python

## Outcome

Bipartite, assignment, general and weighted matching are available from `campion.graph` with the same results as Rust.

## Context

Follow `python-graph`. Certificates come back as arrays, and stubs stay in step.

## Done when

- [x] Each solver has a pytest on a committed fixture, and a CLI test asserts the same expected result.

## Validation

- Run `just check`.

## Result

campion.graph exposes Hopcroft-Karp, Edmonds, the sparse assignment solver and the three weighted blossom modes, with certificates as arrays and the same results as the CLI on shared fixtures.

Validation:

- just rust passed
- just python passed
- just check passed
- just msrv passed
- zdev check graph passed
- git diff --check passed
- independent verification: full review, one correction pass, a passing focused recheck
