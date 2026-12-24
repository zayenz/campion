# PBQP solver

This brief records the plan agreed with the user on 2026-11-04 in an
interview on branch `plan/pbqp`. It was revised on 2026-11-08 after S0, when
S1 and S2 were planned together and S3, S4 and S6 were given basic plans.
It was revised again on 2026-11-10, after S2, with the measured gap to
toulbar2 ([toulbar2-gap.md](background/toulbar2-gap.md)), when the order
of the remaining stages and the compiler corpus were settled.
It is the authoritative synthesis for the area. Background research, with
sources, is indexed under [Background](#background).

## Objective

Build Campion's first solver, for Partitioned Boolean Quadratic Programming
(PBQP). It is a research-grade solver with a pluggable architecture, both
exact and heuristic, parallel, and usable from Rust, Python and C++.

PBQP minimises Σᵢ cᵢ(xᵢ) + Σ₍ᵢ,ⱼ₎ Cᵢⱼ(xᵢ, xⱼ) over finite domains. Costs
may be ∞, and those choices are forbidden. Compilers use it for register
allocation (LLVM's `-regalloc=pbqp`, libFirm) and instruction selection. It
is the same problem as a weighted CSP or cost function network restricted to
unary and binary functions, and as MAP inference in a pairwise MRF.

**Priority.** Both uses matter, but research comes first. The exact solver
leads, and the heuristic serves as a component of it as well as a standalone
mode. Compiler use follows from the same core.

Observable success:

- Two benchmark tracks run from one reproducible harness.
  - On the pairwise cost function network and MRF sets (CELAR,
    ProteinDesign, PIC2011 and OpenGM order-2 families), the exact solver
    tracks and closes its gap to toulbar2 over the stages.
  - On a Campion-built suite of compiler PBQP instances, it beats toulbar2
    outright by exploiting PBQP structure.
- Every reported optimum and infeasibility agrees with a brute-force oracle
  and an independent checker on small instances, and with toulbar2 on
  benchmark instances.
- Exact lower bounds come with a reparametrisation certificate that can be
  checked cheaply. From S6 on, results come with VeriPB proofs.
- Python and C++ users can build, solve, warm-start and observe solves with
  the same semantics as Rust.

## Boundaries and non-goals

- Cost functions are unary and binary only. Higher-arity functions, global
  cost functions and general WCSP modelling are out of scope. A converter may
  reject non-pairwise input or, later, binarise it.
- This area does not decide Campion's crate structure, shared
  infrastructure or binding mechanism. Those belong to
  `docs/architecture.md` and the `structure` area, which also records how the
  two areas divide the work. Where this brief needs them, it states its
  assumptions under [Open questions](#open-questions).
- The design must not copy LLVM's data structures. LLVM, KAPS and toulbar2
  are references and baselines, not templates.
- Campion builds its own instances. It does not redistribute SPEC-derived
  instances or any corpus whose licence forbids redistribution.
- Commercial MIP and QP solvers such as Gurobi and CPLEX are neither
  baselines nor dependencies (settled 2026-11-10). The baselines are toulbar2
  and LLVM's heuristic.

## Terms

- **Node / option.** A PBQP variable and one value in its domain. Domains
  are `0..dᵢ`, and options may carry labels.
- **Edge.** An unordered pair of nodes with a dᵢ×dⱼ cost matrix, stored in
  one canonical orientation.
- **∞.** A distinguished absorbing cost: ∞ + x = ∞. There is no −∞.
- **c₀.** The constant (zero-arity) cost. After normalisation it is the
  current lower bound, as in toulbar2.
- **Δ (reparametrisation).** A per-edge, per-endpoint vector of cost moved
  between an edge and its endpoint's unary costs. The effective edge cost is
  C(a,b) − Δᵢ(a) − Δⱼ(b). Together with the per-node amounts moved into c₀,
  Δ is a feasible point of the dual of the local-polytope LP.
- **EPT.** An equivalence-preserving transformation: it moves cost between
  c₀, the unary costs and the edges without changing the cost of any
  complete assignment.
- **Instance.** The immutable, checked model the builder produces
  (`crates/campion-pbqp/src/model.rs`). It keeps the caller's tables and the
  normalised tables.
- **Working state.** The solver's mutable state for one search: an overlay
  on an `Instance` that holds domains, Δ, reparametrised unary costs, c₀ and
  graph structure. It shares the instance's tables and never copies them.
- **EPT kernel.** The few operations that are the only writers of the
  working state (D16).
- **Decision.** A branching constraint, `Assign(node, option)` or
  `Remove(node, option)`. Assumptions are decisions applied at the root.
- **Reductions.**
  - R0: degree-0 elimination.
  - RE: removing an independent edge, one with a constant matrix after
    normalisation.
  - RI and RII: degree-1 and degree-2 elimination.
  - RM: functional merge (Buchwald et al. 2011).
  - RN: a heuristic decision at a node of higher degree.
- **Early and late decision.** In early-decision RN, the RN node's option is
  chosen when it is reduced. In late-decision RN (LLVM), the node is
  disconnected and chosen during backpropagation.
- **Decision path.** The sequence of decisions from the root. It is the unit
  of work for DFS, HBFS, work stealing and determinism.

## Settled decisions

### D1. Research first, with two benchmark tracks

The exact solver is the lead deliverable. Success is measured on two
tracks, as described under Objective.

### D2. Cost type: generic, with i64 as the primary type

The core is generic over a `Cost` trait, which covers:

- saturating addition with ∞
- subtraction of a finite cost from a cost, where ∞ − x = ∞
- comparison, zero and ∞

There are two concrete instantiations. `i64` is the primary type with
guaranteed exactness, and only exact results are certified: i64, i128
since pbqp-125 and `Lex<K>` since pbqp-127, through a fold into integers
(below). `f64` is supported
but not certified. Python and C++ see two concrete graph and solver types
selected by dtype.

Wider exact costs (user, 2026-11-22, after an outside report on compiler
layout selection whose folded six-priority costs reach about 6.6e27):

- `i128` becomes a second exact integer type, with ∞ as `i128::MAX` and the
  same construction range rule. Callers choose it explicitly, through the
  library type or a CLI and bench selector. i64 stays the default and never
  promotes automatically; an instance that does not fit i64 gets the typed
  range error, which names the selector.
- A lexicographic cost holds i64 components compared in priority order, and
  the cost type and its storage are generic. `Lex<K>` is the fixed-width
  `Copy` form; library code chooses any K. The CLI and bench ship a few
  sizes and pick the smallest that holds an instance's priorities, padding
  the missing trailing components with zeros. A heap-allocated form, for
  priority counts chosen at run time, follows by relaxing `Cost`'s `Copy`
  requirement without slowing i64. Its order (decided 2026-12-12 after the
  external review): the `Lex` trailing-range task first makes trailing
  overflow a typed failure (numeric rules below); pbqp-128 then specifies
  widthless zero and infinity, the rejection of mixed widths and buffer
  reuse, and relaxes `Copy`; pbqp-129 prototypes the heap form inside PBQP
  at a width beyond the shipped sizes and measures retired instructions,
  allocations and nodes before formats and the CLI use it. Until then the
  padded shipped widths and the i128 route serve wide instances.
- Each type is certified only once its proof task lands. Until then proof
  mode refuses it with a typed error before writing any file. The bindings
  keep their i64 and f64 dtypes.
- i128 is certified since pbqp-125 (user, 2026-12-01): its exact solves,
  LNS and fusion write proofs as i64's do, while the Δ-certificate and the
  root certificate stay i64-only. A step whose number leaves the proof's
  range is the typed error `ProofError::CoefficientRange` (D19).
- `Lex<K>` is certified since pbqp-127 (user, 2026-12-09). Proof mode logs
  the lexicographic search through one linear fold, with weights of the
  proof's own that count each table's range together with 0, so no
  normalised entry folds below 0; they may differ from `convert --fold`'s.
  The model is the folded instance's. The log checks each order fact about
  working costs that a step rests on, and stops with
  `ProofError::FoldReach` where the fold does not keep one; a fold out of
  range is refused before writing with `ProofError::FoldRange`. DFS, HBFS,
  restarts, RII, RM, DEE, LNS and fusion are covered; VAC stays refused. A
  stopped solve's proof concludes the fold of the root's bound, under HBFS
  too.

Numeric rules:

- i64 represents ∞ as `i64::MAX`.
- A trailing component of `Lex<K>` has no infinity of its own, and the
  builder's per-component limit bounds it only with an engineering margin,
  not a proof. A trailing component that would leave i64 is a typed failure
  of the solve, never a silent clamp, and an algorithm whose correctness
  rests on scalar magnitude bounds accepts only scalar costs or checks each
  component (decided 2026-12-12 after the external review; the `Lex`
  trailing-range task, which also records this in ADR 0012).
- Construction returns a typed error for any instance whose finite costs,
  summed over its worst assignment together with the normalisation offset,
  could reach the sentinel.
- f64 uses IEEE infinity and compares costs exactly in S0. An f64 `Optimal`
  means best under floating-point arithmetic, and it is never certified. S2
  sets the tolerance for comparing against bounds (open question 8).
- A reader that targets i64 scales decimal and float costs by a power of ten
  and records the digits on the instance. The default is 6 digits and the
  caller can change it. A reader that targets f64 keeps the values.
- An f64 solve computes in the normalised scale. Its `Optimal`, its pruning
  and its lower bounds hold under that arithmetic. When costs span more than
  f64 precision, normalisation and cost moves can round away distinctions
  between assignments. For example, with −1e16 beside unit costs, an f64
  `Optimal` or lower bound can then be wrong by more than ε in the caller's
  scale. Callers who need exact results use i64 (clarified on 2026-11-09).

### D3. ∞ and negative costs

- Input may contain negative finite costs, which arise as coalescing
  benefits in register allocation. Internally the solver normalises to
  non-negative costs plus the offset c₀, and it reports costs in the
  caller's original scale.
- Search prunes against a dynamic top, top = min(UB, ∞).
- If every assignment costs ∞, the result is an explicit `Infeasible`
  status, never an ∞-cost "solution".

### D4. Representation

- The `Instance` built in S0 stays immutable: interned vectors and dense
  row-major matrices, with the original and normalised tables. Solvers read
  it and never change it.
- The working state is a trailed overlay on the instance (D15, D17). It
  holds:
  - sparse adjacency with stable node and edge ids, and edge disconnection in
    O(1) that can be undone in LIFO order;
  - a Δ vector per edge endpoint;
  - cached reparametrised unary costs, because reading them through Δ costs
    O(degree);
  - domains as one bitset per node;
  - c₀.
- Each interned matrix gets metadata when it is interned:
  - row and column ∞ bitmasks, which hard propagation reads;
  - zero, constant or independent;
  - has-∞;
  - structural kind, such as "∞ on the diagonal" (interference) or
    functional (for RM);
  - the information behind LLVM's `WorstRow`/`UnsafeRows`.
- Three things create new matrices: merging parallel edges once at solver
  setup, RII and RM. Matrices that RII and RM create live in a per-worker
  arena that is released in LIFO order on undo.
- Sparse and structured matrix storage may come later behind the same
  matrix interface, if benchmarks warrant it.

toulbar2 stores binary functions the same way, as a base matrix minus
trailed per-endpoint deltas (see
[propagation-and-bounds.md](background/propagation-and-bounds.md) §3).

### D5. Configurable architecture behind a concrete surface

The solver is built from these components, selected by configuration:

- **Reduction rule:** R0, RE, RI, RII, RM.
- **Propagator / bound:** hard ∞ propagation, NC, AC*, and later DAC, EAC,
  DEE and VAC, all on the shared Δ state (D16).
- **Brancher:** variable and value choice, in d-way (assignment) or binary
  (assign/remove) mode.
- **Search strategy:** DFS, LDS, HBFS, and later beam search (D17).
- **Primal heuristic:** RN variants, local search, LNS.
- **Observer:** statistics, solution and bound events, proof log (D19).

Each search node runs the propagation engine until its stopping policy says
stop (D16), with reductions as one of its priority classes, then branches. The RN heuristic seeds the initial upper bound, and its
selection rules are available as variable orderings. The default ordering is
chosen by measurement on both tracks, not inherited from RN (D17).
Eliminated nodes are restored by backpropagation at leaves.

**Public extension surface (decided 2026-12-12 after the external review).**
The components above are internal seams, not public traits. Callers extend
a solve through the concrete `exact::Config` with its named ids and text
form, assumptions, warm starts, limits, the typed `Observer` and the
portfolio interface (`crates/campion-pbqp/src/exact.rs`). There are no user
propagation kernels and no foreign branchers or heuristics: they would
expose the reversible working state and threaten proof coverage (D9). A
narrow hook is added only for a named experiment that cannot use those
inputs; a concrete brancher request from a caller reopens this decision.

### D6. Dispatch: static core, with `dyn` only for observers

- The core uses generics with static dispatch, so inner loops are
  monomorphised.
- A registry of named, pre-instantiated configurations is reached through
  enum dispatch from the CLI and the bindings. Their type keeps the name
  `Config`, because its values are named presets with registry ids and a
  text form (decided 2026-12-12 after the external review; pbqp-139
  documents it in `docs/conventions.md`).
- The only `dyn` surface is `&mut dyn Observer<C>`, for callers such as the
  bindings that cannot be generic. Python and C++ callbacks are observers.
  The earlier plan for a `dyn` adapter that lets external plug-ins act as
  branchers and heuristics is withdrawn (D5).

### D7. Incremental use in v1: assumptions and warm start

- Callers edit through the builder, and the solver reads an immutable
  instance with stable ids. A change journal for reuse across edits is S7.
- Each solve call accepts assumptions (fixing a node, forbidding options),
  an optional warm-start solution or upper bound, and limits. Limits include
  node counts and, from S4, a discrepancy limit, so LNS can call the same
  solve (D10). The discrepancy limit is a PBQP solve option, not a change to
  `campion_core::Limits`.
- Solves are anytime: callbacks report every improving solution and every
  lower-bound improvement.
- Keeping reductions and bounds valid across graph edits, through
  LLVM-style listeners, is deferred to S7.

### D8. Native `.pbqp` format plus converters

- Campion has a small, versioned, line-based native text format, read
  transparently when gzipped. It supports exact integer or decimal costs,
  `inf`, optional node and option labels, and matrices shared by reference.
- A written grammar and specification ship with the reader in S0.
- Readers: LLVM `.pbqpgraph`, pbqp-papa JSON, pairwise `.wcsp` and `.cfn`,
  and pairwise UAI. Writers: `.pbqp`, `.wcsp` and `.cfn`, so toulbar2 can run
  the same instances.
- The runner adapter reads every format the crate reads, not only `.pbqp`.
- OpenGM hdf5 is deferred to S7. It is read directly by a Rust reader, which
  makes libhdf5 a system build dependency of the library and the wheels
  (user decision, 2026-11-10).

The format is specified in `crates/campion-pbqp/formats/pbqp.md`.

### D9. Layered correctness, with VeriPB as a later stage

From the first stage:

- a brute-force oracle;
- an independent checker that recomputes cost and feasibility from the
  original model;
- property-based generators (proptest);
- metamorphic tests:
  - option and node relabelling;
  - adding a constant to a node vector or edge;
  - splitting an edge into two parallel edges;
  - transposing edge orientation;
- differential tests against toulbar2.

From S2, each lower bound comes with a Δ-certificate, the final
reparametrisation. It is an LP dual solution, checked in polynomial time by
confirming that every reparametrised cost over the live options is
non-negative. It proves that every assignment within the current domains
costs at least c₀. Removed options are justified separately by their recorded
prune reasons (∞, a decision, or the UB bound), which S6 turns into proof
steps. Certificates are produced and checked for i64 only (D2). S2 attaches
the root certificate to Rust results; the bindings report only the lower
bound until a later task fixes the certificate's shape. Full VeriPB proof
logging for reductions, EPTs and branch and bound is S6. Once S6 lands,
each new propagator, reduction or search strategy comes with its proof
justification in the same task, or proof mode refuses it until a follow-up
adds one (settled 2026-11-10). The Observer
interface is designed for it from the start (D19). We found no existing
certified WCSP solver, so this is treated as a research contribution.

### D10. Heavy primal side

The upper-bound side covers:

- reduction-based heuristics with early- and late-decision RN;
- pluggable RN node selection: LLVM's rule (conservatively allocatable
  nodes first, then spill cost and degree compared
  lexicographically), cost/degree ratio and max
  degree. The named S1 configurations are `pbqp.rn_llvm` (late decision,
  LLVM's rule, the baseline), `pbqp.rn_early_llvm` and `pbqp.rn_early_ratio`;
  the selection rules double as variable orderings in search (D17);
- RM;
- beam RN: beam search along the RN order, where width 1 is early-decision
  RN (S4, see D17);
- local search: ICM/min-conflicts descent with restarts, then tabu search,
  on per-node gain vectors;
- LNS that uses the exact core on neighbourhoods.

The basic S4 plan:

- Gain vectors store, per node and option, the pair (∞ count, finite sum).
  A move updates its neighbours in O(degree·d). Moves are compared
  lexicographically, violations first, rather than with a big-M penalty.
- LNS follows toulbar2's UDGVNS. The neighbourhood is a tree-decomposition
  cluster or a BFS ball, and its size k adapts. The solver fixes every node
  outside the neighbourhood with D7 assumptions, warm-starts with the
  incumbent and caps nodes or discrepancies. A neighbourhood that forms a
  forest or has treewidth ≤ 2 goes straight to the RI/RII engine and is
  solved exactly.
- Extracting a separate sub-instance for LNS is built only if measurements
  show assumption setup dominating.
- Local search and LNS share the incumbent with branch and bound (D12).
- S4 needs a min-fill elimination order and tree decomposition. It is built
  as an ordinary `campion-graph` algorithm, with that crate's tests, docs
  page and maturity, and PBQP calls it on its interaction graph (settled
  2026-11-10). Component decomposition in S5b can reuse it.

Detail: [primal-and-proofs.md](background/primal-and-proofs.md) Q4.

### D11. Corpus

- Seeded, deterministic generators live in the repo:
  - uniform random (S0);
  - register-allocation-like: chordal interference, register classes,
    aliasing, spill and rematerialisation options, coalescing;
  - instruction-selection-like DAGs;
  - grid/MRF.
- Small fixtures live in the repo.
- Compiler instances are dumped from a debug LLVM build over the LLVM
  test-suite and other open-source code.
- Large corpora live in a separate data repository, as release assets, with a checksummed manifest that records provenance and
  licence, and a fetch script.
- Publishing the compiler PBQP suite is an explicit goal.

### D12. Parallel from the start: portfolio plus work stealing

- Every open subproblem is a decision path plus its lower bound (D17).
- Workers own their search state and rebuild stolen nodes by replaying the
  path.
- All workers share an atomic incumbent UB. Its cost is an `AtomicI64`
  updated with `fetch_min`, and the assignment sits behind a lock. f64 costs
  are non-negative after normalisation, so their bit patterns order like
  integers and the same scheme works on `to_bits`.
- The incumbent is versioned. Each accepted change increments an epoch, so
  workers adopt a new incumbent at their next safe point by comparing epochs,
  and shared items can name the epoch they depend on. Its assignment can be
  read cheaply, without copying, for solution-guided value ordering and as
  the LNS source.
- **Offer before you prune.** A worker prunes only with bounds read from the
  incumbent, and offers each solution it finds before using that solution's
  cost as a bound. An exhausted search then proves the incumbent optimal. An
  offer's cost comes from evaluating the assignment against the original
  instance, never from the search's running c₀.
- Optimality and infeasibility are conclusions from coverage, never a
  worker's label. The basis is either a complete search exhausted under
  incumbent bounds, or an explicit, checked combination of covered
  subproblems and lower bounds. Detecting termination in the work pool is a
  proof step, and its tests use adversarial interleavings.
- Shared items state their authority: certified, guarded or advisory. Only
  certified items, or guarded items whose guard still holds, prune or count
  towards closure. The guards are D17's cutoff and assumption scopes, so a
  removal derived under UB u holds at every cutoff ≤ u. Advisory items steer
  ordering only.
- A portfolio is an ordered list of worker values, truncated by the thread
  count. Each value names its strategy and options, its phase eligibility and
  the smallest thread count that includes it. The list is a value in the D6
  registry with a text form, so experiments need no rebuild and no enum per
  experiment. Diversity comes mainly from restart policy and value choice,
  especially solution-guided values, rather than from seeds alone.
- Workers are long-lived. They keep their search state and learned
  statistics when allocation moves compute between them, they can be parked
  without being destroyed, and they take in shared items at safe boundaries
  without discarding that state. A guarded root removal enters a live state
  as a restriction, not an assumption: the state imposes it again after every
  undo and replay past it (open question 16). Work splitting runs within a
  configuration.
- A deterministic mode, with fixed splitting and reproducible results and
  statistics, is required for tests and benchmarks (D18).
- No global mutable state is allowed, and solver state is `Send`.

The basic S3 plan, in order (settled 2026-11-10):

1. Sequential HBFS on the open-node record and path-prefix store (D17),
   which are built here as their first consumer.
2. A portfolio sharing the atomic incumbent.
3. Parallel HBFS as master and workers, where the HBFS open list is the
   work pool (Beldjilali et al., CP 2022). Workers run DFS probes bounded by
   nodes and return their open nodes.
4. Deterministic mode as bulk-synchronous HBFS rounds: the k best open
   nodes go out, each worker probes to a node limit, and open nodes and
   incumbents merge at a barrier in task order (open question 14).

DFS work stealing by path replay on the thief is delayed to S7, not dropped.
It reuses the same path store and open-node record. Proof mode runs
sequentially until parallel proofs can be merged (S7).

Detail: [search-and-state.md](background/search-and-state.md) §4.

### D13. Bindings and API shape

The binding mechanisms come from the workspace work: Python uses PyO3 in
`campion-python`, and C/C++ uses Diplomat in `campion-ffi`. Both bindings
have the same builder and solve semantics:

- Graph builder: add nodes with cost vectors and edges with matrices, with
  optional labels.
- `solve(graph, config=..., time_limit=..., assumptions=..., warm_start=...,
  on_solution=..., on_bound=...)` returns a result. The result holds:
  - the status (`Optimal`, `Feasible`, `Infeasible`, `Unknown`);
  - the assignment and its cost;
  - the lower bound;
  - statistics;
  - the certificate when available.
- Python uses NumPy arrays for vectors and matrices. Float64 arrays use
  `math.inf` for ∞, and int64 arrays use the constant `campion.pbqp.INF`, which
  equals the i64 sentinel. The int64 or float64 instantiation is chosen by
  dtype. Python callbacks are the observers `on_solution` and `on_bound`.
- C++ gets observers for solutions and bounds. Custom branchers and
  heuristics are offered in neither binding (D5).
- A CLI solves, converts, generates, checks and benchmarks instances.

### D14. Staged roadmap

Each stage ends with something measurable. The benchmark harness grows from
S1 onwards.

**Order (settled 2026-11-10).** Stage labels name content, not order, and
keep their meaning in earlier records. After S2 the order is:

1. S5a and S0c together (done);
2. the per-node speed-ups that the S5a profile found (2026-11-10): residual
   full supports in DAC and EAC, and cheaper hard propagation;
3. S6;
4. S3;
5. S4;
6. S5b;
7. S7.

**Amendment (settled 2026-11-14).** The order above stays for S3, S4 and S7,
but S5b's bound work no longer waits for them. Restricted DEE (`pbqp-079`),
VAC at the root (`pbqp-081`), the interchangeable-register and colouring-core
investigations (`pbqp-085`, `pbqp-086`), CABS/DP search (`pbqp-087`, later
closed without implementation), the
fragmentation measurement (`pbqp-088`) and bucket elimination (`pbqp-102`)
depend only on the exact engine and the elimination order of `pbqp-070`, and the harness tasks `pbqp-069`,
`pbqp-070` and `pbqp-073` depend only on what is built. They run beside S3.
The reason is the recorded evidence: the pairwise track is solved, and five
compiler instances stay at the root bound under every configuration
([toulbar2-gap.md](background/toulbar2-gap.md)), so the bound limits both
tracks and parallel search multiplies an engine whose bound is the limiter.

**S5b scope and S7 order (decided 2026-12-12 after the external review).**

- The S5b study (pbqp-089) waits for the root-only RII re-evaluation
  (pbqp-133), the LAP proof (pbqp-137) and the configuration text form with
  its `--solver` override (pbqp-106), not for optional experiments. Its
  contenders are the default, LAP, RII at the root, RII throughout and VAC
  to depth 2, each measured under its own id; switches are not assumed to
  compose. It ranks on the three equally weighted tracks, reports the hard
  track separately as a stress test, and may choose a compiler-specific
  preview while the global default stays.
- Decomposition during search (pbqp-132, after the root split pbqp-131) and
  register symmetry during DFS (pbqp-134) are optional experiments with
  their own results; the study includes them only if they have landed.
  Fusion label alignment (pbqp-135) is parked behind pbqp-134. CABS/DP
  (pbqp-087) is not built; D17 keeps the idea.
- From S7, the hard-track diagnosis (pbqp-095) runs without waiting for
  S5b. It classifies the misses against matched toulbar2 runs and tries a
  root-only TRW-S bound only if root gaps dominate. DFS work stealing
  (pbqp-091), parallel proof merging (pbqp-092, also behind proof-check
  cost, pbqp-138), reuse across edits (pbqp-094) and structured matrices
  (pbqp-096) are parked behind it. Closing OpenGM HDF5 input (pbqp-093) is
  proposed and waits for the user, because it would reverse the decision of
  2026-11-10 in D8.
- Outcome of pbqp-095 (2026-12-24, [hard-track.md](background/hard-track.md)
  §7). Root gaps dominate: of the 14 misses, 9 are root gaps (six
  ProteinFolding instances, 1UBI.13p.19aa, grid20x20.f10, had14), 3 late
  incumbents (CELAR6-SUB4, CELAR7-SUB3, graph06) and 2 slow searches.
  A root-only integer TRW-S prototype passes the Δ-certificate checker. On
  the root gaps it never passes VAC when started from the EDAC root, and
  adds at most 4 to the ProteinFolding bounds when started from the VAC
  root, far below the build criterion, so **no root TRW-S step is built**.
  Root VAC already leaves less than 2% on the six ProteinFolding instances
  and 1UBI.13p.19aa; pbqp-089's stress report should include it.
  On grid20x20.f10 and had14 VAC and TRW-S stop at the same bound, 77–78%
  below the best known cost; for had14 the LAP clique slot is the existing
  candidate. A warm-start run on the three late incumbents is proposed as a
  follow-up. The result gives no reason to unpark pbqp-091, pbqp-092,
  pbqp-094 or pbqp-096: none of them addresses a root gap or a late
  incumbent.

The reasons:

- The gap to toulbar2 is mostly bound and ordering
  ([toulbar2-gap.md](background/toulbar2-gap.md)).
- Proof logging lands while every propagation step is still an EPT, so later
  features arrive with their proof steps rather than being retrofitted (D9).
- Parallel search then multiplies a strong sequential engine.

**S1 and S2 are designed together.** S1's working state is S2's search
state, and S1's reductions are the operations S2 runs during search. S1
builds the working state to D15–D19, even though S1 does not search yet.

**Maturity (settled 2026-11-08).** Following the graph and path-search
areas, new algorithms are built in ordinary modules, not under
`experimental::`. Each solver gets its `algorithms.toml` entry, at
experimental, in the task that makes it runnable; a promotion task only
raises it to preview, with recorded results, a documentation page and CLI
access (`docs/architecture.md`, Maturity; user decision of 2026-11-14,
`structure-012`). Bindings expose an algorithm only
after it is promoted.

| Stage | Content | Exit criterion |
| --- | --- | --- |
| S0: model and I/O *(done)* | `Cost` trait (i64, f64); instance and builder; interning; `.pbqp` reader, writer and spec; converters (LLVM, pbqp-papa, wcsp/cfn, uai); brute-force solver; independent checker; uniform generator; proptest setup | Met |
| S0b: corpus and runner *(done)* | Register-allocation-like, instruction-selection-like and grid/MRF generators (D11); the runner adapter reads every supported format (D8) | Each generator gives identical instances for a seed on every platform, and its instances satisfy the generator's stated structure; the runner solves a fixture of each format; met |
| S0c: compiler corpus | A pipeline that dumps PBQP graphs from a debug LLVM build (`-regalloc=pbqp -pbqp-dump-graphs`) over the LLVM test-suite and other open-source code, never SPEC; a separate corpus data repository with release assets and a checksummed manifest recording each program's provenance and licence (D11, question 5); a campion manifest that fetches a compiler-track subset | The compiler track runs from the harness on dumped instances, and the default-ordering comparison in S5a uses them |
| S1: working state, reductions and heuristic *(done)* | Working state (D4, D15): parallel-edge merge, matrix metadata and ∞ masks, adjacency with orientation, the EPT kernel, the trail with mark/undo and typed observer events (D19). R0, RE, RI, RII and RM as kernel operations; early- and late-decision RN with pluggable selection; backpropagation; benchmark harness v1; promotion to preview; minimal Python and C++ bindings (build, solve, result) | Every reduction preserves the optimum against brute force; undo restores the state exactly; heuristic quality is measured against the LLVM-style configuration on generated instances (instances dumped from LLVM follow with S0c); the bindings run a solve; met on generated instances |
| S2: exact core *(done)* | The propagation engine (D16): hard ∞ propagation, NC with UB buckets, AC* with residual supports, staged deterministic queues. On-the-fly R0, RE and RI, with RII behind a flag. Decisions and `SearchState` with batched replay (D17); DFS branch and bound with d-way and binary branching; Δ certificates (Rust results only; bindings report the lower bound); anytime callbacks; assumptions and warm start; plug-in traits (D5, D6); toulbar2 cross-check; promotion to preview | Optima match brute force and toulbar2 on both tracks' small and medium instances; certificates check; replay is deterministic and sound (D18); first gap-to-toulbar2 baseline recorded; met on the generated and small public instances, with the compiler track's medium instances waiting on S0c |
| S5a: ordering and soft arc consistency *(done)* | Conflict-weighted variable ordering (dom/wdeg, last-conflict); a DAC order and FDAC; EDAC with an iteration budget; the default ordering chosen by measurement on both tracks (D17); a per-node profile after EDAC, since per-node cost is the remaining 1.3–4× factor | The gap study rerun after each step shows the gap closing on the pairwise track; optima and certificates still check; met, with `pbqp.dfs_bab_wdeg_edac` the default. Its profile led to the per-node speed-ups scheduled before S6 |
| S6: proof logging *(first step done)* | Two steps, for sequential DFS (D19). First: the local-polytope OPB encoding and VeriPB logging of Δ certificates, UB pruning, backtracking and RI, with proof mode refusing RII and RM. Then: `red` proofs for RII and RM eliminations (question 11). From here on each new feature lands with its proof step (D9) | Proofs check with VeriPB on the benchmark subset after each step; overhead measured. VeriPB is the only checker needed; CakePB is out of scope (user, 2026-11-11). First step met: all 18 proofs of `benchmarks/pbqp-proof.toml` check, with overhead measured in primal-and-proofs.md (pbqp-054) |
| S3: HBFS and parallelism | Sequential HBFS on the open-node record and path store; a DFS restart policy for ordering robustness; portfolio with the shared incumbent; parallel HBFS with the open list as the work pool; deterministic mode by bulk-synchronous HBFS rounds (D12) | Speedup curves on both tracks; deterministic mode reproduces results bit for bit; sequential HBFS proofs check. Met: deterministic mode and HBFS proofs (pbqp-066, pbqp-060), and the curves on both tracks, measured under load, with `pbqp.phbfs_wdeg_edac` chosen for promotion (pbqp-067, [parallel-speedup.md](background/parallel-speedup.md)) |
| S4: primal side | Anytime traces and primal-integral recording in the harness; descent and tabu on gain vectors; the D7 discrepancy limit; LNS through assumptions; beam RN; elimination-order helper (D10) | Primal integral and time to best-known solution improve on both tracks. Measured under load (pbqp-077, two tracks, since the layout manifest does not exist yet): met by descent, LNS and fusion against RN, and by `pbqp.portfolio_primal` against the sequential default. `pbqp.dfs_bab_wdeg_edac_ls` meets it except for pairwise time to best-known. Chosen for promotion in pbqp-078: `pbqp.fusion` and `pbqp.dfs_bab_wdeg_edac_ls`. Both choices rest on margins that load could flip. LNS leads fusion on every load-independent count, so a load-free compiler rerun may choose it ([primal-and-proofs.md](background/primal-and-proofs.md)) |
| S5b: further bounds and search | Restricted DEE, with its dominance proof step; VACε at the root and to a depth limit on a scaled instance; VAC-based branching and RASPS upper bounds; the LAP clique bound with its proof (pbqp-100, pbqp-137); decomposition during search (DDS), with the root component split as its depth-0 case (user, 2026-11-23; [decomposition-during-search.md](background/decomposition-during-search.md)), as an optional experiment; from question 15, dynamic interchangeable-register symmetry during DFS (pbqp-085, optional) and a stronger lower bound on the colouring core of flat register-allocation instances. CABS/DP is not built (2026-12-12) | Measured gap closure against toulbar2, ranked on the pairwise, compiler and layout tracks with equal weight, with the hard track as a separate stress report (pbqp-089) |
| S7: later | The hard-track diagnosis first (pbqp-095, not waiting for S5b; done 2026-12-24: root gaps dominate, but TRW-S does not beat root VAC, so no TRW-S step is built); parked behind it: DFS work stealing by path replay (delayed from S3), listener-based incremental reuse across edits, sparse and structured matrices if measurements justify them, and merging parallel proofs; OpenGM hdf5 awaits the user's decision (2026-12-12) | Chosen per item |

### D15. Views: adapt at compile time, materialise the rest

Gecode's views adapt a variable to an interface at compile time and cost
nothing once inlined (Schulte & Tack). Rust generics monomorphise the same
way. The cost is compile time and code size, multiplied by the two cost
types, and `dyn` gives up the inlining. Campion uses views where they remove
a copy from an inner loop.

Build in S1/S2:

- **Orientation** as a zero-sized type parameter on edge kernels, so one
  kernel serves both endpoints of the stored matrix. toulbar2 uses the same
  pattern.
- **The reparametrised matrix** C(a,b) − Δᵢ(a) − Δⱼ(b) over the interned
  base. This is the D4 representation. An entry is ∞ when the base ∞ mask
  says so, not when a subtraction saturates.
- **Live options** as iterators over the domain bitsets, never as
  materialised submatrices.
- **The working state** as an overlay on the immutable instance, which it
  references and never copies.

Materialise once instead of viewing:

- merged parallel edges, at solver setup. AC* on the sum is stronger than on
  the parts, and a summing view would double every access;
- the ×K scaled instance that VAC needs in S5b;
- an LNS sub-instance, only if measurements show it pays (D10).

Skip or defer:

- offset views between original and normalised unary costs, because the
  instance already stores both;
- subgraph views for assumptions, because assumptions are root decisions;
- a `GraphView` trait over which reductions are generic, and connected-
  component views, until a second real implementation exists.

Detail: [propagation-and-bounds.md](background/propagation-and-bounds.md) §4.

### D16. Propagation engine: one dual state, two kinds of propagator

The named soft consistencies (NC, AC*, DAC, FDAC, EDAC, VAC, OSAC) are not
separate bounds. Each is a stopping condition for cost moves within one
state, a dual-feasible point (Δ, u) of the local-polytope LP. Only OSAC, the
LP optimum, has a unique value; the others depend on the order of moves.
Campion therefore unifies the state, not the algorithm. Every bound
algorithm reads and writes the same Δ, unary, c₀ and domain state, and the
certificate is that state.

**Gecode's propagator model applies as it stands.** Gecode models a
propagator as a contracting, weakly monotonic function (Schulte & Tack, CP
2009). It does not require classical monotonicity or idempotence. So the
order of propagation can change the result but not its correctness, and
recomputing a node can reach an incomparable fixpoint. Running to a true
fixpoint is also a choice, not a requirement: the engine may stop early,
for example on a budget or before an expensive stage.

The propagators come in two kinds, and both fit that model:

- **Hard propagation.** Δ is always finite, so an edge's forbidden pairs are
  the ∞ entries of its immutable base matrix. Arc consistency on them runs on
  the ∞ bitmasks from D4. It happens to be monotone and idempotent as well,
  so its result does not depend on order.
- **Cost propagation.** EPT moves are block-coordinate ascent on the LP
  dual. As a propagator for "cost < UB" they are contracting and weakly
  monotonic: they only prune and never remove a cheaper assignment. They are
  not monotone, so the order of execution decides the bound, not just the
  speed.
- **∞ is outside the LP.** No cost move can detect some infeasibilities, so
  hard propagation is needed in its own right, not as a special case of cost
  propagation.

The engine design that follows:

- **The EPT kernel is the only writer:** project an edge to a unary, extend
  a unary into an edge, project a unary to c₀, remove an option. It is the
  single place for trailing, events, certificates and the later VeriPB log.
  Branching decisions and assumptions are kernel operations.
- **Priority classes**, cheapest first: hard propagation, elimination
  (R0, RE, RI, optional RII), NC, AC* (later DAC and EAC), DEE, and finally
  global staged propagators (VAC), which run only when every local queue is
  empty.
- **Deterministic order.** Fixed priorities and FIFO queues, because order
  affects strength (D18). The exception is DAC, whose queue pops the latest
  node in the DAC order first, as toulbar2 does; that order is what bounds
  each run to descending waves (clarified for pbqp-040, 2026-11-10).
- **Incremental wake-ups.**
  - Each edge endpoint keeps a pending set of removed options, like an
    advisor, so AC* repairs only the values whose support was lost.
  - Residual supports are hints and are not trailed.
  - NC indexes nodes in buckets by their largest unary cost, so a rise in c₀
    or a drop in UB revisits only nodes that can now prune.
- **Where propagation stops is a policy.** Each engine configuration states
  when it stops: at a fixpoint of the classes it runs, or earlier.
  - c₀ never decreases and is bounded by UB, which bounds the work on
    integer costs.
  - Explicit budgets bound it further. toulbar2, for example, falls back from
    EDAC to FDAC after 10000 iterations, and VAC stops on thresholds.
  - Stopping early is always sound, because every operation is an EPT or a
    sound prune.
- **UB pruning.** An option with c₀ + c̃ᵢ(a) ≥ top is removed, and a node
  fails when c₀ ≥ top.
- **No message passing inside search.** TRW-S, MPLP and diffusion are kept
  out of the search loop because they create fractional Δ, spread cost so
  zero-cost supports vanish, and need global sweeps after every decision.
  They may later write a warm start into the same state at the root (S7).
- **VAC keeps i64 exactness** by running on an instance scaled by K and
  reporting ⌈c₀/K⌉ (S5b).
- **Redundant global slots** (user decision, 2026-11-11; contract settled by
  pbqp-100). A global bound that no EPT expresses may sit beside the Δ state
  as a slot with its own residual. The LAP clique slot
  (`pbqp.dfs_bab_wdeg_edac_lap`) is the first:
  - *How it adds to c₀.* It reads only the residual unary costs c̃ that Δ
    leaves over the live options, never moves a cost, and its only writes are
    option removals with their own reason. Its value Σ_Q LAP_Q(c̃), summed
    over node-disjoint cliques, adds to c₀: a node fails when c₀ plus the
    slot reaches the top, and otherwise that sum is the floor of the node's
    branches. Forced-pair costs remove each option that c₀, the other
    cliques' values and the clique's least cost with the option price at the
    top. The value comes from the clique duals normalised to a dual-feasible
    point, so it never rests on an incremental re-solve.
  - *When it is recomputed.* At the root and at every search node whose
    propagation ends stable, after VAC, by re-solving each clique from its
    last result with the rows whose costs fell declared. After forced-pair
    removals the node propagates and the slot is evaluated again. A restart
    returns to the root's value.
  - *How the family is chosen.* Once at the stable root, greedily by gain
    (LAP value less the nodes' least residuals) over one candidate clique per
    live seed node of the ∞ graph, until none gains. The family is fixed for
    the search; dropping eliminated nodes below the root only weakens it.
  - *Certificate and proof.* The root certificate carries each clique's
    integral duals, which `Certificate::check` confirms from the instance
    (D9). Proof mode refuses the slot with a typed error until its `pol`
    over clique at-most-one constraints is written.

The S2 baseline is hard propagation, NC with buckets and AC* with residual
supports, plus on-the-fly R0, RE and RI. The path after it, in order of value
per effort, is FDAC and EDAC with a budget (S5a), then restricted DEE, VACε,
and VAC-based branching and upper-bound heuristics (S5b).

**Measured after S2** ([toulbar2-gap.md](background/toulbar2-gap.md)). The
gap to toulbar2 is in node count, not node speed. In plain depth-first
search, EDAC instead of AC* cuts toulbar2's nodes on CELAR6-SUB0 from 1.1
million to 154 and proves cap131 and example, which AC* does not within
60 s. Campion's AC* root bound equals toulbar2's. Per-node cost differs by
about 1.3–4×. This confirms FDAC and EDAC as the first bound steps. DEE,
dichotomic branching and HBFS each gave at most about 2× once EDAC was on.

Detail: [propagation-and-bounds.md](background/propagation-and-bounds.md)
§§1–3 and §5.

### D17. Search state, decisions and restoration

- **Decisions are constraints.** A path holds `Assign(node, option)` and
  `Remove(node, option)`, not branch indices. Weakly monotonic propagation
  can reach a different state on replay, and then replaying "alternative 1"
  could choose a different node.
- **Paths never record eliminations.** Replay derives them again, which
  requires a deterministic engine (D18).
- **One open-node record serves every strategy:** a reference into a shared
  path-prefix store, the lower bound, the depth, an auxiliary key
  (discrepancies or rank), and an optional state snapshot. DFS, LDS,
  restarts, HBFS, work stealing and fixed decomposition all use it. Replay
  is the fallback, and a snapshot is a cache.
- **Restoration** (settled 2026-11-09 after a measured study,
  [state-restoration.md](background/state-restoration.md)). DFS restores by
  trailing. Copying plus recomputation as in Gecode was rejected on our
  cases: undo is 1.5–5.8 % of DFS time, batched replay re-runs expensive AC*
  and reductions, and trailing has the lowest peak memory. Frontier
  strategies use path replay, complete forks or both, chosen per strategy.
  The contracts in §5 of that file are part of this decision.
- **`SearchState`** is an owned value holding the graph, the engine and a
  private trail. It offers:
  - `apply(decision)` and `propagate`, which ends stable, failed or partial;
  - checkpoints scoped to the state's history token, and `undo_to`;
    strategies never hold raw trail marks;
  - `replay(&[decision])`, batched into one propagation run; when a decision
    targets an eliminated node, replay retreats to an ancestor where every
    target is live and never skips the decision;
  - `fork()`, a complete, independent state without history, as the
    snapshot primitive. It owns every mutable field, keeps frozen
    reconstruction data, shares immutable matrices through `Arc`, starts with
    fresh engine queues and residues copied as hints, and rebinds session
    services (observer, worker id, statistics, incumbent). The derived
    `Clone` is not the snapshot primitive.
- **Engine coupling.** The engine reads a forward change feed that undo does
  not write, trusts cached data only under the state's history token, and
  resets created-edge records by identity. AC* residues stay validated
  hints.
- **Storage.** Δ and unary costs live in flat arrays. The trail is packed
  and restores i64 and f64 exactly; root history is dropped at the search
  root. Listable moves (D19) come from a separate optional journal.
- **Conflict-analysis readiness.** Decision ids, typed reasons that can name
  several antecedents, decision-level checkpoints and evidence lifetime are
  settled now (state-restoration.md §5.6). Learning itself is later
  research.

  The shared path-prefix store and the open-node record are built with their
  first consumer, HBFS in S3, not in S2. An open
  node's bound is valid only under its path, assumptions and cutoff.
- **What search can ask of the state:**
  - per-value child bounds c₀ + c̃ᵢ(a), which are free after AC*;
  - `prefix_cost`, the exact cost of the assigned part, kept separate from
    c₀;
  - an optional state key and dominance test, if CABS/DP is ever built
    (see Beam and best-first search below).
- **BAB integration.**
  - The S1 heuristic or a warm start seeds UB before search.
  - Value order prefers the incumbent's option, then the lowest
    reparametrised unary cost.
  - The D10 RN selection rules become variable-ordering plug-ins.
  - S5a adds conflict-weighted ordering: dom/wdeg, which weights each edge
    by the failures it caused, and last-conflict, which branches again on
    the node of the last failure. toulbar2 uses both by default. Under AC*
    they let toulbar2 prove CELAR6-SUB1 in 3.4 s, which its plain EDAC
    search cannot do in 60 s.
  - LLVM's rule ranks nodes by the cost of the spill option, which means
    nothing outside register allocation: max degree proves `example` in
    1.3 s where the LLVM rule does not finish in 60 s. `pbqp.dfs_bab` keeps
    the LLVM rule; a change of default is a new configuration id, so earlier
    run records keep their meaning.
  - **Chosen default (measured 2026-11-10, pbqp-045):**
    `pbqp.dfs_bab_wdeg_edac`, dom/wdeg with last-conflict, EDAC with a
    budget of 10,000 repairs and RII off. It proves 42 of 43 pairwise and 25
    of 30 compiler instances, against 33 and 25 for `pbqp.dfs_bab`, with a
    PAR2 score of 11.58 s against 24.29 s. Its RII variant is 0.2% faster
    with the same proved score; a PAR2 margin under 1% counts as a tie, so
    RII stays off. All ten candidates prove the same compiler instances, so
    the pairwise track decides
    ([toulbar2-gap.md](background/toulbar2-gap.md) §5). Promoting it is a
    separate task.
  - **Sequential default for S3 (measured 2026-11-20, pbqp-062):**
    `pbqp.dfs_bab_wdeg_edac` stays. DFS, DFS with Luby restarts (unit 100)
    and HBFS were each run with EDAC under LLVM's rule, max degree and
    dom/wdeg, on runs that met the load rule. It proves 43 of 43 pairwise
    and 25 of 30 compiler instances with a PAR2 score of 10.29 s;
    `pbqp.hbfs_wdeg_edac` proves the same with 10.38 s, a tie under the 1%
    margin that goes to DFS. On ordering robustness: under every strategy
    LLVM's rule proves two pairwise instances fewer than the best ordering
    (both regalloc-30 instances under DFS and HBFS), so neither HBFS nor
    restarts narrows the spread across orderings, and restarts at this
    unit lose CELAR6-SUB1 under every ordering. The ordering, not the
    strategy, decides robustness
    ([toulbar2-gap.md](background/toulbar2-gap.md) §7).
  - **Candidate (pbqp-110), not promoted (measured 2026-11-30, pbqp-115):**
    `pbqp.dfs_bab_wdeg_edac_alt` adds toulbar2's alternating DAC rounds at
    the root. Three interleaved rounds over both tracks from commit
    `68a5258` were measured under load (7.8–115 on 10 cores; round 2's
    pairwise segments at 8.3–10.8). Both ids prove 43 of 43 pairwise and 25
    of 30 compiler instances in every round, but the alternating root's
    median pairwise PAR2 is 1.07% higher (0.5337 s against 0.5281 s). The
    rise is outside the 1% margin. The timings were taken under load and
    round 3 reverses them, but the load-free counts agree: on CELAR6-SUB1 it
    searches 0.3% more nodes and retires 1.6% more instructions, and over the
    pairwise track it retires 1.04% more instructions despite 0.3% fewer
    nodes and a root bound that is higher on 17 instances and never lower.
    `pbqp.dfs_bab_wdeg_edac` stays the default
    ([toulbar2-gap.md](background/toulbar2-gap.md) §6).
  - **Parallel configuration for S3 (measured 2026-11-22, pbqp-067):**
    `pbqp.phbfs_wdeg_edac`, parallel HBFS. The portfolio,
    `pbqp.phbfs_wdeg_edac` and `pbqp.dhbfs_wdeg_edac` were run at 1, 2, 4
    and 8 threads on both tracks from one snapshot. Every segment was
    measured under load (44–273 on 10 cores). The rule ranks
    `pbqp.phbfs_wdeg_edac` first at 8 threads, tied with 4 threads;
    deterministic HBFS at 8 and 4 threads trails by 1.5% and 2.4%, and a
    tie between the modes would also go to parallel HBFS, which has fewer
    features. Each of these proves 43 of 43 pairwise and 26 of 30 compiler
    instances, against 25 for the sequential default. The margins are
    smaller than the load noise seen on identical work (7%), so a load-free
    rerun of both HBFS modes at 4 and 8 threads may revisit the choice. The
    portfolio is out on load-independent evidence: it multiplies nodes
    (2.36 M pairwise at 8 threads against 357 k) without lowering time to
    optimality. Deterministic HBFS gave identical results at every thread
    count on all 68 instances proved at every count
    ([parallel-speedup.md](background/parallel-speedup.md)).
  - **Primal configurations for S4 (measured 2026-11-23, pbqp-077):**
    `pbqp.dfs_bab_wdeg_edac_ls` as the exact configuration and `pbqp.fusion`
    as the standalone heuristic, both measured under load (11–184 on 10
    cores) from one snapshot on the pairwise and compiler tracks. By the rule
    below, the seeded default ranks first: the primal portfolio is 1.1% behind
    and the default 1.6%, with the same 43 of 43 pairwise and 25 of 30
    compiler proofs. Its load-independent gains are fewer pairwise nodes
    (311 k against 357 k) and a cheaper sqlite3GenerateConstraintChecks
    solution. Standalone heuristics prove nothing as a rule and are ranked by
    primal score, the primal integral averaged over the tracks, then by time
    to best-known. Fusion leads descent and LNS there. Its lead over LNS
    comes from compiler figures that load decides, and LNS reaches the
    reference on all 72 instances where fusion misses cap131. A load-free
    rerun of the compiler segments of the two may therefore choose LNS
    ([primal-and-proofs.md](background/primal-and-proofs.md)). Promotion is
    pbqp-078.
  - The comparison ranks configurations by instances proved, then PAR2 at
    the 60 s limit, each computed per track and averaged with the pairwise
    and compiler tracks weighted equally. From 2026-11-23 the generated
    layout track (benchmarks/pbqp-layout.toml, pbqp-123) is a third track of
    equal weight once its manifest exists (user decision); earlier
    selections keep their two-track meaning. The hard track
    (`benchmarks/pbqp-hard.toml`) is a separate stress report and never a
    fourth weight (decided 2026-12-12 after the external review). Ties go
    to the configuration with
    fewer non-default features (AC* before FDAC before EDAC, RII off before
    on, then LLVM's rule before other orderings, DFS before HBFS and no
    restarts before Luby, then no primal component before a local-search
    seed before primal workers; `benchmarks/pbqp_study.py` holds each id's
    features). It reports each track as well, and `pbqp.dfs_bab` may win. The
    promoted configuration becomes the default algorithm of the CLI and
    Python when none is named, replacing brute force, which stays available
    by name (settled 2026-11-10).
  - At a leaf, backpropagation runs in reverse elimination order, and the
    checker confirms the full assignment.
- **Beam and best-first search (CABS, A\*).**
  - Gecode's experimental A* and CABS and the DIDP solvers keep a frontier of
    full states with dominance keys.
  - For PBQP, a sound key is the induced unary cost on each unassigned
    node that borders the assigned set. For interference edges this is the
    set of registers forbidden at that node.
  - A key is sound only if the residual problem is a function of the key. So
    keyed dominance requires d-way assignment branching along a fixed order,
    because removed options would otherwise belong to the state (Gecode
    commit `e88f66d2b3`). It also requires reductions off, or layers defined
    by assigned original nodes.
  - The number of states scales with pathwidth. That helps grids with few
    labels and narrow residual graphs, but not CELAR, ProteinDesign or large
    interference cliques.
  - So beam search entered as beam RN in S4, not as the S2 core. An exact
    CABS/DP strategy was planned for S5b (pbqp-087) and is not built
    (decided 2026-12-12 after the external review): no measured workload
    shows repeated residual boundary states, and reparametrisation and the
    edges that RII and RM generate make the key's soundness condition costly
    to keep. Reconsider it for a workload whose residual boundary states
    recur, shown for example by counting repeated keys under d-way branching
    along a fixed order with reductions off. S2 keeps d-way branching and
    the queries above available.
- **Location.** The search code lives in `campion-pbqp::search`, behind a
  PBQP-local trait seam. The path store, open list, incumbent, task pool and
  search statistics stay free of PBQP types, so moving them is mechanical.
  A shared crate is extracted, with an ADR, only when a second family needs
  the same engine.
- **Boundary with vallmo.** ADR 0011, amended 2026-12-09, lets a Campion
  solver propagate and search internally for its own problem class and keeps
  a general engine out of Campion. The PBQP solver's trail, propagation and
  search serve PBQP instances and stay private to campion-pbqp; they are not
  exposed as a framework. A public general-purpose propagation API, or a
  solver for general cost function networks, belongs to vallmo. An external
  host such as vallmo does not by itself justify moving PBQP, lifting its
  trail into campion-core or exposing its search; the PBQP solver's location
  is revisited only when a real general cost function network implementation
  overlaps it (decided 2026-12-12 after the external review).

Detail: [search-and-state.md](background/search-and-state.md).

### D18. Determinism

Cost propagation is order-dependent, and UB feeds pruning. Batched replay
also propagates once after all decisions, where the original search
propagated after each one. So replaying a path can legitimately reach a
state incomparable with the one search reached; only correctness is
guaranteed. Determinism therefore means that the same inputs give the same
result, not that replay matches incremental search. From S1 on:

- Propagation and reduction queues have a fixed order. Solver state uses no
  `HashMap` iteration order and no randomly seeded hasher.
- Random choices use a seeded generator per task or path, never per
  thread.
- Deterministic mode measures work in nodes, not time, and breaks incumbent
  ties by (cost, lexicographic assignment).
- In deterministic parallel mode, the UB a task sees is fixed when the task
  starts (D12).
- Tests check that replaying a path twice with the same UB gives identical
  states, and that a replayed state is sound: it keeps every assignment
  consistent with the path that costs less than UB, and its certificate
  checks.

### D19. Hooks that S3, S4 and S6 need from S1/S2

S1 and S2 provide these so that later stages need no restructuring:

- **Original identities.** Options keep their original indices. Every
  internal edge, merged or created by RII or RM, maps to the original edges
  and endpoints it came from.
- **Typed events from the EPT kernel**, for the observer:
  - cost moves (edge, endpoint, option, amount) and (node → c₀, amount);
  - prunes (node, option, reason), where the reason is ∞ unary, ∞ support
    (edge, partner), cost bound (c₀, c̃, UB in force), decision or
    dominance;
  - eliminations (kind, node, its domain then, neighbours, produced edge and
    matrix);
  - search events (open, branch, close, fail) carrying the path, c₀ and UB.

  Events carry a worker id. The observer is statically dispatched with a
  no-op default, so an unobserved solve pays nothing.
- **Listable Δ changes.** An optional move journal, separate from the undo
  trail and the engine's change feed, lists the Δ and unary → c₀ moves since
  a checkpoint. A per-node proof then logs only those changes.
- **Exact arithmetic.** Checked i64 costs; certificate sums in i128. Proof
  steps use i128 coefficients, degrees and bounds and u128 `pol` factors for
  both exact cost types, so i64 proofs keep their numbers. The proof log
  computes them with checked arithmetic in a few helpers, and a step that
  would leave that range ends the solve with `ProofError::CoefficientRange`
  (user, 2026-12-01, pbqp-125).
- **Solutions as the UB source.** In proof mode a warm start must be a
  solution, not a bare number, and assumptions are unit constraints.
- **Graph access for local search.** Adjacency iteration yields (neighbour,
  edge, orientation), and oriented matrix entries are O(1).
- **Solve inputs and shared state.**
  - The solve call takes assumptions, a warm start, and node and discrepancy
    limits (D7).
  - The incumbent is a shared, versioned object even in a sequential solve,
    and search prunes only with bounds read from it (D12).
  - Solver state is `Send` and uses no globals.

The S6 encoding is the local-polytope (tuple) encoding:

- one literal per option, with exactly-one per node;
- one literal per finite matrix entry, with marginal constraints;
- forbidden pairs simply have no literal;
- a pure-constraint pair, whose finite entries all cost the same (0/∞ on
  the compiler track), is written instead as one binary clause per forbidden
  pair, with no entry literals or marginals. A proof introduces the pair's
  entry literals and marginals by `red` when a Δ or an elimination first
  touches it (user, 2026-11-12; pbqp-051 measured the compiler track at
  1.69 GB without this and 34 MB with it);
- the objective is written from the caller's original tables.

Each solver step is justified as follows:

- A Δ-certificate is one `pol` linear combination that proves objective ≥ c₀.
  Intermediate EPTs need no logging.
- UB pruning uses `soli` and `pol`, followed by a `rup` of the negated path.
- RI is an EPT.
- RII and RM introduce auxiliary literals with `red`, following certified DP
  (Demirović et al., CP 2024).
- Backtracking uses Gocht's RUP clause per closed subtree.

S6 starts with sequential DFS, in two steps (settled 2026-11-10). The first
logs everything that needs only `pol`, `soli` and RUP: Δ-certificates, UB
pruning, backtracking and RI, while proof mode refuses RII and RM. The second
adds the `red` proofs for RII and RM. VeriPB is the only checker we need. CakePB
shows that verified checking exists, but it is out of scope (user,
2026-11-11). No published method merges
parallel VeriPB proofs, so that is S7 research.

Detail: [primal-and-proofs.md](background/primal-and-proofs.md) Q1–Q3.

## Adjacent algorithms (2026-11-11)

The roadmap note [roadmap-2026-11.md](../_notes/roadmap-2026-11.md), section 8,
checked earlier proposals against sources. The decisions:

- **Partial optimality.** Shekhovtsov, Swoboda and Savchynskyy
  (https://arxiv.org/abs/1508.07902) show that DEE is a special case of their
  improving substitutions. They report labels eliminated on OpenGM:
  ProteinFolding 55.7%, against 4.6% for Kovtun and 2% for MQPBO. A measurement
  (`persistency-measure`) comes before restricted DEE and decides whether
  `qpbo-root` and `substitution-pruning` are built.
- **QPBO.** On two-option PBQP the roof dual equals the local-polytope LP. So
  QPBO only adds speed and persistent fixes, and only where d = 2 (for example
  the PIC2011 Grid category). Dinic on the doubled graph is enough. This answers
  open decision 7 of
  [flows-and-cuts.md](../graph/background/flows-and-cuts.md): QPBO only if the
  measurement shows binary instances matter.
- **Measured (pbqp-097, 2026-11-12)** in
  [persistency-measure.md](background/persistency-measure.md). Family
  medians of the options removed beyond Campion's root after EDAC:
  - part_opt: ProteinDesign 96.6%, OpenGM order-2 53.2%, CELAR 0%, PIC2011
    Grid 0%;
  - toulbar2 DEE=1: 14.4%, 40.6%, 0% and 0%;
  - toulbar2 DEE=2: 42.0%, 41.7%, 2.0% and 0%.

  Four of 15 instances are binary after the root: the three Grid instances
  and ChineseChars.
  - **`qpbo-root`: no-go.** On Grid, the one binary family, neither part_opt
    nor DEE fixes any of the 3,600 two-option nodes. On ChineseChars
    part_opt fixes 84.7%, the same as DEE.
  - **`substitution-pruning`: go, as the criteria are written.**
    ProteinDesign leads the better DEE level by 54.6 points. OpenGM leads by
    11.6 points, just over the 10-point margin, and trails on 2BE6. The
    median time is 0.10 s. The soundness checks passed wherever an optimum
    could be proved, which excludes only ChineseChars.
    Outcome (pbqp-101): `pbqp.dfs_bab_wdeg_edac_subst` did not reach
    part_opt's figures. It removes more than `_dee` on the gap and mid
    tracks, but less on compiler and on the ProteinDesign instances; on 2BE6
    it uses its whole budget and removes nothing. Its EDAC/VACε dual is weaker
    than part_opt's
    ([persistency-measure.md §6](background/persistency-measure.md#6-improving-substitutions-in-campion-pbqp-101)).
  - DEE=2 (soft neighbourhood substitutability) removes far more than DEE=1
    on ProteinDesign, 2BE6 and cap131, so pbqp-079 should include it.
  - toulbar2's plain EDAC removed options beyond Campion's root (27% on
    5000194), with a higher bound on every instance with a nonzero bound
    except warehouse. pbqp-110 found the main cause: toulbar2's
    preprocessing always repeats the root propagation in the reverse and the
    original DAC order. `pbqp.dfs_bab_wdeg_edac_alt` does the same; its root
    equals or passes toulbar2's on 6 of the 14 study instances with a
    nonzero bound and is at most 1.6% below on the rest
    ([toulbar2-gap.md §6](background/toulbar2-gap.md#6-why-toulbar2s-edac-root-is-stronger-pbqp-110)).
- **Fusion moves** (Lempitsky et al., TPAMI 2010) need no QPBO here. Restrict
  each node to {aᵢ, bᵢ} with D7 assumptions and run exact search with a node
  cap; this is fusion done as LNS. Two colourings that differ by a register
  renaming may fuse badly, so the task measures that risk.
- **LAP clique bound for the colouring core.** Summed over node-disjoint
  interference cliques (measured by pbqp-086, question 15), take for each clique
  a min-cost assignment of its nodes to registers (capacity 1) or spill
  (unbounded), using the `campion-graph` assignment workspace and forced-pair
  costs. It
  dominates both the spill-count bound and the clique cut of de Givry and
  Katsirelos. **D16 allows it** (user decision, 2026-11-11): such a bound may keep
  a redundant global slot with its own residual in the Δ state. The certificate
  is that state plus the slot's integral duals. The proof is a `pol` over clique
  at-most-one constraints derived from ∞ edges.
- **Bucket elimination** is a cheap exact path when the min-fill width × log₂ d
  is small. RI and RII are bucket elimination of width ≤ 2.
  Outcome (pbqp-102): `pbqp.dfs_bab_wdeg_edac_be` solves the residual problem
  at the stable root when its messages hold at most 2²⁰ costs and its bags at
  most 2²⁴ tuples. It is narrow on 10 of 54 gap, mid and compiler instances,
  all of which the default also proves in at most 2,366 nodes and 0.037 s, so
  it proves nothing new and is slower on seven of them; on the compiler track no
  branching root is narrow. Proof mode refuses it. A scratch VeriPB proof of
  one bucket checked, at 374 to 662 bytes per bag tuple
  ([primal-and-proofs.md](background/primal-and-proofs.md#bucket-elimination-in-campion-pbqp-102)).
- **QAP** is a dense PBQP (user decision, 2026-11-11). QAPLIB and the Cost
  Function Library `qaplib` directory are read as a PBQP benchmark source, and
  there is no QAP family. Sewa et al.'s LAP-based alldifferent in toulbar2 beats
  CP-SAT and CPLEX on QAPLIB (AAAI-26; cpkb
  `2026-sewa-quadratic-assignment-problems-in-cost-function-n` and
  `2026-sewa-singleton-node-consistency-for-quadratic-assignm`).
- **Dropped.**
  - AND/OR branch and bound: daoopt solved 1,812 of 2,564 instances against
    toulbar2's 2,220 in Hurley et al. 2016, and toulbar2 took the top three
    places at UAI 2022 MPE. This drops static pseudo-tree search with context
    caching as a solver line, not dynamic decomposition: decomposition during
    search is planned for S5b (user, 2026-11-23).
  - Marginals and the partition function: they need f64, are #P-hard and cannot
    be certified.
  - Message passing beyond pbqp-095.

## Evaluation

Every run records:

- solved count;
- PAR2 at a fixed time limit;
- time to optimality;
- primal integral and the gap over time, using the anytime log;
- optimality gap at the time limit;
- nodes per second.

Runs use fixed hardware, recorded commit and configuration, and seeded
generators. A timing run that chooses a default or states a figure on a
documentation page records the one-minute load average before and after, and
the figure is reported together with those readings. Load does not reject a
run. A figure measured with a reading above the machine's core count is
marked as measured under load. Configurations that are compared are run
interleaved or back to back, so that they see similar load; once run
records carry CPU time, comparisons report it beside wall time. (The user
relaxed the rule on 2026-11-22. From 2026-11-14 to 2026-11-21, a run was
repeated when
the reading before exceeded the core count, or the reading after exceeded the
core count plus the run's own threads. Loads from parallel sessions,
reaching 617, then blocked measurements for hours.) Node counts and proved
optima do not depend on load. Results are stored as machine-readable JSON or
CSV, separately from the code.

The baselines are:

- toulbar2, at its defaults and with the closest matching configuration.
  For plain DFS branch and bound that is `hbfs = 0`, `weightedDegree = 0`,
  `lastConflict = False`, `DEE = 0`, `elimDegree = -1`,
  `elimDegree_preprocessing = -1` and `dichotomicBranching = 0`, with
  `LcLevel` set to the consistency campion enforces (1 for AC*)
  ([toulbar2-gap.md](background/toulbar2-gap.md) §1);
- LLVM's PBQP heuristic, through a faithful port or the dumped solutions.

Micro-benchmarks, such as reduction throughput and EPT cost, use the
workspace's standard Rust benchmarking tool.

## Open questions

### Structure and workspace

These are assumptions about the work on `plan/structure` and
`setup/workspace`, which own the decisions. Both have since landed, and
`docs/architecture.md` settles some of the questions below:

- Question 1: PBQP lives in `campion-pbqp`, the `Cost` trait is in
  `campion-core`, generators sit behind a `generators` feature, and benchmarks
  and the CLI go in `campion-bench` and `campion-cli`.
- Question 2: settled for now by D17. Search code starts in `campion-pbqp`
  and moves to a shared crate only when a second family needs it.
- Question 3: the Python module is `campion.pbqp`, and the FFI boundary fixes
  costs to `i64` and `f64` as `Int64…` and `Float64…` types.
- Question 5: benchmark instances are listed in manifests, fetched into a
  local cache and never committed. The self-built compiler suite lives in a
  separate data repository (S0c).

1. **Crate placement.** Settled; see above.
2. **Shared search infrastructure.** Settled for now by D17.
3. **Bindings.** Settled; see above.
4. **Diplomat callbacks.** Settled for Diplomat 0.17.0 and diplomat-runtime
   0.16.1 by a prototype that went through the real generator and ran as C++23
   under Apple clang (`structure-009`). The C++ dyn escape hatch can use
   closures now, but not traits.
   - **Closures work.** An `impl Fn` or `impl FnMut` parameter becomes a
     `std::function` parameter. Closures with primitive, struct, `&str` and
     `&[T]` parameters ran, returning nothing, a primitive, `Option` or
     `Result`. The generator also accepts `&mut [T]` parameters and `'static`
     slice returns. A closure with a `'static` bound can be stored in a Rust
     opaque and called after the binding call returns.
   - **Closure limits.** A `&[usize]` parameter generates C++ that does not
     compile, because the runtime has no span conversion for `size_t`, so an
     observer must receive an assignment as `&[u64]` or `&[u32]`. An `&Opaque`
     parameter needs the config `unsafe_references_in_callbacks = true`.
     Closures cannot return `Box<Opaque>` or owned slices, cannot nest, and
     cannot be fields of Diplomat structs. `impl Fn + Send` is refused, so a
     closure cannot cross threads. A C++ exception that leaves a closure
     aborts the process.
   - **Traits are not usable yet.** A bridge trait becomes an abstract C++
     class passed as `std::unique_ptr`, and with warnings off one ran,
     including a `Send` trait on another thread. But the base class has no
     virtual destructor, so a subclass destructor never runs, and the header
     fails `-Wall -Wextra -Wpedantic -Werror`. Two traits in one translation
     unit redefine `general_destructor`, and trait methods cannot take
     `&[usize]` either.

   S2 can therefore give C++ `on_solution` and `on_bound` as closures, as long
   as they run on the calling thread. Custom C++ branchers and heuristics stay
   a stretch goal: closures can carry them on one thread, and parallel search
   needs an upstream trait fix or plain `extern "C"` code.
5. **Corpus storage.** Settled on 2026-11-10: large corpora, starting with
   the compiler suite of S0c, live in a separate data repository, published
   as release assets with a checksummed manifest that records provenance and
   licence per program. Campion manifests fetch from it.

### Solver design

6. **State restoration.** Settled on 2026-11-09 in D17, after the study in
   [state-restoration.md](background/state-restoration.md). Rerun on
   2026-11-12 under `pbqp.dfs_bab_wdeg_edac` on both tracks, before
   sequential HBFS (state-restoration.md §8, pbqp-058). HBFS restores an
   open node by batched replay of its path from the search root, adapts Z by
   toulbar2's node-count rule (recomputation 5–10 %, Z ≤ 2¹⁴), and keeps no
   snapshot cache. Forking the parent, or the nearest snapshot at every 8th
   level, met the time thresholds, but their snapshots need 1.3–9.3 GB on the
   largest compiler instance. Replay takes 1–9 % of
   time on the pairwise track, but 12 % (class median) to 24 % (worst
   instance) on the compiler track at 10 % recomputation. That is an S3 risk
   for pbqp-059's benchmark to check. pbqp-059 found that it did not
   materialise: replay took 0.8 % and undo 2.9 % of an HBFS profile on
   convertToWithoutRowidTable. HBFS explores 3.8–4.5× fewer nodes than DFS on
   the two sqlite instances, because best-first order picks shallower nodes
   that cost more propagation, which a snapshot cache would not change
   (state-restoration.md §8). Rerun when VAC lands.
7. **i64 details.** Settled in D2.
8. **f64 bound tolerance.** Settled on 2026-11-08: an f64 solve prunes only
   when a bound reaches UB + ε·max(1, |UB|), where ε is a solver parameter
   with default 1e-9. Rounding in cost moves then cannot prune the optimum.
   f64 results stay uncertified (D2).
9. **Hames & Scholz bounds.** Still unread: the 2006 paper is behind an
   authentication wall and the thesis was not found. Priority is low,
   because NC plus AC* subsumes any bound built from the assigned cost plus
   row and column minima.
10. **HBFS with work stealing.** Settled: the HBFS open list is the work pool
    (D12).
11. **VeriPB details.** Answered by pbqp-051 with VeriPB 3.0.2
    ([primal-and-proofs.md](background/primal-and-proofs.md) Q1, Q2 and
    VeriPB features):
    - RUP derives the coverage direction (Σ t ≥ literal) of the triangle
      marginals summed over one index, but not the one over two indices in
      general, and no at-most direction with two or more terms. Short `pol`
      steps, or at-most marginals introduced by `red`, cover the rest. A
      complete RII elimination proof on a small instance checks.
    - CELAR and a generated 100-option grid have no pure-constraint pairs,
      at about 60 bytes per finite entry (5.7–37 MB). On the compiler track
      every pair is 0/∞: the D19 encoding is 1.69 GB, and its largest
      instance takes VeriPB 8.5 GB just to load. Encoding those pairs as
      clauses cuts the track to 34 MB. The user amended D19
      accordingly (2026-11-12): pure-constraint pairs are clauses, and
      their y literals come by `red` only when needed (pbqp-105).
    - VeriPB's arithmetic is arbitrary precision, so Campion's own writer
      types are the limits: i128 coefficients, terms and bounds and u128
      `pol` factors since pbqp-125, i64 OPB coefficients before (D19). The tier-2 check proves costs of
      ±(i64::MAX − 1) with `pol` sums past i64 in under 0.01 s and 4 MB
      each, and rejects a factor one unit short.
12. **toulbar2 in CI.** Answered by pbqp-028: pytoulbar2 1.4.0.1 installs
    unattended from wheels on macOS arm64 and Linux x86_64 and aarch64, and
    the passing set takes about 6 s. The cross-check is still the opt-in
    `just crosscheck-toulbar2`; whether CI runs it is open.
13. **RII during search.** Answered by pbqp-045: RII stays behind its flag
    and out of the default. With `pbqp.dfs_bab_wdeg_edac` on the mid-sized
    and compiler instances it cuts nodes by 37–69% on regalloc and grid and
    by 19% on the compiler track, but the node rate falls by 19–32%. It
    proves nothing more, its PAR2 score is 0.2% lower, a tie under the
    selection rule, and the incumbents at the limit on the unproved compiler
    instances do not change ([toulbar2-gap.md](background/toulbar2-gap.md)
    §5). Reopened on 2026-11-23: on the second Loom report's 12,024-node
    chain component the default stops at 60 s with a 45% gap while RII
    proves it at the root in 1.9 s
    ([decomposition-during-search.md](background/decomposition-during-search.md)
    §1); a task re-evaluates RII for the default on the generated layout
    track.
    Re-evaluated by pbqp-133 ([toulbar2-gap.md](background/toulbar2-gap.md)
    §12), measured under load (load 90–326 on 10 cores). It adds
    `pbqp.dfs_bab_wdeg_edac_rii_root`, which runs RII only in the root's
    first propagation. That ran beside the default, RII at every node and
    VAC to depth 2 on the pairwise, compiler and layout tracks at 60 s. The
    default ranks first. All four prove 43/43, 25/30 and every layout entry
    they run. VAC to depth 2 (0.2% behind) and RII at the root (0.5%) are
    ties, and RII at every node is 1.1% behind. These margins are inside
    pbqp-067's 7% load noise, and no task yet reruns them on a quiet
    machine; pbqp-089 ranks them again.
    VAC refuses two layout entries for its cost scaling, and counting those
    as unproved puts it last. RII at the root keeps the default's search and
    avoids RII's 24% pairwise slowdown, but it costs 0.01–0.44 s per layout
    entry and 1.2 s on `sqlite3VdbeExec.1`. On these tracks it proves
    nothing the default does not: the default proves every generated layout
    entry in under a second, so the track lacks the outside chain component.
    The default stays `pbqp.dfs_bab_wdeg_edac`; pbqp-089 decides.
14. **Deterministic parallel mode.** Settled on 2026-11-10 with the S3 order:
    bulk-synchronous HBFS rounds (D12). A fixed up-front decomposition is no
    longer planned.
15. **Flat-cost register allocation.** Answered by pbqp-045 on the 30
    compiler instances: ∞ propagation and the reductions do not suffice, and
    symmetry handling belongs in S5b. Every edge holds only 0 and ∞, register
    options carry at most two unary cost levels, and colour refinement finds a
    class of two or more candidate-interchangeable options at every node with
    two live options, 15 options on average. On the five unproved instances
    every configuration ends at the root lower bound, which FDAC and EDAC do
    not raise, so a stronger bound on the colouring core is needed as well
    ([toulbar2-gap.md](background/toulbar2-gap.md) §5).
    - **Interchangeable registers.** Answered by pbqp-085
      ([toulbar2-gap.md](background/toulbar2-gap.md) §9): the
      interchangeability is exact. Register fragments, one option per node
      joined by one-to-one ∞ entries, swap as automorphisms in classes as
      large as colour refinement's bound, 6–24 registers on every compiler
      instance; CELAR, cap131 and example have none. Dynamic unused-register
      symmetry is chosen: in DFS, after an `Assign(n, r)` branch closes
      cleanly, the `Remove(n, r)` branch also removes at n every register
      interchangeable with r that no assignment on the path uses. It proves
      27 of 30 compiler instances against the default's 25 (ecjpake_zkp_write
      in 19 nodes, mpi_miller_rabin in 18,835), PAR2 12.20 s against
      20.06 s, and ties on the pairwise track (+0.4%). Static root value
      precedence over a clique per class proves 26 (ecjpake in one node), so
      it is not within the tie. Proof mode refuses the dynamic rule: no
      VeriPB 3.0.2 step checks its removals, because an ancestor's swap
      moves the clauses derived inside a closed child and core deletion is
      refused or moves the closures into the core. The root precedence step
      `red … : swap(R_j, R_m)` does check, for k ≤ 12 on K_{k+1}. The other
      three open compiler instances keep the root bound under both
      candidates, even at 600 s on BZ2_compressBlock.2, so the
      colouring-core bound (pbqp-100) is still needed.
    - **Colouring-core bound.** Answered by pbqp-086
      ([toulbar2-gap.md](background/toulbar2-gap.md) §10): the LAP clique
      bound summed over a node-disjoint greedy clique cover. Each clique's
      nodes are assigned to capacity-one resources (register fragments whose
      options are pairwise ∞) or to an unbounded spill. The cover is chosen
      once at the root by gain, and the slot is evaluated at every stable
      node with the assignment workspace's `reoptimise`. It raises the root
      on the five open compiler instances from 12, 24, 25, 151 and 23 to
      21.00157, 78.00062, 59.04024, 1006.33942 and 26. Their optima are
      21.00157, 78.00062, 59.06431, 1009.06472 and 26; the best known for
      sqlite3GenerateConstraintChecks was 1060.46903. A scratch prototype
      proves all 30 compiler instances at 60 s (measured under load), the
      largest in 4,428 nodes, at a mean of 2.0–29 µs per evaluation. The
      maximum over cliques, which pbqp-100 specified, stops at 52.04 and
      799.26 on two of them. The
      spill count is weaker, the single-resource clique cut of de Givry and
      Katsirelos gains nothing, VAC gains nothing, and the clique LP is at
      most 0.27% higher. The bound is a redundant slot under D16, never an
      EPT: it reads the residuals Δ leaves and adds to c₀. Node-disjoint
      cliques have disjoint residuals, so their bounds add. Its certificate
      is the Δ state plus each clique's integral LAP duals. Its proof step
      derives each clique-resource at-most-one constraint once at the root
      from the D19 binary clauses (Dold, Katsirelos et al., CP 2026), then
      adds one `pol` per node. pbqp-100, amended to this sum, is the
      implementation task.
16. **Shared removals in a live state.** Answered by pbqp-064 and
    pbqp-120: a live `SearchState` takes in a guarded root removal as a
    restriction that it imposes again after every undo and replay past it.
    The default portfolio (`pbqp.portfolio`) shares the root regions that
    its DFS and Luby workers close, since pbqp-120 measured a clean win on
    both tracks at 4 and 8 threads: PAR2 falls by a third to two thirds on
    the gap track and by up to 13% on the compiler track, where compiler
    instance 17 proves at 4 threads in every round. `share=on;` in front of
    a worker list turns it on for any other list.
    - **Mechanism.** The state keeps a queue of adopted restrictions
      (node, option, guard) and the number its graph holds; the root and each
      checkpoint record that number. `propagate` and `replay` first impose
      the part of the queue the graph lacks, with a `Shared` reason, so an
      undo to a checkpoint older than an adoption imposes the restriction
      again before the next propagation, and replay imposes the queue after
      the target decisions. A restriction whose node is eliminated or whose
      option is already removed is skipped: it is an optional strengthening,
      so D17's rule that replay refuses a decision on an eliminated node is
      untouched. The stack, the checkpoints and the ordering's learned state
      survive, which is what Gecode lost
      ([portfolio lessons](background/portfolio-lessons.md) §2). A fork
      copies the queue. Three alternatives lose. A new root at a restart
      boundary is never reached by plain DFS, and for HBFS, root propagation
      under the removal can eliminate nodes that stored open paths decide,
      which replay must refuse. Forking and imposing the removal throws away
      the trail, the checkpoints and the stack, with the same replay hazard.
      An untrailed level-0 write breaks the trail, the change feed and every
      checkpoint below it.
    - **Guards.** A restriction x ≠ a with guard u states that no solution
      with x = a costs less than u in the normalised scale, so it holds at
      every cutoff ≤ u (D12). The publisher's guard is the incumbent's cost
      when the region closes, in the caller's scale, so that a reader on a
      VAC-scaled instance converts it with its own cutoff. A reader refreshes
      its incumbent after it reads the board, so every guard it reads is at
      least its bound, and it adopts the item; only a scaled cutoff can round
      a guard below the bound, and that item is dropped. The state refuses
      an upper bound above the least adopted guard (`RelaxedCutoff`), as it
      refuses a looser cutoff. Restrictions are not assumptions, which stay
      fixed for the state's lifetime; a shared item's assumption scope is
      the board's lifetime, one solve, whose workers share their
      assumptions. Proof mode refuses more than one worker, so no
      proof-logged state adopts anything.
    - **Producer.** DFS and Luby workers publish the closure of each
      `Assign` branch on their right spine, whose path holds only the
      assumptions and `Remove` decisions whose `Assign` sibling closed
      cleanly in the current run. A region closes cleanly when it was pruned
      or explored with no abandoned part; its removal carries the incumbent's
      cost at closure as its guard, and offer-before-prune means every
      solution in it was offered first. Workers with dead-end elimination or
      improving substitutions publish nothing, since their removals keep
      only some optimal assignments, and HBFS dives publish nothing, since
      an `Assign` sibling may wait in the open list. DFS, Luby and HBFS
      workers adopt, checking for news with one atomic load before each
      propagation below the root and at each restart, and an `Assign`
      branch on an adopted restriction is pruned. A restart under new
      restrictions propagates the root again first. Parallel and
      deterministic parallel HBFS neither publish nor adopt, and one thread
      makes no board, so it repeats the default solver node for node.
    - **Effect.** Measured by pbqp-120 from the clean commit 0b16d11 on
      local branch `pbqp-120-measure` (the change on 335d018), all 456
      records `dirty: false`. Each instance of the 4- and 8-thread portfolio
      manifests ran off and on back to back at 60 s, alternating which went
      first from instance to instance and flipping each round, for three
      rounds. The one-minute load read 7.17–410.39 before and after the
      runs, and 373 of 456 runs read above 10, so the timings are measured
      under load. PAR2 off → on, rounds 1, 2 and 3:

      | Track, threads | Proved off/on | PAR2 off → on (s) |
      | --- | --- | --- |
      | gap, 4 | 8/8, 8/8, 8/8 | 1.98 → 1.17 (−41%), 4.85 → 2.47 (−49%), 2.68 → 1.80 (−33%) |
      | gap, 8 | 8/8, 8/8, 7/8 | 1.98 → 0.69 (−65%), 4.00 → 1.56 (−61%), 15.02 → 5.04 (−66%) |
      | compiler, 4 | 25/26 in each | 20.09 → 17.43 (−13%), 20.12 → 18.00 (−11%), 20.43 → 18.49 (−9.5%) |
      | compiler, 8 | 26/26, 25/26, 25/25 | 17.57 → 17.29 (−1.6%), 20.14 → 18.09 (−10%), 20.10 → 20.10 (+0.0%) |

      Proved sets, nodes and optima, which load does not change: the gap
      track's nodes fall from 0.66–0.82M to 0.34–0.40M at 4 threads and
      from 0.81–1.28M to 0.41–0.46M at 8. CELAR6-SUB1 proves in 9.3, 19.7
      and 14.3 s instead of 15.8, 38.7 and 21.3 s at 4 threads (0.66–0.81M
      → 0.34–0.40M nodes), and in 5.5, 12.4 and 40.2 s at 8 threads, where
      off took 15.8 and 31.9 s and missed the limit in round 3. Compiler
      instance 17 proves at 4 threads in 40.2, 55.6 and 54.4 s with sharing
      and never without; at 8 threads on proves it in rounds 1 and 2 and
      off in round 1 only. Compiler instances 24, 25, 27 and 28 stay
      unproved at both thread counts with the same incumbents and bounds,
      except instance 27 at 8 threads in round 3, whose incumbent improved
      in both modes. No optimum differs between the modes or from a known
      optimum, and the toulbar2 crosscheck of the four manifests with
      sharing reports 66 ok, 0 MISMATCH and 10 UNPROVEN: compiler instances
      17, 24, 25, 27 and 28 at each thread count, where campion's incumbent
      equals or beats toulbar2's. At one thread, where no board exists
      whatever the setting, 0b16d11 repeats 335d018 node for node on all 33
      proved instances of the one-thread manifests, CELAR6-SUB1 at 171171
      nodes. pbqp-064's probe,
      at loads 4.40–9.55, saw the same gap-track gain.
    - **Reproduce.** `exact::Portfolio::default` shares; in a manifest,
      `options = { threads = T, workers = "share=on; …" }` or the list
      without the prefix chooses explicitly. `target/pbqp-120/driver.py`
      in the pbqp-120 checkout writes one-entry manifests under
      `target/pbqp-120/manifests/` with the default list with and without
      the prefix, runs them interleaved as above with the measure
      worktree's release `campion-bench`, and appends to
      `target/pbqp-120/runs.jsonl`; `analyse.py` beside it prints the
      tables and the verdict.

## Testing

This is the area-level testing policy. Individual tasks may narrow it.

- **Level.** Broader regression coverage: focused unit tests plus
  property-based tests for every reduction, EPT and search component. The
  risk that justifies this is silent wrong optima.
- **Oracles.** Every solver path is checked against brute force on
  instances small enough to enumerate (the product of domain sizes within the
  brute-force limit), and every result is checked with the independent checker.
- **State.** Undo returns the working state exactly to its mark. Replay is
  deterministic and sound as D18 states; it is not required to match the
  state that incremental search reached.
- **Certificates.** An independent check confirms that each reported lower
  bound's Δ-certificate leaves every reparametrised cost non-negative and
  sums to the bound.
- **Generators.** Fixed-seed tests pin each generator's output, as the
  uniform generator's tests do.
- **Metamorphic tests.** The D9 transformations should preserve the optimum,
  or shift it by a known constant.
- **Differential tests.** Comparisons against toulbar2 on fixtures run where
  toulbar2 is available (see open question 12).
- **Bindings.** Python (pytest) and C++ (ctest) tests cover API semantics
  only and do not repeat solver correctness.
- **Determinism.** Seeds and deterministic mode make every failure
  reproducible. A failing generated instance is minimised and committed as a
  fixture.
- **Avoid.** Do not write tests that mirror implementation structure, and do
  not build broad configuration matrices beyond the named registry
  configurations.

## Validation

- Use the workspace's `just check`, which runs the Rust, Python and C++
  checks. Run `just msrv` when a change might affect the minimum supported
  Rust version.
- Run `zdev check pbqp --format json`.

## Background

Read only the file whose question you are working on.

- [reference-implementations.md](background/reference-implementations.md):
  how LLVM, libFirm KAPS, pbqp-papa and the PBQP papers represent and solve
  PBQP. Read it for S1 reductions, RN and backpropagation.
- [propagation-and-bounds.md](background/propagation-and-bounds.md): what
  the soft consistencies compute as an LP dual, how hard and cost
  propagation map onto Gecode's engine model, the proposed propagator
  decomposition, views, and the pairwise benchmark results. Read it for D15,
  D16, the S2 engine and S5a and S5b bounds.
- [search-and-state.md](background/search-and-state.md): open-node
  representation, CABS, DIDP and Gecode's A*/CABS, PBQP as a DP, state
  restoration, parallel search and BAB integration. Read it for D12, D17,
  D18, S2 search, S3 and S5b search. Its §3 on restoration is superseded by
  state-restoration.md.
- [state-restoration.md](background/state-restoration.md): the measured
  study of trailing against copying plus recomputation, and the contracts
  for `SearchState`, fork, replay, the change feed and the trail. Read it
  for D17 and any task that touches restoration.
- [portfolio-lessons.md](background/portfolio-lessons.md): what Gecode's
  portfolio work found about sharing, proofs from coverage, worker lists and
  long-lived workers, including its false-optimality defects. Read it for
  D12, the incumbent, DFS pruning and S3.
- [primal-and-proofs.md](background/primal-and-proofs.md): VeriPB encoding
  and step justification, what S1/S2 must record, local search and LNS
  for pairwise problems, and the min-fill widths of the gap and compiler
  manifests, and the S4 comparison of the primal configurations on both
  tracks (pbqp-077). Read it for D10, D19, S4, S6 and bucket elimination.
- [toulbar2-gap.md](background/toulbar2-gap.md): the measured gap between
  the S2 solver and toulbar2, split by toulbar2 feature and by campion's
  node ordering. Read it for S5a, variable ordering and roadmap order.
- [parallel-speedup.md](background/parallel-speedup.md): the speedup
  curves of the portfolio, parallel HBFS and deterministic parallel HBFS
  at 1–8 threads on both tracks, measured under load, and the choice
  of the parallel configuration to promote. Read it for S3 and pbqp-068.
- [persistency-measure.md](background/persistency-measure.md): the measured
  options that Shekhovtsov's improving substitutions (part_opt) and
  toulbar2's DEE remove beyond Campion's root after EDAC, and the binary
  instances. Read it for restricted DEE (pbqp-079), `qpbo-root` and
  `substitution-pruning`.
- [instances-and-formats.md](background/instances-and-formats.md): formats
  to convert, benchmark families that are pairwise, and the sourcing of
  compiler instances. Read it for S0b, D8, D11 and the harness.
- [hard-track.md](background/hard-track.md): the hard pairwise track
  (`benchmarks/pbqp-hard.toml`), its selection and the sources of its known
  values, the default's run on it, toulbar2 at its defaults on the compiler
  track, and repeat spreads, measured under load (pbqp-107). Read it before
  ranking bound or search changes on the pairwise track.
