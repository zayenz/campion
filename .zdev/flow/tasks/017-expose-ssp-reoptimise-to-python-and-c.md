+++
schema_version = 1
id = "flow-017"
key = "reoptimise-bindings"
area = "flow"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Expose SSP reoptimise to Python and C++

## Outcome

Python and C++ callers can re-solve a changed network from the workspace's held flow and potentials, as Rust's `SspWorkspace::reoptimise` does, passing the changed arrays on each call.

## Context

Rust's `SspWorkspace::reoptimise` (`crates/campion-flow/src/ssp.rs:~330`) re-solves a borrowed `NetworkView` from the flows and potentials of the last call, so a small change of costs, bounds or supplies costs a few augmentations. The bridges expose only `solve` and `solve_warm`: Python's `SspWorkspace.solve(..., warm=...)` (`bindings/python/src/flow.rs:~249`) and C++'s `Int64SspWorkspace`/`Float64SspWorkspace::solve_warm` (`bindings/cpp/src/flow.rs:~563`). Repeated callers such as a cost-GCC propagator re-solve after each closure or restoration, so warm potentials alone leave most of the gain unused.

Add a `reoptimise` call to both. C++ passes spans and Python typed arrays (NumPy) for the graph's supplies, bounds, capacities and costs on every call, as `solve` does; the workspace handle keeps only the solver's flows and potentials, never copies of the inputs. Build a `NetworkView` over the passed data where the binding can borrow it.

Topology: the review asked the binding to validate topology compatibility. The Rust method needs no such check for correctness: per the "Re-solving" section (`ssp.rs:106-133`), any flow within the bounds is a sound start, a different graph with the same counts is solved correctly with little gain, and a different edge count falls back to lower bounds and zero potentials. So the binding adds no extra rejection; its documentation states these rules, and a test passes a network with a different number of edges and gets the from-scratch optimum.

## Boundaries

- Do not store input arrays in the workspace handle.
- Do not change Rust's `reoptimise` semantics.
- Keep `.pyi` stubs and the generated C++ headers in step.

## Done when

- [x] Python `SspWorkspace` and both C++ SSP workspaces have `reoptimise`, and their docs state the re-solving rules.
- [x] In each language a test solves, changes one capacity and one cost, re-solves with `reoptimise`, and gets the optimal cost of a cold solve of the changed network.
- [x] In each language a test re-solves a network with a different edge count and gets the cold optimum.
- [x] The flow documentation pages gain the Python and C++ re-solve examples, and the generated headers are committed.

## Validation

- just check

## Result

Python SspWorkspace.reoptimise and C++ Int64/Float64SspWorkspace reoptimise (present since 24261b4, with tests in both languages) now document the full re-solving rules in the C++ bridge doc comments (headers regenerated) and Python docstrings: start from the last flow and potentials, clamp into new bounds, unusable potentials become zeros, cold-solve outcome and cost, other edge counts start at lower bounds, nothing checked or kept; set_potentials notes it feeds reoptimise; docs/algorithms/flow-ssp.md links the rules.

Validation:

- just check in worktree; verifier: just python (824 passed) and just cpp (ffi-check, ctest 15/15) passed; independent verifier pass
