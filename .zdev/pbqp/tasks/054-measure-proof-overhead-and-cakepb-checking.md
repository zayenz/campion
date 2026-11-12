+++
schema_version = 1
id = "pbqp-054"
key = "proof-study"
area = "pbqp"
status = "done"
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

- [x] primal-and-proofs.md gains a measured section: per instance, solve time with and without proofs, proof and OPB size, and VeriPB check time, with commit, machine and versions.
- [x] `brief.md` records that the first S6 step met its exit criterion, or names the instances where it did not.

## Validation

- Run `git diff --check` and `zdev check pbqp --format json`.
- Measure from a clean checkout, on the M1 Max with one run at a time.

## Result

The first S6 step met its exit criterion: all 18 proofs of benchmarks/pbqp-proof.toml check with VeriPB 3.0.2 at 16a19c2 on the M1 Max. primal-and-proofs.md records per instance solve time with and without proofs, proof and OPB size and VeriPB time. Logging costs 1.4-5.2x where search is real and 4.6x in nodes per second on time-limited example.wcsp dfs-bab; CELAR6-SUB0 checks in 111 s (dfs-bab) and 65 s (wdeg-edac).

Validation:

- just proof-check run once: 18 accepted, 0 rejected, 0 timeouts; git diff --check and zdev check pbqp passed; independent Codex verification matched all 18 sizes and reran VeriPB on two proofs; its one finding (a summary sentence that omitted the 22.6 s example.wcsp check) was corrected
