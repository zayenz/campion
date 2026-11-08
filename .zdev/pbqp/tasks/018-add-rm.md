+++
schema_version = 1
id = "pbqp-018"
key = "rm"
area = "pbqp"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
slice = "core"
blocked_by = ["pbqp-017"]
+++
# Add RM

## Outcome

RM merges a node into a neighbour across a functional edge, and backpropagation handles it.

## Context

RM is Buchwald, Zwinkau & Bersch's functional merge (CC 2011), summarised in [the reference implementations](../background/reference-implementations.md). The functional flags come from the matrix-metadata task; check the live part when the rule runs, as RE does. Created matrices use the RII arena, and events and edge mapping follow D19 in `.zdev/pbqp/brief.md`.

## Boundaries

- Do not add RN.

## Done when

- [ ] On an instance with a functional edge, RM fires and the result stays brute-force optimal.
- [ ] On generated general instances, the optimum is preserved after RM in the same sense as the basic-reductions task.
- [ ] Undoing to a mark taken before RM restores the state exactly.

## Validation

- Run `just check`.
- Run `just msrv`.
