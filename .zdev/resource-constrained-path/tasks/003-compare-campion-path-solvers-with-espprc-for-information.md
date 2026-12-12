+++
schema_version = 1
id = "resource-constrained-path-003"
key = "benchmark"
area = "resource-constrained-path"
status = "open"
complexity = "standard"
afk = true
priority = "low"
blocked_by = ["resource-constrained-path-002", "resource-constrained-path-004"]
+++
# Compare Campion path solvers with ESPPRC for information

## Outcome

A reproducible informational comparison describes the behaviour and performance of Campion's simple, bidirectional and bucket-screened solvers alongside the linked ESPPRC solver, run under identical problem conventions.

## Context

The user explicitly asked to benchmark against https://github.com/rezamirjaliliphd/ESPPRC. Read `brief.md`, especially "Implementation references and benchmark comparison". This follows the algorithm work and is a modest information-gathering task, not a promotion gate or a requirement to outperform another solver. Reuse `benchmarks/` and `campion-bench` where practical; inspect the existing runner conventions before adding a small comparison driver.

Comparable runs need the same problem on both sides, as the external review of 2026-12-12 (section 4D) stressed: the same elementarity, cost signs, source and sink conventions (ESPPRC may model a depot as one node with a sink copy) and resource semantics. Run the same pricing sequence, that is the same series of repriced costs, through each solver.

## Boundaries

- Use the supported semantic overlap; disable SRI floor-cost terms and early-stop options, and start with serial execution.
- Keep fetched reference code, builds and raw measurements in ignored storage. No new benchmark framework, CI timing gate or solver optimization is required.

## Done when

- [ ] Reproduction instructions pin an ESPPRC revision and record compiler/build options, hardware, threads, repetitions and whether graph conversion is included in timing.
- [ ] The conversion states how elementarity, cost signs, source and sink, and resources map between the two solvers, and a small case shows both sides solve the same problem.
- [ ] A shared input set includes compatible bundled ESPPRC fixtures and seeded cases varying graph size/density, resource tightness and signed costs; any unsupported fixtures are identified with their reason.
- [ ] Measurements compare the simple solver, the bidirectional solver, the bucket-screened variant and ESPPRC on identical supported inputs and pricing sequences, recording runtime, cost, completion or timeout and available search counters.
- [ ] Solutions pass the independent checker, small-instance optima agree with enumeration, and larger cost disagreements are investigated rather than silently included as comparable timings. External timeouts are reported as incomplete runs, not infeasibility.
- [ ] A concise report records observed algorithm trade-offs and limitations without a speed threshold, with commands and inputs sufficient to reproduce the comparison.

## Validation

- Run a small end-to-end comparison and the chosen informational measurements; retain raw results outside tracked files.
- Run git diff --check; run just check if repository code changes.
