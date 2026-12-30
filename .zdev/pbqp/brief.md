# PBQP solver

This brief holds the area's binding decisions (D1–D19), the state of each
stage, the evaluation and testing rules, and the questions that are still
open. The user agreed the plan on 2026-11-04 and has amended it since; each
amendment carries its date. How the plan and the stage order changed, the
plans of built stages and the measurements behind each default are in
[plan-history.md](background/plan-history.md). Settled questions keep their
numbers in [settled-questions.md](background/settled-questions.md).
Background research, with sources, is indexed under
[Background](#background).

## Objective

Build Campion's first solver, for Partitioned Boolean Quadratic Programming
(PBQP). It is a research-grade solver with a configurable architecture (D5),
both exact and heuristic, parallel, and usable from Rust, Python and C++.

PBQP minimises Σᵢ cᵢ(xᵢ) + Σ₍ᵢ,ⱼ₎ Cᵢⱼ(xᵢ, xⱼ) over finite domains. Costs
may be ∞, and those choices are forbidden. Compilers use it for register
allocation (LLVM's `-regalloc=pbqp`, libFirm) and instruction selection. It
is the same problem as a weighted CSP or cost function network restricted to
unary and binary functions, and as MAP inference in a pairwise MRF.

**Priority.** Both uses matter, but research comes first. The exact solver
leads, and the heuristic serves as a component of it as well as a standalone
mode. Compiler use follows from the same core.

Observable success:

- Benchmark tracks run from one reproducible harness (`campion-bench` and
  `benchmarks/pbqp_study.py`):
  - the pairwise track: `benchmarks/pbqp-gap.toml` (public CELAR, warehouse,
    cap131 and example instances), `pbqp-dfs-bab.toml` and `pbqp-mid.toml`
    (generated register-allocation, instruction-selection, grid and uniform
    instances). The exact
    solver tracks and closes its gap to toulbar2 here;
  - the compiler track, `benchmarks/pbqp-compiler.toml`: 30 graphs dumped
    from LLVM into Campion's own corpus. Here it beats toulbar2 outright by
    exploiting PBQP structure;
  - the layout track, `benchmarks/pbqp-layout.toml`, generated from an
    outside report's compiler-layout structure (pbqp-123);
  - the hard track, `benchmarks/pbqp-hard.toml`, a stress report drawn from
    the CELAR, ProteinDesign, PIC2011, QAPLIB and OpenGM order-2 families
    (ProteinFolding stands in for OpenGM's other order-2 sets, which evalgm
    publishes only as `.tar.xz`, an archive that manifests cannot fetch;
    hard-track.md §3).
- Every reported optimum and infeasibility agrees with a brute-force oracle
  and an independent checker on small instances, and with toulbar2 on
  benchmark instances.
- Exact lower bounds come with a reparametrisation certificate that can be
  checked cheaply, and exact results come with VeriPB proofs (S6).
- Python and C++ users can build, solve, warm-start and observe solves with
  the same semantics as Rust.

The families the first plan named are in
[plan-history.md](background/plan-history.md#objective-as-first-written-2026-11-04).

## Boundaries and non-goals

- Cost functions are unary and binary only. Higher-arity functions, global
  cost functions and general WCSP modelling are out of scope. A converter may
  reject non-pairwise input or, later, binarise it.
- This area does not decide Campion's crate structure, shared
  infrastructure or binding mechanism. Those belong to
  `docs/architecture.md` and the `structure` area, which also records how the
  two areas divide the work.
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

### D1. Research first, with benchmark tracks

The exact solver is the lead deliverable. Success is measured on the tracks
described under Objective; D17 states how they rank configurations.

### D2. Cost type: generic, with i64 as the primary type

The core is generic over a `Cost` trait, which covers:

- saturating addition with ∞
- subtraction of a finite cost from a cost, where ∞ − x = ∞
- comparison, zero and ∞

`Cost` requires `Clone`, not `Copy`, since pbqp-128; ADR 0012 and the
`Cost` documentation specify widthless zero and infinity, the typed
rejection of mixed widths and reuse of cost storage by moves, undo, trail
and incumbent. The exact cost types are `i64`, the primary type and the
default, `i128` and `Lex<K>`. `f64` is supported but never certified.
Python and C++ see two concrete graph and solver types, i64 and f64,
selected by dtype.

Wider exact costs (user, 2026-11-22, after an outside report whose folded
six-priority costs reach about 6.6e27):

- `i128` is a second exact integer type, with ∞ as `i128::MAX` and the same
  construction range rule. Callers choose it explicitly, through the library
  type or a CLI and bench selector. i64 never promotes automatically; an
  instance that does not fit i64 gets the typed range error, which names
  the selector.
- `Lex<K>` holds i64 components compared in priority order, and library
  code chooses any K. The CLI and bench ship `Lex<2>`, `Lex<4>` and
  `Lex<8>` and pick the smallest that holds an instance's priorities,
  padding missing trailing components with zeros.
- `HeapLex` (pbqp-129) is the heap-allocated lexicographic cost for priority
  counts chosen at run time. It gives `Lex<12>`'s results and nodes at 2.4
  to 3.4 times the instructions, an overhead the user accepted on
  2026-12-29, and `campion pbqp solve` and `check` use it above width 8;
  `convert`, the bench and the bindings do not, and it writes no proofs.
- A cost type is certified only once its proof task lands; until then proof
  mode refuses it with a typed error before writing any file. i64, i128
  (pbqp-125) and `Lex<K>` (pbqp-127) are certified. For i128 the
  Δ-certificate and the root certificate stay i64-only. `Lex<K>` proofs log
  the search through one linear fold of the proof's own, and stop with
  `ProofError::FoldReach` where the fold does not keep an order fact; a
  fold out of range is refused before writing with `ProofError::FoldRange`.
  VAC stays refused for `Lex`. The bindings keep their i64 and f64 dtypes.

Numeric rules:

- i64 represents ∞ as `i64::MAX`.
- A trailing component of `Lex<K>` has no infinity of its own, and the
  builder's per-component limit bounds it only with an engineering margin,
  not a proof. A trailing component that would leave i64 is a typed
  failure of the solve (`SolveError::ComponentRange`), never a silent
  clamp, and an algorithm whose correctness rests on scalar magnitude bounds
  accepts only scalar costs or checks each component (decided 2026-12-12;
  pbqp-141, ADR 0012).
- Construction returns a typed error for any instance whose finite costs,
  summed over its worst assignment together with the normalisation offset,
  could reach the sentinel.
- f64 uses IEEE infinity. An f64 `Optimal` means best under floating-point
  arithmetic, and it is never certified. An f64 solve prunes only when a
  bound reaches UB + ε·max(1, |UB|), with ε = 1e-9
  ([question 8](background/settled-questions.md#question-8-f64-bound-tolerance)).
  Question 8 made ε a solver parameter; the code fixes it as a crate
  constant, and which should give way is open for the user.
- A reader that targets i64 scales decimal and float costs by a power of ten
  and records the digits on the instance. The default is 6 digits and the
  caller can change it. A reader that targets f64 keeps the values.
- An f64 solve computes in the normalised scale. Its `Optimal`, its pruning
  and its lower bounds hold under that arithmetic. When costs span more than
  f64 precision, normalisation and cost moves can round away distinctions
  between assignments. For example, with −1e16 beside unit costs, an f64
  `Optimal` or lower bound can then be wrong by more than ε in the caller's
  scale. Callers who need exact results use i64 (clarified on 2026-11-09).

The decisions as recorded, with the order of the wider-cost tasks, are in
[plan-history.md](background/plan-history.md#d2-wider-exact-costs-as-decided).

### D3. ∞ and negative costs

- Input may contain negative finite costs, which arise as coalescing
  benefits in register allocation. Internally the solver normalises to
  non-negative costs plus the offset c₀, and it reports costs in the
  caller's original scale.
- Search prunes against a dynamic top, top = min(UB, ∞).
- If every assignment costs ∞, the result is an explicit `Infeasible`
  status, never an ∞-cost "solution".

### D4. Representation

- The `Instance` stays immutable: interned vectors and dense row-major
  matrices, with the original and normalised tables. Solvers read it and
  never change it.
- The working state is a trailed overlay on the instance (D15, D17). It
  holds:
  - sparse adjacency with stable node and edge ids, and edge disconnection in
    O(1) that can be undone in LIFO order;
  - a Δ vector per edge endpoint;
  - cached reparametrised unary costs, because reading them through Δ costs
    O(degree);
  - domains as one bitset per node;
  - c₀.
- Each interned matrix gets metadata when it is interned: row and column
  ∞ bitmasks, which hard propagation reads; zero, constant or independent;
  has-∞; structural kind, such as "∞ on the diagonal" (interference) or
  functional (for RM); and the information behind LLVM's
  `WorstRow`/`UnsafeRows`.
- Three things create new matrices: merging parallel edges once at solver
  setup, RII and RM. Matrices that RII and RM create live in a per-worker
  arena that is released in LIFO order on undo.
- Matrices stay dense: no sparse, bitmask-only or class-structured storage
  and no stored transpose (pbqp-096, 2026-12-30). Interning already leaves at
  most 0.6 MB of distinct matrices on a compiler graph, beside up to 109 MB
  of search state. On instances with real costs and d ≤ 55 the best form
  less than halves the costs and saves about 0.5 MB. Entry reads are 16–65%
  of the time on most instances, but every form must still visit each finite
  entry, because options have their own deltas; no other kernel was timed. A
  transpose would save an estimated 5% at most. Real instances with larger
  domains were not measured. [matrix-storage.md](background/matrix-storage.md)
  §5 says which measurements would reopen the question.

toulbar2 stores binary functions the same way, as a base matrix minus
trailed per-endpoint deltas (see
[propagation-and-bounds.md](background/propagation-and-bounds.md) §3).

### D5. Configurable architecture behind a concrete surface

The solver is built from these internal components, selected by
configuration:

- **Reduction rule:** R0, RE, RI, RII, RM.
- **Propagator / bound:** hard ∞ propagation, NC, AC*, DAC, FDAC, EDAC, DEE,
  VAC and the LAP clique slot, all on the shared Δ state (D16).
- **Brancher:** variable and value choice, in d-way (assignment) or binary
  (assign/remove) mode.
- **Search strategy:** DFS, Luby restarts, HBFS and its parallel forms, and
  the AND node of independent components (D17).
- **Primal heuristic:** RN variants, beam RN, local search, LNS, fusion.
- **Event sink:** statistics, typed kernel events and the proof log (D19).

Each search node runs the propagation engine until its stopping policy says
stop (D16), with reductions as one of its priority classes, then branches.
The RN heuristic seeds the initial upper bound, and its selection rules are
available as variable orderings (`exact::Order`). The default ordering is
chosen by measurement, not inherited from RN (D17). Eliminated nodes are
restored by backpropagation at leaves.

**Public extension surface (decided 2026-12-12 after the external review).**
The components above are internal seams, not public traits. Callers extend
a solve only through what `crates/campion-pbqp/src/exact.rs` exposes:

- `exact::Config`, a concrete `Copy` struct of public fields, with named
  presets (`Config::DFS_BAB_WDEG_EDAC` and the others) and their registry
  ids (`Config::id`, `Config::from_id`);
- `exact::Inputs`: assumptions, a warm start, limits, threads, a
  discrepancy limit and a cancellation handle;
- the `Observer<C>` trait, with `on_solution` and `on_bound`, each of which
  can stop the solve. It is the only public trait a caller implements;
  `ExactCost` is public but sealed;
- `Portfolio` and `Worker`, with the portfolio text form, through
  `solve_portfolio` and `solve_portfolio_observed`;
- `solve`, `solve_observed` and `root_bound`.

There are no user propagation kernels and no foreign branchers or
heuristics: they would expose the reversible working state and threaten
proof coverage (D9). A narrow hook is added only for a named experiment that
cannot use those inputs; a concrete brancher request from a caller reopens
this decision.

### D6. Dispatch: static core, with `dyn` only for observers

- The core uses generics with static dispatch, so inner loops are
  monomorphised.
- A registry of named, pre-instantiated configurations is reached through
  enum dispatch from the CLI and the bindings. Their type keeps the name
  `Config`, because its values are named presets with registry ids and a
  text form (decided 2026-12-12; `docs/conventions.md`, pbqp-139). A single
  configuration has its own text (`exact/text.rs`, pbqp-106), such as
  `pbqp.dfs_bab_wdeg_edac(seed=none)`, whose parser and printer the portfolio
  text form shares. `campion-bench` accepts it wherever it accepts a named id;
  the CLI and the bindings take named ids only.
- The only `dyn` surface is `&mut dyn Observer<C>`, for callers such as the
  bindings that cannot be generic. Python and C++ callbacks are observers.
  There is no `dyn` adapter for branchers or heuristics (D5).

### D7. Incremental use in v1: assumptions and warm start

- Callers edit through the builder, and the solver reads an immutable
  instance with stable ids.
- Each solve call accepts assumptions (fixing a node, forbidding options),
  an optional warm-start solution or upper bound, and limits. Limits include
  node counts and a discrepancy limit, so LNS can call the same solve (D10).
  The discrepancy limit is a PBQP solve option, not a change to
  `campion_core::Limits`. Today `exact::Inputs::warm_start` and the bindings
  take only a solution; whether to add a bare upper bound is open for the
  user.
- Solves are anytime: callbacks report every improving solution and every
  lower-bound improvement.
- Campion does not keep reductions and bounds valid across graph edits: no
  change journal and no LLVM-style listeners (pbqp-094, 2026-12-30). No
  caller has asked for it. On 16 compiler graphs a re-solve after one edit
  costs as much as the first solve, 0.93 ms in the median. Most of these
  solves end at the root; where search dominates, reuse would not reach the
  search, which is the larger part. On the 169 of 224 edits that keep the old
  optimum feasible, passing it as the warm start leaves 0.30 of the time in
  the median, and reuse could then save at most 98 ms. The other 55 edits get
  no warm start, and there reuse could save about 0.9 ms in the median and at
  most about 420 ms. Reopen it when a named caller's own edit-and-resolve
  workload spends too long in the build and root of its re-solves,
  warm-started where the old optimum survives ([reuse-across-edits.md](background/reuse-across-edits.md)).

### D8. Native `.pbqp` format plus converters

- Campion has a small, versioned, line-based native text format, read
  transparently when gzipped. It supports exact integer or decimal costs,
  `inf`, optional node and option labels, and matrices shared by reference.
- The format is specified in `crates/campion-pbqp/formats/pbqp.md`.
- Readers: LLVM `.pbqpgraph`, pbqp-papa JSON, pairwise `.wcsp` and `.cfn`,
  pairwise UAI and QAPLIB `.dat`. Writers: `.pbqp`, `.wcsp` and `.cfn`, so
  toulbar2 can run the same instances.
- The runner adapter reads every format the crate reads, not only `.pbqp`.
- Campion reads OpenGM hdf5 with a small reader of its
  own for the part of HDF5 that OpenGM writes, and refuses the rest with a
  typed error (pbqp-093). There is no libhdf5 dependency; until 2026-12-30
  the plan was to link it ([plan-history.md](background/plan-history.md)).

### D9. Layered correctness, with VeriPB proofs

Every solver path is checked by:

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

Each i64 lower bound comes with a Δ-certificate, the final
reparametrisation. It is an LP dual solution, checked in polynomial time by
confirming that every reparametrised cost over the live options is
non-negative. It proves that every assignment within the current domains
costs at least c₀. Removed options are justified separately by their
recorded prune reasons (∞, a decision, or the UB bound), which the proof log
turns into steps. Rust results carry the root certificate; run records carry
it when asked (pbqp-122); the bindings report only the lower bound.

VeriPB proof logging covers the exact search (S6, D19). Each new
propagator, reduction or search strategy comes with its proof justification
in the same task, or proof mode refuses it with a typed error until a
follow-up adds one (settled 2026-11-10). We found no existing certified WCSP
solver, so this is treated as a research contribution. The S2 plan for
certificates and proofs is in
[plan-history.md](background/plan-history.md#d9-the-certificate-and-proof-plan-of-s2).

### D10. Heavy primal side

The upper-bound side covers:

- reduction-based heuristics with early- and late-decision RN;
- three RN node-selection rules: LLVM's rule (conservatively allocatable
  nodes first, then spill cost and degree compared lexicographically),
  cost/degree ratio and max degree. The named configurations are
  `pbqp.rn_llvm` (late decision, LLVM's rule, the baseline),
  `pbqp.rn_early_llvm` and `pbqp.rn_early_ratio`; the selection rules double
  as variable orderings in search (D17);
- RM;
- beam RN: beam search along the RN order, where width 1 is early-decision
  RN (`pbqp.rn_beam`);
- local search on per-node gain vectors: descent with restarts and tabu
  search;
- LNS that uses the exact core on neighbourhoods, and fusion, which is LNS
  over a solution pool.

Rules that still bind:

- Gain vectors store, per node and option, the pair (∞ count, finite sum).
  Moves are compared lexicographically, violations first, rather than with
  a big-M penalty.
- LNS fixes every node outside the neighbourhood with D7 assumptions,
  warm-starts with the incumbent and caps nodes or discrepancies. Extracting
  a separate sub-instance for LNS is built only if measurements show
  assumption setup dominating.
- Local search and LNS share the incumbent with branch and bound (D12).
- Elimination orders and tree decompositions come from `campion-graph`
  (min-fill), applied to the PBQP interaction graph.

The S4 plan as written is in
[plan-history.md](background/plan-history.md#d10-the-basic-s4-plan). Detail:
[primal-and-proofs.md](background/primal-and-proofs.md) Q4 and its measured
sections.

### D11. Corpus

- Seeded, deterministic generators live in the repo: uniform random,
  register-allocation-like (chordal interference, register classes,
  aliasing, spill and rematerialisation options, coalescing),
  instruction-selection-like DAGs, grid/MRF and compiler layout.
- Small fixtures live in the repo.
- Compiler instances are dumped from a debug LLVM build over the LLVM
  test-suite and other open-source code.
- Large corpora live in a separate data repository, as release assets, with
  a checksummed manifest that records provenance and licence, and a fetch
  script. Public instances are fetched by manifest into a local cache and
  never committed.
- Publishing the compiler PBQP suite is an explicit goal.

### D12. Parallel from the start: portfolio plus work stealing

- Every open subproblem is a decision path plus its lower bound (D17).
- Workers own their search state and rebuild stolen nodes by replaying the
  path.
- All workers share an incumbent UB whose solution sits behind a lock. For
  i64 and f64 its cost is also an atomic word that only a writer holding the
  lock stores, after the swap, so it never rises; f64 costs are non-negative
  after normalisation, so their bit patterns order like integers. Wider
  costs keep the cost behind a mutex.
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
  undo and replay past it. The default portfolio shares the root regions
  that its DFS and Luby workers close (pbqp-064, pbqp-120;
  [question 16](background/settled-questions.md#question-16-shared-removals-in-a-live-state)).
  Work splitting runs within a configuration.
- Parallel HBFS uses the HBFS open list as the work pool.
- A deterministic mode, with fixed splitting and reproducible results and
  statistics, is required for tests and benchmarks (D18). It runs
  bulk-synchronous HBFS rounds.
- DFS work stealing by path replay on the thief is delayed to S7
  (pbqp-091), not dropped; it reuses the path store and open-node record.
  Proof mode runs sequentially. A prototype merged parallel HBFS proofs
  (pbqp-092, D19), but none of it is in the tree.
- No global mutable state is allowed, and solver state is `Send`.

The S3 plan as written is in
[plan-history.md](background/plan-history.md#d12-the-basic-s3-plan). Detail:
[search-and-state.md](background/search-and-state.md) §4 and
[portfolio-lessons.md](background/portfolio-lessons.md).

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
  - statistics.
  Rust results also carry the certificate when available (D9).
- Python uses NumPy arrays for vectors and matrices. Float64 arrays use
  `math.inf` for ∞, and int64 arrays use the constant `campion.pbqp.INF`, which
  equals the i64 sentinel. The int64 or float64 instantiation is chosen by
  dtype. Python callbacks are the observers `on_solution` and `on_bound`.
- C++ gets observers for solutions and bounds, run on the calling thread.
  Neither binding offers custom branchers or heuristics (D5).
- A binding exposes an algorithm only after it is promoted (D14).
- A CLI solves, converts, generates, checks and benchmarks instances.

What Diplomat 0.17 supports for C++ callbacks is in
[question 4](background/settled-questions.md#question-4-diplomat-callbacks).

### D14. Staged roadmap

Each stage ends with something measurable. Stage labels name content, not
order, and keep their meaning in earlier records.

**Order now.** S0, S0b, S0c, S1, S2, S5a, S6, S3 and S4 are built. Every
S5b bound and search task has landed or closed, the optional
register-symmetry experiment (pbqp-134) last. The S5b study (pbqp-089) is
done, and pbqp-090 has promoted its winner, `pbqp.dfs_bab_wdeg_edac_lap`, to
preview as the default on i64 and i128 costs. `pbqp.dfs_bab_wdeg_edac` stays
the default for lexicographic costs, which LAP refuses, and for f64 costs,
where the two tie (D17). What remains, in order:

1. The rest of the hard-track report. It covers 10 of 20 entries, because the
   host of the others was down; the ten ProteinFolding, ProteinDesign and grid
   entries, on which root VAC was to be judged, have not run.
2. S7. The hard-track diagnosis (pbqp-095) is done. DFS work stealing
   (pbqp-091) is parked behind it and behind S5b; pbqp-095's result gives no
   reason to unpark it. Reading OpenGM HDF5 (pbqp-093) is done (D8), and a
   prototype merged parallel proofs (pbqp-092, D19). Two items are answered
   and not built: reuse across edits (pbqp-094, D7) and structured matrices
   (pbqp-096, D4).

Beside the order: pbqp-140 reruns the close promotion calls on a quiet
machine, when the user finds a time for it. Register symmetry (pbqp-134)
missed its early gate, but the user chose on 2026-12-29 to finish it, for the
CPU time it saves together with the LAP clique bound. It is built, at
experimental, as `pbqp.dfs_bab_wdeg_edac_sym`; beside the LAP clique bound it
runs as `pbqp.dfs_bab_wdeg_edac_lap(sym=on)`, which has no id of its own.
Together they prove all 30 compiler instances in 14 s of CPU time; the bound
alone takes 22 s and, under the load of that measurement, left one open in two
rounds of three ([toulbar2-gap.md](background/toulbar2-gap.md) §9). Fusion
label alignment (pbqp-135) is parked behind it. CABS/DP (pbqp-087) is not built; D17 keeps the idea.
How the order and its amendments came about is in
[plan-history.md](background/plan-history.md#d14-stage-order-amendments-and-the-old-stage-table).

**Maturity (settled 2026-11-08).** Following the graph and path-search
areas, new algorithms are built in ordinary modules, not under
`experimental::`. Each solver gets its `algorithms.toml` entry, at
experimental, in the task that makes it runnable; a promotion task only
raises it to preview, with recorded results, a documentation page and CLI
access (`docs/architecture.md`, Maturity; user decision of 2026-11-14,
`structure-012`). Bindings expose an algorithm only after it is promoted.
Named configurations that are not algorithms are benchmark ids
(`runner::CONFIGURATION_IDS`) and share their algorithm's maturity.

**Stages.** Built from `algorithms.toml`, the task index and the code on
2026-12-25, with the defaults of pbqp-090. "Default" is what the CLI and
Python run when no algorithm is named: `pbqp.dfs_bab_wdeg_edac_lap` on i64 and
i128 costs, `pbqp.dfs_bab_wdeg_edac` on lexicographic and f64 costs
(`ExactCost::DEFAULT_CONFIG`).

| Stage | Built | Measured | Maturity and default |
| --- | --- | --- | --- |
| S0: model and I/O | `Cost` trait and its types (D2); instance and builder; interning; `.pbqp` reader, writer and spec; readers for LLVM, pbqp-papa, wcsp, cfn, UAI and QAPLIB; brute force; independent checker; uniform generator | — | `pbqp.brute_force` preview, no longer the default |
| S0b: corpus and runner | Register-allocation, instruction-selection, grid and layout (pbqp-123) generators; the runner reads every format; hard track (pbqp-107) | Generators are pinned by fixed-seed tests; toulbar2 at its defaults on the compiler and hard tracks ([hard-track.md](background/hard-track.md)) | — |
| S0c: compiler corpus | LLVM dump pipeline, the corpus data repository and its 30-graph compiler manifest (pbqp-042 to pbqp-044) | — | — |
| S1: working state, reductions, heuristic | Working state and trail (D4, D15), EPT kernel, R0, RE, RI, RII, RM, backpropagation; RN with three selection rules; Python and C++ heuristic bindings | RN rules against LLVM's (pbqp-021) | `pbqp.rn_llvm`, `pbqp.rn_early_llvm`, `pbqp.rn_early_ratio` preview |
| S2: exact core | Propagation engine with hard propagation, NC and AC* (D16); decisions, `SearchState` and replay (D17); DFS branch and bound; Δ-certificates and `root_bound` (pbqp-122); assumptions, warm start, observers; toulbar2 cross-check; exact solver in Python and C++ (pbqp-030) | First gap to toulbar2 ([toulbar2-gap.md](background/toulbar2-gap.md) §1–4) | `pbqp.dfs_bab` preview |
| S5a: ordering and soft arc consistency | dom/wdeg and last-conflict; FDAC; EDAC with a budget; alternating root DAC (pbqp-110); per-node speed-ups (pbqp-047 to pbqp-049, pbqp-108, pbqp-113, pbqp-114, pbqp-117 to pbqp-119) | Default chosen by pbqp-045; alternating root kept out by pbqp-115 (toulbar2-gap.md §5–6) | `pbqp.dfs_bab_wdeg_edac` preview, the default on lexicographic and f64 costs; `pbqp.dfs_bab_wdeg_edac_alt` preview |
| S6: proof logging | OPB encoding with pure-constraint pairs as clauses (pbqp-105); VeriPB steps for Δ-certificates, UB pruning, backtracking, RI, RII and RM; then HBFS, DEE, VAC, the LAP slot, LNS, fusion, i128 and `Lex<K>` as each landed; Python and C++ proof logging (pbqp-057) | Overhead and check cost ([primal-and-proofs.md](background/primal-and-proofs.md): pbqp-054, pbqp-060, pbqp-080, pbqp-083, pbqp-109, pbqp-138); `just proof-check` accepted all 156 proofs of `benchmarks/pbqp-proof.toml` at 4241eb36 (pbqp-138); root-only RII has since joined its solvers | Proof mode refuses f64, more than one thread, parallel HBFS, improving substitutions and bucket elimination, and some combinations of DEE, VAC and LAP with restarts, HBFS, RII or RM (`ProofError`) |
| S3: HBFS and parallelism | Sequential HBFS; Luby restarts; portfolio with the shared incumbent and shared root regions (pbqp-120); parallel HBFS; deterministic parallel HBFS | Restoration rerun (pbqp-058); HBFS and restarts across orderings (pbqp-062); speedup curves (pbqp-067) and sharing (pbqp-120), under load ([parallel-speedup.md](background/parallel-speedup.md)) | `pbqp.phbfs_wdeg_edac` preview; `pbqp.dhbfs_wdeg_edac` experimental; `pbqp.portfolio` and `pbqp.hbfs_wdeg_edac` benchmark ids; sequential default unchanged by S3 |
| S4: primal side | Anytime traces and primal integrals; min-fill decomposition; descent; tabu; discrepancy limit; LNS; beam RN; primal workers in portfolios; fusion (pbqp-098); interruptible setup (pbqp-136) | Primal side on two tracks, under load (pbqp-077, primal-and-proofs.md) | `pbqp.fusion`, `pbqp.dfs_bab_wdeg_edac_ls` preview; `pbqp.ls_descent`, `pbqp.ls_tabu`, `pbqp.lns`, `pbqp.rn_beam`, `pbqp.portfolio_primal` experimental |
| S5b: further bounds and search | Restricted DEE with proofs; VACε at the root and to a depth with proofs; the LAP clique slot with proofs (pbqp-100, pbqp-137); improving substitutions; bucket elimination; root component split in DFS solves (pbqp-131), under LAP too (pbqp-143); decomposition during search (pbqp-132); RII at the root only (pbqp-133). Evaluated and not built: VAC branching and RASPS (pbqp-084), QPBO (pbqp-099), CABS/DP (pbqp-087) | toulbar2-gap.md §8–12, [persistency-measure.md](background/persistency-measure.md), [decomposition-during-search.md](background/decomposition-during-search.md) §6–7, primal-and-proofs.md (bucket elimination); the study pbqp-089 chose LAP (toulbar2-gap.md §13), and pbqp-090 compared it with the old default on f64 (§14) | `pbqp.dfs_bab_wdeg_edac_lap` preview, the default on i64 and i128 costs; `pbqp.dfs_bab_wdeg_vac_root`, `pbqp.dfs_bab_wdeg_vac`, `pbqp.dfs_bab_wdeg_edac_subst`, `_be`, `_dds`, `_sym` experimental; `_dee`, `_dee_sns`, `_rii_root` benchmark ids |
| S7: later | Hard-track diagnosis (pbqp-095): no root TRW-S step. Parked: pbqp-091; OpenGM HDF5 input is built (pbqp-093); parallel proofs merged in a prototype (pbqp-092). Not built: reuse across edits (pbqp-094), structured matrices (pbqp-096) | [hard-track.md](background/hard-track.md) §7; [reuse-across-edits.md](background/reuse-across-edits.md); [matrix-storage.md](background/matrix-storage.md) | — |

### D15. Views: adapt at compile time, materialise the rest

Campion uses views, adapted at compile time and monomorphised as Gecode's
are (Schulte & Tack), where they remove a copy from an inner loop. Their
cost is compile time and code size per cost type; `dyn` gives up the
inlining.

- **Views:** orientation as a zero-sized type parameter on edge kernels, so
  one kernel serves both endpoints, as in toulbar2; the reparametrised
  matrix C(a,b) − Δᵢ(a) − Δⱼ(b) over the interned base (D4), where an entry
  is ∞ when the base ∞ mask says so, not when a subtraction saturates; live
  options as iterators over the domain bitsets, never materialised
  submatrices; the working state as an overlay that references the
  instance and never copies it.
- **Materialised once:** merged parallel edges at solver setup, since AC*
  on the sum is stronger than on the parts; the ×K scaled instance that VAC
  needs; an LNS sub-instance only if measurements show it pays (D10).
- **Skipped or deferred:** offset views between original and normalised
  unary costs, which the instance stores both; subgraph views for
  assumptions, which are root decisions; a `GraphView` trait for
  reductions and connected-component views, until a second real
  implementation exists.

Detail: [propagation-and-bounds.md](background/propagation-and-bounds.md) §4.

### D16. Propagation engine: one dual state, two kinds of propagator

The named soft consistencies (NC, AC*, DAC, FDAC, EDAC, VAC, OSAC) are not
separate bounds. Each is a stopping condition for cost moves within one
state, a dual-feasible point (Δ, u) of the local-polytope LP; only OSAC, the
LP optimum, has a unique value. Campion therefore unifies the state, not the
algorithm. Every bound algorithm reads and writes the same Δ, unary, c₀ and
domain state, and the certificate is that state.

Propagators follow Gecode's model: contracting, weakly monotonic functions
(Schulte & Tack, CP 2009), with neither monotonicity nor idempotence
required. Order can change the result but not its correctness, recomputing
a node can reach an incomparable fixpoint, and the engine may stop before a
fixpoint. There are two kinds:

- **Hard propagation:** arc consistency on the ∞ entries of the immutable
  base matrices (Δ is always finite), on the D4 bitmasks. It is also
  monotone and idempotent, so its result does not depend on order.
- **Cost propagation:** EPT moves, block-coordinate ascent on the LP dual.
  They only prune and never remove a cheaper assignment, but they are not
  monotone, so the order of execution decides the bound.
- **∞ is outside the LP**, so hard propagation is needed in its own right.

The engine design that follows:

- **The EPT kernel is the only writer:** project an edge to a unary, extend
  a unary into an edge, project a unary to c₀, remove an option. It is the
  single place for trailing, events, certificates and the VeriPB log.
  Branching decisions and assumptions are kernel operations.
- **Priority classes**, cheapest first: hard propagation, elimination
  (R0, RE, RI, optional RII), NC, AC* (or DAC, FDAC and EDAC), DEE, and
  finally global staged propagators (VAC), which run only when every local
  queue is empty.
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
  They may write a warm start into the same state at the root; pbqp-095
  found that a root-only TRW-S step does not beat root VAC, so none is built
  ([hard-track.md](background/hard-track.md) §7).
- **VAC keeps i64 exactness** by running on an instance scaled by K and
  reporting ⌈c₀/K⌉.
- **Redundant global slots** (user decision, 2026-11-11; contract settled by
  pbqp-100). A global bound that no EPT expresses may sit beside the Δ state
  as a slot with its own residual. It reads only the residual unary costs
  that Δ leaves over the live options, never moves a cost, and writes only
  option removals with their own reason; its value adds to c₀, fails a node
  that reaches the top, and floors the node's branches. The LAP clique slot
  (`pbqp.dfs_bab_wdeg_edac_lap`) is the first: a node-disjoint clique family
  chosen once at the stable root by gain, re-solved at every stable search
  node after VAC, with forced-pair removals, and inside a root component over
  that component's nodes alone (pbqp-143); the root certificate carries
  each clique's integral duals, which `Certificate::check` confirms (D9).
  HBFS and its parallel forms refuse it (`SolveError::UnsupportedCliqueBound`),
  and so do `Lex` solves (`SolveError::CliqueBoundNeedsScalarCosts`). Proof
  mode logs it under DFS and Luby restarts (pbqp-137) and refuses it together
  with DEE, VAC, RII or RM (`ProofError::CliqueBound`). `Config::lap` in
  `exact.rs` documents the slot in full; the contract as pbqp-100 settled it
  is in
  [plan-history.md](background/plan-history.md#d16-the-lap-clique-slot-as-settled-by-pbqp-100).

The S2 baseline, the order of the bound work after it and the gap measured
after S2 are in
[plan-history.md](background/plan-history.md#d16-the-s2-baseline-and-the-gap-measured-after-s2).
Detail: [propagation-and-bounds.md](background/propagation-and-bounds.md)
§§1–3, §5 and §6.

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
  is the fallback, and a snapshot is a cache. An open node's bound is valid
  only under its path, assumptions and cutoff.
- **Restoration** (settled 2026-11-09 after a measured study,
  [state-restoration.md](background/state-restoration.md)). DFS restores by
  trailing. Copying plus recomputation as in Gecode was rejected on our
  cases: undo is 1.5–5.8 % of DFS time, batched replay re-runs expensive AC*
  and reductions, and trailing has the lowest peak memory. Frontier
  strategies use path replay, complete forks or both, chosen per strategy;
  HBFS restores an open node by batched replay from the root and keeps no
  snapshot cache
  ([question 6](background/settled-questions.md#question-6-state-restoration)).
  VAC is a rerun trigger for the comparison (state-restoration.md §7). It
  has landed and no task has rerun the comparison yet; whether to do so is
  open for the user.
  The contracts in §5 of that file are part of this decision.
- **`SearchState`, engine coupling and storage.** `SearchState` is an owned
  value holding the graph, the engine and a private trail. It offers `apply`
  and `propagate` (ending stable, failed or partial); checkpoints scoped to
  its history token, with `undo_to`, so strategies never hold raw trail
  marks; `replay`, batched into one propagation, which retreats to an
  ancestor rather than skip a decision on an eliminated node; and `fork()`,
  a complete, history-free state that is the snapshot primitive (the derived
  `Clone` is not). The engine reads a forward change feed that undo does not
  write, and residues are validated hints. Δ and unary costs live in flat
  arrays; the packed trail restores i64 and f64 exactly and drops root
  history; listable moves (D19) come from a separate optional journal. The
  contracts are in state-restoration.md §5.1–5.4.
- **Conflict-analysis readiness.** Decision ids, typed reasons that can name
  several antecedents, decision-level checkpoints and evidence lifetime are
  settled now (state-restoration.md §5.6). Learning itself is later
  research.
- **What search can ask of the state:**
  - per-value child bounds c₀ + c̃ᵢ(a), which are free after AC*;
  - `prefix_cost`, the exact cost of the assigned part, kept separate from
    c₀;
  - an optional state key and dominance test, if CABS/DP is ever built
    (see Beam and best-first search below).
- **Independent components.** A DFS solve whose stable root splits into
  components solves them as one AND node under shared budgets (pbqp-131);
  `Config::dds` splits stable nodes below the root as well (pbqp-132). LAP,
  the default on i64 and i128 costs, splits its root too (pbqp-143): each
  component's search evaluates the clique slot over its own nodes. On two
  copies of `regalloc-20-2` it takes 360 nodes, as `pbqp.dfs_bab_wdeg_edac`
  does, where the unsplit search took 45,035. With `dds` LAP splits its root
  alone. Symmetry, VAC, Luby restarts, a discrepancy limit, portfolios of more
  than one worker, f64 costs and proof mode keep the root whole. The rules are
  in the Components section of `exact.rs`'s module documentation.
- **BAB integration.**
  - The RN heuristic, a local-search seed or a warm start seeds UB before
    search.
  - Value order prefers the incumbent's option, then the lowest
    reparametrised unary cost.
  - The D10 RN selection rules are variable orderings (`exact::Order`), with
    dom/wdeg, which weights each edge by the failures it caused, and
    last-conflict, which branches again on the node of the last failure.
  - LLVM's rule ranks nodes by the cost of the spill option, which means
    nothing outside register allocation. `pbqp.dfs_bab` keeps the LLVM rule;
    a change of default is a new configuration id, so earlier run records
    keep their meaning.
  - **Measured choices.** Each was ranked by the rule below. The figures
    and their caveats are in
    [plan-history.md](background/plan-history.md#d17-measured-choices-of-configuration).
    - *Chosen default (pbqp-045, 2026-11-10):* `pbqp.dfs_bab_wdeg_edac`,
      dom/wdeg with last-conflict, EDAC with a budget of 10,000 repairs and
      RII off ([toulbar2-gap.md](background/toulbar2-gap.md) §5).
    - *Sequential default for S3 (pbqp-062, 2026-11-20):* it stays; HBFS
      ties and goes to DFS, and the ordering, not the strategy, decides
      robustness (toulbar2-gap.md §7).
    - *Candidate (pbqp-110), not promoted (pbqp-115, 2026-11-30):*
      `pbqp.dfs_bab_wdeg_edac_alt` is 1.07% behind on pairwise PAR2
      (toulbar2-gap.md §6).
    - *Parallel configuration for S3 (pbqp-067, 2026-11-22):*
      `pbqp.phbfs_wdeg_edac`, ahead of deterministic HBFS by 1.5% and 2.4%
      at 8 and 4 threads, margins smaller than the load noise, so a
      load-free rerun of both HBFS modes at 4 and 8 threads may revisit the
      choice (pbqp-140). The portfolio is out on load-independent evidence
      ([parallel-speedup.md](background/parallel-speedup.md)).
    - *Primal configurations for S4 (pbqp-077, 2026-11-23):*
      `pbqp.dfs_bab_wdeg_edac_ls` as the exact configuration and
      `pbqp.fusion` as the standalone heuristic, both on margins that load
      could flip; a load-free compiler rerun may choose LNS over fusion
      (pbqp-140; [primal-and-proofs.md](background/primal-and-proofs.md)).
    - *RII at the root (pbqp-133):* the default ranks first; root-only RII
      ties ([question 13](background/settled-questions.md#question-13-rii-during-search)).
    - *S5b (pbqp-089, 2026-12-29):* `pbqp.dfs_bab_wdeg_edac_lap` becomes the
      new default on i64 and i128 costs, promoted by pbqp-090. It proves 30 of 30 compiler
      instances where every other contender and toulbar2 prove 25, and all
      of the pairwise and layout tracks. It wins with refusals left out and
      with refusals counted as unproved. Measured under load, but the 25
      compiler misses of the others also miss with 62 CPU seconds each. Load
      can cost LAP one proof as well: sqlite3GenerateConstraintChecks needs
      about 15 CPU seconds, and reruns under load missed it, which leaves 29
      against 25. Two limits: the win rests on the compiler track alone, on
      the five graphs the bound was designed for, and without that track the
      old default wins. And LAP refuses `Lex<K>` and `HeapLex`, so
      `pbqp.dfs_bab_wdeg_edac` stays the default on those costs. The
      pairwise gap to toulbar2 stays open ([toulbar2-gap.md](background/toulbar2-gap.md) §13).
    - *f64 costs (pbqp-090, 2026-12-30):* `pbqp.dfs_bab_wdeg_edac` stays the
      default. On the pairwise and compiler tracks read as f64, it and LAP
      prove the same 61 of 73 entries and their PAR2 scores differ by 0.1%, a
      tie that goes to fewer features. Measured under load (toulbar2-gap.md
      §14).
    - *Where the default lives (pbqp-090):* one constant per cost type,
      `ExactCost::DEFAULT_CONFIG`, which the CLI and Python read. The run
      record names the id that ran. In C++, `solve_exact` without a config still
      runs `pbqp.dfs_bab`; every other solve names one.
  - **Ranking rule.** The comparison ranks configurations by instances
    proved, then PAR2 at the 60 s limit, each computed per track and
    averaged with the pairwise and compiler tracks weighted equally. From
    2026-11-23 the generated layout track (`benchmarks/pbqp-layout.toml`,
    pbqp-123) is a third track of equal weight (user decision); earlier
    selections keep their two-track meaning. The hard track
    (`benchmarks/pbqp-hard.toml`) is a separate stress report and never a
    fourth weight (decided 2026-12-12 after the external review). A PAR2
    margin under 1% counts as a tie. Ties go to the configuration with
    fewer non-default features (AC* before FDAC before EDAC, RII off before
    on, then LLVM's rule before other orderings, DFS before HBFS and no
    restarts before Luby, then no primal component before a local-search
    seed before primal workers; `benchmarks/pbqp_study.py` holds each id's
    features). Standalone heuristics prove nothing as a rule and are ranked
    by primal score, the primal integral averaged over the tracks, then by
    time to best-known. The study reports each track as well, and
    `pbqp.dfs_bab` may win. The promoted configuration becomes the default
    algorithm of the CLI and Python when none is named, replacing brute
    force, which stays available by name (settled 2026-11-10).
  - At a leaf, backpropagation runs in reverse elimination order, and the
    checker confirms the full assignment.
- **Beam and best-first search (CABS, A\*).** Beam search entered as beam
  RN. Exact CABS/DP (pbqp-087) is not built (decided 2026-12-12): no
  measured workload shows repeated residual boundary states, and
  reparametrisation and the edges RII and RM generate make the boundary
  key's soundness condition costly to keep. Reconsider it for a workload
  whose residual boundary states recur, shown for example by counting
  repeated keys under d-way branching along a fixed order with reductions
  off; d-way branching and the queries above stay available. The key and
  its conditions are in
  [plan-history.md](background/plan-history.md#d17-beam-and-best-first-search)
  and [search-and-state.md](background/search-and-state.md) §2.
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
result, not that replay matches incremental search.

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

### D19. Hooks for search, primal and proofs

The working state provides these, so that later stages need no
restructuring:

- **Original identities.** Options keep their original indices. Every
  internal edge, merged or created by RII or RM, maps to the original edges
  and endpoints it came from.
- **Typed events from the EPT kernel**, for the internal event sink:
  - cost moves (edge, endpoint, option, amount) and (node → c₀, amount);
  - prunes (node, option, reason), where the reason is ∞ unary, ∞ support
    (edge, partner), cost bound (c₀, c̃, UB in force), decision or
    dominance;
  - eliminations (kind, node, its domain then, neighbours, produced edge and
    matrix);
  - search events (open, branch, close, fail) carrying the path, c₀ and UB.

  Events carry a worker id. The sink is statically dispatched with a no-op
  default, so an unobserved solve pays nothing.
- **Listable Δ changes.** An optional move journal, separate from the undo
  trail and the engine's change feed, lists the Δ and unary → c₀ moves since
  a checkpoint. A per-node proof then logs only those changes.
- **Exact arithmetic.** Checked i64 costs; certificate sums in i128. Proof
  steps use i128 coefficients, degrees and bounds and u128 `pol` factors for
  every exact cost type, so i64 proofs keep their numbers. The proof log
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

The proof encoding is the local-polytope (tuple) encoding:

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

VeriPB is the only checker we need. CakePB shows that verified checking
exists, but it is out of scope (user, 2026-11-11). No published method
merges parallel VeriPB proofs. A prototype for finished HBFS solves does, and
VeriPB accepts its proofs: each worker's fragment cites one objective bound,
that of the best solution, and a merger closes the joint tree (pbqp-092,
[measured](background/primal-and-proofs.md#measured-merging-of-parallel-hbfs-proofs-pbqp-092)).
Proof mode stays sequential. The S6 plan in two steps is in
[plan-history.md](background/plan-history.md#d19-the-s6-plan-in-two-steps).

Detail: [primal-and-proofs.md](background/primal-and-proofs.md) Q1–Q3 and
[question 11](background/settled-questions.md#question-11-veripb-details).

## Adjacent algorithms (2026-11-11)

The roadmap note [roadmap-2026-11.md](../_notes/roadmap-2026-11.md), section 8,
checked earlier proposals against sources. The decisions, with their
outcomes; the measurements are in
[plan-history.md](background/plan-history.md#adjacent-algorithms-2026-11-11-with-measured-outcomes)
and the files linked there:

- **Partial optimality and QPBO.** Shekhovtsov, Swoboda and Savchynskyy
  (https://arxiv.org/abs/1508.07902) show that DEE is a special case of
  their improving substitutions. pbqp-097 measured the potential
  ([persistency-measure.md](background/persistency-measure.md)):
  `substitution-pruning` was a go and became
  `pbqp.dfs_bab_wdeg_edac_subst` (pbqp-101), which did not reach part_opt's
  figures; `qpbo-root` was a no-go, so pbqp-099 closed unbuilt. On
  two-option PBQP the roof dual equals the local-polytope LP, so QPBO would
  add only speed and persistent fixes where d = 2. This answers open
  decision 7 of [flows-and-cuts.md](../graph/background/flows-and-cuts.md).
- **Fusion moves** (Lempitsky et al., TPAMI 2010) need no QPBO here.
  Restrict each node to {aᵢ, bᵢ} with D7 assumptions and run exact search
  with a node cap; this is fusion done as LNS (`pbqp.fusion`). Two
  colourings that differ by a register renaming may fuse badly (pbqp-098
  measured it); pbqp-135, which is open, would align labels first.
- **LAP clique bound for the colouring core.** Summed over node-disjoint
  interference cliques, a min-cost assignment of each clique's nodes to
  registers (capacity 1) or spill (unbounded), using the `campion-graph`
  assignment workspace and forced-pair costs. It dominates both the
  spill-count bound and the clique cut of de Givry and Katsirelos. **D16
  allows it** (user decision, 2026-11-11) as a redundant global slot; built
  as `pbqp.dfs_bab_wdeg_edac_lap` (pbqp-100, proofs pbqp-137).
- **Bucket elimination** is a cheap exact path when the min-fill width ×
  log₂ d is small; RI and RII are bucket elimination of width ≤ 2. Built as
  `pbqp.dfs_bab_wdeg_edac_be` (pbqp-102); it proves nothing new on the
  tracks, and proof mode refuses it.
- **QAP** is a dense PBQP (user decision, 2026-11-11). QAPLIB and the Cost
  Function Library `qaplib` directory are read as a PBQP benchmark source,
  and there is no QAP family. Sewa et al.'s LAP-based alldifferent in
  toulbar2 beats CP-SAT and CPLEX on QAPLIB (AAAI-26; cpkb
  `2026-sewa-quadratic-assignment-problems-in-cost-function-n` and
  `2026-sewa-singleton-node-consistency-for-quadratic-assignm`).
- **Dropped.**
  - AND/OR branch and bound: daoopt solved 1,812 of 2,564 instances against
    toulbar2's 2,220 in Hurley et al. 2016, and toulbar2 took the top three
    places at UAI 2022 MPE. This drops static pseudo-tree search with context
    caching as a solver line, not dynamic decomposition, which is built as
    decomposition during search (user, 2026-11-23).
  - Marginals and the partition function: they need f64, are #P-hard and
    cannot be certified.
  - Message passing beyond pbqp-095.

## Evaluation

Every run records:

- solved count;
- PAR2 at a fixed time limit;
- time to optimality;
- primal integral and the gap over time, using the anytime log;
- optimality gap at the time limit;
- nodes per second.

**Solvers and tracks.** A configuration runs on a track through
`campion-bench --solver` with an id or a configuration text, not through a copy
of the track's manifest ([ADR 0009](../../docs/adr/0009-benchmark-manifests.md),
amended 2026-12-29 with the user's agreement; pbqp-106). Each set of
instances has one manifest, and the gap and compiler sets have one more per
thread count for the parallel solvers (`pbqp-gap-threads-N.toml` and
`pbqp-compiler-threads-N.toml`). Dated commands in `background/` may name a
deleted per-solver manifest, such as `pbqp-gap-wdeg-edac.toml` or
`pbqp-gap-phbfs-4.toml`: run the surviving manifest of the same instances,
`pbqp-gap.toml` or `pbqp-gap-threads-4.toml`, with `--solver` and the id that
the old name stands for.

Runs use fixed hardware, recorded commit and configuration, and seeded
generators. Results are stored as machine-readable JSON or CSV, separately
from the code.

**Load rule** (relaxed by the user on 2026-11-22). A timing run that chooses
a default or states a figure on a documentation page records the one-minute
load average before and after, and the figure is reported together with
those readings. Load does not reject a run. A figure measured with a reading
above the machine's core count is marked as measured under load.
Configurations that are compared are run interleaved or back to back, so
that they see similar load; once run records carry CPU time, comparisons
report it beside wall time. Node counts and proved optima do not depend on
load. The stricter rule of 2026-11-14 to 2026-11-21 is in
[plan-history.md](background/plan-history.md#evaluation-the-load-rule-before-2026-11-22).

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

Questions 1–8, 10, 11 and 13–16 are settled; each keeps its number in
[settled-questions.md](background/settled-questions.md):

- 1 crate placement, 2 shared search infrastructure, 3 bindings and
  5 corpus storage: settled by `docs/architecture.md` and D11, D13 and D17;
- 4 Diplomat callbacks: closures work on the calling thread, traits do not
  yet (structure-009);
- 6 state restoration: D17;
- 7 i64 details and 8 f64 bound tolerance: D2;
- 10 HBFS with work stealing and 14 deterministic parallel mode: D12;
- 11 VeriPB details: D19 (pbqp-051);
- 13 RII during search: off by default; pbqp-133 re-evaluated it, and
  pbqp-089 ranked it behind LAP (D17);
- 15 flat-cost register allocation: interchangeable registers (pbqp-085,
  with the search rule finished by pbqp-134) and the LAP clique bound (pbqp-086, pbqp-100);
- 16 shared removals in a live state: D12 (pbqp-064, pbqp-120).

Still open:

**Question 9: Hames & Scholz bounds.** Still unread: the 2006 paper is
behind an authentication wall and the thesis was not found. Priority is
low, because NC plus AC* subsumes any bound built from the assigned cost
plus row and column minima.

**Question 12: toulbar2 in CI.** pbqp-028 found that pytoulbar2 1.4.0.1
installs unattended from wheels on macOS arm64 and Linux x86_64 and
aarch64, and the passing set takes about 6 s. The cross-check is still the
opt-in `just crosscheck-toulbar2`; whether CI runs it is open.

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

- [plan-history.md](background/plan-history.md): how the brief and the stage
  order changed, plans of built stages, the old stage table and the
  measurements behind each configuration D17 names. Read it when a task asks
  why a decision or default stands, or reruns one of those measurements.
- [settled-questions.md](background/settled-questions.md): settled questions
  1–16 under their old numbers. Read it when a task cites one.
- [reference-implementations.md](background/reference-implementations.md):
  how LLVM, libFirm KAPS, pbqp-papa and the PBQP papers represent and solve
  PBQP. Read it for reductions, RN and backpropagation.
- [propagation-and-bounds.md](background/propagation-and-bounds.md): the soft
  consistencies as an LP dual, Gecode's engine model, the propagator
  decomposition, views and VACε measured. Read it for D15, D16 and bounds.
- [search-and-state.md](background/search-and-state.md): open nodes, CABS,
  DIDP, PBQP as a DP, parallel search and BAB integration. Read it for D12,
  D17 and D18; its §3 is superseded by state-restoration.md.
- [state-restoration.md](background/state-restoration.md): trailing against
  copying plus recomputation, measured, and the `SearchState`, fork, replay,
  change-feed and trail contracts. Read it for D17 and restoration.
- [portfolio-lessons.md](background/portfolio-lessons.md): Gecode's
  portfolio findings on sharing, proofs from coverage and long-lived
  workers. Read it for D12, the incumbent and parallel search.
- [primal-and-proofs.md](background/primal-and-proofs.md): VeriPB encoding
  and steps, measured proof overhead and check cost, local search, LNS,
  fusion, primal workers, min-fill widths and bucket elimination. Read it
  for D10, D19, primal work and proofs.
- [toulbar2-gap.md](background/toulbar2-gap.md): the gap to toulbar2, the
  default's selection, per-node cost, the alternating root, HBFS and
  restarts, VAC branching, interchangeable registers, colouring-core bounds,
  the LAP slot, RII at the root and the S5b ranking and its f64 comparison (§§1–14). Read it for
  ordering, bounds and default choices.
- [parallel-speedup.md](background/parallel-speedup.md): speedup curves of
  the portfolio and both HBFS modes at 1–8 threads, under load, and the
  parallel choice. Read it for parallel search and pbqp-140.
- [persistency-measure.md](background/persistency-measure.md): options that
  part_opt and toulbar2's DEE remove beyond Campion's root, the binary
  instances, and improving substitutions in Campion. Read it for DEE, QPBO
  and substitution pruning.
- [decomposition-during-search.md](background/decomposition-during-search.md):
  the second Loom report, DDS design, measured fragmentation (pbqp-088) and
  the DDS configuration (pbqp-132). Read it for component splits and
  chain-heavy layout instances.
- [instances-and-formats.md](background/instances-and-formats.md): formats,
  pairwise benchmark families and compiler-instance sourcing. Read it for
  D8, D11 and the harness.
- [reuse-across-edits.md](background/reuse-across-edits.md): who might edit
  and re-solve a graph, what a re-solve costs on the compiler track, and why
  no state is kept between solves (pbqp-094). Read it for D7.
- [matrix-storage.md](background/matrix-storage.md): bytes of matrices, masks
  and search state, the same matrices in sparse and structured forms, and the
  share of time in entry reads (pbqp-096). Read it for D4 and memory use.
- [hard-track.md](background/hard-track.md): the hard pairwise track, its
  selection and known values, toulbar2 on the compiler track, repeat
  spreads (pbqp-107) and the classified misses with the TRW-S trial
  (pbqp-095). Read it before ranking bound or search changes on the
  pairwise track.
