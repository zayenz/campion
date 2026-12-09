+++
schema_version = 1
id = "structure-026"
key = "limits-cancellation"
area = "structure"
status = "open"
complexity = "standard"
priority = "normal"
blocked_by = []
+++
# Add cooperative cancellation to campion_core::Limits

## Outcome

Callers can stop long-running solves cooperatively through campion_core::Limits without waiting for a time or node budget to expire, and every solver that takes Limits respects the cancellation signal.

## Context

docs/architecture.md and docs/conventions.md note that campion-core promises cooperative cancellation, yet campion_core::Limits (crates/campion-core/src/solve.rs) currently holds only time and nodes and is Copy. Settling the representation (for example an Arc<AtomicBool> flag or a lightweight cancel token type that keeps Limits ergonomic across Rust, Python, and C++ bindings) needs a design decision before implementation.

## Boundaries

- Keep deterministic node-limit stopping unchanged when cancellation is not triggered.
- Do not add OS signal handling inside library crates; expose an explicit caller-driven cancellation handle.

## Done when

- [ ] The cancellation representation on campion_core::Limits (or its companion token) is decided and implemented in crates/campion-core/src/solve.rs.
- [ ] Solvers that accept Limits check cancellation alongside time/node limits and return a clean partial outcome (Feasible or Unknown).
- [ ] Tests cover cancelling an active solve and docs/conventions.md no longer lists cooperative cancellation as missing.

## Validation

- cargo test -p campion-core --locked
- just rust
