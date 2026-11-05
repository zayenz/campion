+++
schema_version = 1
id = "graph-025"
key = "arborescence"
area = "graph"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["graph-007", "graph-010"]
+++
# Add minimum arborescence

## Outcome

A minimum spanning arborescence from a given root comes from Tarjan's algorithm with duals, and an independent checker confirms it.

## Context

Read "Directed: minimum spanning arborescence" in [spanning-and-connectivity.md](../background/spanning-and-connectivity.md), including the warning that Tarjan's published reconstruction is wrong and Camerini's should be used. It needs `Cost::minus` on finite costs. Check the input range on entry. A node unreachable from the root means infeasible, so manifest instances keep every node reachable from the first. Follow the path `kruskal` set: adapter, command, its own manifest and a documentation page. The stage's promotion task records results and adds the registry entry. Apply "Benchmarks", "Recorded cost" and "Solver ids" from the [brief](../brief.md).

## Done when

- [ ] The result agrees with a brute-force oracle on small generated digraphs, with parallel arcs and ties.
- [ ] The dual checker accepts every result and rejects tampered duals and arborescences.
- [ ] An unreachable node gives an infeasible outcome.
- [ ] `campion graph arborescence` works on a `p sp` file, with `--root` defaulting to the first node. An adapter, a command, a manifest of its own and a documentation page exist.
- [ ] A property test shows that permuting the input edges leaves the optimal value unchanged.
- [ ] An infinite arc counts as absent, negative weights are accepted, and weights whose sum could overflow give an error.

## Validation

- Run `just rust`.
- Run `just bench` on the new manifest; a dirty-checkout warning is expected here, and the recorded run belongs to the promotion task.
