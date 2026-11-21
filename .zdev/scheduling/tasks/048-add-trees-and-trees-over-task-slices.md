+++
schema_version = 1
id = "scheduling-048"
key = "theta-tree"
area = "scheduling"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["scheduling-025"]
+++
# Add Θ-trees and Θ-Λ trees over task slices

## Outcome

The `unary` module offers a reusable Θ-tree and Θ-Λ tree over slices of earliest starts, processing times and latest completions: tasks move between Θ, Λ and absent in O(log n), the trees report the earliest completion time of Θ and of Θ with one task of Λ, and each value comes with the task set that attains it, so an overload returns a set Ω with est(Ω) + p(Ω) > lct(Ω).

## Context

vallmo asked for the theta-tree on 2026-11-21: its CP solver's disjunctive propagator will run the overload check and edge-finding on these trees, and explain each inference from the responsible task set, widened by slack (Schutt et al., `Explaining the cumulative propagator`). Read "The vallmo boundary" in the brief: the trees and the overload set are Campion's; edge-finding, not-first/not-last and detectable precedences stay in vallmo. Sources: Vilím's Θ-tree and Θ-Λ tree (2004, 2008), Gecode `int/task/tree.hpp`, OR-Tools `util/scheduling.h` (`ThetaLambdaTree`); Tempo (Hebrard et al., 2025) keeps per-node values from which a smallest responsible set can be read. No measurement shows a gain from keeping trees across calls, so the caller rebuilds from slices each time, in O(n log n) after sorting. Follow the slice and workspace conventions scheduling-025 sets for Jackson's preemptive schedule in the same module. This is a building block with no command or registry entry of its own.

## Boundaries

- Do not add edge-finding, not-first/not-last, detectable precedences or any other domain-narrowing rule; those are vallmo's.

## Done when

- [ ] For random sequences of insertions, moves to Λ and removals on generated task sets, the earliest completion time of Θ equals the brute-force maximum of est(Ω') + p(Ω') over subsets Ω' of Θ, and that of Θ with Λ equals the brute-force maximum over Θ plus any one task of Λ.
- [ ] The responsible set returned with each value attains it, and the responsible Λ task does so too, each confirmed from the input by a checker; an overload set Ω satisfies est(Ω) + p(Ω) > lct(Ω).
- [ ] Once warm, rebuilding and updating the trees allocates nothing, shown by a test with a counting allocator.
- [ ] Mismatched slice lengths and values that could overflow are refused with typed errors.

## Validation

- Run `just rust`.
