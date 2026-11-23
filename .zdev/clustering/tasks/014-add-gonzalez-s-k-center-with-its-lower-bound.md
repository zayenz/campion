+++
schema_version = 1
id = "clustering-014"
key = "gonzalez"
area = "clustering"
status = "done"
afk = true
blocked_by = ["clustering-012"]
+++
# Add Gonzalez's k-center with its lower bound

## Outcome

`clustering.gonzalez` returns k centres by farthest-first traversal and their radius, and on a metric matrix the certificate that the optimum is at least half that radius, all checked independently.

## Context

Read the "k-center" item in the [brief](../brief.md). The first centre is the seeded or given start object; the certificate is the (k+1)-th object the traversal would pick, whose distance r to the centres bounds a metric optimum below by r/2 (⌈r/2⌉ for `i64`). Only matrices whose metric flag is set get the bound; others get the centres and radius only. Report the bound where `campion_core::Report` holds one. Extend the oracle and add a checker that recomputes the radius and verifies the certificate's pairwise distances. With k = n the radius is 0 and there is no (k+1)-th object. The command is `campion clustering kcenter`. Published p-center optima for the pmed instances are unverified, so pmed entries use the solver's own checked results as `best_bound`, and small generated entries use the oracle's optima.

## Done when

- [x] On small generated metric matrices the radius is at most twice the oracle's optimum and the certified bound never exceeds it.
- [x] A non-metric matrix (for example d(0,1) = 1, d(1,2) = 1, d(0,2) = 100) gets no certified bound. Neither do the rounded points [0], [1.4], [2.8] with distances 1, 1, 3.
- [x] The checker rejects a wrong radius and a certificate whose objects are closer than claimed.
- [x] `benchmarks/clustering-gonzalez.toml` covers pmed1–pmed40 and small generated matrices and runs with no contradiction; the page exists and the registry test passes.

## Validation

- Run `just rust`.

## Result

Add the Gonzalez farthest-first traversal for k-center with a certified separation lower bound, a k-center checker and brute-force oracle, the campion clustering kcenter command, a pmed and random benchmark manifest, docs and an experimental algorithms.toml entry.

Validation:

- just rust exited 0 (fmt, Clippy -D warnings, all tests including experimental-feature builds, docs)
- campion-bench benchmarks/clustering-gonzalez.toml release run on cached pmed files: 46 records, no contradictions
