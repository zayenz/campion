+++
schema_version = 1
id = "pbqp-006"
key = "wcsp-codec"
area = "pbqp"
status = "done"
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

- [x] On a tiny fixture, every assignment has the same feasibility and original-scale cost before and after conversion, and the test enumerates them.
- [x] Constant cost functions and the forbidden-cost threshold are covered by fixtures.
- [x] An instance written and read back keeps every assignment's cost.
- [x] Non-pairwise input returns a typed error.

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

Added a pairwise .wcsp reader through an Iris spec and a validating writer. Costs at or above the header bound become infinite, constants fold into node 0, non-pairwise input is a typed error, and files whose total could reach the bound are refused because the model has no global bound.

Validation:

- just check; just msrv; cargo check -p campion-pbqp --no-default-features; zdev check pbqp; git diff --check; one correction pass on the global bound, then independent recheck pass on snapshot W5d6d2c784ee2e30d. toulbar2 is not installed, so no written file ran through it.
