+++
schema_version = 1
id = "pbqp-006"
key = "wcsp-codec"
area = "pbqp"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["pbqp-004", "pbqp-003"]
+++
# Read and write pairwise .wcsp files

## Outcome

`campion-pbqp` reads and writes pairwise `.wcsp` files, so toulbar2 can run the same instances.

## Context

Read D2 and D8 in `.zdev/pbqp/brief.md` and [the format notes](../background/instances-and-formats.md). Use Iris where it can express the format; otherwise write the reader by hand and say why in the module documentation. The format's forbidden-cost threshold maps to infinity.

## Boundaries

- Reject non-pairwise input with a typed error, and do not binarise it.

## Done when

- [ ] On a tiny fixture, every assignment has the same feasibility and original-scale cost before and after conversion, and the test enumerates them.
- [ ] Constant cost functions and the forbidden-cost threshold are covered by fixtures.
- [ ] An instance written and read back keeps every assignment's cost.
- [ ] Non-pairwise input returns a typed error.

## Validation

- Run `just check`.
- Run `just msrv`.
