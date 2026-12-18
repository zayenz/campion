+++
schema_version = 1
id = "scheduling-027"
key = "subset-dp"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-018"]
+++
# Add the subset dynamic program for 1‖ΣwjTj

## Outcome

An exact dynamic program over job subsets solves 1‖ΣwjTj on small instances, as `machine.subset_dp`, with a command, a manifest, a page and an experimental registry entry. It is the bounded reference for later weighted-tardiness solvers, and it refuses an instance whose tables would exceed a stated byte limit, with a typed reason that a caller can tell apart from a stopped search.

## Context

The recurrence: for a subset S of jobs with total processing time P(S), F(∅) = 0 and F(S) = min over j in S of F(S \ {j}) + wⱼ·max(0, P(S) − dⱼ), since the last job of S completes at P(S). F(all jobs) is the optimum. Reconstruct the order by replaying the minimum from the full set downwards if that saves a parent table.

The table costs O(2^n) memory, and one `i64` per subset is already 128 MiB at 24 jobs before any parent or processing-time arrays. So before allocating, compute the bytes of every table the program would allocate with checked arithmetic, check that 1 << n cannot overflow, and refuse above a stated byte limit. Follow `lawler_moore::MAX_TABLE_CELLS` and `LawlerMooreError::TableTooLarge` in `crates/campion-machine-scheduling/src/lawler_moore.rs`: the refusal is a typed error naming the size, which the runner reports as a refused solve. Do not return a bare `Outcome::Unknown` for it: `Unknown` carries no reason in `campion-core`, so it would look like a solve stopped by `Limits`. The program honours `Limits` and returns `Unknown` when a limit stops it.

This is not a competitor for the OR-Library wt40, wt50 and wt100 sets: no subset DP reaches 40 jobs. Those sets belong to Tanaka's SSDP, a later item in the brief. `machine.subset_dp` stays experimental; promotion of the machine family (`scheduling-028`) does not wait for it, and a later task promotes it if a weighted-tardiness solver needs it as a reference.

## Done when

- [x] The program agrees with the oracle on small generated instances, and permuting the input order leaves the optimum unchanged.
- [x] An instance whose tables would exceed the byte limit is refused before any table is allocated, with a typed error that names the size, and a test shows the runner reports this differently from a solve stopped by a time or node limit.
- [x] It refuses release dates, precedences, parallel machines and other objectives with typed errors.
- [x] It runs from `campion machine`, `benchmarks/machine-subset-dp.toml` holds generated instances of rising size up to its limit and runs through `campion-bench`, it has a page that states the byte limit, and `algorithms.toml` has an experimental `machine.subset_dp` entry with class `1||ΣwjTj`.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/machine-subset-dp.toml`; a dirty-checkout warning is expected here.

## Result

Added the subset dynamic program for 1||ΣwjTj with a 64 MiB table limit, runner, CLI and bench wiring, benchmark manifest, docs and an experimental algorithms.toml entry.

Validation:

- just rust exited 0 (fmt, clippy, tests, docs)
- just bench benchmarks/machine-subset-dp.toml exited 0 with five optimal records matching the manifest costs
