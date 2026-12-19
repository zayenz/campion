+++
schema_version = 1
id = "scheduling-048"
key = "theta-tree"
area = "scheduling"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
blocked_by = ["scheduling-025"]
+++
# Add Θ-trees and Θ-Λ trees over task slices

## Outcome

The `unary` module offers a reusable Θ-tree and Θ-Λ tree over slices of earliest starts, processing times and latest completions: tasks move between Θ, Λ and absent in O(log n), the trees report the earliest completion time (envelope) of Θ and of Θ with at most one task of Λ, and on request each value comes with the task ids that attain it, so an overload returns a set Ω with est(Ω) + p(Ω) > lct(Ω).

## Context

vallmo asked for the theta-tree on 2026-11-21: its CP solver's disjunctive propagator will run the overload check and edge-finding on these trees, and explain each inference from the responsible task set, widened by slack (Schutt et al., `Explaining the cumulative propagator`). Read "The vallmo boundary" in the brief: the trees, the envelopes and Ω are Campion's; edge-finding, not-first/not-last, detectable precedences, slack weakening and host literals stay in vallmo.

Follow Vilím's Θ-tree and Θ-Λ tree (2004, 2008) and Gecode's task tree (`int/task/tree.hpp`); OR-Tools `util/scheduling.h` (`ThetaLambdaTree`) and Tempo (Hebrard et al., 2025) are further references. The design:

- Sort tasks by earliest start, ties by stable task id, so leaves are in a deterministic order.
- Each node stores the total duration P and the envelope E of its leaves, combined as P = P_left + P_right and E = max(E_right, E_left + P_right).
- The Θ-Λ tree also stores the gray values P̄ and Ē, the best with one Λ task added. The one optional task lies in either the left or the right child, never both: P̄ = max(P̄_left + P_right, P_left + P̄_right) and Ē = max(Ē_right, E_left + P̄_right, Ē_left + P_right). Keep the winning choice for the duration and for the envelope separately, since they can differ.
- Each node records which child or case won, so that Ω and the responsible Λ task are reconstructed on demand by walking down the winners. A caller that asks only for the envelope pays the logarithmic update and nothing more; materialising k responsible tasks costs O(k).
- Use widened, checked arithmetic (`i128` or checked `i64`) for sums, and a genuine empty state (no task, envelope minus infinity) rather than a sentinel that can overflow.
- Return task ids and values, not references into the tree.

The caller rebuilds the trees from slices for each call, in O(n log n) after sorting; no measurement yet shows a gain from keeping them across calls. Follow the slice and workspace conventions that `scheduling-025` set for Jackson's preemptive schedule in the same module. This is a building block with no command or registry entry of its own.

## Boundaries

- Do not add edge-finding, not-first/not-last, detectable precedences or any other domain-narrowing rule; those are vallmo's.
- Do not keep trees across calls or add persistence.

## Done when

- [x] For random sequences of insertions, moves to Λ and removals on generated task sets, including equal earliest starts and moves that change the winning Λ task, the envelope of Θ equals the brute-force maximum of est(Ω') + p(Ω') over subsets Ω' of Θ, and that of Θ with Λ equals the brute-force maximum over Θ plus any one task of Λ.
- [x] The reported set and Λ task are validated by recomputation from the input alone: min est, summed duration and the resulting value of the reported set equal the reported envelope.
- [x] An overload check sweeps tasks in latest-completion order, and on random instances it finds an overloaded set whenever brute force over all subsets finds one; every reported Ω satisfies est(Ω) + p(Ω) > lct(Ω), recomputed from the input.
- [x] Once warm, rebuilding and updating the trees and reading the envelope allocate nothing, shown by a test with a counting allocator.
- [x] Empty trees report the empty state, and mismatched slice lengths and values that could overflow are refused with typed errors.

## Validation

- Run `just rust`.

## Result

campion-machine-scheduling gains unary::theta: ThetaTree and ThetaLambdaTree (Vilím's Θ and Θ-Λ trees over jobs sorted by earliest start, with O(log n) insert, insert_lambda and remove, envelope and gray envelope with the responsible λ, and envelope job sets built on request into a caller buffer in O(k log(n/k))), an OverloadWorkspace overload check with a recomputable witness, typed ThetaTreeError refusals, an entry overflow check that keeps all node arithmetic in i64, brute-force proptests, and allocation tests showing warm use allocates nothing.

Validation:

- just rust passed in the worktree; independent verifier pass (accepted the O(k log(n/k)) set-read bound against the Context's O(k) note, as the saved plan chose)
