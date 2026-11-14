+++
schema_version = 1
id = "clique-007"
key = "kernel"
area = "clique"
status = "done"
complexity = "advanced"
afk = true
blocked_by = ["clique-005"]
+++
# Solve independent set and vertex cover through a kernel and the complement

## Outcome

`clique.max_independent_set` and `clique.min_vertex_cover` apply degree reductions and the Nemhauser-Trotter LP kernel, solve each remaining component as maximum clique on its complement under one shared budget, and lift the result, complete or not, back to a checked solution of the input graph.

## Context

The brief settles the route: the Nemhauser-Trotter kernel through bipartite matching (Akiba and Iwata, TCS 609, 2016) with campion-graph's Hopcroft-Karp (`campion_graph::matching::maximum_bipartite_matching`), simple degree reductions, then the clique engine on the complement through `BitGraph`. One kernel serves both problems, since a maximum independent set is the complement of a minimum vertex cover. Solve components separately: the complement of a disconnected graph is connected. `Limits` cover the whole solve, so preprocessing and every component solve draw on one cumulative time and node budget. When the budget runs out, lift what exists: a stopped component contributes its incumbent clique, and a component not yet solved contributes no independent-set vertices (all of them to the cover), so the result is still a valid `Feasible` solution. Complement bitsets are quadratic in size, so large sparse inputs such as PACE 2019 instances must shrink first: before allocating a component's complement, a component above a documented vertex limit makes the solve return a typed error, so a caller cannot mistake it for a limit stop. This area owns the kernel; the graph area's vertex cover approximations (G12) do not build one.

## Boundaries

- Exact only: no local search (NuMVC is later work) and no branch and reduce beyond the kernel and the stated reductions.

## Done when

- [x] Each reduction and the kernel are shown to preserve the optimum against `clique.brute_force` on small G(n,p) graphs, and the documentation states which vertices each fixes in or out.
- [x] Both solvers agree with the oracle on G(n,p) graphs at several densities, every result passes the checker, and a property test over permuted vertex ids leaves the optimum unchanged.
- [x] Tests show node and time limits counted across preprocessing and all component solves, and a run stopped mid-way returning `Feasible` with a solution that passes the checker.
- [x] A test shows a component above the vertex limit returning the typed error before its complement is allocated, and the documentation states the limit.
- [x] The runner adapter and `campion clique solve` reach both.

## Validation

- Run `just rust`.

## Result

Max independent set and min vertex cover solve through degree reductions and the Nemhauser-Trotter kernel (Hopcroft-Karp on the bipartite double cover), then branch and bound on each component's complement under one shared budget, lifting complete or stopped results to checked solutions; oversized components return ComponentTooLarge before any complement is built; runner adapters and the CLI branch-and-bound path reach both.

Validation:

- just rust (fmt check, clippy -D warnings, workspace tests, rustdoc -D warnings) passed
- Independent verification against snapshot Wfed882e81e628037 passed with no findings
