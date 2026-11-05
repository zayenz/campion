+++
schema_version = 1
id = "graph-016"
key = "cut-tree"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-015"]
+++
# Add the Gusfield cut tree, disjoint paths and vertex connectivity

## Outcome

The Gusfield cut tree gives all-pairs minimum cuts through `campion graph cut-tree`, and library builders give edge-disjoint and vertex-disjoint paths and vertex connectivity.

## Context

See "Cut trees, connectivity and disjoint paths" in [flows-and-cuts.md](../background/flows-and-cuts.md). These are small builders over the Dinic workspace, and reuse it between solves. Only the cut tree is a registered solver with a command. Disjoint paths and vertex connectivity are library building blocks. Vertex connectivity uses node splitting, as a helper that maps results back to the original nodes and edges. Follow the path `kruskal` set: adapter, command, its own manifest and a documentation page. The stage's promotion task records results and adds the registry entry. Apply "Benchmarks", "Recorded cost" and "Solver ids" from the [brief](../brief.md).

## Done when

- [ ] For every pair on small generated graphs, the cut tree's minimum on the path equals Dinic's minimum cut.
- [ ] The smallest edge in the cut tree equals the Stoer-Wagner value.
- [ ] Returned disjoint paths are checked to be disjoint and their number equals the cut value, on directed and undirected graphs.
- [ ] Vertex connectivity agrees with a brute-force oracle over node subsets on small graphs.
- [ ] `campion graph cut-tree` works on a `p edge` file, with the sum of tree edge weights as its recorded cost. An adapter, a command, a manifest of its own and a documentation page exist.
- [ ] A property test shows that permuting the input edges leaves the optimal value unchanged.
- [ ] A negative or infinite weight, and weights whose sum could overflow, each give an error, because a cut tree needs a finite value for every pair.

## Validation

- Run `just rust`.
- Run `just bench` on the new manifest; a dirty-checkout warning is expected here, and the recorded run belongs to the promotion task.
