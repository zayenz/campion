+++
schema_version = 1
id = "resource-constrained-path-002"
key = "smarter"
area = "resource-constrained-path"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["resource-constrained-path-001"]
+++
# Add exact bidirectional labelling

## Outcome

The same elementary resource-constrained path model has an exact bidirectional labelling solver that joins forward and backward labels at a meeting vertex, callable beside the simple solver and reporting label, dominance and join counts.

## Context

Build on the instance, checker, oracle and forward solver of resource-constrained-path-001, and follow the "Labelling rules" in `brief.md`. The external review of 2026-12-12 (section 4D) split the earlier task into this exact join and a separate resource-bucket screening task, so that join correctness and bucket speed-ups are measured apart.

- **Join.** A forward label ending at v and a backward label starting at v form a path only if their visited sets intersect in exactly {v}, every resource's combined use is within its budget, and the cost is the sum. Resources are per arc, so nothing at v is counted twice.
- **Split.** A halfway rule on one resource can miss paths, because a path can cross the half-budget with a zero increment or jump past it in one arc. Use a split on arc count as the reference: extend forward labels up to ⌈(n − 1)/2⌉ arcs and backward labels up to ⌊(n − 1)/2⌋ arcs, so that every elementary path has a split point both sides reach. Cover paths of zero and one arc explicitly. Dominance can remove a label a particular join would have used; document why every feasible elementary path is still formed by at least one join, or restrict dominance (for example to labels of equal length) until it is.
- **Signs.** Costs are signed. Do not stop or prune with rules that assume non-negative costs, such as the stopping rule of bidirectional Dijkstra; prune only with the bounds the brief allows.

Read ESPPRC's and cspy's join code and the papers named in the brief for ideas, not for their API.

## Boundaries

- Preserve the model, checker, status semantics and the simple solver.
- Resource buckets, SRI pricing, time windows and parallel execution are out of scope.

## Done when

- [x] A bidirectional solver joins labels only under the join rule above, with the arc-count split, and its module docs explain why every feasible elementary path is found despite dominance.
- [x] The simple and bidirectional solvers are separately callable and report label, dominance and join counts.
- [x] Completed results agree with the simple solver and the oracle on the brief's testing cases, returned paths pass the checker, and an interrupted solve reports so.
- [x] A short note in the module docs or the task result compares label, dominance and join counts with resource-constrained-path-001 on the shared seeded cases.

## Validation

- Run `just check`.
- Run the shared oracle comparisons for the simple and bidirectional solvers.

## Result

Added exact bidirectional labelling (bidirectional::solve, BidirectionalWorkspace) beside forward labelling, both on a shared private label search with direction and edge cap; forward caps at ceil((n-1)/2), backward at floor((n-1)/2), joins every listed pair whose visited sets meet exactly at the join node within budget; docs prove dominance loses no path. Both workspaces report LabelCounts. Forward results are byte-identical before and after on 1000 seeded solves. Count comparison (seeds 0..500 x 2 pricings): forward 1868 labels / 294 dominance / 0 joins / 688 nodes; bidirectional 3084 / 421 / 268 / 945, i.e. more work on these small instances (n <= 8); informational, not a speed claim. Resource buckets were descoped to a separate task.

Validation:

- Independent verifier PASS: cargo test -p campion-resource-constrained-path, clippy -D warnings, cargo doc -D warnings, facade doctests (11), fmt, git diff --check; counts reproduced from c2419c5. Implementer just check passed all stages except the final clang-tidy, which failed on a missing macOS SDK header (environment fault; no C++ changes).
