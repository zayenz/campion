+++
schema_version = 1
id = "graph-100"
key = "assignment-placement-adr"
area = "graph"
status = "done"
complexity = "routine"
afk = true
priority = "low"
blocked_by = []
+++
# Record in ADR 0014 that assignment and matching stay in campion-graph

## Outcome

ADR 0014 records the deliberate decision that assignment, matching and graph storage stay in campion-graph although assignment meets the split trigger, and names what would reopen it.

## Context

ADR 0014's "Condition to revisit" (`docs/adr/0014-graph-algorithms-in-a-foundation-crate.md`) says to split a module into a family when it grows a model and formats of its own. Assignment now has the `p asn` format and several solvers (shortest augmenting path, bottleneck, k-best, forced-pair costs), so it meets that trigger. The external review of 2026-12-12 recommended keeping it in place, and the graph brief records that decision ("Settled decisions", Crate; decided 2026-12-12 after the external review). Graph matching, dense potentials and shared edge ids remain central to assignment, and a new crate would touch PBQP's `search/clique_slot.rs`, machine scheduling, the bindings and format routing without changing an algorithm. Add an amendment, dated, in the style of the ADR's existing 2026-11-11 amendment.

## Boundaries

- Change only ADR 0014.

## Done when

- [x] ADR 0014 states that assignment, matching and graph storage stay in campion-graph by decision, gives the reasons above, and names the condition that would reopen it: a standalone assignment model or a dependency that campion-graph should not carry.

## Validation

- Run `git diff --check`.

## Result

Added a 2026-12-18 amendment to ADR 0014 recording that assignment meets the split trigger but stays in campion-graph by decision, with the reasons and the conditions that would reopen it.

Validation:

- git diff --check passed; independent verification passed against snapshot Wac462d65579646b5.
