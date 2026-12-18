+++
schema_version = 1
id = "graph-069"
key = "promote-assignment"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["graph-066", "graph-067", "graph-068"]
+++
# Promote bottleneck and k-best assignment to preview

## Outcome

Bottleneck and k-best assignment are preview algorithms: their results are recorded and `algorithms.toml` says so. The ordinary assignment page states refreshed figures, and the Tier 2 cross-check compares the whole k-best list, not only its first cost.

## Context

Stage GA of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11); the external review of 2026-12-12 put the assignment group first in the graph area. Read "Benchmarking" and "Maturity" in `docs/architecture.md`, and see how `graph-026` did this. Run each manifest from a clean checkout, writing the output to `target/`, so that each line names a commit with `dirty` false. Results are evidence and are not committed. If a gate is not met, fix the gap or report it, rather than lowering the gate. `graph.assignment` is already preview, but its manifest and possibly its initialisation changed in `lap-initialisation`, so rerun it clean and update the figures on its page too.

What the k-best evidence proves. `Instance::check_k_best` (`crates/campion-graph/src/assignment/check.rs:130–154`) confirms that the listed assignments are complete, distinct and in non-decreasing cost order. It does not prove that they are the k cheapest, and `docs/algorithms/graph-k-best-assignment.md` says so. The Rust tests already compare the entire cost list with the brute-force oracle on small generated instances with ties and parallel edges (`crates/campion-graph/tests/k_best_assignment.rs:168`). The Tier 2 cross-check does not: `benchmarks/crosscheck.py` compares only the first listed cost with SciPy's optimum (`first_listed_cost`, case `graph.k_best_assignment` near line 1331), so a missing second-best assignment would pass it. Add to that case an exhaustive enumeration in Python for instances small enough (the manifest's 8 × 8 entry), treating parallel edges as distinct and comparing the whole listed cost sequence. The preview page must state that the checker validates the list and the oracle comparisons establish its rank. For bottleneck assignment keep the strict-below-threshold Hall witness that `check_bottleneck` takes.

## Done when

- [x] A clean run of the assignment, bottleneck-assignment and k-best-assignment manifests gives lines with `dirty` false and no contradiction.
- [x] Each solver has a preview entry in `algorithms.toml`, its module is checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [x] The documentation pages state the measured figures and their commit, including refreshed figures for `graph.assignment`.
- [x] `just crosscheck` compares the entire k-best cost list with an exhaustive enumeration on the small k-best instance, and the comparison reports a mismatch when fed that list with its second assignment removed.

## Validation

- Run `just rust`.
- Run `just crosscheck`.
- Run `zdev check graph`.

## Result

Promoted bottleneck and k-best assignment to preview with clean benchmark figures at e87f4d8, refreshed graph.assignment figures, and made the Tier 2 crosscheck compare the whole k-best cost list with an exhaustive enumeration on instances with at most 10 nodes a side.

Validation:

- just rust passed; just crosscheck reported 0 mismatches, including k best assignments 10 values on k-best-8-1, and flagged a list with its second assignment removed; zdev check graph and git diff --check passed; independent verification passed.
