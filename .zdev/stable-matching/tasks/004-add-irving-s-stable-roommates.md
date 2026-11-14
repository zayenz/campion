+++
schema_version = 1
id = "stable-matching-004"
key = "roommates"
area = "stable-matching"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["stable-matching-003"]
+++
# Add Irving's stable roommates

## Outcome

Irving's algorithm gives a stable matching for a stable roommates instance, or reports that none exists. It is reached as `campion stable-matching roommates`, with a manifest and a documentation page.

## Context

Irving 1985 (brief "Sources"): phase one is a proposal sequence that shortens the lists, and phase two eliminates rotations. Lists may be incomplete, with the semantics in `model`. Use the published adaptation of Irving's algorithm to incomplete lists (Gusfield and Irving, The Stable Marriage Problem, 1989, §4.5), cite it on the page, and do not assume that an agent whose list empties in phase one is simply unmatched: with complete lists a: b,c,d; b: c,a,d; c: a,b,d; d: a,b,c phase one empties d's list and no stable matching exists. The brief leaves the non-existence certificate to this task: a stable partition with an odd party (Tan) proves that no stable matching exists. Provide it only if an independent check of a partition from the input is simple and polynomial; otherwise non-existence is tested against the oracle only and the page says so. Record the decision in the task result. Non-existence gives infeasible status, so manifest instances must admit a stable matching. The recorded cost is the number of matched agents. Follow the path the `gale-shapley` task set.

## Done when

- [x] On small generated instances Irving finds a stable matching exactly when the oracle finds one, and every matching it returns passes the checker.
- [x] Non-existence is an outcome, not an error, and either comes with a witness that an independent check accepts and that a test tampers with, or is covered by oracle agreement alone, as the result records.
- [x] An incomplete instance with an isolated agent, one with an empty list, gives a stable matching that leaves that agent unmatched, and the checker accepts it.
- [x] The complete-list instance a: b,c,d; b: c,a,d; c: a,b,d; d: a,b,c reports that no stable matching exists.
- [x] Hand-made instances from the literature, with and without a stable matching, give the expected answers.
- [x] A property test shows that relabelling the agents leaves the existence and size of the result unchanged.
- [x] `campion stable-matching roommates` works on a file, and `benchmarks/stable-matching-roommates.toml` and `docs/algorithms/stable-matching-roommates.md` exist.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/stable-matching-roommates.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-stable`.

## Result

Irving's stable roommates algorithm for incomplete lists (Gusfield and Irving 1989, §4.5) returns a stable matching or RoommatesOutcome::Infeasible as an outcome, reached as 'campion stable-matching roommates' with a manifest and documentation page. Decision: non-existence comes with Tan's stable-partition witness, because Roommates::check_no_stable_matching checks a partition from the input independently in linear time; a test tampers with it six ways. The page states that what the witness proves rests on Tan's theorem.

Validation:

- just rust passed: fmt, clippy -D warnings, workspace tests including oracle agreement on 720 generated instances, the relabelling proptest and the bench manifest test, and docs
- just bench benchmarks/stable-matching-roommates.toml solved all three instances optimally, with the expected dirty-checkout warning
- Independent verification against snapshot W87c4bcfad0c7c977 passed
