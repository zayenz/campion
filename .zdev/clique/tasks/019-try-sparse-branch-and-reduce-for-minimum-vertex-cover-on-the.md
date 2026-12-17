+++
schema_version = 1
id = "clique-019"
key = "sparse-branch-and-reduce"
area = "clique"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
blocked_by = ["clique-016"]
+++
# Try sparse branch and reduce for minimum vertex cover on the unresolved PACE cases

## Outcome

An experimental vertex-cover solver branches and reduces on the sparse kernel instead of complementing it, and the documentation reports whether it proves `vc-exact_017` and `vc-exact_019` optimal and handles `vc-exact_175` within the challenge manifest's limit.

## Context

`independent_set::find` (`crates/campion-clique/src/independent_set.rs`, around lines 115–160) kernels once, refuses a component above `MAX_COMPONENT_NODES = 2048` with `ComponentTooLarge`, and otherwise builds a dense complement edge list (`complement`, around lines 270–278) for maximum-clique search. `clique-012` moved the share of PACE 2019 instances that fit from 97/100 to 99/100; `vc-exact_175` still has a 4,000-node component. `vc-exact_017` (135 nodes) and `vc-exact_019` (149 nodes) reach a cover of optimal size but spend 6,639,517 and 11,570,032 nodes in 60 s without proving it. The missing piece is a stronger lower bound, not a better first cover.

Follow Akiba and Iwata's branch and reduce (TCS 609, 2016; https://arxiv.org/abs/1411.2680), with WeGotYouCovered (https://arxiv.org/abs/1908.06795) as the portfolio reference: branch on taking a high-degree vertex into the cover versus taking all its neighbours; reapply the cheap degree rules; split components; bound with a matching or double-cover lower bound; recompute the Nemhauser–Trotter reduction only where the residual changed materially. Start by copying small residuals and reusing the existing lift logic. Keep the complement path for small dense residuals.

Feeding the complement's bit rows straight to the clique search (a 4,000² bit matrix is about 1.91 MiB) would remove the dense conversion for 175 but not the search problem; keep the size guard until memory and search are both measured. Register the new solver at experimental when it gets a runner adapter (ADR 0006).

## Boundaries

- The preview `clique.min_vertex_cover` stays unchanged; replacing it is a later decision.
- No reversible kernel until interrupted lifted incumbents agree with the tiny oracle and bounds are shown valid on the original graph.
- No proof logging for the new solver.

## Done when

- [x] The solver agrees with the brute-force oracle on small generated graphs, and every interrupted lifted incumbent checks as a cover of the input graph with a bound valid on the original graph.
- [x] It has an experimental registry entry and a runner adapter.
- [x] A documentation section reports its results against the current solver on the vertex-cover manifests and the challenge manifest, from release runs.

## Validation

- `just rust`
- A release run of the vertex-cover manifests with `just bench`.

## Result

The experimental clique.branch_and_reduce solver searches the sparse kernel with a double clique cover bound. Release runs prove vc-exact_017 and vc-exact_019 optimal in under 0.1 s each; vc-exact_175 is searched and ends Feasible at 60 s with a cover of 3924 and a lower bound of 3900.

Validation:

- just rust passed
- just bench on the branch-and-reduce manifest wrote 11 records without contradictions
- just bench on both existing vertex-cover manifests ran as documented, with the expected refusal of vc-exact_175
- Independent verifier passed with snapshot W765a735deafb1dde, including 13,120 node-limited solves on generated graphs
