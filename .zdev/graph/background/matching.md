# Matching algorithms

Read this when you plan or implement bipartite matching, assignment, general
matching or their certificates in `campion-graph`.

Provenance: the facts come from the cited papers, source code and
documentation, fetched 2026-11-04. A sentence with a link reports that
source, *Inference:* marks my own reasoning, and **Unverified** marks claims
that could not be checked. Blossom V's source was deliberately not read.

## Summary

- Build in this order: checkers and greedy starts, bipartite cardinality,
  assignment, general cardinality, general weighted. Each step reuses the one
  before, and the last is much the largest.
- Choose Hopcroft-Karp with the Duff-Wiberg pass and a minimum-degree start,
  SciPy's no-init shortest augmenting paths, union-find Edmonds, and Galil's
  O(n³) weighted form, which its author chose for Boost in 2025.
- `Cost` serves assignment as it stands. It does not serve blossom duals,
  which need exact halving and must not saturate.
- Do not vendor or derive from Blossom V. Its licence forbids commercial use
  and redistribution of derivatives, which conflicts with `MIT OR Apache-2.0`.
- The request's "Edmonds karp blossom" means Edmonds' blossom algorithm.
  Edmonds-Karp is a maximum-flow algorithm.

## Variants and reductions

| Problem | Output | Family |
|---|---|---|
| Bipartite cardinality | Largest matching | Augmenting paths, push-relabel |
| Assignment | Least-cost matching covering the smaller side | Shortest augmenting paths |
| General cardinality | Largest matching | Blossom |
| Maximum-weight | Greatest weight, any cardinality | Weighted blossom |
| Maximum-weight maximum-cardinality | Greatest weight among largest | Weighted blossom, `maxcardinality` mode |
| Minimum-weight perfect | Least-cost perfect matching | Weighted blossom |

