+++
schema_version = 1
id = "pbqp-008"
key = "uai-reader"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["pbqp-004", "pbqp-003"]
+++
# Read pairwise UAI files

## Outcome

`campion-pbqp` reads pairwise UAI files, converting probabilities to costs.

## Context

Read D2 and D8 in `.zdev/pbqp/brief.md` and [the format notes](../background/instances-and-formats.md). Use Iris where it can express the format; otherwise write the reader by hand and say why in the module documentation. Costs are the negative logarithm of each probability, scaled by the D2 rule for `i64`. A zero probability maps to infinity.

## Boundaries

- Reject non-pairwise input with a typed error, and do not binarise it.
- Do not add OpenGM hdf5, which is deferred to S7.

## Done when

- [x] On a tiny fixture, a test enumerates every assignment and independently verifies feasibility and converted cost from the source factors: it sums negative logarithms for `f64`, applies the D2 scaling for `i64`, and treats zero factors as forbidden. The brute-force optimum also matches the fixture's MAP assignment.
- [x] Zero-probability entries become infinite costs.
- [x] Non-pairwise input returns a typed error.

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

Added a pairwise UAI reader through an Iris spec, converting each probability to its negative logarithm, with zero entries infinite, i64 costs rounded per entry at the D2 digits, and non-pairwise input as a typed error. Split CostSums out of the shared bound code.

Validation:

- just check; just msrv; cargo check -p campion-pbqp --no-default-features; zdev check pbqp; git diff --check; independent verifier pass on snapshot Wbdfdd36709572284, including the table order against the UAI format page
