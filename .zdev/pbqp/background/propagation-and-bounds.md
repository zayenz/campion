# Lower bounds and pruning as a propagation system

Read this when you design the S2 propagation engine, the Δ state, the
propagator and reduction traits (D5), or the S5 bound work (EDAC, DEE, VAC).

Provenance: *(KB: id)* is a cpkb paper at `~/lab/knowledge/cpkb`; *(paper)*
is an external publication that was read; *(source: path@commit)* is code that
was read; *Inference* is our own reasoning, which no source states.
**Unverified** marks claims that could not be checked. Code read: toulbar2
`4d13826c2c519fb618cdf6828721fac130897df0` (cpkb `sources/code/toulbar2`),
Gecode `0c81e65ae53173d616dbf2712baa00a29c8d33ba` (`~/gecode/gecode`), Campion
`d3ef2a4`.

## 1. One dual, many consistencies

**Common frame.** A reparametrisation is a choice of Δ and of per-node amounts
uᵢ ≥ 0. Write c̃ for the reparametrised costs:

- C̃ᵢⱼ(a,b) = Cᵢⱼ(a,b) − Δₑ,ᵢ(a) − Δₑ,ⱼ(b)
- c̃ᵢ(a) = cᵢ(a) + Σₑ∋ᵢ Δₑ,ᵢ(a) − uᵢ
- c̃₀ = c₀ + Σᵢ uᵢ

Every complete assignment keeps its cost, so this is an EPT. If every c̃ is at
least 0, then c̃₀ is a lower bound. The best such bound is the LP

  max Σᵢ uᵢ  s.t.  cᵢ(a) − uᵢ + Σₑ Δₑ,ᵢ(a) ≥ 0,  Cₑ(a,b) − Δₑ,ᵢ(a) − Δₑ,ⱼ(b) ≥ 0,

