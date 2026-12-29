+++
schema_version = 1
id = "graph-101"
key = "revisit-parked"
area = "graph"
status = "done"
complexity = "standard"
priority = "low"
blocked_by = []
+++
# Revisit parked graph tasks

## Outcome

Each parked task is either rewritten around a named caller, workload or benchmark and unparked, or closed as won't-do.

## Context

After the external review of 2026-12-12 the graph area parked planarity (graph-072), edge colouring (graph-075), k-best spanning trees (graph-084), k-best arborescences (graph-085) and further generators (graph-089): none has a caller, workload or benchmark, and new k-best families would multiply promotion and binding work before k-best assignment reaches preview. Each parked task names its trigger under its title. This gate needs the user, because only the user can name a new caller or decide that the classical toolbox wants a result without one. A planarity or edge-colouring task that is unparked also needs its own promotion and binding tasks, since graph-076 to graph-078 now cover maximal cliques only.

## Boundaries

- Decide each parked task; do not implement any of them here.

## Done when

- [x] Each of graph-072, graph-075, graph-084, graph-085 and graph-089 is either rewritten around a named caller, workload or benchmark with its parked paragraph removed, or recorded for closure as won't-do with the reason.

## Validation

- Run `zdev check --format json`.

## Result

The user unparked all five tasks on 2026-12-29: graph-072, graph-075, graph-084, graph-085 and graph-089. graph-102 to graph-104 promote and bind planarity and edge colouring.

Validation:

- zdev check --format json: ok
