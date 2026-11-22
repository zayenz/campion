+++
schema_version = 1
id = "pbqp-129"
key = "heap-lexicographic-costs"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
blocked_by = ["pbqp-128"]
+++
# Add a heap-allocated lexicographic cost

## Outcome

A heap-allocated lexicographic cost, whose priority count is chosen at run time, works through the exact solvers, heuristics, checker, formats and CLI. The CLI uses it for instances with more priorities than the largest shipped `Lex<K>`.

## Context

Brief D2 (user, 2026-11-22). The clone-costs task relaxes `Cost` to `Clone`, and lexicographic-costs defines `Lex<K>`, its range rule, its file format and the CLI's shipped sizes. A run-time width needs rules that a fixed K gets for free: what `ZERO` and `INFINITY` mean without a width, and how costs of different widths combine.

## Boundaries

- i64, i128 and `Lex<K>` keep their node counts and speed.
- The bindings are not extended.
- Proof mode refuses the heap form with a typed error.

## Done when

- [ ] The docs define `ZERO` and `INFINITY` for a run-time width, and instance construction rejects mixed widths with a typed error.
- [ ] A property test on generated layout instances shows the heap form agrees with `Lex<K>` in status, optimal priority vector and node count.
- [ ] The format reader produces the heap form when the priority count exceeds the largest shipped K, and the CLI solves such an instance.
- [ ] benchmarks/pbqp-gap.toml gives identical node counts for deterministic runs that finish before the limit. Unfinished searches are compared under the same node budget, not by nodes accumulated in a timed run, and timing is measured separately on equal work.

## Validation

- Run `just check`.
- Run `just bench` on benchmarks/pbqp-gap.toml from a clean checkout, as the brief's load rule allows.
