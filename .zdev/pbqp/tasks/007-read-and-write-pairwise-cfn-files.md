+++
schema_version = 1
id = "pbqp-007"
key = "cfn-codec"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["pbqp-004", "pbqp-003"]
+++
# Read and write pairwise .cfn files

## Outcome

`campion-pbqp` reads and writes pairwise `.cfn` files, scaling decimal costs by the D2 rule when the target is `i64`.

## Context

Read D2 and D8 in `.zdev/pbqp/brief.md` and [the format notes](../background/instances-and-formats.md). Use Iris where it can express the format; otherwise write the reader by hand and say why in the module documentation.

## Boundaries

- Reject non-pairwise input with a typed error, and do not binarise it.

## Done when

- [x] On a tiny fixture, every assignment has the same feasibility and original-scale cost before and after conversion, and the test enumerates them.
- [x] Decimal costs scale by the D2 rule and the digits are recorded on the instance.
- [x] An instance written and read back keeps every assignment's cost.
- [x] Non-pairwise input returns a typed error.

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

Added a pairwise .cfn reader and writer, using Iris for tokens and Rust for structure. Decimal costs scale by the D2 rule, maximisation and non-pairwise input are typed errors, and the bound rule is shared with .wcsp in formats/bound.rs. Exact sums use checked arithmetic, so overflow refuses a file rather than changing a cost.

Validation:

- just check; just msrv; cargo check -p campion-pbqp --no-default-features; zdev check pbqp; git diff --check; one correction pass on overflow, then independent recheck pass on snapshot Wb7d32d63614c5ab0. toulbar2 is not installed, so no written file ran through it.
