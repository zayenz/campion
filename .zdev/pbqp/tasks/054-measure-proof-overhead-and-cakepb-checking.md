+++
schema_version = 1
id = "pbqp-054"
key = "proof-study"
area = "pbqp"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
slice = "proofs"
blocked_by = ["pbqp-053", "pbqp-104"]
+++
# Measure proof overhead

## Outcome

The first S6 step's exit criterion is recorded: proofs check with VeriPB on the benchmark subset, and logging and checking overhead are measured.

## Context

The S6 row of D14 in `brief.md` requires measured overhead. VeriPB is the only checker; CakePB is out of scope (user, 2026-11-11). [primal-and-proofs.md](../background/primal-and-proofs.md) cites published overheads to compare against (VeriPB features). The proof manifest and recipe come from the proof-root task. Read the [proofs slice](../slices/proofs.md).

## Boundaries

- No solver changes, except fixes that a rejected proof shows are needed, which become their own task.

## Done when

- [ ] primal-and-proofs.md gains a measured section: per instance, solve time with and without proofs, proof and OPB size, and VeriPB check time, with commit, machine and versions.
- [ ] `brief.md` records that the first S6 step met its exit criterion, or names the instances where it did not.

## Validation

- Run `git diff --check` and `zdev check pbqp --format json`.
- Measure from a clean checkout, on the M1 Max with one run at a time.
