+++
schema_version = 1
id = "scheduling-031"
key = "shop-model"
area = "scheduling"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["scheduling-047"]
+++
# Add campion-shop-scheduling with its model, checker and generator

## Outcome

A new `crates/campion-shop-scheduling` crate lets a caller build flow-, job- and open-shop instances as jobs of operations on machines, each operation with its own id, and represent a solution as one order of operation ids per machine and, in an open shop, one order of operation ids per job. A caller can check a solution independently and generate seeded instances behind `generators`.

## Context

Read the [brief](../brief.md) crate table and "Testing", and "Family crates" in `docs/architecture.md`. Start times follow from the machine orders semi-actively. In an open shop a solution also fixes each job's operation order, so the solution type carries it explicitly. Orders name operations, not jobs, so two visits of one job to a machine cannot be confused. The objective is the makespan. The checker computes start times from the orders by its own longest-path pass, rejects orders that close a cycle, and recomputes the makespan; a wrong claimed makespan is a `CheckError::WrongCost`. It must share no code with the evaluator that `disjunctive-graph` (`scheduling-032`) adds, or it checks nothing. Decide whether a job may visit a machine twice, and refuse it if not. The dependency on `campion-machine-scheduling` that the brief names arrives with `shifting-bottleneck`. The crate split and its boundary are recorded first, in `scheduling-047`. Copy the crate layout from `crates/campion-path-search`, and add the crate to the workspace members.

## Boundaries

- Do not add solvers, formats, a runner adapter or a command.

## Done when

- [x] A test builds flow-, job- and open-shop instances through the public builder, and the builder rejects invalid references, negative times and values that could overflow with typed errors.
- [x] Solutions name operations by id, and an open-shop solution holds one operation order per job.
- [x] The checker accepts hand-checked solutions of each shop type. It rejects a missing or repeated operation in an order, an open-shop solution without a valid job order, and orders that close a cycle, each with a typed violation, and a wrong claimed makespan with `CheckError::WrongCost`.
- [x] Seeded generators behind `generators` produce instances of each shop type, and the same seed gives the same instance.
- [x] The crate is a workspace member with `publish = false`.

## Validation

- Run `just rust`.
- Run `cargo test -p campion-shop-scheduling --features generators`.

## Result

campion-shop-scheduling holds a validated flow, job and open shop model with operation ids, a Selection of machine and job orders, a checker with its own longest-path pass that reports a cycle as an operation list, and seeded generators with Taillard's distribution. A job visits each machine at most once. Unpublished.

Validation:

- just rust exited 0 for the implementer and again for the verifier
- cargo test -p campion-shop-scheduling --features generators: 30 tests and 2 doctests passed
- Independent verification: PASS; 20,000 random selections agreed with a separate oracle
