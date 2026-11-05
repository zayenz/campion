# Spanning structures and basic connectivity

Read this when you choose or implement spanning-tree, arborescence, union-find
or basic connectivity algorithms in `campion-graph`.

Provenance: sources fetched 2026-11-04. A linked claim is what that source says.
**Inference** marks my own reasoning. **Unverified** marks claims I could not
check against the source's text; the last section lists them.

Notation: n vertices, m edges, α the inverse Ackermann function, `Cost` the core
trait of [ADR 0012](../../../docs/adr/0012-generic-costs-exact-integers-first.md).

## Main findings

- Kruskal, Filter-Kruskal and Prim cover practice. The linear-time algorithms
  are not competitive on general inputs; their only reported wins are on
  structured inputs, in one unreviewed report.
- MST needs only a total order on costs. Arborescence needs subtraction, which
  `Cost::minus` provides, as long as the subtrahend is finite.
- Input form decides the ranking as much as the algorithm does. Building an
  adjacency array can take ten times longer than the MST itself.
- A total order of (cost, edge id) makes the MST unique, so every algorithm
  returns the same edge set. That gives determinism and strong tests together.
- Solvers need an MST under mandatory and forbidden edges or changing weights
  far more than they need a dynamic MST.

## Undirected MST

| Algorithm | Bound | Practical standing |
|---|---|---|
| Kruskal | O(m log m); O(mα) if pre-sorted ([Fages, Lorca](https://arxiv.org/pdf/1206.3437)) | Good for very sparse graphs. Offered by [Boost](https://www.boost.org/doc/libs/1_86_0/libs/graph/doc/kruskal_min_spanning_tree.html), [petgraph](https://docs.rs/petgraph/latest/src/petgraph/algo/min_spanning_tree.rs.html), [rustworkx](https://www.rustworkx.org/apiref/rustworkx.minimum_spanning_edges.html) |
| Filter-Kruskal | Expected O(m + n log n log(m/n)), random weights ([Osipov et al.](https://ae.iti.kit.edu/documents/teaching/algorithm-engineering/ss22/fkruskal.pdf)) | Good at all densities from an edge list; its authors' preferred choice |
| Prim (Jarník) | O(m log n) binary heap, O(m + n log n) Fibonacci ([Erickson](https://jeffe.cs.illinois.edu/teaching/algorithms/book/07-mst.pdf)); **Inference:** O(n²) with a plain array | Best on dense and small graphs when an adjacency array exists |
| Borůvka | O(m log n) ([Erickson](https://jeffe.cs.illinois.edu/teaching/algorithms/book/07-mst.pdf)) | Usually slowest sequentially; the base of parallel MST work |
| I-Max-Filter | Expected O(n log n + m) ([Katriel et al.](https://ae.iti.kit.edu/documents/people/sanders/papers/filter.pdf)) | Wins on dense, adversarial inputs |
| Karger-Klein-Tarjan | Expected O(m) ([paper](https://www.cs.princeton.edu/courses/archive/fall09/cos521/Handouts/randomized.pdf)) | Theoretical; large constants, see below |
| Chazelle | O(mα(m,n)), comparison-based, soft heaps ([paper](https://www.cs.princeton.edu/courses/archive/fall05/cos528/handouts/A%20Minimum%20Spanning.pdf)) | Theoretical; I found no measured implementation |
| Pettie-Ramachandran | O(T*(m,n)), optimal with T* unknown ([paper](https://www.cs.princeton.edu/courses/archive/fall05/cos528/handouts/An%20Optimal%20Minimum.pdf)) | Theoretical; far slower than Prim |

### Measured evidence

| Study | Result |
|---|---|
| [Osipov, Sanders, Singler 2009](https://ae.iti.kit.edu/documents/teaching/algorithm-engineering/ss22/fkruskal.pdf) | At n = 2¹⁶, Kruskal is good to about 8n edges and Prim above that. Filter-Kruskal is uniformly good, losing to Prim only when rather dense, and is the clear winner on 8 cores. At n = 1024 pairing-heap Prim is best; at n = 2²² Filter-Kruskal is. On graphs forcing a decrease-key per edge, filtering fails and both are somewhat worse than Kruskal. Filter-Kruskal+ is always slightly slower. Building an adjacency array can take ten times the MST |
| [Katriel, Sanders, Träff 2003](https://ae.iti.kit.edu/documents/people/sanders/papers/filter.pdf) | I-Max-Filter is up to 2.46 times faster than Prim at n = 10,000 and 3.35 times on dense worst cases, but Prim wins on uniform random graphs on a Pentium 4. The authors claim space, simple input and worst-case behaviour, not average time |
| [Moret, Shapiro 1991](https://infoscience.epfl.ch/record/165150/) | Prim with pairing or binary heaps preferred over Fibonacci and relaxed heaps. **Unverified**: abstract level |
| [JGraphT 2019](https://arxiv.org/pdf/1904.08355) | Prim (Fibonacci heap) is 2 to 3 times faster than Kruskal and Borůvka on Barabási-Albert, G(n,p) and US roads; Kruskal is about 3.8 times faster on R-MAT |
| [Andersen 2008](https://cs.au.dk/~gerth/advising/thesis/claus-andersen.pdf) | Pettie-Ramachandran, without decision trees or soft heaps, is generally slowest and Prim generally fastest: no benefit on practical instances |
| [Thiesen 2026](https://github.com/FranciscoThiesen/karger-klein-tarjan/blob/master/docs/kkt-report/REPORT.md) (unreviewed, one machine) | KKT leads Kruskal, Prim and Borůvka on 21 of 52 structured cases, but repeating its own compacting Borůvka step beats it in 18 of 20. In the [large study](https://github.com/FranciscoThiesen/karger-klein-tarjan/blob/master/benchmark/results/crossover-2026-10-13/README.md), on three selected inputs with m = 16n, it takes 4.33 to 5.21 times Kruskal's time and beats Prim. Timings include conversion from tuples, which penalises Prim |
| [Sanders, Schimek 2023](https://arxiv.org/abs/2302.12199); [MASTIFF 2022](https://blogs.qub.ac.uk/DIPSA/wp-content/uploads/sites/14/2023/02/MASTIFF-Authors-Copy.pdf) | Borůvka variants scale to at least 65,536 cores. Contraction took 56 to 81% of Borůvka's time; avoiding it gave 3.4 to 5.9 times over earlier work on up to 128 cores |
| [Larkin, Sen, Tarjan 2014](https://arxiv.org/pdf/1403.0252); [Chen et al. 2007](https://cs.utexas.edu/ftp/techreports/tr07-54.pdf) | L1 misses track wall-clock time and heap folklore is sometimes wrong. For Dijkstra, a queue without decrease-key is better in most cases (**Unverified** beyond a summary). Neither measures Prim |

**Inference:** JGraphT and Osipov et al. disagree on sparse graphs, so Campion
must measure its own rankings. For Prim, start with an implicit 4-ary heap and
compare no decrease-key (O(m) space) with a position array (O(n) space).

### What each algorithm needs

| Algorithm | Graph needs | Workspace | Incremental use |
|---|---|---|---|
| Kruskal | Edge list; a sorted permutation helps | Permutation (m), union-find (n) | Reuse the sort ([OR-Tools](https://github.com/google/or-tools/blob/stable/ortools/graph/minimum_spanning_tree.h) has a sorted-arcs entry point for this); pre-add mandatory edges, skip forbidden ones ([de Uña et al.](https://people.eng.unimelb.edu.au/schachte/papers/cpaior2016.pdf)) |
| Filter-Kruskal | Edge list only | As Kruskal, partitioned in place; a seeded local generator for pivots | **Inference:** none; no sort is retained |
| Prim | Adjacency with edge ids, or a dense cost matrix or function | Heap, visited, best edge | Weights can change with no sort, so it suits Held-Karp ([Fages, Lorca](https://arxiv.org/pdf/1206.3437)) |
| Borůvka | Edge list; contraction optional | Union-find or labels, best edge per component | None |
| I-Max-Filter | Edge sampling and iteration, each edge stored once ([paper](https://ae.iti.kit.edu/documents/people/sanders/papers/filter.pdf)) | Sample, O(n log n) prefix and suffix tables | Its table answers heaviest-edge queries |

All of these need comparison only; Chazelle's also makes no numeric assumption.
**Inference:** the MST is unchanged by any strictly increasing map of costs, so
negative costs are harmless and float rounding cannot change the tree. Only the
reported total needs addition: sum it in edge-id order so `f64` repeats, and
report overflow as an error in the total.

## Forests, ties and determinism

| Topic | Observed | Inference |
|---|---|---|
| Disconnected input | [petgraph](https://docs.rs/petgraph/latest/src/petgraph/algo/min_spanning_tree.rs.html), [rustworkx](https://www.rustworkx.org/apiref/rustworkx.minimum_spanning_edges.html), [SciPy](https://docs.scipy.org/doc/scipy/reference/generated/scipy.sparse.csgraph.minimum_spanning_tree.html), [igraph](https://igraph.org/c/doc/igraph-Structural.html) and OR-Tools' Kruskal return a forest; OR-Tools' Prim assumes connected input | Return the forest and component count c; restart Prim per component. Disconnection is not an error |
| Ties | Numbering edges and breaking ties by number makes the MST unique ([KKT](https://www.cs.princeton.edu/courses/archive/fall09/cos521/Handouts/randomized.pdf)); the rule must be consistent ([Erickson](https://jeffe.cs.illinois.edu/teaching/algorithms/book/07-mst.pdf)). SciPy says output may vary by version; NetworkX's [iterator](https://networkx.org/documentation/stable/reference/algorithms/generated/networkx.algorithms.tree.mst.SpanningTreeIterator.html) breaks ties arbitrarily | Compare (cost, edge id) everywhere. All algorithms then return one edge set whatever the pivots or thread order, and Borůvka cannot form a tie cycle |
| Floats | `total_cmp` is total but orders −0.0 before +0.0 and places NaN by sign ([Rust](https://doc.rust-lang.org/std/primitive.f64.html)). [NetworkX](https://github.com/networkx/networkx/blob/main/networkx/algorithms/tree/mst.py) and rustworkx raise on NaN by default | Reject NaN when costs are supplied, then use `total_cmp` |
| Encoding | SciPy treats zero as "no edge" and rounds dense entries below 1e-8 to zero | Do not copy this; absence must be explicit |

## MST certificates and verification

The tree is its own certificate. T is a minimum spanning forest exactly when it
is a maximal forest and every non-tree edge is at least as heavy as the heaviest
edge on its tree path; the cut form is equivalent
([Ahuja et al.](https://mauricio.resende.info/hao/abs/8_6.html)).

| Check | Bound | Notes |
|---|---|---|
| Path walk per non-tree edge | O(nm) | **Inference:** oracle-grade: tiny and independent |
| Sweep (below) | O(m log m) | **Inference:** the recommended production checker |
| Komlós; Dixon, Rauch, Tarjan | Linear comparisons with nonlinear overhead ([King](https://www.cs.princeton.edu/courses/archive/fall09/cos521/Handouts/simplerminimum.pdf)); O(m) | The second also gives [sensitivity](https://www.cs.princeton.edu/research/techreps/812) |
| King | O(m), unit-cost RAM | Full branching tree and table lookups ([paper](https://www.cs.princeton.edu/courses/archive/fall09/cos521/Handouts/simplerminimum.pdf)). Thiesen's verifier first had [superlinear defects](https://github.com/FranciscoThiesen/karger-klein-tarjan/blob/master/docs/kkt-report/REPORT.md) in this machinery |
| Hagerup 2009; Williamson, Subramani | O(m); O(m + nK), K distinct weights | The second [beat](https://ideas.repec.org/a/spr/coopap/v61y2015i1p189-204.html) the first, called among the more practical, when K ≤ 24. **Unverified**: Hagerup not read |
| Dual witness | From T alone | The n − 1 partitions from sorted tree edges, y as successive weight differences, for non-negative weights ([McConnell et al.](https://www.mpi-inf.mpg.de/~mehlhorn/ftp/CertifyingAlgorithms.pdf)) |

**Inference: the sweep check.** Sort edges by cost. For each group of equal cost,
union its tree edges, then require each non-tree edge in the group to have both
endpoints in one component. Also check T is acyclic. This compares only and
needs no LCA or path-maximum structure, and a linear verifier saves little after
an O(m log m) run.

**Sensitivity** says how far an edge's cost can move before T changes. Bounds:
O(mα) by Tarjan, O(m log α) by [Pettie](https://arxiv.org/pdf/1407.1910).
**Inference:** returning edge ids needs comparison only; margins need subtraction.

**Oracle (Inference).** On small graphs, enumerate edge subsets of size n − c.
Compare exact edge sets across algorithms, and include all-equal and negative
costs, parallel edges, self-loops, isolated vertices and long paths.

## Directed: minimum spanning arborescence

| Variant | Bound | Standing ([Böther et al.](https://arxiv.org/pdf/2208.02590)) |
|---|---|---|
| Chu-Liu/Edmonds | O(nm) | Slower and heavier than Tarjan ([Espada et al.](https://arxiv.org/pdf/2311.03262)) |
| Tarjan, adjacency matrix | O(n²) | Best on dense graphs (50 untied wins) |
| Tarjan, binary heaps merged smaller-into-larger | O(m log² n) | Most untied wins (229); beats the others on most real networks |
| Tarjan, skew heap in a pool | O(m log n) | 76 untied wins, on instances of average degree below 10 |
| Gabow-Galil-Spencer-Tarjan (GGST) | O(n log n + m) ([abstract](https://bibbase.org/network/publication/gabow-galil-spencer-tarjan-efficientalgorithmsforfindingminimumspanningtreesinundirectedanddirectedgraphs-1986)) | 177 untied wins, all but three on generated GIRGs; first implemented in 2022 |

Observed in [Böther et al.](https://arxiv.org/pdf/2208.02590) (code:
[arbok](https://github.com/chistopher/arbok)):

- Logarithmic differences are mostly irrelevant in practice, and real networks
  are far easier than worst cases. O(n²) library solvers time out on hard ones.
- Pointer-based heaps scaled worst with density; a preallocated pool did not.
- Tarjan's published reconstruction is wrong; use Camerini et al.'s forest.
- Contraction leaves the graph alone: a DSU maps endpoints at each lookup, and a
  second DSU over weak components detects cycles.
- Rooted, multi-root and optimum-branching forms are linear-time equivalent.

**Needs and `Cost`.** In-edges grouped by head, stable edge ids, no mutation.
Subtraction is essential: entering edges are reduced by the cheapest
in-edge or a per-set offset. Unlike MST, the result depends on magnitudes.
**Inference:**

- With non-negative integers, reduced costs stay in [0, max cost], so `i64`
  intermediates cannot overflow. Negative inputs can be normalised by adding a
  constant to a vertex's in-edges, but extreme `i64` differences can overflow.
- With `f64`, rebasing keys rounds, so near-ties can resolve either way. The
  output is still an arborescence, but optimality is approximate: recompute the
  cost from original edges and check the dual with a tolerance.
- Infinite costs must not enter, as ∞ − ∞ is undefined. Treat them as absent.

**Dual certificate.** For non-negative costs, the Bock-Fulkerson theorem says the
minimum cost equals the maximum total y over vertex sets avoiding the root, with
y ≥ 0 and each arc's entered sets summing to at most its cost. An optimal y exists
on a laminar family, integral for integer costs
([Frank, Horváth](https://arxiv.org/pdf/2608.02496),
[Fulkerson](https://link.springer.com/article/10.1007/BF01580218)). LEMON exposes
a dual so optimality can be checked
([docs](https://lemon.cs.elte.hu/pub/doc/1.3.1/a00264.html)); **Unverified**: search summary only.

**Inference:** the contraction forest is the laminar family, each vertex or cycle
carrying its reduction as y. A checker confirms T is an arborescence, every arc
is within cost and Σy = cost(T). Negative costs need y free on singletons. The
infeasibility witness is the set of vertices the root cannot reach.

**Filtering.** O(n²) filtering exists, and GGST lacks the reduced costs it needs
([Fages, Lorca](https://arxiv.org/pdf/1206.3437);
[Houndji et al.](https://rd.springer.com/chapter/10.1007/978-3-319-59776-8_15)).
**Inference:** a vallmo bound favours Tarjan-style code that keeps the dual.

**Oracle (Inference).** Enumerate one in-edge per non-root vertex, keep acyclic
choices, take the cheapest, then run the dual checker.

## Neighbouring problems

| Problem | Known | Assessment |
|---|---|---|
| k-best spanning trees | Gabow's [exchange method](https://epubs.siam.org/doi/10.1137/0206011); [Eppstein](https://ics.uci.edu/~eppstein/pubs/p-kmst.html) first reduces to O(k) edges; NetworkX [partitions](https://networkx.org/documentation/stable/reference/algorithms/generated/networkx.algorithms.tree.mst.SpanningTreeIterator.html) into included, excluded and open edges with a modified Kruskal | **Inference:** take the partition scheme, as it reuses masked Kruskal. Needs addition. Oracle: enumerate all trees, compare cost sequences |
| k-best arborescences | Camerini et al., O(KN²); [Zmigrod et al.](https://arxiv.org/pdf/2106.00780) simplify it and add a root constraint | Same partition idea over arborescence |
| Degree at one vertex | GGST [extends](https://bibbase.org/network/publication/gabow-galil-spencer-tarjan-efficientalgorithmsforfindingminimumspanningtreesinundirectedanddirectedgraphs-1986) to it; exactly q red edges costs [O(n log n) more](https://collaborate.princeton.edu/en/publications/efficient-algorithms-for-a-family-of-matroid-intersection-problem/). Parsers report root violations up to [24%](https://aclanthology.org/2020.emnlp-main.390) | Polynomial and small; later |
| Degree at all vertices | Bound 2 is Hamiltonian path, so NP-hard. [Singh, Lau](https://cs.uwaterloo.ca/~lapchi/papers/mbdst.pdf) reach optimal cost with excess at most one, by LP rounding | Not a foundation algorithm |
| 1-tree | MST of G − v plus the two cheapest edges at v ([McConnell et al.](https://www.mpi-inf.mpg.de/~mehlhorn/ftp/CertifyingAlgorithms.pdf)) | **Inference:** needs only a vertex mask |
| Steiner tree | Erickson-Monma-Veinott O(3ᵗn + 2ᵗ(n log n + m)) for t terminals; a [pruned version](https://ojs.aaai.org/index.php/AAAI/article/view/3965) won PACE 2018's few-terminals track. [SCIP-Jack](https://www.zib.de/news/gold-silver-bronze-scip-jack-pace-competition) placed in all three. Best factor [ln 4 + ε ≈ 1.39](https://eprints.whiterose.ac.uk/200962/1/LIPIcs-STACS-2018-26.pdf). [Mehlhorn's](https://www.research.ibm.com/publications/a-faster-approximation-algorithm-for-the-steiner-problem-in-graphs) method uses shortest paths and an MST; **Unverified**: its bound | **Inference:** NP-hard, additive, with its own formats. Under "one crate per problem class" it is a family crate using `campion-graph` |

### Dynamic and incremental

| Structure | Bound | Measured ([Hanauer et al.](https://arxiv.org/pdf/2102.11169) unless linked) |
|---|---|---|
| [Holm, de Lichtenberg, Thorup](https://www.cs.princeton.edu/courses/archive/fall09/cos521/Handouts/polylogarithmic.pdf) | O(log² n) connectivity, O(log⁴ n) MSF, amortised | Simple algorithms beat it on random and worst-case inputs; it wins on k-clique inputs |
| Best known | O(log n (log log n)²) expected connectivity, O(log⁴ n / log log n) MSF; lower bound Ω(log n) | None found |
| Partially dynamic Kruskal adaptation | Not stated | Fastest on random inputs in Amato et al. |
| [Eppstein](https://ics.uci.edu/~eppstein/pubs/c-wads.html), offline weight changes | O(log n) average per update | None found |
| [ATree](https://arxiv.org/pdf/2311.03262), dynamic arborescence | O(n) space | About twice as fast as recomputing on deletion, at least twice on insertion |
| Link-cut (ST) trees | Logarithmic | Best overall of the dynamic trees ([Tarjan, Werneck](https://www.microsoft.com/en-us/research/publication/dynamic-trees-in-practice/)); a newer structure wins on unrooted forests ([Berendsohn](https://arxiv.org/pdf/2310.18036)) |

**Inference:** insert-only MSF is one path-maximum query, plus a link and a cut,
per edge on a link-cut tree; I found no primary source stating this. Fully
dynamic structures are large, lose on ordinary inputs and have no consumer.

### What propagators actually use

| Constraint | Technique |
|---|---|
| Weighted spanning tree | Masked Kruskal gives the bound, with supports and substitutes for filtering, at O(\|E\|(\|N\| + log \|E\|)) per call, using a rerooted union-find that recovers paths. On their degree-constrained benchmark, the version with explanations was 95.1% faster than no propagator ([de Uña et al.](https://people.eng.unimelb.edu.au/schachte/papers/cpaior2016.pdf)) |
| Same, incremental | [Régin 2008](https://dblp.uni-trier.de/rec/conf/cpaior/Regin08.html), reported as O(αm) by [Fages, Lorca](https://arxiv.org/pdf/1206.3437); **Unverified** in Régin's text. [Dooms, Katriel](https://research.dial.uclouvain.be/entities/publication/0d8b8cc9-cc96-43b0-823a-97b3c216f625) prune with King's algorithm |
| Weighted circuit | [Benchimol et al.](https://hal.archives-ouvertes.fr/hal-01099501): Held-Karp 1-trees. Costs change per iteration, so Prim is preferred, and to Fages and Lorca's knowledge neither algorithm applies incrementally |
| Unweighted tree | GAC in O(n + m) through [dominators](https://sambuz.com/doc/revisiting-the-tree-constraint-ppt-presentation-1088092): a different problem, for the catalogue track |

**Inference:** the useful "incremental" API is a warm workspace (retained sort,
masks, reweighting) plus sensitivity output. Tree repair is not needed yet.

### Union-find variants

| Variant | Bound | Notes |
|---|---|---|
| Rank with compression or halving | Near-constant amortised ([Osipov et al.](https://ae.iti.kit.edu/documents/teaching/algorithm-engineering/ss22/fkruskal.pdf)) | Baseline; test parents for equality before a full find |
| Rem's splicing | Worse worst case | Fastest in [Patwary et al.](https://www.sciweavers.org/node/60641), by small amounts per [Tarjan's slides](https://users-cs.au.dk/gerth/madalgo/old-madalgo.au.dk/img/SS2013/Course%20material/H-DisjointSetUnionWithRandomizedLinkingMS_Tarjan.pdf) |
| Rollback: rank, no compression | O(log n) find, O(1) undo | **Inference:** a stack of (child, old rank); simplest fit for a trail |
| Deunion | O(log n / log log n) amortised, tight for separable pointer algorithms ([Westbrook, Tarjan](https://www.cs.princeton.edu/research/techreps/631)) | Too intricate for the gain |
| Undo log with compression | Log grows with finds | [ena](https://github.com/rust-lang/ena/blob/master/src/unify/mod.rs) (rustc) compresses and [logs each write](https://github.com/rust-lang/ena/blob/master/src/snapshot_vec.rs) in a snapshot |
| Persistent | Close to imperative under limited backtracking ([Conchon, Filliâtre](https://usr.lmf.cnrs.fr/~jcf/ftp/publis/puf.pdf)) | Little reason in Rust |

**Inference:** `ena` is built for unification keys. A plain `u32` parent array
suits workspaces better, and rollback should be a separate type, since
compression is unsafe there unless logged. Oracle: a naive label array under
random operations, snapshots and rollbacks.

## Closely related primitives

All run in O(n + m). Traversals must be iterative: a recursive Borůvka
[overflowed the stack](https://github.com/FranciscoThiesen/karger-klein-tarjan/blob/master/benchmark/results/crossover-2026-10-13/README.md)
on a million-vertex path.

| Primitive | Needs | Certificate |
|---|---|---|
| Connected components | Adjacency or edge list | Component numbers, plus a numbering where each non-root vertex has a lower neighbour ([McConnell et al.](https://www.mpi-inf.mpg.de/~mehlhorn/ftp/CertifyingAlgorithms.pdf)) |
| Bridges, cut vertices, biconnected components | **Inference:** undirected edge ids, because with parallel edges DFS must skip the parent edge, not the parent vertex | [Schmidt's](https://arxiv.org/abs/1209.0700) chain decomposition; certifying per his [thesis](https://algo.uni-rostock.de/storages/uni-rostock/Alle_IEF/Inf_ALGO/Publications/Schmidt2011.pdf) (**Unverified**: snippet only) |
| Strongly connected components | Out-edges | **Inference:** an order of the condensation, plus in and out trees per component |
| Topological order | Out-edges | **Inference:** the order, or a directed cycle. Online forms: [Pearce, Kelly](https://whileydave.com/publications/pk07_jea/), [Haeupler et al.](https://arxiv.org/pdf/1105.2397) |

## Recommended tiering

| Tier | Item | Reason |
|---|---|---|
| First | Union-find (rank or size, halving) | Used by everything here and by other tracks |
| First | Rollback union-find | Tiny; the embedding primitive for trailing solvers |
| First | Kruskal with sort reuse and edge masks | Sparse baseline; the core of WST bounds and k-best |
| First | Filter-Kruskal | Best general choice from an edge list |
| First | Prim (4-ary heap) and dense O(n²) form | Dense graphs, existing adjacency, changing weights |
| First | Sweep MSF checker | Core checking trait for every MST solver |
| First | Tarjan arborescence (binary heaps, dual, Camerini reconstruction) and dual checker | Simple, best on real networks, certifying |
| First | Components, SCC, topological order, bridges, biconnected components | Linear primitives others depend on |
| Later | Borůvka, parallel Filter-Kruskal | Pay off only with a parallelism decision |
| Later | MST sensitivity, path-maximum index | When a filtering consumer exists |
| Later | k-best trees and arborescences (partition scheme) | Cheap once masks exist; needs a consumer |
| Later | One-vertex degree constraint, root-degree arborescence, 1-tree | Small additions for Held-Karp or parsing |
| Later | Dense O(n²) arborescence, GGST | Add on benchmark evidence; GGST has no reduced costs |
| Later | ATree dynamic arborescence, link-cut incremental MSF | Measured or plausible gains, no consumer yet |
| Later | Steiner tree | As its own family crate |
| Excluded | Chazelle, Pettie-Ramachandran | No practical benefit; heavy machinery |
| Excluded | Karger-Klein-Tarjan, I-Max-Filter | Narrow wins; acceptable only as `experimental` work |
| Excluded | Filter-Kruskal+, qKruskal | Measured no better than Filter-Kruskal |
| Excluded | King, Komlós and other linear verifiers | The O(m log m) check suffices and is far simpler |
| Excluded | Fully dynamic connectivity and MSF | Large, loses to simple methods, no consumer |
| Excluded | Fibonacci and pairing heaps | No evidence yet that they pay for themselves |
| Excluded | General degree-bounded trees | NP-hard; belongs in a family or in vallmo |
| Excluded | Persistent union-find | Rollback covers the need in Rust |

## What this needs from the graph representation

Most important first. **Inference** from the above unless linked.

| Requirement | Why |
|---|---|
| Stable dense `u32` edge ids, one per undirected edge, shared by both adjacency entries | Tie-breaking, masks, bridges, certificates, results and bindings all rest on them |
| Costs outside the topology, as a slice by edge id | Held-Karp reweights with no rebuild; one topology serves `i64` and `f64`. Inlined weights [scan faster](https://ae.iti.kit.edu/documents/people/sanders/papers/filter.pdf), so a workspace may copy them |
| Edge list as a first-class view | Kruskal variants and Borůvka need nothing else; forcing CSR can cost [ten times the MST](https://ae.iti.kit.edu/documents/teaching/algorithm-engineering/ss22/fkruskal.pdf) |
| CSR of (neighbour, edge id), with optional in-edges | Prim and DFS use out-edges; arborescence uses in-edges grouped by head |
| Edge and vertex masks | Mandatory, forbidden and G − v must not copy the graph |
| Immutable after building | Nothing here mutates. Contraction is a [DSU mapping](https://arxiv.org/pdf/2208.02590) in a workspace, and [rewriting topology](https://blogs.qub.ac.uk/DIPSA/wp-content/uploads/sites/14/2023/02/MASTIFF-Authors-Copy.pdf) is Borůvka's main cost |
| Parallel edges and self-loops allowed, with their own ids | Multigraphs arise in contraction and input; deduplication is never implicit |
| Dense or implicit input | Prim and matrix arborescence should take a cost function on complete graphs without storing m edges |
| Caller-held workspaces sized for (n, m) | Retained sort, index pools, iterative stacks; [recursive state](https://github.com/FranciscoThiesen/karger-klein-tarjan/blob/master/docs/kkt-report/REPORT.md) must shrink with the subproblem |

## Open decisions

| Decision | Why it matters |
|---|---|
| Does MST use `Cost`, or take a narrower order-only bound? | MST needs only comparison, while arborescence, reduced costs and margins need `Cost::minus` |
| What does an infinite edge cost mean? | I suggest "absent", so infeasibility comes from reachability alone |
| Reject NaN at the boundary? Accept −0.0 before +0.0? | Fixes float semantics for every algorithm |
| Is (cost, edge id) a public guarantee? | Renumbering edges becomes a visible change, binding future algorithms |
| One `mst` entry that chooses, or named algorithms only? | OR-Tools lists a switch as a to-do; "no generic solver trait" suggests named functions |
| Parallelism: is Rayon acceptable? | Its global pool sits awkwardly with "no global state"; results stay deterministic either way |
| How will vallmo backtrack, and which tree constraint does it mean? | Trailing suits rollback, copying suits plain arrays. vallmo is not on this machine: weighted, arborescence and unweighted forms need different things |
| How do maturity gates apply to a foundation crate, and which benchmark set? | They assume a family's oracle, runner adapter and benchmarks, but `campion-graph` sits below the runner, and Osipov et al. note no established real-world MST suite |
| Does the first set include arborescence? | The brief starts with MST, cuts and matching, and no consumer is named yet |

## Could not be verified

- Full texts not read: Moret and Shapiro; Hagerup; Patwary et al.; Westbrook and
  Tarjan; Régin 2008; Benchimol et al.; Houndji et al.; Mehlhorn; Chen et al.
  Iyer et al. and Cattaneo et al. were read only through Hanauer et al.
- LEMON's site refused direct fetches, so its dual API is from search summaries.
- Eppstein's overall k-best bound: the available text was garbled.
- I found no sequential MST comparison newer than JGraphT, bar Thiesen's report.
