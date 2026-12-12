# Hard families not yet planned

These NP-hard families came out of the 2026-11-11 roadmap
([roadmap-2026-11.md](roadmap-2026-11.md), section 9). Each becomes its own
family crate and zdev area when its work starts. `clique` is already an area.

Priority, updated 2026-12-12 after the external review: no new hard family
starts before the commissioned graph and scheduling blocks, the proof and
hard-instance work and the elementary-path baseline are done. Then colouring
is the one to start. The others start on a trigger, not by position in the
list:

- `campion-tsp` with an actual routing or geometry workload;
- `campion-isomorphism`, ahead of GAP and Steiner, if a subgraph use appears;
- `campion-gap` and `campion-steiner` with a caller or instance set;
- exact modularity, `campion-bin-packing`, a general knapsack crate and
  assignment variants unrelated to an existing caller are deferred until an
  instance set or caller justifies them.

Order after `clique`:

1. **Exact graph colouring** with certified proofs. The next hard family.
   - Start from DSATUR (`campion-graph`) for the upper bound and the clique
     solver's lower bound, following ZykovColor; k-core prunes.
   - Source: cpkb `2026-katsirelos-end-to-end-certified-graph-colouring`
     (ZykovColor; logging overhead under 14%, checking 1.4× solve time). Large
     cliques force at-most-one to be re-derived per colour, and the fractional
     bound cannot be logged because VeriPB has no rationals.
   - Also cpkb `2020-hebrard-constraint-and-satisfiability-reasoning-for-grap`.
2. **`campion-tsp`**.
   - Algorithms: nearest neighbour and insertion, Christofides, 2-opt and
     Or-opt with neighbour lists, the Held-Karp 1-tree bound by subgradient,
     and Held-Karp DP as the oracle.
   - Reuses MST, Euler (graph G10), the blossom and min cut.
   - Iris already reads TSPLIB.
   - LKH and Concorde stay external for licence reasons.
   - cpkb `2021-isoart-a-k-opt-based-constraint-for-the-tsp`.
   - Hamiltonian cycle is a TSP case (FHCP instances).
   - Mining source: the user's half-checking propagators code (simplified STR
     spatial index, 1-tree and Christofides bounds, no-crossing-lines rules);
     see [half-checking-propagators.md](half-checking-propagators.md).
3. **`campion-gap`**, generalised assignment.
   - Algorithms: a Lagrangian bound by knapsack DP, a greedy start plus ejection
     chains, and branch and bound (Posta, Ferland and Michelon, COAP 2012).
   - Instances: OR-Library gap1–12 (maximisation) and Yagiura's types A–E
     (minimisation), https://www-or.amp.i.kyoto-u.ac.jp/~yagiura/gap/
4. **`campion-steiner`**.
   - Algorithms: the Mehlhorn or Kou-Markowsky-Berman 2-approximation and
     Dreyfus-Wagner DP.
   - Instances: PACE 2018.
   - cpkb `2016-una-steiner-tree-problems-with-side-constraints-usin`.
5. **`campion-isomorphism`**.
   - VF2++, and subgraph isomorphism in the Glasgow style with VeriPB.
   - Sources: IJCAI 2020 "Subgraph isomorphism meets cutting planes"; Solnon's
     comparison.
   - Needs colour refinement (graph G12).
6. **Exact modularity / clique partitioning**.
   - Methods: Aloise et al. 2010 column generation (up to 512 nodes), and
     Bayan-style branch and cut, https://arxiv.org/abs/2209.04562
   - VeriPB is plausible.
   - Dense pairwise costs make it a poor fit for PBQP.
7. **`campion-bin-packing`**.
   - Algorithms: FFD, the L1 and L2 bounds, and an exact solver.
   - Gives exact P‖Cmax for scheduling.
   - BPPLIB is CC BY-NC-ND, so fetch only.

Not planned:

- 3-index assignment;
- AND/OR branch and bound;
- marginals and the partition function;
- canonical labelling (nauty, Traces and dejavu dominate).
