+++
schema_version = 1
id = "scheduling-031"
key = "shop-model"
area = "scheduling"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = []
+++
# Add campion-shop-scheduling with its model, checker and generator

## Outcome

A new `crates/campion-shop-scheduling` crate lets a caller build flow-, job- and open-shop instances as jobs of operations on machines and represent a solution as one order per machine. A caller can check a solution independently and generate seeded instances behind `generators`.

## Context

Read the [brief](../brief.md) crate table and "Testing", and "Family crates" in `docs/architecture.md`. Start times follow from the machine orders semi-actively. In an open shop a solution also fixes each job's operation order. The objective is the makespan. The checker computes start times from the orders by its own longest-path pass, rejects orders that close a cycle, and recomputes the makespan; a wrong claimed makespan is a `CheckError::WrongCost`. It must share no code with the evaluator that `disjunctive-graph` adds, or it checks nothing. Decide whether a job may visit a machine twice, and refuse it if not. The dependency on `campion-machine-scheduling` that the brief names arrives with `shifting-bottleneck`. Copy the crate layout from `crates/campion-path-search`, and add the crate to the workspace members.

## Boundaries

- Do not add solvers, formats, a runner adapter or a command.

## Done when

- [ ] A test builds flow-, job- and open-shop instances through the public builder, and the builder rejects invalid references, negative times and values that could overflow with typed errors.
- [ ] The checker accepts hand-checked solutions of each shop type. It rejects a missing or repeated operation in an order, and orders that close a cycle, each with a typed violation, and a wrong claimed makespan with `CheckError::WrongCost`.
- [ ] Seeded generators behind `generators` produce instances of each shop type, and the same seed gives the same instance.
- [ ] The crate is a workspace member with `publish = false`.

## Validation

- Run `just rust`.
- Run `cargo test -p campion-shop-scheduling --features generators`.
