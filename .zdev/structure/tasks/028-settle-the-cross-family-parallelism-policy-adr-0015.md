+++
schema_version = 1
id = "structure-028"
key = "settle-parallelism-policy"
area = "structure"
status = "open"
complexity = "standard"
priority = "normal"
blocked_by = []
+++
# Settle the cross-family parallelism policy (ADR 0015)

## Outcome

ADR 0015 records settled workspace-wide rules for parallel execution and existing parallel crates (campion-clustering and campion-pbqp) conform to them.

## Context

docs/adr/0015-parallelism-policy.md currently marks five cross-family design choices as open because campion-clustering (Cargo parallel feature, rayon, global thread pool, always deterministic) and campion-pbqp (always compiled, std::thread::scope, explicit Inputs::threads, separate deterministic mode) diverged. Resolving feature gating, thread-count passing, rayon versus std::thread::scope, default determinism, and Send/HashMap enforcement requires a human design decision.

## Boundaries

- Do not regress PBQP's deterministic parallel mode or clustering's deterministic single-thread output.
- Avoid adding rayon to crates that do not need work-stealing data parallelism unless chosen in the ADR.

## Done when

- [ ] docs/adr/0015-parallelism-policy.md resolves all five open points and moves from provisional to accepted.
- [ ] campion-clustering, campion-pbqp, bindings, and docs/conventions.md match the settled policy.
- [ ] Workspace tests pass both with default features and with all features enabled.

## Validation

- just check