| Reduction | How | Source |
|---|---|---|
| Maximum-weight to perfect | Duplicate the graph, join copies at zero weight: 2n vertices, 2m+n edges | [JGraphT](https://github.com/jgrapht/jgrapht/blob/master/jgrapht-core/src/main/java/org/jgrapht/alg/matching/blossom/v5/KolmogorovWeightedPerfectMatching.java) |
| Perfect to maximum-weight | Add a constant of at least n times the weight range | [van Rantwijk](https://git.jorisvr.nl/joris/maximum-weight-matching/raw/branch/master/doc/Algorithm.md) |
| The same without the constant | `maxcardinality` drops the delta-1 stop, so vertex duals may go negative | [NetworkX](https://github.com/networkx/networkx/blob/main/networkx/algorithms/matching.py) |
| Minimum-weight to maximum-weight | `maxcardinality` on `1+max−w`; docs once promised a maximal matching, which is NP-hard | [NetworkX #8117](https://github.com/networkx/networkx/issues/8117) |

*Inference:* one maximum-weight core with a `maxcardinality` switch covers the
three weighted rows. Minimum-weight perfect is that core on negated weights
plus a perfection check, with cardinality matching first for a witness.

## Bipartite cardinality

τ is the number of edges. Rows 1 to 5 are from Duff, Kaya and Uçar
(<https://perso.ens-lyon.fr/bora.ucar/papers/mmaker.pdf>).

| Algorithm | Worst case | Practical standing | Difficulty |
|---|---|---|---|
| Plain DFS or BFS | O(nτ) | Not robust | Trivial |
| Pothen-Fan fair (PF+) | O(nτ) | Near the best, most robust to permutation, bad on some inputs (amazon0312) | Low |
| Hopcroft-Karp (HK) | O(√n τ) | Worst relative results on some random inputs | Low |
| HK with Duff-Wiberg pass (HKDW) | O(√n τ) | Among the best | Low |
| ABMP | Min of O(√n τ), O(n^1.5 √(τ/log n)) | Weaker than its reputation once the start is good | Medium |
| Push-relabel, tuned FIFO | O(nm); O(√n m) min-distance | Slightly ahead of PF+, sensitive to relabel frequency | Medium |
| MS-BFS-Graft, serial | O(nm) | Wins on network graphs, no gain on scientific matrices | Medium to high |

| Finding | Source |
|---|---|
| "Instead of PF and HK, one should use PF+ and HKDW". HKDW adds a disjoint DFS after each shortest-path phase | [Duff et al.](https://perso.ens-lyon.fr/bora.ucar/papers/mmaker.pdf) |
| "Instead of SGM or KSM one should use MDM". MDM is a minimum-degree greedy start, in effect an extended Karp-Sipser; SGM is simple greedy. Almost every algorithm is highly permutation-sensitive | Same |
| Tuned push-relabel was within 2× of the fastest on 95% of instances, PF+ on 85%; global relabelling needs both adjacency directions | [Kaya et al.](https://perso.ens-lyon.fr/bora.ucar/papers/klmu_13.pdf) |
| Karp-Sipser took almost half the push-relabel time and did not pay; heuristics usually match at least 95% of vertices | Same |
| Serial MS-BFS-Graft averaged 5.7× over serial push-relabel and 4.8× over PF | [Azad et al.](https://www.cs.purdue.edu/homes/apothen/Papers/cardinality-matching-TPDS-2016.pdf) |
| Karp-Sipser kernel code covers bipartite and general graphs, CeCILL-B | [Inria GitLab](https://gitlab.inria.fr/bora-ucar/karp--sipser-reduction/-/tree/master) |
| SciPy runs Hopcroft-Karp on CSR, and duplicate entries overflowed its stack | [SciPy #26297](https://github.com/scipy/scipy/pull/26297) |

*Inference:* HKDW with MDM is the right first choice. It has the better bound,
search needs one adjacency direction, and the same DFS serves repair. Only MDM
needs the transpose. PF+ is a cheap later comparison.

## Assignment

| Algorithm | Worst case | Practical standing | `Cost` needs |
|---|---|---|---|
| Hungarian, plain | O(n⁴) | Obsolete in this form | Subtraction |
| Shortest augmenting path (SAP: JV, Crouse) | O(n³) | Default for dense | Add, subtract, compare, infinity |
| LAPJVsp | n shortest-path runs | SciPy's sparse choice | As above |
| Goldberg-Kennedy CSA | O(nm log(nC)) | Best on large sparse in 1995 | Integers scaled by about n |
| Auction with ε-scaling | O(nm log(nC)) | Same steps as CSA, weak when unbalanced | Integers for exactness |
| Gabow-Tarjan scaling | O(√n m log(nC)) | No implementation evidence found | Integers |

| Finding | Source |
|---|---|
| Jonker-Volgenant: O(n³), initialisation routines, specialised Dijkstra, dense and sparse | [1987 paper](https://www.Gwern.net/doc/statistics/decision/1987-jonker.pdf) |
| SciPy: "modified Jonker-Volgenant algorithm with no initialization", after Crouse 2016 (paywalled, so read via this source). Transposes tall matrices, rejects NaN and −∞, treats +∞ as forbidden, reports infeasibility. BSD-3 | [SciPy](https://github.com/scipy/scipy/blob/main/scipy/optimize/rectangular_lsap/rectangular_lsap.cpp) |
| SciPy's sparse solver hangs on infeasible input in its two-pass initialisation, and supports only full matchings | [#17269](https://github.com/scipy/scipy/issues/17269), [#14041](https://github.com/scipy/scipy/issues/14041) |
| Jonker's code can loop forever on floats: "a tolerance not suited for the data" | [pyLAPJV](https://github.com/hrldcpr/pyLAPJV) |
| CSA-Q beat auction on all but one class, and SJV and DJV on large instances in every class. Old evidence, so a direction only | [Goldberg-Kennedy](https://homes.di.unimi.it/righini/Didattica/OttimizzazioneSuGrafo/MaterialeOG/1995%20Goldberg%20Kennedy%20-%20Cost%20scaling%20for%20assignment%20problem.pdf) |
| OR-tools ships Goldberg-Kennedy: integer costs times `1 + num_left_nodes`, overflow check at start, perfect only | [OR-tools](https://github.com/google/or-tools/blob/stable/ortools/graph/linear_assignment.h) |
| Auction is exact on integers with ε < 1/n; asymmetric problems need forward-reverse variants | [Bertsekas](https://faculty.engineering.asu.edu/bertsekas/wp-content/uploads/sites/129/2019/10/A-Forward-Reverse-Auction-Algorithm-for-Asymmetric-Assignment-Problems.pdf) |
| Auction and Goldberg-Kennedy perform equivalent steps. Auction won when balanced, Hungarian with one side of size log n. **Unverified:** the quality of their Hungarian code | [Alfaro et al.](https://arxiv.org/pdf/1810.03562) |
| `pathfinding::kuhn_munkres` is O(n³) but excludes `f64` | [Source](https://github.com/evenfurther/pathfinding/blob/main/src/kuhn_munkres.rs) |

**Unverified:** Dell'Amico and Toth's 2000 comparison of eight dense codes was
blocked, and no modern SAP against CSA comparison on sparse inputs was found.

*Inference:* the no-init form terminates by construction, as each row takes one
Dijkstra scanning each column at most once, with no tolerance in control flow.
Cardinality matching on finite edges first turns infeasibility into a Hall
violator instead of a hang. Add initialisation only if a benchmark asks.

## General cardinality

| Algorithm | Worst case | Practical standing | Difficulty |
|---|---|---|---|
| Edmonds, Gabow's labelling | O(n³) | Behind union-find, high variance | Medium |
| Edmonds with union-find | O(nm α) | Fastest in the most thorough study | Medium |
| Micali-Vazirani (MV) | O(√n m) | No modern evidence of a win | Very high |
| Gabow's 2017 alternative | O(√n m) | No implementation found (<https://arxiv.org/pdf/1703.03998>) | Very high |
| Cherry trees, Droschinsky et al. | **Unverified** | Paper blocked, results not read | Medium |

| Finding | Source |
|---|---|
| O(mn α) Edmonds with a DFS stopping test was fastest to 100,000 vertices: up to 50× over LEDA 2, 350× over Rothberg's Gabow code, 4× over Crocker's MV. The stopping test gave the largest gain. Crocker's code was Pascal, a confound | [Kececioglu-Pecqueur](https://www2.cs.arizona.edu/~kece/Research/papers/KP98.pdf) |
| MV: "all four previous peer-reviewed pen-and-paper proofs of its correctness had major mistakes"; the latest was accepted in 2024. Vazirani calls the 1980 pseudocode "complete and error-free" | [Abdulaziz-Mehlhorn](https://arxiv.org/pdf/2412.20878), [Vazirani](https://arxiv.org/pdf/2012.03582) |
| MV's RAM bound needs incremental-tree set merging; that blossoms give linear merging "remains unsubstantiated" | [Gabow](https://arxiv.org/pdf/1501.00212) |
| MV's phase count is the bottleneck, worst near average degree 3; greedy starts removed about 60% of phases. Relative measures, Python 2.7 | [Huang-Stein](https://drops.dagstuhl.de/entities/document/10.4230/LIPIcs.SEA.2017.10) |
| MV code is thin: `maxmatch_MV` has no licence, `AlexanderSoloviev/mv-matching` is MIT Python 2.7 | [maxmatch_MV](https://github.com/dkondor/maxmatch_MV) |
| Boost follows Tarjan's description, with greedy starts and a verifier giving the Edmonds-Gallai certificate | [Boost](https://github.com/boostorg/graph/blob/develop/include/boost/graph/max_cardinality_matching.hpp) |
| LEMON's `MaxMatching` has `greedyInit`, `matchingInit` (a warm start) and a status per vertex | [LEMON](https://github.com/hcorrada/lemon-mirror/blob/master/lemon/matching.h) |
| petgraph's `maximum_matching` is O(\|V\|³) | [docs.rs](https://docs.rs/petgraph/latest/petgraph/algo/matching/fn.maximum_matching.html) |
| X-Blossom reports up to 992× on 96 cores over sequential Boost and LEMON, with a recursion-free path table and no licence | [VLDB 2025](https://www.vldb.org/pvldb/vol18/p3339-fan.pdf) |

Does MV beat blossom in practice? The only direct evidence is the 1998 result,
where it lost by 4×. **Unverified** either way for one language on modern
hardware. *Inference:* not worth the risk in a first version.

## General weighted

Van Rantwijk's timeline: Edmonds O(n⁴), Gabow 1973 O(n³), Galil-Micali-Gabow
O(nm log n), Gabow 1990 O(nm + n² log n), of which he writes "I don't
understand this algorithm at all"
(<https://git.jorisvr.nl/joris/maximum-weight-matching/raw/branch/master/doc/Algorithm.md>).
Gabow's 2018 account takes 80 pages (<https://arxiv.org/pdf/1611.07541>).
**Unverified:** that no implementation exists; none was found.

| Implementation | Solves | Bound | Numbers | Licence |
|---|---|---|---|---|
| [NetworkX](https://github.com/networkx/networkx/blob/main/networkx/algorithms/matching.py) | Max-weight, `maxcardinality` | O(n³) | Int exact, float allowed | BSD-3 |
| [rustworkx-core](https://github.com/Qiskit/rustworkx/blob/main/rustworkx-core/src/max_weight_matching.rs) | Port of NetworkX | O(n³) | `i128` | Apache-2.0 |
| [Boost](https://github.com/boostorg/graph/pull/400) | Max-weight, van Rantwijk 2025 | O(V³) | Int scale 2, float | BSL-1.0 |
| [van Rantwijk](https://git.jorisvr.nl/joris/maximum-weight-matching) | Max-weight, Python and C++ | O(n(n+m) log n) | Int exact, float | MIT, docs CC BY-ND |
| [LEMON](https://github.com/hcorrada/lemon-mirror/blob/master/lemon/matching.h) | Max-weight and perfect | O(nm log n) | Int scale 4, float | BSL-1.0 |
| [LEDA](https://leda.uni-trier.de/leda/manual/mw_matching.html) | All, with checkers | O(nm log n) | Guaranteed for int only, scale 4 | Proprietary, **Unverified** |
| [Blossom V](https://pub.ista.ac.at/~vnk/papers/blossom5.pdf) | Min-cost perfect | Believed O(n³m) | Int, half-integral | Non-commercial |
| [Blossom VI](https://github.com/Paul566/blossom-vi) | Min-cost perfect | Not stated | Int, scale 4 | GPL-3.0 |
| [OR-tools](https://github.com/google/or-tools/blob/stable/ortools/graph/perfect_matching.h) | Min-cost perfect, work in progress | Not stated | Non-negative `int64` | Apache-2.0 |
| [JGraphT](https://github.com/jgrapht/jgrapht/blob/master/jgrapht-core/src/main/java/org/jgrapht/alg/matching/blossom/v5/KolmogorovWeightedPerfectMatching.java) | Perfect, plus reductions | Not stated | `double` with EPS | EPL-2.0 or LGPL-2.1+ |
| [PyMatching](https://github.com/oscarhiggott/PyMatching) | Decoding graphs only | Observed about n^1.32 | Even integers | Apache-2.0 |
| [fusion-blossom](https://github.com/yuewuo/fusion-blossom) | Decoding graphs, Rust | Not stated | Integers | MIT |

| Finding | Source |
|---|---|
| Blossom V beat Blossom IV and Mehlhorn-Schäfer: Delaunay n=160,000 at 3.02 s against 52.7 s and 21.3 s. Ideas: variable δ per tree, queues over an auxiliary tree graph, fractional starts, price-and-repair | [Kolmogorov](https://pub.ista.ac.at/~vnk/papers/blossom5.pdf) |
| Mehlhorn-Schäfer returned wrong results through 32-bit overflow of the matching cost | Same |
| Blossom VI runs a cardinality phase on the tight subgraph with cherry trees. lrb744710: 2.45 s against Blossom V's 120.27 s. Up to 2× slower on one family; Blossom V timed out at 500 s on sparse random families | [Arkhipov-Kolmogorov](https://arxiv.org/pdf/2604.20351) |
| Van Rantwijk: "For serious use cases, LEMON may be a better choice". For Boost he judged the code for O(VE log V) disproportionate | [Boost PR](https://github.com/boostorg/graph/pull/400) |
| Sparse blossom solves embedded matching on the detector graph, with integer event times | [Higgott-Gidney](https://arxiv.org/pdf/2303.15933) |
| Duan-Pettie (1−ε) runs in O(m ε⁻¹ log ε⁻¹). From the abstract, as the PDF timed out; no implementation found | [JACM 2014](https://www.eecs.umich.edu/~pettie/papers/ApproxMWM-JACM.pdf) |

*Inference:* sparse blossom and fusion-blossom do not solve arbitrary sparse
matching, so they are design references, not substitutes. **Unverified:** how
far the O(n³) form falls behind at n = 10⁵, as no benchmark uses shared inputs.

## Integer and float duals

With integer weights, vertex duals are multiples of ½ and blossom duals are
integers, so store 2u. All S-vertex duals share parity, so slack between two
S-vertices stays even (van Rantwijk, above). NetworkX asserts this before
`d = kslack // 2`.

NetworkX, rustworkx, van Rantwijk and Boost scale by 2 and start with equal
duals. LEMON, LEDA and Blossom VI scale by 4 and use fractional starts. Blossom
V stays half-integral by design. OR-tools has a TODO: "might need to scale by 4".

*Inference:* 2 suffices when all duals start equal and one δ serves all trees.
Fractional starts or per-tree δ break the common parity and need 4.

Van Rantwijk's ranges, in units of u: duals to maxweight, slack to
2·maxweight, modified slack to 3·maxweight. *Inference:* doubled values stay
near 6·maxweight, so |w| up to about 2⁵⁹ fits `i64`. Derive the
`maxcardinality` range separately before fixing a limit.

Floats give a valid matching that may be suboptimal. Van Rantwijk: "I don't
know how to properly analyze the floating point accuracy". NetworkX verifies
optimality only for integers (<https://github.com/networkx/networkx/pull/8685>).

### What this means for `Cost`

`Cost` has `plus`, `minus`, `ZERO`, `INFINITY` and `PartialOrd`
(`crates/campion-core/src/cost.rs`). This subsection is all *inference*.

| Algorithm | Fits today? | Issue |
|---|---|---|
| SAP assignment | Yes | Forbidden stays infinite, potentials stay finite |
| CSA or auction | No | Needs integer scaling by about n |
| Weighted blossom | No | Needs exact halving of even values, no saturation |

- `i64` saturation is the main hazard. A finite sum at the top of the range
  becomes infinity, which silently turns a dual into "forbidden".
- So check input range on entry, as OR-tools does, or compute wider. SAP
  potentials can reach about n·max|c|, so this applies there too.
- Halving needs a new method, such as a sub-trait with `half` on even values.
- `minus` panics on an infinite subtrahend, so potentials must stay finite.
- Total weight can reach n/2·max and `Solution` refuses infinity, so an
  overflowing total needs an explicit status.

## Known bugs and subtleties

| Where | What went wrong | Lesson |
|---|---|---|
| [Boost, old code](https://github.com/boostorg/graph/issues/399) | Over 50% failure on random 1000-vertex, 10000-edge graphs; stack overflow on unit weights (#199); hang depending on edge order (#223) | Test large random graphs, constant weights and permuted edges |
| [rustworkx #1545](https://github.com/Qiskit/rustworkx/issues/1545) | Nondeterminism from hash order | No hash-order dependence |
| [van Rantwijk](https://git.jorisvr.nl/joris/maximum-weight-matching/raw/branch/master/doc/Algorithm.md) | Recursion depth O(n) in nested blossoms | Use explicit stacks |
| [Blossom V README](https://git.kent-dobias.com/research/rbmp/code/plain/blossom5-v2.05.src/README.TXT) | Undefined without a perfect matching | Return a status |
| [NetworkX tests](https://github.com/networkx/networkx/blob/main/networkx/algorithms/tests/test_matching.py) | Named hard shapes: `test_s_blossom`, `test_nested_s_blossom*`, `test_nasty_blossom*` | Port them as fixtures, with negative weights and self-loops |
| [Gent et al. errata](https://www-users.york.ac.uk/peter.nightingale/alldiff-journal-errata.pdf) | Published SCC pseudocode would prune wrongly | Test filtering against brute force |

## Certificates

| Problem | Certificate | Check (*inference*) | Source |
|---|---|---|---|
| Bipartite maximum | König cover of size \|M\| | O(m) | [NetworkX](https://github.com/networkx/networkx/blob/main/networkx/algorithms/bipartite/matching.py) |
| Bipartite, not perfect | Hall violator, \|N(S)\| < \|S\| | Degrees of S | [McIlree](https://theses.gla.ac.uk/86049/2/2026McIlreePhD.pdf) |
| Bipartite structure | Dulmage-Mendelsohn coarse, fine by SCC | O(n+m) | [Pothen-Fan](https://www.cs.purdue.edu/homes/apothen/Papers/BTF.pdf) |
| General maximum | Tutte-Berge set or odd-set cover | O(n+m) | [Boost](https://github.com/boostorg/graph/blob/develop/include/boost/graph/max_cardinality_matching.hpp), [LEDA](https://arxiv.org/pdf/1907.04065) |
| General structure | Gallai-Edmonds status | O(n+m) | [LEMON](https://github.com/hcorrada/lemon-mirror/blob/master/lemon/matching.h) |
| Assignment | Potentials, reduced cost ≥ 0, tight on M | O(m) or O(n²) | SciPy computes but does not return them |
| General weighted | Vertex duals, laminar odd sets with duals | O(m·depth), O(n+m) with LCA | [LEDA](https://leda.uni-trier.de/leda/manual/mw_matching.html), NetworkX `verifyOptimum` |

The cardinality checker has been verified in Isabelle
(<https://isa-afp.org/browser_info/current/AFP/Max-Card-Matching/outline.pdf>).
Van Rantwijk calls the weighted check "simpler and faster than the matching
algorithm". Maximum-weight mode adds y ≥ 0, y = 0 on unmatched vertices and
full blossoms where z > 0. Certificates need exact arithmetic; JGraphT's
`getError` suits `f64`, as a measured gap and not a proof.

VeriPB is plausible and cheap here. Alldifferent via Hall sets already has proof
logging (<https://ojs.aaai.org/index.php/AAAI/article/view/5507>, PDF blocked;
McIlree above). *Inference:* a blossom inequality is one Chvátal-Gomory step:
sum degree constraints over odd S, add x ≥ 0 on the boundary, divide by 2. A
laminar dual is therefore a short proof. The dual check is simpler, so VeriPB
pays only when matching sits inside a larger proof.

## Incremental and embedded use

| Topic | Finding | Source |
|---|---|---|
| Alldifferent | Régin: a maximum matching, then SCCs on the residual graph | [Régin 1994](https://www.dcs.gla.ac.uk/~pat/cpM/papers/allDiff/ReginAAAI-1994.pdf) |
| Repair | k lost edges cost O(√k r d). A matching is "backtrack stable", so it need not be restored; the incremental gain was under 40% | [Gent et al.](https://www-users.york.ac.uk/peter.nightingale/gac-alldifferent.pdf) |
| Weighted filtering | Uses duals, and one dual suffices for plain alldifferent, so potentials are useful output | [Claus et al.](https://www.arxiv.org/abs/2207.10325) |
| Dynamic assignment | Dynamic Hungarian repairs in O(n²) per stage. *Inference:* with SAP, a row change is one unassignment and one Dijkstra | [CMU report](https://www.ri.cmu.edu/publications/the-dynamic-hungarian-algorithm-for-the-assignment-problem-with-changing-costs) |
| Warm start | LEMON has `matchingInit`, Blossom V price-and-repair, OR-tools a TODO | Above |
| b-matching | Gabow gives O(min{b(V), n log n}(m + n log n)); Müller-Hannemann and Schwartz implement Pulleyblank's algorithm. **Unverified:** gadget reductions in practice | [Gabow](https://arxiv.org/pdf/1611.07541), [TU Berlin](https://depositonce.tu-berlin.de/items/7eaa700a-5094-4c3b-9367-3a2e93ae6303/full) |
| Capacitated bipartite | A flow problem, so see the flows notes | [flows-and-cuts.md](flows-and-cuts.md) |

Stable matching does not belong in `campion-graph`. Gale-Shapley runs over
preference lists, not a graph with `Cost`
(<https://en.wikipedia.org/wiki/Stable_matching_problem>). It would be its own
family crate, if a consumer appears.

## Test oracles and licences

| Oracle | Use | Terms |
|---|---|---|
| Brute force to n of about 12, certificates in property tests | Tier 1, all algorithms | Own code |
| SciPy | Tier 2, cardinality and assignment | BSD-3 |
| NetworkX, rustworkx | Tier 2, fixtures | BSD-3, Apache-2.0, reusable with attribution |
| LEMON | Tier 2, strongest permissive weighted oracle | BSL-1.0, reusable with attribution |
| Van Rantwijk's repository | Reference and test graphs | MIT code; CC BY-ND docs, so do not copy text |
| CP-SAT or a MIP | Tier 2, independent of blossom logic | Subprocess |
| Blossom V | Opt-in, downloaded by the user, as fusion-blossom handles it | Comparison only, never vendored |
| Blossom VI | Comparison | GPL-3.0, no derived code |

- Blossom V's README: "evaluation and non-commercial research purposes only.
  Commercial use is prohibited. Public redistribution of the code or its
  derivatives is prohibited" (linked above). *Inference:* work from the paper.
- LEMON's site refused connections, so claims come from the mirror.
- Generators: DIMACS `hardcard.f`, `t.f`, `tt.f`
  (<http://archive.dimacs.rutgers.edu/pub/netflow/>). Weighted general needs at
  least random graphs at n ≥ 1000, constant weights and permuted edge order.

## Recommended tiering

First set, in order:

| # | Item | Reason |
|---|---|---|
| 0 | Matching and certificate checkers, minimum-degree start | Everything else is tested against these |
| 1 | HKDW with König cover, Hall violator, coarse Dulmage-Mendelsohn | Best simple bipartite choice, and vallmo's base |
| 2 | Single-source repair from an existing matching | Same DFS, and alldifferent needs it |
| 3 | SAP assignment: dense, sparse, rectangular, forbidden pairs, potentials returned | Fits `Cost` now, and is a warm-up for duals |
| 4 | Edmonds O(nm α), implicit blossoms, stopping test, warm start, Gallai-Edmonds | Blossom bookkeeping without duals, and gives infeasibility witnesses |
| 5 | Weighted blossom, Galil O(n³), `maxcardinality`, min-weight perfect wrapper, dual certificate | The requested goal, in the form with several readable references |

Later, then deliberately excluded:

| Tier | Item | Reason |
|---|---|---|
| Later | O(nm log n) concatenable-queue blossom | Only when a benchmark needs it; van Rantwijk's MIT code shows the way |
| Later | Fine Dulmage-Mendelsohn, residual SCC helper | When vallmo asks |
| Later | One of CSA or auction | Large sparse integer assignment; they are equivalent, so never both |
| Later | Push-relabel, PF+, serial MS-BFS | Experimental comparison on recorded benchmarks |
| Later | Variable-δ and cherry-blossom methods | Experimental, from papers only, if O(nm log n) is not enough |
| Later | Greedy ½-approximations, general b-matching, incremental weighted general | When a consumer appears |
| Excluded | Micali-Vazirani by default | Hard, troubled proofs, no evidence of winning |
| Excluded | Gabow O(n(m + n log n)), Gabow-Tarjan, Duan-Pettie | No implementation found, no consumer |
| Excluded | Algebraic matching | No practical case; not researched further |
| Excluded | Parallel algorithms | Conflict with determinism, no consumer |
| Excluded | Sparse blossom as such | Solves decoding, not general matching |
| Excluded | Online, streaming, hypergraph | Outside the stated need |
| Excluded | Stable matching | Not a graph or `Cost` problem |

## What this needs from the graph representation

| Need (*inference*) | Reason |
|---|---|
| Immutable CSR with stable edge ids | Every algorithm scans adjacency and never edits it |
| Undirected edges stored once, with half-edge ids: `edge = h / 2`, `rev(h) = h ^ 1` | The `2*edge` trick from NetworkX and rustworkx; a mate as a half-edge survives parallel edges and gives both ends |
| External weights, as slices indexed by edge id | One graph serves many cost vectors |
| Parallel edges allowed, self-loops ignored | Half-edge mates need no deduplication; fix the policy at construction (SciPy's stack bug) |
| Separate bipartite type: `n_left`, `n_right`, own index spaces, CSR from the left, optional transpose | MDM and push-relabel need both directions, search needs one |
| Checked 2-colouring into the bipartite type | Moves a general graph to the faster algorithms |
| Dense row-major matrix for assignment, `Cost::INFINITY` for forbidden pairs | SAP's dense case; the sparse case uses bipartite CSR |
| Implicit contraction: blossoms never mutate the graph | Union-find base for cardinality; blossom tree with ids n to 2n, cycles and duals for weighted |
| Reusable O(n+m) workspaces, `u32` ids, no recursion | Embedding rules, and blossom nesting depth is O(n) |
| Filtered view or small adjacency trait | vallmo changes domains constantly and cannot rebuild CSR per propagation |
| Deterministic order, ties by index | Results must not depend on hashing; benchmarks and tests must shuffle input, given permutation sensitivity |

## Open decisions

1. **Stop at O(n³)?** Recommended: yes, until a benchmark says otherwise.
2. **`Cost` for blossom.** A sub-trait with exact `half`, or integer-only with
   `f64` scaled at the boundary? The second sits badly with ADR 0012.
3. **Overflow.** Range-check with a status, or `i128` internally?
4. **Licence rules.** May permissive code be ported with attribution, or must
   it be rederived? Is Blossom V allowed as an opt-in oracle?
5. **The vallmo boundary.** Which view API, and does Régin's helper live here?
6. **Infeasible perfect matching.** An outcome with a witness, or an error?
7. **Maturity gates.** `campion-graph` has no runner adapter, yet preview status
   asks for CLI reach. How does a foundation crate qualify?
8. **Optional experiments.** Do MV, a VeriPB `proof` feature or a stable
   matching family enter the plan at all?