which is the dual of the local-polytope relaxation *(paper: Cooper et al.,
"Soft arc consistency revisited", AIJ 174, 2010, Fig. 2 and Thm 5.5,
<https://miat.inrae.fr/degivry/Cooper10a.pdf>)*. Dlask, Werner & de Givry state
the same dual in max-sum form, where reparametrisation is the subspace
hᵢ = Σⱼ φᵢⱼ, hᵢⱼ = −φᵢⱼ − φⱼᵢ *(KB:
`2021-dlask-bounds-on-weighted-csps-using-constraint-propaga`, §3.1 and fn. 4)*.

The consequence for Campion: **Campion's Δ plus u is exactly a dual-feasible
point of that LP.** The D9 certificate is therefore an LP dual solution, and
every algorithm below is a strategy for moving within that one state space.

The algorithms differ in which moves they allow and when they stop:

| Name | Moves | Stops when (property) | Closure unique? | Bound | Cost per enforcement |
| --- | --- | --- | --- | --- | --- |
| NC | UnaryProject (cᵢ→c₀); prune c₀+cᵢ(a) ≥ UB | every node has an option with c̃ᵢ(a)=0 and none reaches UB | yes, given fixed edges (*Inference*: per-node moves commute) | best bound from unary + c₀ alone | O(nd) |
| AC* | NC + Project (edge→cᵢ(a)) | NC, and every live (i,a) has b with C̃(a,b)=0 on each edge | **no**, even for 2 variables with 2 values | order-dependent | O(n²d² + ed³) *(paper: Larrosa & Schiex, AIJ 159, 2004, abstract)* |
| DAC | Extend cⱼ→edge, then project to i, for i<j | ∀a ∃b: C̃(a,b)=c̃ⱼ(b)=0 for i<j | depends on the order | solves trees under a topological order | O(ed²) |
| FDAC | AC* + DAC | both hold | **no** once n>2 | order-dependent | O(end³) on bounded integers |
| EDAC | FDAC + EAC (each node gets one value fully supported by all neighbours) | EAC and FDAC | **no** | order-dependent | O(ed² max(nd, k)) |
| VAC | Sequences of Project/Extend found by AC on Bool(P), the 0-cost tuples | AC closure of Bool(P) is non-empty | **no**; the bound is not unique | ≥ any SAC-reachable increase from that state | O(ed²) per iteration; may need unboundedly many iterations |
| OSAC | Any rational SAC transformation = LP optimum | dual optimal | **the value is unique** | local-polytope LP optimum | LP solve; preprocessing only |

The rows from DAC to OSAC, including the properties, the uniqueness facts, the
complexities and the "preprocessing only" note, are from Cooper 2010, §4,
Defs 4.1–4.6, §5 and §7.

The statements that matter for the design, precisely:

- **Hierarchy by implication, not by bound value.**
  - VAC is equivalent to "no sequence of SAC operations can raise c₀"
    (Cooper 2010, Thm 7.3).
  - So in a VAC state EDAC cannot raise c₀ (Cor 7.4), and OSAC implies VAC
    (Cor 7.5).
  - Because closures are not unique, an EDAC closure reached by one trajectory
    can have a *higher* c₀ than a VAC state reached by another. Only OSAC's
    value is canonical. *(Inference from Thm 7.3 plus non-uniqueness.)*
- **VAC is the shared fixpoint of the LP-dual heuristics.**
  - Werner shows that the fixpoints of the Augmenting DAG algorithm, and
    (conjecturally, for diffusion) of max-sum diffusion, are states where the
    active (maximal) tuples are arc consistent.
  - He also shows that arc consistency of the active tuples is necessary but
    not sufficient for LP optimality. These are "spurious minima", the same
    phenomenon as TRW-S's weak-tree-agreement fixpoints *(paper: Werner, "A
    Linear Programming Approach to Max-sum Problem: A Review", CTU-CMP-2005-25,
    §§1.3, 6.2–6.3, 7.3, 8; TPAMI 29(7) 2007,
    <https://dspace.cvut.cz/handle/10467/60905>)*.
  - Dlask et al. confirm that the Augmenting DAG and VAC algorithms are the
    same scheme up to how the certificate is computed (KB, §3.2.1).
  - **Unverified:** that diffusion has since been proved to converge. We
    believe Schlesinger & Antoniuk 2011 proved it, and Savchynskyy's monograph
    §8.4 discusses convergence of dual block-coordinate ascent *(paper:
    arXiv:2001.09017, contents only)*.
- **Where VAC is exact.**
  - VAC solves submodular instances (Cooper 2010, §10).
  - On tree-structured instances and on 2-label domains, a non-empty AC kernel
    gives satisfiability, and for 2 labels also LP optimality (Werner §6.4–6.5).
- **Integrality.**
  - Over the integers, finding the best AC closure is intractable. OSAC and VAC
    work over ℚ and create fractional costs (Cooper 2010, §1 and §5).
  - With integer input, any bound L can be rounded up to ⌈L⌉ (Cooper 2010,
    after Thm 7.3).
  - *Inference for D2:* run VAC on an instance scaled by K and report ⌈c₀/K⌉.
    That keeps i64 exactness and a checkable certificate, at the cost of K×
    headroom in the overflow check.
- **∞ is outside the LP.**
  - Infinite costs must be propagated before the LP applies.
  - A 2-colouring of a triangle with costs in {0, ∞} is infeasible, yet no SAC
    transformation raises c₀ (Cooper 2010, Thm 5.7 discussion).
  - The hard part therefore needs its own propagation (§2).

**What wins on pairwise benchmarks** *(paper: Hurley et al., Constraints
2016, <https://miat.inrae.fr/degivry/Hurley16b.pdf>)*:

- toulbar2 (VAC + DEE + HBFS) clearly dominates on CELAR, ProteinDesign and
  Pedigree, and solved all 715 SceneDecomp instances at about 0.07 s each.
- CPLEX with the local-polytope (tuple) encoding is competitive when
  n·d ≲ 20k.
- Kappes et al. (OpenGM2, <https://arxiv.org/abs/1404.0533>) found LP and
  combinatorial hybrids such as CombiLP strong on second-order models
  *(paper)*.

## 2. Two lattices, two kinds of propagator

**Gecode's model.** Gecode models a propagator as a contracting, weakly
monotonic function *(KB: `2009-schulte-weakly-monotonic-propagators`)*.
Classical monotonicity and idempotence are not required. Propagation order
can therefore change the result but not its correctness, recomputation can
reach an incomparable fixpoint, and running to a true fixpoint is a design
choice rather than a requirement. Both parts below fit this model; they
differ only in which extra properties they happen to have. (This framing
was confirmed by the user, a Gecode author, on 2026-11-08.)

**Hard part: also monotone and idempotent.**

- Δ is always finite and ∞ − x = ∞, so the forbidden relation of an edge is
  the ∞-pattern of its *immutable base matrix*. It never changes during search.
  *(Inference from D2 and D4.)*
- AC on these relations happens to be monotone and idempotent as well, so
  its fixpoint is unique and order only affects speed. The engine theory of
  Schulte & Stuckey applies, including idempotence and event reasoning *(KB: `2008-schulte-efficient-constraint-propagation-engines`,
  §2 and §§4–5)*.
- Pruning against the incumbent, c₀ + c̃ᵢ(a) ≥ UB (and the tuple version, GAC
  condition 1 in Cooper 2010, Def 4.2), also only removes values. It does not
  depend monotonically on domains, however, because c₀ depends on the EPT
  trajectory.

**Cost part: block-coordinate ascent on the dual.**

- Project and Extend move (Δ, u) around an affine space. Extend lowers unary
  costs, so no information order on (Δ, u) makes these operators contracting.
- Each local operator is idempotent on its own: re-projecting an edge that
  already has supports is a no-op. The operators do not commute, however, so
  the "fixpoint" is a local-consistency property whose strength depends on
  order (§1 table).

**The bridge: weak monotonicity.** Read the whole cost machinery as one domain
propagator for the constraint "cost(x) < UB". It is contracting, because it
only prunes. It is also correct: no EPT changes any assignment's cost, so an
assignment cheaper than UB is never pruned. On a fully assigned domain it is
checking, because NC turns c₀ into the exact cost. That is exactly Schulte &
Tack's weak monotonicity, "the minimal property that guarantees constraint
propagation to be sound and complete" *(KB:
`2009-schulte-weakly-monotonic-propagators`, Def 3 and abstract)*. Soft arc
consistency is therefore an ordinary Gecode propagator. It is simply not
monotone, so the consequences that paper lists apply in practice: fixpoints
are not unique, and recomputation may reach an incomparable state (its §4).
*(Inference: the mapping to that paper's terms.)*

What carries over from Gecode, and where the cost part needs more care:

| Gecode principle | In PBQP | Replacement / adaptation |
| --- | --- | --- |
| Propagators are contracting and weakly monotonic | Holds for both parts; hard AC is also monotone | Soundness is weak monotonicity; for the cost part strength is order-dependent |
| Running to a fixpoint is optional | Matters more here, because EPT trajectories can be long | Stopping policy per configuration: fixpoint of the cheap classes, budgets for the rest |
| With monotone propagators, order matters only for speed | False for the cost part: order decides the bound | Fix priorities and FIFO order so the trajectory is deterministic; toulbar2 sorts its AC and DAC queues at depth 0 *(source: src/core/tb2wcsp.cpp:5608–5639@4d13826)* |
| Termination from finite descending chains | Fails for EPT moves | A potential function (c₀ non-decreasing, bounded by UB on integers; DAC's direction), plus **budgets**: toulbar2 drops EDAC to FDAC after `maxEACIter`=10000 inner iterations (tb2wcsp.cpp:6224–6229, tb2types.hpp:668), and VAC stops via ε and θ thresholds (Cooper 2010, §11) |
| Idempotence (ES_FIX) avoids requeueing | Holds per local operator | Keep ES_FIX-like status per edge-endpoint and per node |
| Events and propagation conditions | Domain events carry over (option removed, node fixed) | New events: c̃ᵢ(a) increased, c̃ᵢ(a) became 0 or lost support, c₀ up, UB down. The global ones (c₀ and UB) need an index: toulbar2 buckets variables by log₂ of their maximum unary cost and revisits only the buckets that can now prune (tb2wcsp.cpp:5557–5594) |
| Cost classes and priority queues: Gecode runs the cheapest of seven classes first *(source: gecode/kernel/core.hpp:497–513@0c81e65)* | Carry over directly | Order the classes: hard AC → elimination → NC → AC*/DAC/EAC → DEE → global VAC |
| Staged propagators: a cheap stage, then an expensive stage at its own cost (Schulte & Stuckey §7.2; ES_FIX_PARTIAL in core.hpp:1140–1150) | Essential | VAC runs only when the local queues are empty. toulbar2's loop nests NC/AC*/DAC/EAC/DEE inside, with `vac->propagate()` outside and the comment "VAC requires soft AC" (tb2wcsp.cpp:6173–6250) |
| Advisors deliver change Δ-information (Lagerkvist & Schulte 2007, KB: `2007-lagerkvist-advisors-for-incremental-propagation`; `advise` contract in core.hpp:1160–1192) | An edge must know *which* option was removed, or which unary entry changed, to repair residual supports locally | A per-edge-endpoint pending set; residues need no trailing |
| Subsumption | A reparametrised edge that is all-zero or constant is subsumed | That is RE: disconnect the edge |

## 3. Proposed decomposition

**State, all trailed:**

- domains, as one bitset per node;
- c̃ᵢ, cached per node (toulbar2 caches unary costs as well; otherwise a read
  costs O(deg));
- c₀;
- Δₑ,first and Δₑ,second per edge;
- structure: alive flags, degrees, disconnected edges, and RII-created edges.

Base matrices and vectors stay immutable and interned. toulbar2 uses exactly
this layout, base `costs` plus `deltaCostsX`/`deltaCostsY` of trailed
`StoreCost`, with `getCost = costs[ix·sizeY+iy] − (δX[ix] + δY[iy])` *(source:
src/core/tb2binconstr.hpp:30–42, 85–94@4d13826)*. That is independent
confirmation of D4.

All writes go through one small **EPT kernel**: `project_edge(e, end, a, α)`,
`extend_edge(e, end, a, α)`, `project_unary(i, α)` and `remove_option(i, a)`.
That gives a single point for trailing, events, the certificate and, later, the
VeriPB log. *(Inference.)*

**Propagators**: what each reads and writes, what wakes it, and its class.

1. **HardAC(e, end)** reads the domains and the per-row and per-column ∞
   bitmasks of the interned matrix, computed at interning, much as LLVM already
   computes `UnsafeRows`. It writes domains. A value survives if
   live_j ∧ ¬inf_row(a) ≠ 0, with residues. It wakes on option removal at the
   other end. Class: cheapest. It is also monotone and idempotent, so its result is order-independent.
2. **Eliminate**: R0, RE (subsumption), RI and optionally RII, as structural
   propagators. They wake on degree ≤ 2 or on an edge becoming constant. In
   toulbar2, `eliminate()` heads each inner round (tb2wcsp.cpp:6178).
   RII creates a matrix, which is allowed by D4.
3. **NC(i)** is unary projection to c₀, plus pruning when c₀ + c̃ᵢ(a) ≥ UB. It
   wakes on option removal at i, on a rise in c̃ᵢ, and through buckets on a rise
   in c₀ or a fall in UB. Failure: c₀ ≥ UB or a wipe-out.
4. **AC\*(e, end)** projects min_b C̃(a,b) into c̃ᵢ(a). It wakes on removal of
   a supporting b, through its advisor delta, and on an extension at the other
   end.
5. *(S5)* **DAC(e)** in a fixed variable order, then **EAC(i)** with an
   iteration budget. Both wake on changes to the neighbours' c̃.
6. *(S5)* **DEEr(i)** picks the pair from unary costs and runs in
   O(ned²) for binary functions *(KB:
   `2013-givry-dead-end-elimination-for-weighted-csp`, §§4–5)*.
   - It preserves the optimum but not all solutions. It "can break soft AC but
     not VAC" (tb2wcsp.cpp:6222).
   - It is incompatible with any future "enumerate all optima" mode.
7. *(S5)* **VACε**: a global, staged propagator that runs only when classes
   1–6 are quiescent.
   - Each iteration has three phases: AC on Boolθ(P), a minimal traceback, and
     applying λ.
   - θ thresholds go in buckets, and iterations stop after ε stalls.
   - Its default is the root only. toulbar2's `-A=d` enables it below depth d
     (man page, <https://manpages.ubuntu.com/manpages/noble/man1/toulbar2.1.html>),
     and Cooper 2010 §11 stops it early in search with a coarser θ.

**Branching decisions inside the same engine.** xᵢ = a removes every other
option at i. AC* on each incident edge then degenerates to projecting row a
into c̃ⱼ, after which the edge is constant and RE disconnects it. Assumptions
are the same operations performed at the root, so they need no separate
mechanism (*Inference*).

**Unified LP-dual message passing versus the NC/AC\* hierarchy.**

- Every method here is a block update on (Δ, u). TRW-S, MPLP and min-sum
  diffusion update large blocks with averaging. TRW-S has a non-decreasing
  bound and weak-tree-agreement fixpoints, which may miss the LP optimum when
  there are more than 2 labels (Werner §1.3 on Kolmogorov).
- They are a poor fit for the inner loop of DFS branch and bound, for three
  reasons. *(Inference.)*
  1. Averaging creates fractional Δ, which conflicts with exact i64 values and
     certificates unless the instance is scaled.
  2. They spread cost over all tuples. That destroys the zero-support
     structure that NC pruning and Bool(P) exploit.
  3. After a decision they need global sweeps of O(ed²), while AC* repair is
     local, O(deg·d²) around the changed node.
- toulbar2 calls `propagateTRWS` only in preprocessing (
  tb2wcsp.cpp:4424–4425, and VAC is skipped when TRW-S is on, tb2wcsp.cpp:6235).
- **The unifying abstraction is therefore the state, not the algorithm.** One
  Δ/u/domain state, one EPT kernel and one certificate. Cheap, integral,
  local operators maintain it in search, and expensive global operators (VAC,
  TRW-S, an LP) write a warm start into the same state at the root or at
  shallow depth.

**Recommendation for the S2 baseline:**

- HardAC on static ∞ bitmasks, NC with UB buckets, and AC* with residual
  supports.
- On-the-fly R0, RE and RI. Add RII behind a flag and measure it.
- A deterministic, fixed-priority, staged queue engine, with the EPT kernel as
  the only writer.
- The S2 certificate is the root (Δ, u).

The reasons:

- These are exactly the brief's S2 items.
- AC* is incremental and integral.
- The engine already has the slot structure (classes, stages, budgets) that S5
  fills in.
- Supporting a DAC order costs nothing now: sort the queue.

**The S5 path, in order of value per effort** *(Inference, informed by Hurley
et al. 2016 in §1 and DEEr's results)*:

1. FDAC (cheap once DAC ordering exists).
2. EDAC with an EAC budget.
3. DEEr. Its gains are largest on large domains (KB 2013-givry, §6).
4. VACε at the root and to depth k, on a scaled instance.
5. VAC-integrality heuristics and RASPS, which reuse VAC's LP information for
   branching and upper bounds *(paper: Trösser, de Givry & Katsirelos, CPAIOR
   2020, pp. 475–491, <https://miat.inrae.fr/degivry/Trosser20a.pdf>,
   abstract)*.
6. TRW-S or LP bounds stay in S7.

**Brief question 9, still unverified.** We still could not read Hames & Scholz
(2006); the paper is behind an authentication wall.

- pbqp-papa's B&B bounds only by the cost of the assigned prefix, in BFS order
  *(paper: Baumstark 2019 thesis, §3.3.2,
  <https://pp.ipd.kit.edu/uploads/publikationen/mbaumstark19bachelorarbeit.pdf>)*.
- Lang Hames advised running B&B after the heuristic, to get its upper bound
  (LLVM-dev, March 2015).
- Whatever Hames & Scholz used, the baseline above subsumes any bound based on
  assigned cost plus row and column minima. *(Inference.)*

## 4. Views

Schulte & Tack showed views and iterators to be free when they are resolved at
compile time. Inlining them away left no runtime penalty, while non-inlined
calls cost 29–58% *(KB:
`2005-schulte-views-and-iterators-for-generic-constraint-imple`, §9, Table 1)*.
A derived propagator is φ⁻ ∘ p ∘ φ *(KB:
`2008-schulte-perfect-derived-propagators`)*. Rust generics monomorphise like
C++ templates. The price is compile time and code size, multiplied by Cost
(i64 and f64) × the views; `dyn` loses inlining. Each candidate below is judged
on that basis.

| Candidate | Verdict | Runtime cost / notes |
| --- | --- | --- |
| **Transposed matrix** (orientation) | **Build in S2**, as a zero-sized orientation type parameter on edge kernels | Free with monomorphisation. toulbar2 does precisely this with `Functor_getCost` and `Functor_getCostReverse` templates (tb2binconstr.hpp:13–28, 60–65). Column scans stride by dⱼ: irrelevant for d ≤ 32 (a 32×32 i64 matrix is 8 KB, in L1), but significant for d ≈ 400 (protein design). If profiling demands it, intern the transpose as well (*Inference*) |
| **Reparametrised C − Δᵢ − Δⱼ** over the interned base | **Build in S2**: it *is* the D4 representation | Two loads and two subtractions per entry, plus ∞ handling. i64::MAX − x is not ∞, so test the base ∞ bit (from the bitmask) rather than saturating per entry (*Inference*) |
| **Restricted to live options** | **Build in S2 as iterators** over domain bitsets, never as materialised submatrices | Bitset scans; Gecode's iterator lesson applies |
| Unary original vs normalised (offset view) | **Skip**; `Instance` already stores both plus the offset (model.rs) | — |
| Working graph as an overlay on the immutable `Instance` | **Build in S1/S2**, but as the trailed search state, not as a read-only view | Alive flags, degrees and O(1) disconnect, plus a per-solve arena for RII matrices |
| Merged parallel edges | **Materialise once at solver setup**. The builder keeps parallel edges separate (builder.rs:75), and AC* on a sum is stronger than on its parts (min of a sum ≥ sum of mins) | A summing view would double every access. Note that this creates matrices outside RI/RII/RM, so D4 needs a one-line amendment |
| Subgraph under assumptions | **Skip as a view**: assumptions are root decisions in the same engine | — |
| LNS neighbourhood | **S4: materialise a compact sub-instance** (id remap, boundary folded into unary costs) rather than a view | Building it costs O(\|N\| + boundary); it gives locality, and the exact core runs unchanged on it (*Inference*) |
| Connected-component view | **S5 or later**: solve components independently and sum their bounds; keep decision paths able to represent AND-splits | High value only if reductions fragment the graph; measure on compiler instances |
| Reductions generic over a `GraphView` trait | **Defer** until a second real implementation exists (LNS or components) | Monomorphisation would make it free, but one implementation does not justify the trait (AGENTS.md: keep it simple) |
| Scale view (×K for VAC) | **Materialise a scaled instance once** | It is one-off and avoids a multiply per access |

## 5. Incremental data and restoration

- **After a decision (xᵢ = a), or the removal of option (i,a):**
  - HardAC on each neighbour j needs row a's ∞ mask and liveⱼ.
  - AC* needs the changed node, its incident edges and the residual supports.
    Only the values whose residue was a are revisited.
  - NC(i) reruns if a was the unary support.
  - A decision makes every incident edge constant, so RE removes them, degrees
    fall and RI/RII may follow.
  - c₀ and UB changes reach other nodes only through the NC buckets.
- **On backtrack**, restore the domains, c̃, c₀, the touched Δ entries and the
  structure (disconnected edges, eliminated nodes with their backpropagation
  records, RII edges). Residues and queues need no restoration, because queues
  are empty at a stable state and residues are only hints *(Inference)*.
- **What this implies for open question 6** *(Inference)*:
  - Writes are many small scalar updates, which suits a word trail of
    (address, old value), as toulbar2's `StoreCost` does.
  - A full copy is Σₑ(dᵢ+dⱼ) + Σᵢdᵢ words. That is roughly 1–2 MB for n≈1000,
    e≈5000, d≈16, against O(changes) for a trail per node.
  - So trail inside a worker, and copy or recompute only at steals and HBFS
    jumps.
- **A determinism caveat for D12.** The cost part is weakly monotonic and UB
  feeds NC pruning (and VAC thresholds), so the state at a node is not a
  function of its decision path alone. It also depends on the UB that was
  current when the node was propagated. Recomputing a path stays sound (Schulte
  & Tack 2009, §4), but deterministic mode must make UB updates and queue order
  reproducible, or replay will yield different bounds. *(Inference.)*

## 6. VACε at the root, measured (pbqp-081)

**Provenance.** Measured on 23 November 2026 on the M1 Max at snapshot
commit `5d2e377` over campion `e92656a`, holding the uncommitted pbqp-081
change: `pbqp.dfs_bab_wdeg_vac_root` with K = 1000 and the stage cap at 32.
The `pbqp.dfs_bab_wdeg_edac` runs and the toulbar2 runs were taken at the
earlier snapshot `3745558`/`47cca41` of the same change, where they behave as
at `5d2e377`, since only root VAC's stage cap and the harness differ. The
one-minute load stayed between 31 and 154 throughout, so **every time and
every node count of a time-limited run below was measured under load**; root
bounds, proofs and node counts of proved runs do not depend on load. Every
run was one at a time in a fresh process with the manifests' 60-second limit,
wall-clock for campion and CPU time for toulbar2. toulbar2 was pytoulbar2
1.4.0.1 at `LcLevel` 4. Its root bound is `GetDDualBound` after a solve with
`backtrackLimit` 0, so it includes toulbar2's other preprocessing (variable
elimination, DEE), which is why its `defaults` root is above Campion's EDAC
root on cap131 and the grids (§6 of toulbar2-gap.md). `vac` 1 must go to the
`CFN` constructor; setting it afterwards crashes pytoulbar2, so
`toulbar2_crosscheck.py` now passes it there.

**The stage cap.** The plan's cap of 4 stages bound on CELAR7-SUB0: each
stage stops each threshold after 5 small gains, so the root needs several
stages, and the fourth ended at 8,497 while the bound still rose by about
3,000 per stage. Without a cap the root converges after 11 stages at 10,004;
example needs 7, every other instance at most 4, and no compiler instance more
than 1. The cap is now 32. CYCLES (5), ITERATIONS_PER_THRESHOLD (1,000) and
the 20 thresholds stayed as planned; no threshold reached 1,000 gains.

**Root bounds** where any of the four differ, in the caller's scale:

| Instance | EDAC | VAC root | toulbar2 defaults | toulbar2 vac | Optimum |
|---|---:|---:|---:|---:|---:|
| CELAR7-SUB0 | 0 | 10,004 | 0 | 10,001 | 10,310 |
| cap131 | 7,901,515 | 7,934,385 | 7,911,470 | 7,934,385 | 7,934,385 |
| example | 15 | 24 | 20 | 22 | 27 |
| grid-8x8-1 | 527 | 590 | 589 | 590 | 590 |
| grid-8x8-2 | 520 | 571 | 569 | 571 | 571 |
| grid-9x9-1 | 706 | 771 | 770 | 771 | 771 |
| grid-9x9-2 | 686 | 755 | 743 | 755 | 755 |
| uniform-32-1 | −2,515 | −2,157 | −2,249 | −2,157 | −2,157 |
| uniform-40-1 | −4,944 | −4,406 | −4,606 | −4,383 | −3,773 |
| uniform-40-2 | −6,245 | −5,233 | −5,751 | −5,214 | −5,078 |
| isel-48-2 | 570 | 600 | 592 | 601 | 606 |
| isel-64-1 | 772 | 773 | 773 | 773 | 773 |
| isel-64-2 | 735 | 765 | 766 | 767 | 770 |

On the other instances all four agree: CELAR6-SUB0 and SUB1 stay at 0 under
toulbar2's VAC too, the regalloc instances gain nothing, and on all 30
compiler instances, the five unproven ones included, the VAC root equals the
EDAC root and toulbar2's. The VAC root rises on 3 of the 8 gap instances and
10 of the 16 mid-sized ones and never falls. It is within 23 of toulbar2's
VAC root everywhere: above it on CELAR7-SUB0 and example, below it on
uniform-40-1, uniform-40-2, isel-48-2 and isel-64-2. VAC states are not
unique (§1), and toulbar2's root also has DEE and elimination.

**Search.** Both configurations prove the same 8 gap, 16 mid-sized and 25
compiler instances with the same optima, and the toulbar2 cross-check agrees
on all of them. On the proved instances:

| Set | Nodes EDAC | Nodes VAC root | Seconds EDAC | Seconds VAC root |
|---|---:|---:|---:|---:|
| gap | 173,107 | 172,466 | 17.07 | 17.75 |
| mid | 183,965 | 182,706 | 5.09 | 4.99 |
| compiler | 25 | 25 | 1.84 | 2.55 |

The totals hide the instances where VAC matters, because CELAR6-SUB1 and the
regalloc instances hold almost all the nodes and gain nothing. Where the root
rises the tree shrinks: example 915 → 110 nodes, grid-9x9-1 1,053 → 183,
grid-8x8-1 153 → 60, cap131 580 → 548. CELAR7-SUB0 is the exception: the root
rises from 0 to 10,004 but the search takes 516 nodes against 320 and 0.38 s
against 0.03 s, about 0.3 s of it in root VAC; the reparametrised costs
change dom/wdeg's choices and the EDAC supports below the root. toulbar2
takes 274 nodes there with VAC and 267 without. The compiler seconds are one
instance, sqlite3VdbeExec, proved at the root in 2.5 s against 1.8 s; it runs
no VAC stage, so the difference is load and the scaled copy. On the five
unproven compiler instances both end with the same bound and incumbent.

**Conclusion.** Root VACε reaches toulbar2's VAC root bound on these sets and
pays for itself where the EDAC root is weak (grids, isel, example, cap131),
but the default's node counts are dominated by instances where it adds
nothing. It stays experimental; VAC to depth k (§3, item 4) and
VAC-integrality branching are the steps that would use it below the root.

Reproducing, from a snapshot checkout with the toulbar2 group installed:

```sh
just bench benchmarks/pbqp-gap-vac-root.toml > target/pbqp-gap-vac-root.jsonl
just bench benchmarks/pbqp-mid-vac-root.toml > target/pbqp-mid-vac-root.jsonl
just bench benchmarks/pbqp-compiler-vac-root.toml > target/pbqp-compiler-vac-root.jsonl
just crosscheck-toulbar2 benchmarks/pbqp-gap-vac-root.toml benchmarks/pbqp-mid-vac-root.toml benchmarks/pbqp-compiler-vac-root.toml
just toulbar2-reference benchmarks/pbqp-gap-vac-root.toml --configuration vac --lc-level 4
just toulbar2-reference benchmarks/pbqp-gap-vac-root.toml --configuration defaults --lc-level 4
```

The `pbqp.dfs_bab_wdeg_edac` side uses copies of the same manifests with that
solver.
