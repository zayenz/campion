+++
schema_version = 1
id = "graph-036"
key = "rewrite-the-weighted-blossom"
area = "graph"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
blocked_by = ["graph-022"]
+++
# Rewrite the weighted blossom from a specification

## Outcome

The core of the weighted blossom is an independent implementation written from `background/weighted-blossom-spec.md` alone, and nothing in the source calls it a port.

## Context

The core landed by graph-020 is a close port of `mwmatching.py` of 2013-04-07, which states no licence, while Campion is MIT OR Apache-2.0. The owner chose a clean-room replacement. One agent read the port and wrote the specification; a different agent, who has not seen the port, writes the new core from the specification. The specification is the plan for this task. `weighted_blossom.rs`, `weighted_check.rs` and the public tests stay.

## Boundaries

- The implementer reads only the specification, the public tests and the code that stays. It reads neither the removed core, in the tree or in Git history, nor any other implementation of this algorithm, nor the graph-019 and graph-020 task records, nor `background/matching.md`.
- The fixtures from NetworkX stay, with their credit.
- Git history is not rewritten.

## Done when

- [x] `weighted_blossom/search.rs` and any helper modules are new work, and `tree.rs` as it stood is gone.
- [x] `crates/campion-graph/tests/weighted_blossom.rs`, `perfect_matching.rs`, `matching_allocation.rs` and `weighted_check.rs` pass unchanged.
- [x] `matching.rs`, the page and any other source cite the published algorithm and no longer describe the code as a port.

## Validation

- Run `just check`.

## Result

Replaced the core ported from mwmatching.py with an independent implementation written from a specification by an agent who never saw the port. Independent verification passed, including a comparison with the old core.

Validation:

- just rust\njust check\njust msrv\nzdev check graph --format json\ngit diff --check
