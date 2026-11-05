+++
schema_version = 1
id = "graph-013"
key = "assignment"
area = "graph"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["graph-007", "graph-010", "graph-011"]
+++
# Add the assignment solver

## Outcome

The assignment problem is solved by shortest augmenting paths, for dense and sparse input, rectangular problems and forbidden pairs, returning potentials as its certificate.

## Context

See "Assignment" and "What this means for `Cost`" in [matching.md](../background/matching.md). SciPy's no-init shortest augmenting path form is the model, and it is BSD-licensed. Dense input is a row-major slice. Sparse input is a `Graph` with `Sides`. A forbidden pair is `Cost::INFINITY`, and no complete assignment means infeasible. Potentials can reach about n·max|c|, so check the range on entry as the brief's "Overflow" decision says. Follow the path `kruskal` set: adapter, command, its own manifest and a documentation page. The stage's promotion task records results and adds the registry entry. Apply "Benchmarks", "Recorded cost" and "Solver ids" from the [brief](../brief.md).

## Done when

- [ ] A brute-force oracle over permutations agrees on small generated instances, for square and rectangular shapes, dense and sparse, with forbidden pairs.
- [ ] A checker confirms optimality from the returned potentials without using the solver.
- [ ] An instance whose sums could overflow gives an error, and an instance with no complete assignment gives an infeasible outcome.
- [ ] `campion graph assignment` works on a `p asn` file.
- [ ] An adapter, a command, a manifest of its own and a documentation page exist.
- [ ] A property test shows that permuting the input edges leaves the optimal value unchanged.

## Validation

- Run `just rust`.
- Run `just bench` on the new manifest; a dirty-checkout warning is expected here, and the recorded run belongs to the promotion task.
