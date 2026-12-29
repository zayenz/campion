+++
schema_version = 1
id = "pbqp-129"
key = "heap-lexicographic-costs"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
blocked_by = ["pbqp-128"]
+++
# Prototype and add a heap-allocated lexicographic cost

## Outcome

A lexicographic cost whose priority count is chosen at run time solves inside PBQP at a width beyond the CLI's shipped sizes, with measured retired instructions, allocations and node counts against `Lex<K>` of the same width. Once that measures acceptably, the exact solvers, heuristics, checker, formats and CLI use it for instances with more priorities than the largest shipped `Lex<K>`.

## Context

Brief D2 (user, 2026-11-22) asks for this run-time-width form. pbqp-128 specifies its zero, infinity, mixed-width rule and buffer reuse and relaxes `Cost` to `Clone`; the `Lex` trailing-range task makes trailing overflow a typed failure, which this form must keep. Order decided 2026-12-12 after the external review: prototype and measure first, then wire into formats and the CLI.

The CLI ships `Lex<2>`, `Lex<4>` and `Lex<8>` and pads an instance's priorities to the smallest that holds them (`crates/campion-cli/src/pbqp.rs`, around lines 158 and 224–240). The six-priority layout example of the outside report runs on `Lex<8>` or as a folded `i128`; that route stays until the prototype here works.

Prototype step: implement the form per pbqp-128's specification and run the exact DFS on generated layout instances (pbqp-123's generator) at a width above 8, for example 12 priorities, against `Lex<12>` built from the same instances. Status, optimal priority vector and node counts must agree. Record retired instructions and allocations per node for both. A heap clone per hot read could outweigh the feature; if the measured overhead looks disproportionate, stop before wiring formats and the CLI and report the figures to the user, because D2 is the user's decision.

User decision, 2026-12-29: finish the task despite the measured overhead. The prototype gives the same status, optimum, bound and nodes as `Lex<12>` in all six layout cases, retires 2.40 to 3.36 times its instructions, and uses 0.87 to 1.04 times its peak memory. Redesigning the computed cost reads, about 150 sites, is not part of this task. The documentation states the overhead.

## Boundaries

- i64, i128 and `Lex<K>` keep their node counts and speed.
- Instances that fit a shipped width keep the padded `Lex<K>` route; the i128 route stays.
- The bindings are not extended.
- Proof mode refuses the heap form with a typed error.

## Done when

- [x] The docs define `ZERO` and `INFINITY` for the heap form as pbqp-128 specifies, and instance construction rejects mixed widths with a typed error.
- [x] On generated layout instances at a width above 8, the heap form agrees with `Lex<K>` of the same width in status, optimal priority vector and node count, and the task result reports retired instructions and allocations per node for both.
- [x] A property test on generated layout instances shows the heap form agrees with `Lex<K>` in status, optimal priority vector and node count.
- [x] The format reader produces the heap form only when the priority count exceeds the largest shipped K, and the CLI solves such an instance.
- [x] benchmarks/pbqp-gap.toml gives identical node counts for deterministic runs that finish before the limit. Unfinished searches are compared under the same node budget, not by nodes accumulated in a timed run, and timing is measured separately on equal work.

## Validation

- Run `just check`.
- Run `just bench` on benchmarks/pbqp-gap.toml from a clean checkout, as the brief's load rule allows.

## Result

campion-core has HeapLex, and PBQP's solvers, checker, formats and the CLI's solve and check take it, so files with 9 to 64 priorities work. At width 12 it retires 2.4 to 3.4 times the instructions of Lex<12> over the same search, which the user accepted. Proofs, convert, campion-bench and the bindings stay at Lex widths up to 8.

Validation:

- just rust, just python and just cpp exit 0 on the rebased branch (4,623 Rust tests, 929 Python tests)
- HeapLex and Lex<K> agree on status, cost, bound, assignment and nodes over 1,200 random instances at widths 1, 3, 9 and 12
- i64 solves retire 1.1 to 1.8% more instructions with identical nodes, under the 2% stop line
- Independent review: PASS after one correction to comparisons with infinite costs
