# Primal side and proof logging

Read this when you design S1/S2 data structures that S4 (local search, tabu,
LNS) or S6 (VeriPB proofs) will build on, or when you start S4 or S6.

Provenance: *(KB: id)* is the local cpkb corpus, *(paper)* a publication,
*(doc)* tool documentation, *Inference* our own reasoning that no source
states. "From memory" marks a citation whose details were not re-checked.

## Prior work: still no certified WCSP solver

- KB and web searches found no proof logging for WCSP, cost function
  networks, MRF MAP or soft arc consistency; toulbar2 entered PB 2025 with no
  sign of a certified entry (<http://www.cril.univ-artois.fr/PB25/>) *(doc)*.
  Confirms the earlier finding; still **unverified** (not exhaustive).
- Closest work: certified DP *(KB:
  2024-demirovi-pseudo-boolean-reasoning-about-states-and-transi)*, the
  auditable CP solver *(KB: 2022-gocht-an-auditable-constraint-programming-solver)*,
  RoundingSat's LP reasoning with Farkas certificates *(KB:
  2025-koops-practically-feasible-proof-logging-for-pseudo-bo)*, MaxSAT
  objective reformulation *(KB: 2024-berg-certifying-without-loss-of-generality-reasoning)*,
  and planning lower-bound certificates (<https://arxiv.org/abs/2504.18443>)
  *(paper)*.
- **No published method merges parallel or out-of-order VeriPB proofs.**
  PaPILO logs sequentially despite parallel presolvers
  (<https://arxiv.org/abs/2402.17702>) *(paper)*. PalRUP's parallel
  fragments cover clause-sharing SAT only *(KB:
  2026-g-tz-a-natively-parallel-proof-framework-for-clause-s)*.

## VeriPB features we rely on

Sources: <https://www.cril.univ-artois.fr/PB26/descr/Documentation_VeriPB_general.pdf>
and <https://docs.rs/crate/veripb/latest/source/proof_format_overview.md> *(doc)*.
Reported overheads: under 14% logging and 1.4× solve time to check for
graph colouring *(KB: 2026-katsirelos-…)*, 2–10× for smart-table CP
propagators *(KB: 2023-mcilree-proof-logging-for-smart-extensional-constraints)*.

- The objective is affine (Σ wᵢℓᵢ + k). `pol` is a reverse-Polish
  cutting-planes derivation (add, positive multiply, divide, saturate,
  literal axioms, weaken). `rup C` is checked by unit (bounds) propagation on
  ¬C, optionally with hint IDs. `del id` drops derived constraints.
- `red C ; ω` (redundance with a witness substitution, optional subproofs)
  introduces extension variables z ⇔ D. `dom` is dominance under a declared
  preorder *(KB: 2023-bogaerts-certified-dominance-and-symmetry-breaking-for-co)*.
- `soli ρ` checks a solution and adds f ≤ f(ρ) − 1. `obju new|diff` replaces
  the objective once f′ ≥ f and f ≥ f′ are derived **from core constraints
  only** *(doc)*. Berg et al. call this objective reformulation *(KB: 2024-berg-…)*.
- `conclusion BOUNDS LB : id UB : ρ` checks that f_final ≥ LB follows from
  constraint `id` by literal axioms and that a logged solution costs UB.
- `veripb --elaborate` produces the kernel format that the verified CakePB
  checks. Katsirelos et al. also verify the instance-to-OPB translation in a
  CakePB frontend *(KB: 2026-katsirelos-end-to-end-certified-graph-colouring)*.
- **Unverified:** arbitrary-precision coefficients in VeriPB and CakePB, and
  whether OPB `=` gets one ID or two. Write equalities as two `>=` lines.

## Q1. Encoding PBQP in pseudo-Boolean form

**(a) Local-polytope encoding.** This is the tuple encoding with which CPLEX
was competitive in Hurley et al. 2016 *(paper, see `propagation-and-bounds.md` §1)*.

- **Literals and constraints.** x_{i,a} per option with finite unary cost;
  y_{e,a,b} per **finite** entry of edge e = (i,j). Exactly-one
  Σₐ x_{i,a} = 1; marginals Σ_{b:(a,b) finite} y_{e,a,b} = x_{i,a} for each a
  and Σₐ y_{e,a,b} = x_{j,b} for each b.
- **∞ needs no clauses.** A pair with no y literal is forbidden: with x_{i,a}
  and x_{j,b} true, the i-marginal forces some y_{e,a,b′} with b′ ≠ b, whose
  j-marginal needs x_{j,b′} = 1, contradicting exactly-one. *Inference.*
- **Objective** from the caller's **original** tables:
  min Σ cᵢ(a)·x_{i,a} + Σ C_e(a,b)·y_{e,a,b}. Negative coefficients are
  legal (VeriPB normalises them), so D3 normalisation becomes the first,
  checked proof step. All coefficients are i64 inputs, so the model is exact.
- **Size.** Σᵢ dᵢ + Σ_e (finite entries) literals; n exactly-one and
  Σ_e (dᵢ + dⱼ) marginals, each as two inequalities. Zero-cost entries still
  need literals. **Pros:** every reparametrisation is a linear combination of
  model constraints (Q2), and `soli` needs only the x literals because the
  marginals unit-propagate the y literals.

**(b) Sparse product encoding.** This is the same as linearising the
products in an OPB objective.

- y literals only for non-zero finite entries (y ⇔ x_{i,a} ∧ x_{j,b}, three
  clauses), and a clause ¬x_{i,a} ∨ ¬x_{j,b} per ∞ pair. Size is
  proportional to non-zero plus ∞ entries: an interference matrix (∞
  diagonal, 0 elsewhere) needs d clauses instead of about d² literals, much
  smaller on compiler instances.
- **Cons.** The marginals that reparametrisation needs are absent, so each
  edge needs `red` extension variables plus RUP marginals before a Δ on it
  can be logged, like Gocht's lazy x=i variables *(KB: 2022-gocht-…, §3.1)*.

**(c) Order or binary encodings** suit large-domain integers under linear
constraints *(KB: 2022-gocht-…)*. PBQP options are unordered and costs are
tables, so they save nothing. Reject. *Inference.*

**Recommendation.** Make (a) the S6 baseline, generated by a module
independent of the solver (next to the checker), skipping all-zero edges.
Keep room for a per-edge variant: pure-constraint edges (all finite entries
equal) encoded by clauses as in (b), with tuple literals introduced by `red`
only if the solver puts a non-zero Δ on them. Measure first. *Inference.*
Parallel edges keep one literal set per edge id, or are aggregated with a
recorded mapping (pbqp-002 allows both). Expect large OPB files on
ProteinDesign-sized domains; the exit criterion rightly says "benchmark
subset".

## Q2. Justifying each solver step

### Reparametrisations (EPTs) and the Δ-certificate

Let C′ = C − Δᵢ(a) − Δⱼ(b) (the brief's convention), and
c′ᵢ(a) = cᵢ(a) + Σ_e Δ_{e,i}(a) − hᵢ, where hᵢ is the amount moved from unary
i to c₀ = Σ hᵢ. Then, as an identity over the literals:

f = c₀ + Σ c′ᵢ(a)·x_{i,a} + Σ C′_e(a,b)·y_{e,a,b}
    + Σ_{e,i,a} Δ_{e,i}(a)·(Σ_b y_{e,a,b} − x_{i,a}) + Σᵢ hᵢ·(Σₐ x_{i,a} − 1).

The last two sums are zero by the marginals and exactly-one. A `pol` that
adds each marginal, in the direction given by sign(Δ) and multiplied by |Δ|,
plus each exactly-one multiplied by hᵢ, therefore yields a constraint from
which **f ≥ c₀ follows by literal axioms whenever every c′ and C′ is
non-negative**. That is exactly what `conclusion BOUNDS` checks. A
Δ-certificate *is* a Farkas-style dual certificate, logged the same way
RoundingSat logs its LP reasoning *(KB: 2025-koops-…, §3)*. *Inference*
for the PBQP form.

- **Intermediate EPTs need no logging.** The identity is linear, so only the
  cumulative Δ at the moment a bound is *used* (prune, backtrack,
  conclusion) matters, whatever AC*, EDAC or VAC did. The per-node
  certificate is the payload: one `pol` per propagation fixpoint, deleted
  when the node is left. *Inference.*
- **Keeping it small.** Emitting the full Δ costs O(m·d) per node. Better:
  `obju diff` once after root propagation (goals proved by `pol` over the
  core marginals), then log only the Δ changed since the root, which is the
  trail content. *Inference.*
- **Removed values.** Projections take minima over *current* domains, so c′
  of a removed option may be negative. Its literal is false under the path,
  which the RUP step below sees. *Inference.* Measured in pbqp-053 and
  pbqp-104: VeriPB then refutes a removal only by unit propagation through
  the marginals, about 7–11 ms per hint-free `rup` on CELAR6-SUB0 and
  5,499 s for its `dfs-bab` proof. Campion therefore keeps every D clean,
  with no negative coefficient on a literal that can still be true. Each D
  `pol` also adds cancellation moves: a dead row's `at_most` marginal times
  its largest deficit, then a dead option's deficit through its reason. A
  path literal needs nothing, a decision sibling takes its node's EO
  `at_most`, and a removal clause takes its id. With D clean, C = D + S
  alone hints each removal and bound fail (`rup … : C`), and wipeouts and
  closes hint the EO `at_least` with the reason clauses and child nogoods.
  A hinted RUP costs about 0.06 ms, and the check takes 108 s. Summing the
  large C last in each `pol` also matters, because VeriPB's cost per
  addition grows with the size of the running sum.

### Pruning against the upper bound

- Each improving solution is `soli`-logged (f ≤ UB − 1). At a node with
  decisions d₁..d_k and c₀ ≥ UB, `pol` (soli constraint + Δ multiples) gives
  Σ c′·x + Σ C′·y ≤ UB − 1 − c₀ < 0, and `rup ¬d₁ ∨ … ∨ ¬d_k` closes the
  node. Pruning option a of i because c₀ + c′ᵢ(a) ≥ UB uses the same `pol`
  then `rup ¬d₁ ∨ … ∨ ¬x_{i,a}`. This is Gocht et al.'s pattern: a RUP clause
  per backtrack, with explicit cutting-planes steps where propagation beats
  unit propagation *(KB: 2022-gocht-…, §2.3, §4)*.
- **The UB must come from a logged solution.** A bare numeric warm-start UB
  cannot be certified.

### Variable elimination (RI, RII, RM)

- **RI is an EPT**: Δ_{e,i} = −cᵢ, then Δ_{e,j}(b) = minₐ(cᵢ(a) + C(a,b)),
  leaving C′ ≥ 0 and c′ᵢ ≡ 0. No new literals; a tree solved by RI is
  certified by one Δ-certificate. *Inference.*
- **RII and RM create a binary function on (j,k)**, a ternary
  reparametrisation. Use Demirović et al.'s recipe *(KB: 2024-demirovi-…,
  §3–4)*: extension variable per state, implication per transition,
  at-least-one for completeness, conclusion from it.
- **Concrete RII form** (*Inference*): introduce pair literals
  z_{b,c} ⇔ x_{j,b} ∧ x_{k,c} with `red` (reuse y_{jk} if the original edge
  exists) and triple literals t_{a,b,c} likewise. Derive the triangle
  marginals (Σ_{b,c} t = x_{i,a}, Σ_c t = y_{ij,a,b}, Σ_b t = y_{ik,a,c},
  Σₐ t = z_{b,c}) by RUP, *unverified* for both directions, with `pol` as a
  fallback. A `pol` then gives Σ cᵢx_{i,·} + Σ C_ij·y_ij + Σ C_ik·y_ik ≥
  Σ C′(b,c)·z_{b,c} with C′(b,c) = minₐ(…). Proof size is O(dᵢdⱼdₖ), the
  same as the RII computation.
- **RM** is the same, except that missing (∞) tuples make i functionally
  determined by j, so the implications are RUP.
- **Elimination is a lower-bound chain** (f ≥ f_reduced), not an `obju`
  equality; later bounds add these inequalities into their `pol`. In search,
  reuse extension variables per (j,k) pair across nodes and delete per-node
  inequalities on backtrack. Backpropagation needs no proof: the completed
  solution is just `soli`-logged.

### Branching, backtracking and dominance

- **DFS-BAB.** Decide x_{i,a}; on subtree failure log
  `rup ¬(path ∧ x_{i,a})`, so the right branch gets ¬x_{i,a} by unit
  propagation; the parent closes by RUP from both child clauses *(KB:
  2022-gocht-…)*.
- **Dominance (DEE, neighbourhood substitution, S5) is not implied** and
  needs `red`/`dom`: witness x_{i,a} → 0, x_{i,b} → 1 with y literals
  remapped, plus a proof that the objective does not worsen *(KB:
  2023-bogaerts-…)*. S5/S6 research. *Inference.*

### HBFS, CABS and parallel search

- Every derived constraint is a nogood over decision literals, so
  derivations are path-local. Sequential HBFS logs clauses as nodes close; a
  suspended node's parent clause follows once its children close. Nothing
  new is needed. *Inference.*
- **Parallel.** Each worker writes a fragment deriving ¬P for each closed
  path P. A merger writes every `soli` first **in decreasing cost order**
  (soli checks feasibility against earlier improving constraints, so a worse
  solution after a better one fails), renumbers IDs or uses hint-free `rup`,
  namespaces extension variables per worker, and orders fragments
  children-before-parent, ending with the root combination. A `pol` citing
  an older soli constraint stays sound if it cites the final, strongest one.
  This mirrors DRAT cube-and-conquer concatenation (Heule et al., SAT 2016,
  *from memory*). Unpublished for VeriPB: *Inference*, research.
- **S6 v1:** sequential DFS only. Parallel proofs are a later research item.

## Q3. What S1/S2 must record or expose so S6 needs no restructuring

1. **Stable original identities.** Literals are keyed by original (node,
   option) and (edge, a, b). Keep the original tables (pbqp-002 does) and map
   every internal edge, including RII-created ones, to original endpoints.
2. **Exact arithmetic.** Checked i64 costs; certificate and big-M sums in
   i128. Only i64 is certified (D2).
3. **Typed EPTs.** Every cost move is (edge, endpoint, option, amount) or
   (node → c₀, amount); nothing opaque rewrites a matrix. The trail, or copy
   diff, can list the Δ changed since a checkpoint.
4. **Typed prunes.** prune(node, option, reason), with reason ∞ unary, ∞
   support (edge, partner), cost bound (c₀, c′, UB used), decision, or
   dominance (witness).
5. **Typed eliminations.** RI, RII or RM with the node, its domain then, its
   neighbours, and the produced edge id and matrix.
6. **Replayable decision paths** of (node, option, =/≠). Open, branch, close
   and fail events carry the path id, c₀ and the UB in force.
7. **Solutions as complete original-id assignments, the only UB source.** In
   proof mode a warm start must be a solution, and assumptions become unit
   constraints in the OPB.
8. **A zero-cost observer**, statically dispatched with a no-op default
   (D6). Events carry a worker id.

## Q4. Local search on pairwise WCSP, MRF and PBQP

- **ICM / min-conflicts** (Besag 1986, *from memory*) moves each node to its
  best option given its neighbours; minima are poor, so it needs restarts or
  perturbation. Kappes et al. (<https://arxiv.org/abs/1404.0533>) *(paper)*
  find LP and ILP methods competitive; their ICM numbers were not checked.
- **Tabu.** TabuCol (Galinier & Hao 1999, *from memory*) keeps an n×d
  move-delta table updated in O(deg·d) per move, with randomised tenure and
  aspiration. toulbar2's initial-UB methods are INCOP's IDWalk (`-i`; Neveu,
  Trombettoni & Glover, CP 2004, *from memory*), PILS and LR-BCD (low-rank SDP
  rounding) (<https://toulbar2.github.io/toulbar2/userdoc.html>) *(doc)*.
- **UDGVNS** (Ouali et al., AIJ 2020,
  <https://doi.org/10.1016/j.artint.2019.103194>) *(paper)*, toulbar2 `-vns`,
  is LNS with the exact solver as repair. It unassigns k variables from one
  tree-decomposition cluster (adding adjacent clusters if k is larger), fixes
  the rest to the incumbent, and rebuilds them by LDS with soft arc
  consistency, stopping at the first improvement. k resets to k_min on
  success and grows otherwise (Add1/Jump) while cycling clusters. The
  discrepancy limit grows (Mult2), and it is complete at maximal k and
  discrepancy. It had a far better anytime profile than DFBB and LDS on 114
  hard instances, and nearly matched DFBB on proofs (1421–1430 against 1442
  of 1669 solved). Random neighbourhoods (VNS/LDS+CP) are much weaker.
  toulbar2 defaults: k_min = 4, kinc = Add1/Jump *(doc)*.
- Other primal sources: VAC-based probing (`-rasps`) *(doc)*, TRW-S or BP
  labelings (S7), and MRF fusion moves (Lempitsky et al. 2010, *from
  memory*). α-expansion needs metric costs, so it does not fit general PBQP.
- **PBQP-specific:** beyond LLVM's RN only Hames & Scholz's heuristic was
  found, and no PBQP local-search paper (**unverified** absence);
  register-allocation metaheuristics exist outside PBQP
  (<https://arxiv.org/abs/1409.7628>) *(paper)*.

**Incremental evaluation** (*Inference*, standard):

- Per node keep gᵢ(a) = cᵢ(a) + Σ_{j∈N(i)} C_ij(a, x_j) as the pair
  (∞ count, finite sum). Moving j from b to b′ does
  gᵢ(·) += C_ij(·, b′) − C_ij(·, b) for each neighbour, O(deg·d) per move and
  O(Σ dᵢ) memory.
- Compare lexicographically on (∞ violations, cost): big-M risks overflow
  and general WCSPs lack a guaranteed feasible start. Atlantis also orders
  violation first *(KB: topics/search/constraint-based-local-search)*.
  Strict feasibility can be an option (register allocation always has spills).

**PBQP-specific opportunity.** Neighbourhoods inducing a forest or
treewidth ≤ 2 are solved *exactly* in polynomial time by the S1 RI/RII
engine: free "tree-block ICM" moves beside B&B-solved clusters. *Inference.*

## Recommended basic S4 plan

1. **Descent plus tabu** on gain vectors: ICM/min-conflicts with random
   restarts, then TabuCol-style tabu. Seeded and iteration-budgeted in
   deterministic mode.
2. **LNS through the existing solve API.** Fix nodes outside S to the
   incumbent via D7 assumptions, warm-start with the incumbent, require
   strict improvement, and cap nodes or discrepancies. S is a BFS ball around
   high-gain nodes or a tree-decomposition cluster, with k adapted
   DGVNS-style. Forest or series-parallel S goes straight to RI/RII.
3. **Shared incumbent (D12).** B&B solutions seed LS and LNS, and theirs
   tighten the B&B UB. A primal portfolio member is just a configuration.
4. **No primal-side proofs.** Under S6 each improving solution is
   `soli`-logged; LNS sub-solves are never logged, since their optimality
   claims are unused. *Inference.*

**What S1/S2 must provide for this:** adjacency iteration yielding
(neighbour, edge id, orientation); O(1) oriented entry access C(a,b) on
interned matrices; solve with assumptions, warm start, node and discrepancy
limits and LDS; the atomic incumbent plus solution store; per-worker seeded
RNG; and a min-fill elimination-order or tree-decomposition helper (perhaps
from campion-graph).

Assumptions-based LNS costs O(n + m) setup per iteration but needs no new
API. Only if profiling shows setup dominating, add sub-instance extraction (a
small instance sharing interned matrix handles, with overlaid unaries and an
id map). No general "graph view" trait up front. *Inference.*

## Unverified or open items

VeriPB/CakePB coefficient precision and `=` IDs; RUP for the RII triangle
marginals; OPB size of (a) on ProteinDesign and CELAR; the parallel merge
scheme; the two absences above; and the "from memory" citations.
