+++
schema_version = 1
id = "pbqp-103"
key = "qaplib-reader"
area = "pbqp"
status = "open"
complexity = "standard"
afk = true
slice = "corpus"
blocked_by = []
+++
# Read QAPLIB instances as dense PBQP

## Outcome

campion-pbqp reads QAPLIB `.dat` instances, with their `.sln` optima, as dense PBQP, the runner and `campion pbqp convert` accept them, and a fetch-only manifest runs QAPLIB instances, and the Cost Function Library `qaplib` ones where they are pairwise, with known values.

## Context

QAP is a dense PBQP and a benchmark source, not a family (brief, Adjacent algorithms, user decision 2026-11-11). Map it with one node per facility and the locations as its options. The edge between facilities i and j costs a_ij·b_kl + a_ji·b_lk for locations k ≠ l and ∞ for k = l, since two facilities cannot share a location, and diagonal flow terms go to unary costs. Read the format through Iris (D8, `crates/campion-pbqp/formats/`) and teach the runner adapter the new format as pbqp-009 did. Check what the Cost Function Library `qaplib` directory holds ([instances-and-formats.md](../background/instances-and-formats.md)); pairwise `.wcsp` or `.cfn` files go into the manifest as they are. Read the [corpus slice](../slices/corpus.md).

## Boundaries

- Instances are fetched by URL and checksum and never committed (D11); tests use small hand-written fixtures.
- No QAP model or solver, and no binarising of non-pairwise Cost Function Library files.

## Done when

- [ ] The reader builds the PBQP above, rejects costs that overflow i64, and tests show each fixture's `.sln` permutation recomputes to its stated cost through the checker and an assignment of two facilities to one location is infeasible.
- [ ] `campion pbqp convert` and the runner read `.dat` files, and the format documentation states the mapping and which matrix is flow and which distance.
- [ ] `benchmarks/pbqp-qaplib.toml` lists QAPLIB instances, and the pairwise Cost Function Library ones, with checksums, and runs the default exact configuration through `campion-bench`. An entry has `known.optimum` only when QAPLIB marks its `.sln` value as a proven optimum, with that citation; any other `.sln` value is `known.best_bound`.

## Validation

- Run `just check`.
- Run `just bench benchmarks/pbqp-qaplib.toml`.
