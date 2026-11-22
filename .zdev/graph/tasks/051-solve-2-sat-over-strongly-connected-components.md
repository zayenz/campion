+++
schema_version = 1
id = "graph-051"
key = "two-sat"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Solve 2-SAT over strongly connected components

## Outcome

`campion graph two-sat` decides a 2-SAT formula, returning a satisfying assignment or an implication cycle from a literal to its negation and back.

## Context

Stage G10 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). Aspvall-Plass-Tarjan: build the implication graph as a `Digraph` and run the SCC workspace from `graph-024` (`crates/campion-graph/src/scc.rs`); a variable whose two literals share a component gives the witness x -> not x -> x. No graph format fits the input, so read DIMACS CNF (`p cnf`) restricted to clauses of one or two literals; a unit clause l becomes l or l, and a longer clause is an error. Read it through Iris with the `dimacs-cnf` spec from the Iris format library (`formats/dimacs-cnf/dimacs-cnf.iris` in the Iris repository), copied unchanged into `crates/campion-graph/formats/`, rather than writing a new spec ("Instance formats" in `docs/architecture.md`); check the clause-length restriction on the read data, and hand-write only the writer. A satisfying assignment records cost 0, and an unsatisfiable formula is `Infeasible` with the cycle as the library witness, so manifest instances are satisfiable: add a generator of formulas with a planted assignment and a manifest source for it. Solver id `graph.two_sat`. Follow the path `kruskal` set: adapter, command, its own manifest and a documentation page. The stage's promotion task records results and adds the registry entry. Apply "Benchmarks", "Recorded cost", "Solver ids" and "Command line" from the [brief](../brief.md). `benchmarks/crosscheck.py` raises on a manifest whose solver it has no case for, so add a case: it needs no SAT solver: build the implication graph in NetworkX and compare satisfiability through `strongly_connected_components`.

## Done when

- [x] An independent checker confirms a satisfying assignment and an implication cycle against the clauses, and refuses deliberately wrong ones.
- [x] Satisfiability agrees with a brute-force oracle over all assignments on small generated formulas, satisfiable and unsatisfiable.
- [x] `p cnf` files round-trip through reader and writer, and a clause of three literals gives an error naming the clause.
- [x] A property test shows that permuting the clauses leaves satisfiability unchanged.
- [x] `campion graph two-sat` works on a `p cnf` file. An adapter, a command, a manifest of its own, a documentation page and a `benchmarks/crosscheck.py` case exist.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/graph-two-sat.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to the promotion task.
- Run `just crosscheck`.

## Result

Add 2-SAT by implication-graph SCCs (Aspvall-Plass-Tarjan) with an independent assignment and implication-cycle checker, brute-force oracle, Iris dimacs-cnf reader and writer, runner adapter, campion graph two-sat CLI command, benchmark manifest, docs page and NetworkX crosscheck case.

Validation:

- just rust exited 0 (fmt, clippy -D warnings, workspace tests, feature tests, docs)
- just bench benchmarks/graph-two-sat.toml exited 0; all three instances optimal with no contradiction
- just crosscheck exited 0 with 0 mismatches; all graph-two-sat checks ok
- Independent verification against snapshot W5497bf954111d559 passed with no findings
