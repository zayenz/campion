# Clique, independent set and vertex cover

This brief records the plan agreed with the user on 2026-11-11. The roadmap is
in [roadmap.md](../_notes/roadmap-2026-11.md). It is the authoritative synthesis
for the area.

## Objective

Add `campion-clique`, Campion's first NP-hard graph family. It holds an exact
maximum clique solver with VeriPB proof logging, and maximum independent set and
minimum vertex cover through complementation and kernelisation.

Observable success:

- From Rust, a caller gets a maximum clique from a branch-and-bound solver with
  greedy colouring bounds over bitsets (MCS/BBMC style), with optimal, feasible
  or unknown status under limits.
- An optimal maximum clique can come with a VeriPB proof that VeriPB accepts.
  The proof follows Gocht, McCreesh and Nordström (CP 2020). Independent set
  and vertex cover refuse proof requests with a typed error (decided
  2026-11-11).
- Maximum independent set and minimum vertex cover are solved through the same
  engine on the complement, after a kernel of degree 0 and 1, triangle,
  degree-2 folding, domination and twin reductions and the Nemhauser-Trotter
  LP kernel (via bipartite matching), whose solution is lifted to the input.
- Every result agrees with a brute-force oracle on small graphs, and with known
  optima on DIMACS clique and PACE 2019 vertex cover instances. The solvers are
  preview algorithms with a command, manifests, documentation pages and Python
  and C++ bindings.

## Boundaries and non-goals

- One crate holds clique, independent set and vertex cover (user decision,
  2026-11-11). They are one problem class under complement.
- Unweighted first. Weighted clique is later work.
- Maximal clique enumeration belongs to `campion-graph` (graph stage G12).
- Exact colouring is a separate future family
  ([hard families note](../_notes/hard-families.md)).
- Local search (NuMVC) is later work, after the exact solver. It may then seed
  the incumbent.
- No CliSAT-style MaxSAT bounds in the first version.

## Terms and settled decisions

- **Building blocks from `campion-graph`.** The solver uses:
  - the k-core and degeneracy order (graph stage G9) for the initial order and
    for pruning;
  - greedy colouring (G9) for the initial bound;
  - Hopcroft-Karp for the Nemhauser-Trotter kernel.

  The bitset graph is introduced here, as `campion-graph`'s `BitGraph`, because
  this is its first consumer.
- **Proofs.** `campion-proof` currently writes OPB models (`at_least`) and
  `soli` steps only. This area adds the `rup`, `pol` and `red` writers the clique
  proofs need. PBQP's proof stage also needs them, so they stay family-agnostic
  in `campion-proof`, and this area's `proof-writers` task owns them; the PBQP
  proof tasks consume them. The OPB encoding is the standard one: one 0-1 variable per
  vertex, a non-edge constraint per non-adjacent pair, and maximising the
  vertex count.
- **Overhead.** Gocht et al. report mean logging slowdowns of 28.6–298.9×
  (cpkb `2020-gocht-certifying-solvers-for-clique-and-maximum-common`), so proof
  logging is opt-in, behind the `proof` feature.
- **Recorded cost.** Clique size, independent-set size or cover size. Clique
  and independent set are maximised, so `campion-bench`'s known-value checks
  become direction-aware here.
- **Solver ids.** `clique.max_clique`, `clique.max_independent_set`,
  `clique.min_vertex_cover` and `clique.brute_force` (oracle).
- **Formats.** DIMACS `p edge` and `p col` through `campion-graph`'s readers,
  plus PACE 2019 vertex cover `.gr` (`p td`). Read the `p` line, not the file
  extension.
- **Limits.** This family honours `Limits` (time and node limits) and reports
  `Feasible` or `Unknown` when a limit stops the search. Unlike the polynomial
  graph algorithms, it uses the core budget vocabulary.
- **Conventions.** Follow the family rules of the architecture: oracle,
  checker, generators, runner adapter, command and manifests.
- **Publishing.** The crate stays `publish = false` until its first algorithm
  reaches preview.
- **Hard cases and next steps** (decided 2026-12-12 after the external review).
  - `campion clique solve` defaults to branch and bound; brute force is asked
    for by name.
  - Challenge manifests keep the instances the solvers do not finish
    (`MANN_a27`, `p_hat300-3`, `san200_0.9_1`–`3`; PACE `vc-exact_009`, `017`,
    `019` and the oversized `175`), reporting status, incumbent, certified
    bound and nodes. A capacity refusal is never reported as infeasible.
  - A stopped, proof-logged maximum-clique solve proves the initial
    colouring's bound, not −n.
  - Colouring changes (MCS recolouring, scratch buffers, proof caching) wait
    for measurements on the challenge set, and every changed prune keeps a
    loggable colouring.
  - For the unresolved vertex-cover cases, sparse branch and reduce
    (Akiba–Iwata) is tried as an experimental solver beside the complement
    path, which stays for small dense residuals.

## Open questions

None at creation.

## Testing

Broader regression coverage:

- the checker tested against non-cliques and non-covers;
- every solver against the brute-force oracle on small generated graphs (G(n,p)
  at several densities);
- the kernel's reductions checked to preserve the optimum;
- proofs checked by VeriPB in Tier 2 (`just veripb`), and on small instances in
  ordinary tests when VeriPB is installed, following the PBQP VeriPB tests;
- property tests over permuted vertex ids.

## Validation

Run `just rust` for changes confined to Rust, and `just check` for changes that
reach the bindings. Run `just veripb` for proof changes. For records, run
`git diff --check` and `zdev check --format json`.

## Sources

- Prosser, "Exact algorithms for maximum clique: a computational study",
  https://arxiv.org/abs/1207.4616. BBMC is MCSa over bitsets, about 2× faster.
- cpkb `2020-gocht-certifying-solvers-for-clique-and-maximum-common`: VeriPB
  clique proofs.
- Akiba and Iwata, TCS 609 (2016): branch and reduce for vertex cover, with the
  LP kernel by bipartite matching.
- WeGotYouCovered, PACE 2019 winner, https://arxiv.org/abs/1908.06795.
- cpkb `2013-cai-numvc-an-efficient-local-search-algorithm-for-mi`: NuMVC.
- cpkb `2016-carbonnel-propagation-via-kernelization-the-vertex-cover-c`.
- [algorithm-catalogue.md](../graph/background/algorithm-catalogue.md): "Hard
  exact solvers" and benchmark sets.
