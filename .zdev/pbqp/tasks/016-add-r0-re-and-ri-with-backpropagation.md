+++
schema_version = 1
id = "pbqp-016"
key = "basic-reductions"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
slice = "core"
blocked_by = ["pbqp-015"]
+++
# Add R0, RE and RI with backpropagation

## Outcome

R0, RE and RI run as kernel operations on the working graph with a trailed elimination stack, and backpropagation completes an assignment of the remaining nodes into a full solution.

## Context

See the Terms and D5 in `.zdev/pbqp/brief.md`, and the LLVM and KAPS notes in [the reference implementations](../background/reference-implementations.md) (the design must not copy LLVM's data structures). RE applies when the live part of an edge matrix is zero or constant; check the live entries when the rule runs, since the matrix's metadata covers all entries. RI is itself an EPT, folding the minimum over the edge into the neighbour, so it needs no new matrix ([primal and proofs](../background/primal-and-proofs.md), question 2). Each elimination emits a typed event carrying the node, its domain then, its neighbours and the edges it used (D19). A reduction driver applies the rules in a fixed, deterministic order (D18) until none applies; the propagation-engine task later replaces this driver with an engine class. A forest builder for tests can live in the test code.

## Boundaries

- Do not add RII, RM or RN; later tasks add them.

## Done when

- [x] On generated forests, reducing to the empty graph and backpropagating gives an assignment whose cost equals the brute-force optimum, and the checker accepts it.
- [x] On generated general instances, c₀ plus the brute-force optimum over the remaining live nodes equals the original optimum, and backpropagating an optimal remaining assignment gives an optimal full solution.
- [x] RE fires on an edge whose live entries are constant although its full matrix is not.
- [x] A test observer receives one elimination event per eliminated node with the fields above.
- [x] Undoing to a mark taken before reduction restores the state exactly.

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

R0, RE and RI run as kernel-only reductions in a new reduction module. RE checks only the live entries of the reparametrised matrix; RI is an EPT fold that needs no new matrix. A sixth kernel operation, eliminate, pushes onto a trailed elimination stack and emits one NodeEliminated event carrying the node, its domain, its neighbours and the edges it used. A deterministic FIFO driver (reduce) applies the rules until none applies or a domain empties. WorkingGraph::backpropagate completes an assignment of the remaining nodes into a full solution. Forest and general-instance properties check results against brute force and the checker, and check that undo is exact.

Validation:

- just check
- just msrv
- zdev check pbqp --format json
- git diff --check
- independent verification (codex gpt-6.1-sol)
