# PBQP solver

This brief records the plan agreed with the user on 2026-11-04 in an
interview on branch `plan/pbqp`. It is the authoritative synthesis for the
area. Background research, with sources, is indexed under
[Background](#background).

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
mode. Compiler use, with Zirium as a consumer, follows from the same core.

Observable success:

- Two benchmark tracks run from one reproducible harness.
  - On the pairwise cost function network and MRF sets (CELAR,
    ProteinDesign, PIC2011 and OpenGM order-2 families), the exact solver
    tracks and closes its gap to toulbar2 over the stages.
  - On a Campion-built suite of compiler PBQP instances, it beats toulbar2
    and the Gurobi QP baseline outright by exploiting PBQP structure.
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
- Gurobi and CPLEX are optional external baselines in the harness, never
  dependencies.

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
  C(a,b) − Δᵢ(a) − Δⱼ(b).
- **EPT.** An equivalence-preserving transformation: it moves cost between
  c₀, the unary costs and the edges without changing the cost of any
  complete assignment.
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
- **Decision path.** The sequence of branching decisions from the root. It
  is the unit of work for DFS, HBFS, work stealing and determinism.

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
guaranteed exactness, and only i64 results are certified. `f64` is supported
but not certified. Python and C++ see two concrete graph and solver types
selected by dtype.

Numeric rules:

- i64 represents ∞ as `i64::MAX`.
- Construction returns a typed error for any instance whose finite costs,
  summed over its worst assignment together with the normalisation offset,
  could reach the sentinel.
- f64 uses IEEE infinity and compares costs exactly in S0. An f64 `Optimal`
  means best under floating-point arithmetic, and it is never certified. S2
  sets the tolerance for comparing against bounds.
- A reader that targets i64 scales decimal and float costs by a power of ten
  and records the digits on the instance. The default is 6 digits and the
  caller can change it. A reader that targets f64 keeps the values.

### D3. ∞ and negative costs

- Input may contain negative finite costs, which arise as coalescing
  benefits in register allocation. Internally the solver normalises to
  non-negative costs plus the offset c₀, and it reports costs in the
  caller's original scale.
- Search prunes against a dynamic top, top = min(UB, ∞).
- If every assignment costs ∞, the result is an explicit `Infeasible`
  status, never an ∞-cost "solution".

### D4. Representation

- The graph is sparse, with adjacency lists, stable node and edge ids, and
  O(1) edge disconnection.
- Base matrices are dense, row-major, interned and immutable. Unary vectors
  are interned as well.
- Each edge carries trailed Δ vectors for EPTs, plus cached metadata: zero,
  constant or independent, has-∞, and structural kind. Examples of kind are
  "∞ on the diagonal" (interference) and functional (for RM). Metadata
  covering LLVM's `WorstRow`/`UnsafeRows` is computed at interning time.
- Only RI, RII and RM create new matrices.
- Sparse and structured matrix storage may come later behind the same
  matrix interface, if benchmarks warrant it.

### D5. Pluggable architecture from the start

The extension points are traits:

- **Reduction rule:** R0, RE, RI, RII, RM.
- **Propagator / bound:** EPT-based on the shared Δ state; NC, AC*, EDAC,
  DEE, VAC and later others.
- **Brancher:** variable and value choice.
- **Search strategy:** DFS, LDS, HBFS.
- **Primal heuristic:** RN variants, local search, LNS.
- **Observer:** statistics, solution and bound events, proof log.

Each search node runs reduce → propagate → branch. Reductions and
propagators share one fixpoint engine over the Δ state. The RN heuristic is
both the default ordering and a source of the initial upper bound.
Eliminated nodes are restored by backpropagation at leaves.

### D6. Dispatch: static core with a dyn escape hatch

- The core uses generics with static dispatch, so inner loops are
  monomorphised.
- A registry of named, pre-instantiated configurations is reached through
  enum dispatch from the CLI and the bindings.
- A `dyn` adapter lets externally implemented plug-ins act as branchers,
  heuristics and observers. Python callbacks use it, and C++ callbacks use it
  as far as Diplomat allows.

### D7. Incremental use in v1: assumptions and warm start

- The model is a mutable graph with stable ids and a change journal.
- Each solve call accepts assumptions (fixing a node, forbidding options),
  an optional warm-start solution or upper bound, and limits.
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
- OpenGM hdf5 is deferred to S7.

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
reparametrisation, which can be checked in polynomial time. Full VeriPB
proof logging for reductions, EPTs and branch and bound is S6. The Observer
interface is designed for it from the start. We found no existing certified
WCSP solver, so this is treated as a research contribution.

### D10. Heavy primal side

The upper-bound side covers:

- reduction-based heuristics with early- and late-decision RN;
- pluggable RN node selection (LLVM's spill cost then degree, cost/degree
  ratio, max degree);
- RM;
- local search (ICM/min-conflicts descent with restarts);
- tabu search;
- LNS that uses the exact core on neighbourhoods.

### D11. Corpus

- Seeded, deterministic generators live in the repo:
  - uniform random;
  - register-allocation-like (chordal interference, register classes,
    aliasing, spill and rematerialisation options, coalescing);
  - instruction-selection-like DAGs;
  - grid/MRF.
- Small fixtures live in the repo.
- Compiler instances are dumped from a debug LLVM build over the LLVM
  test-suite and other open-source code. Zirium is a later source.
- Large corpora live outside the main repository, as release assets or a
  data repository, with a checksummed manifest that records provenance and
  licence, and a fetch script.
- Publishing the compiler PBQP suite is an explicit goal.

### D12. Parallel from the start: portfolio plus work stealing

- Every open subproblem is a decision path plus its lower bound.
- Workers own their search state and rebuild stolen nodes by recomputing
  the path.
- All workers share an atomic incumbent UB.
- A portfolio races diverse configurations and seeds, and work splitting
  runs within a configuration. Both are part of the first parallel stage.
- A deterministic mode, with fixed splitting and reproducible results and
  statistics, is required for tests and benchmarks.
- No global mutable state is allowed, and solver state is `Send`.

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
  dtype. Python callbacks reach
  the dyn escape hatch, including custom branchers and heuristics.
- C++ gets observers for solutions and bounds at minimum. Custom C++
  branchers and heuristics are a stretch goal until Diplomat's callback
  support has been checked.
- A CLI solves, converts, generates, checks and benchmarks instances.

### D14. Staged roadmap

Each stage ends with something measurable. The benchmark harness grows from
S1 onwards, and the compiler-instance corpus is built in parallel with S1
and S2. The `structure` area delivers benchmark harness v1 and the minimal
bindings with the S0 brute-force solver; S1 extends both to its solvers.

| Stage | Content | Exit criterion |
| --- | --- | --- |
| S0: model and I/O | `Cost` trait (i64, f64); graph; interning; `.pbqp` reader, writer and spec; converters (LLVM, pbqp-papa, wcsp/cfn, uai); brute-force solver; independent checker; generators; proptest setup | Round-trip and converter tests pass; the brute-force solver and checker agree on generated instances; LLVM and pbqp-papa sample files load |
| S1: reductions and heuristics | R0, RE, RI, RII, RM; early- and late-decision RN with pluggable selection; backpropagation; benchmark harness v1; minimal Python and C++ bindings (build, solve, result) | Reductions are proven optimal against brute force; heuristic quality on dumped instances is measured against LLVM's heuristic; bindings run a solve |
| S2: exact core | Plug-in traits (D5, D6); search-state abstraction; NC and AC* on Δ; on-the-fly reductions inside search; path-based DFS branch and bound; Δ certificate; anytime callbacks; assumptions and warm start | Optima match brute force and toulbar2 on both tracks' small and medium instances; certificates check; first gap-to-toulbar2 baseline recorded |
| S3: parallelism | Work stealing with path recomputation; shared incumbent; portfolio; deterministic mode | Speedup curves on both tracks; deterministic mode reproduces results bit for bit |
| S4: primal side | Local search, tabu, LNS over the exact core | Primal integral and time to best-known solution improve on both tracks |
| S5: stronger bounds | EDAC, DEE, VAC, HBFS (including HBFS with work stealing) | Measured gap closure against toulbar2 on the pairwise track |
| S6: proof logging | VeriPB proofs for reductions, EPTs and branch and bound | Proofs check with VeriPB on the benchmark subset; overhead measured |
| S7: later | Listener-based incremental reuse across edits; LP/TRW-S bounds; OpenGM hdf5; sparse and structured matrices if measurements justify them | Chosen per item |

## Evaluation

Every run records:

- solved count;
- PAR2 at a fixed time limit;
- time to optimality;
- primal integral and the gap over time, using the anytime log;
- optimality gap at the time limit;
- nodes per second.

Runs use fixed hardware, recorded commit and configuration, and seeded
generators. Results are stored as machine-readable JSON or CSV, separately
from the code.

The baselines are:

- toulbar2, at its defaults and with the closest matching configuration;
- LLVM's PBQP heuristic, through a faithful port or the dumped solutions;
- optionally Gurobi QP or MIP.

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
- Question 3: the Python module is `campion.pbqp`, and the FFI boundary fixes
  costs to `i64` and `f64`. The names of those instantiations are still open.
- Question 5, in part: benchmark instances are listed in manifests, fetched
  into a local cache and never committed. Where the self-built compiler suite
  is hosted is still open.

Questions 2 and 4 are still open.

1. **Crate placement.** Does PBQP live in its own crate (for example
   `campion-pbqp`) on top of `campion-core`, or as a module in core? The
   generic `Cost` trait, the generators, the benchmark harness and the CLI
   need homes as well.
2. **Shared search infrastructure.** Do the search-state abstraction,
   decision paths, work stealing and portfolio code belong in Campion-wide
   (or vallmo-shared) crates rather than in PBQP? The PBQP design should
   leave room to move them.
3. **Bindings.** What is the Python package namespace (`campion.pbqp`?), and
   how are the i64 and f64 instantiations named across FFI?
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
5. **Corpus storage.** Where do large corpora live: a separate data
   repository or release assets?

### Solver design

6. **State restoration.** The user's direction is to lean towards trailing
   but not decide yet. Gecode's lessons on copying, trailing and
   recomputation should drive the choice. The abstraction must admit
   trailing, copying and hybrids, and the choice is made by measurement in
   S2 and S3. See
   [bounds-search-and-certification.md](background/bounds-search-and-certification.md#state-restoration).
7. **i64 details.** Settled in D2.
8. **f64 bound tolerance.** What tolerance applies when comparing against
   bounds? Decide this in S2. D2 settles what `Optimal` means for f64.
9. **Hames & Scholz bounds.** Which bounds did the 2006 branch and bound
   use? Read the paper before S2 is finalised.
10. **HBFS with work stealing.** How do HBFS's open-node queue and work
    stealing interact? Decide this in S5, but keep the decision-path model
    compatible from S2.
11. **VeriPB encoding.** How is PBQP encoded in pseudo-Boolean form (one-hot
    options plus products for edges, or a tuple encoding)? How are
    elimination steps justified, possibly via the CP 2024 DP certification
    approach?
12. **toulbar2 in CI.** Can toulbar2 be installed in CI? If not, the
    differential tests run as a nightly or opt-in job.

## Testing

This is the area-level testing policy. Individual tasks may narrow it.

- **Level.** Broader regression coverage: focused unit tests plus
  property-based tests for every reduction, EPT and search component. The
  risk that justifies this is silent wrong optima.
- **Oracles.** Every solver path is checked against brute force on
  instances small enough to enumerate (the product of domain sizes within the
  brute-force limit), and every result is checked with the independent checker.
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

- [reference-implementations.md](background/reference-implementations.md):
  how LLVM, libFirm KAPS, pbqp-papa and the PBQP papers represent and solve
  PBQP, and which details the S0 and S1 design borrows or avoids.
- [bounds-search-and-certification.md](background/bounds-search-and-certification.md):
  WCSP bounds and search (soft AC, DEE, VAC, HBFS, variable elimination),
  the state-restoration literature, and the state of proof logging.
  Informs S2, S3, S5 and S6 and open questions 6 and 11.
- [instances-and-formats.md](background/instances-and-formats.md): formats
  to convert, benchmark families that are pairwise, and the sourcing of
  compiler instances. Informs S0, D8, D11 and the harness.
