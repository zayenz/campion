+++
schema_version = 1
id = "pbqp-069"
key = "primal-metrics"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
slice = "primal"
blocked_by = []
+++
# Record anytime traces and primal integrals

## Outcome

Benchmark runs record each improving solution and lower bound with its time, and the study script reports primal integral and time to best-known solution per track.

## Context

The S4 exit criterion in D14 of `brief.md` is that primal integral and time to best-known solution improve on both tracks, and the Evaluation section requires every run to record primal integral and the gap over time from the anytime log. Nothing records them today: `campion-runner`'s run record and `campion-bench` (`crates/campion-bench/src/record.rs`) keep only the final report, and `benchmarks/pbqp_study.py` ranks by proved count and PAR2. Exact solves already report improving solutions and bounds to an observer (`solve_observed` in `crates/campion-pbqp/src/exact.rs`). A manifest's `known` value is the reference: an `optimum`, or a `best_bound`, the best known cost (`Known::BestBound` in `crates/campion-bench/src/known.rs`). Every pairwise manifest entry has an optimum, but five compiler entries have neither (benchmarks/pbqp-compiler.toml:160, 208, 214, 227 and 233: ecjpake_zkp_write, mpi_miller_rabin, convertToWithoutRowidTable, sqlite3GenerateConstraintChecks and BZ2_compressBlock.2). Give them a fixed `best_bound` from one reproducible reference run, for example the best cost toulbar2 and the default configuration find in a stated longer limit, recorded in the manifest comment with solver, settings and commit, so later improvements do not move the reference. Use the primal gap of Berthold (2013), with a fixed reference: 0 when a solution's cost is at or below the reference (so beating the reference never increases the gap), otherwise 0 when reference and cost are both 0, 1 when there is no solution or their signs differ, and |cost − reference| / max(|cost|, |reference|) otherwise, which handles zero and negative costs. Read the [primal slice](../slices/primal.md).

## Boundaries

- The trace is optional in the run record; other families and existing records stay valid.
- No solver behaviour changes.
- A reference is fixed in the manifest, never taken from the runs being compared.

## Done when

- [x] Run records of PBQP exact and heuristic solves carry the trace of improving solutions and bounds with elapsed time, and the record's documentation defines it.
- [x] The five compiler entries without a known value carry a `best_bound` from the documented reference run, and the manifest comment says how to reproduce it.
- [x] `pbqp_study.py` reports per track the primal integral (the primal gap integrated to the time limit, with gap 1 over any interval with no solution) and time to best-known solution (the first time the cost reaches the reference; a run that never reaches it counts at twice the limit, as PAR2 does, and the number reaching it is reported), and lists any instance excluded for lack of a reference, and any run that beat its reference, beside the totals.
- [x] Tests of the metric on hand-built traces cover an initial interval with no solution, a run with no solution at all, a zero reference, negative costs and a reference of the other sign, a run that beats its reference (its gap is 0, and further improvement never increases the gap or the primal integral), and an instance without a reference.

## Validation

- Run `just check`.

## Result

PBQP run records carry an optional trace of improving solutions and lower bounds with elapsed time, from the heuristic, exact, parallel, portfolio and proof-logging adapters (brute force records none); benchmarks/pbqp_primal.py computes primal integral and time to reference, which pbqp_study.py reports per track beside the unchanged ranking; the five compiler entries without a known value carry a best_bound from a documented 600 s campion and toulbar2 reference run at a93339e, in all 17 compiler manifests. Proof files are byte-identical before and after.

Validation:

- just check passed; pbqp_primal tests passed; proof and OPB bytes identical in 24 runs and VeriPB accepted the tiny.pbqp proof; zdev check pbqp ok
