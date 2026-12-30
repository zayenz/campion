# History of the PBQP plan

This file holds text moved out of [brief.md](../brief.md) by pbqp-112 on
2026-12-25: how the plan and the stage order changed, the plans of stages
that are now built, and the measurements behind the chosen configurations.
The brief keeps the decisions that still bind and links here from each one.
Read a section when a task asks why a decision or a default stands, or when
it reruns one of the measurements below. The text is as the brief had it,
so "now" and "open" mean the date each passage gives.

## Revisions of the brief

This brief records the plan agreed with the user on 2026-11-04 in an
interview on branch `plan/pbqp`. It was revised on 2026-11-08 after S0, when
S1 and S2 were planned together and S3, S4 and S6 were given basic plans.
It was revised again on 2026-11-10, after S2, with the measured gap to
toulbar2 ([toulbar2-gap.md](toulbar2-gap.md)), when the order
of the remaining stages and the compiler corpus were settled.
It is the authoritative synthesis for the area. Background research, with
sources, is indexed under [Background](../brief.md#background).

## Objective as first written (2026-11-04)

The success criteria named the benchmark families below. The tracks that the
manifests measure are in the brief's Objective.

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

## D2: wider exact costs, as decided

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

## D9: the certificate and proof plan of S2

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

## D10: the basic S4 plan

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

Detail: [primal-and-proofs.md](primal-and-proofs.md) Q4.

## D12: the basic S3 plan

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

Detail: [search-and-state.md](search-and-state.md) §4.

## D14: stage order, amendments and the old stage table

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
([toulbar2-gap.md](toulbar2-gap.md)), so the bound limits both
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
- OpenGM HDF5 input: on 2026-11-10 the user chose to read `.h5` files
  directly, with libhdf5 as a system build dependency of the library and the
  wheels, and kept that on 2026-12-29. On 2026-12-30 they asked whether
  Campion could reimplement what it needs. OpenGM writes only plain,
  uncompressed arrays, so pbqp-093 now builds a small reader instead.
- Outcome of pbqp-095 (2026-12-24, [hard-track.md](hard-track.md)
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
  ([toulbar2-gap.md](toulbar2-gap.md)).
- Proof logging lands while every propagation step is still an EPT, so later
  features arrive with their proof steps rather than being retrofitted (D9).
- Parallel search then multiplies a strong sequential engine.

**S1 and S2 are designed together.** S1's working state is S2's search
state, and S1's reductions are the operations S2 runs during search. S1
builds the working state to D15–D19, even though S1 does not search yet.


The stage table as it stood before pbqp-112. The S2 row's "plug-in traits
(D5, D6)" were never built as public traits; D5 records the public surface
decided on 2026-12-12.

| Stage | Content | Exit criterion |
| --- | --- | --- |
| S0: model and I/O *(done)* | `Cost` trait (i64, f64); instance and builder; interning; `.pbqp` reader, writer and spec; converters (LLVM, pbqp-papa, wcsp/cfn, uai); brute-force solver; independent checker; uniform generator; proptest setup | Met |
| S0b: corpus and runner *(done)* | Register-allocation-like, instruction-selection-like and grid/MRF generators (D11); the runner adapter reads every supported format (D8) | Each generator gives identical instances for a seed on every platform, and its instances satisfy the generator's stated structure; the runner solves a fixture of each format; met |
| S0c: compiler corpus | A pipeline that dumps PBQP graphs from a debug LLVM build (`-regalloc=pbqp -pbqp-dump-graphs`) over the LLVM test-suite and other open-source code, never SPEC; a separate corpus data repository with release assets and a checksummed manifest recording each program's provenance and licence (D11, question 5); a campion manifest that fetches a compiler-track subset | The compiler track runs from the harness on dumped instances, and the default-ordering comparison in S5a uses them |
| S1: working state, reductions and heuristic *(done)* | Working state (D4, D15): parallel-edge merge, matrix metadata and ∞ masks, adjacency with orientation, the EPT kernel, the trail with mark/undo and typed observer events (D19). R0, RE, RI, RII and RM as kernel operations; early- and late-decision RN with pluggable selection; backpropagation; benchmark harness v1; promotion to preview; minimal Python and C++ bindings (build, solve, result) | Every reduction preserves the optimum against brute force; undo restores the state exactly; heuristic quality is measured against the LLVM-style configuration on generated instances (instances dumped from LLVM follow with S0c); the bindings run a solve; met on generated instances |
| S2: exact core *(done)* | The propagation engine (D16): hard ∞ propagation, NC with UB buckets, AC* with residual supports, staged deterministic queues. On-the-fly R0, RE and RI, with RII behind a flag. Decisions and `SearchState` with batched replay (D17); DFS branch and bound with d-way and binary branching; Δ certificates (Rust results only; bindings report the lower bound); anytime callbacks; assumptions and warm start; plug-in traits (D5, D6); toulbar2 cross-check; promotion to preview | Optima match brute force and toulbar2 on both tracks' small and medium instances; certificates check; replay is deterministic and sound (D18); first gap-to-toulbar2 baseline recorded; met on the generated and small public instances, with the compiler track's medium instances waiting on S0c |
| S5a: ordering and soft arc consistency *(done)* | Conflict-weighted variable ordering (dom/wdeg, last-conflict); a DAC order and FDAC; EDAC with an iteration budget; the default ordering chosen by measurement on both tracks (D17); a per-node profile after EDAC, since per-node cost is the remaining 1.3–4× factor | The gap study rerun after each step shows the gap closing on the pairwise track; optima and certificates still check; met, with `pbqp.dfs_bab_wdeg_edac` the default. Its profile led to the per-node speed-ups scheduled before S6 |
| S6: proof logging *(first step done)* | Two steps, for sequential DFS (D19). First: the local-polytope OPB encoding and VeriPB logging of Δ certificates, UB pruning, backtracking and RI, with proof mode refusing RII and RM. Then: `red` proofs for RII and RM eliminations (question 11). From here on each new feature lands with its proof step (D9) | Proofs check with VeriPB on the benchmark subset after each step; overhead measured. VeriPB is the only checker needed; CakePB is out of scope (user, 2026-11-11). First step met: all 18 proofs of `benchmarks/pbqp-proof.toml` check, with overhead measured in primal-and-proofs.md (pbqp-054) |
| S3: HBFS and parallelism | Sequential HBFS on the open-node record and path store; a DFS restart policy for ordering robustness; portfolio with the shared incumbent; parallel HBFS with the open list as the work pool; deterministic mode by bulk-synchronous HBFS rounds (D12) | Speedup curves on both tracks; deterministic mode reproduces results bit for bit; sequential HBFS proofs check. Met: deterministic mode and HBFS proofs (pbqp-066, pbqp-060), and the curves on both tracks, measured under load, with `pbqp.phbfs_wdeg_edac` chosen for promotion (pbqp-067, [parallel-speedup.md](parallel-speedup.md)) |
| S4: primal side | Anytime traces and primal-integral recording in the harness; descent and tabu on gain vectors; the D7 discrepancy limit; LNS through assumptions; beam RN; elimination-order helper (D10) | Primal integral and time to best-known solution improve on both tracks. Measured under load (pbqp-077, two tracks, since the layout manifest does not exist yet): met by descent, LNS and fusion against RN, and by `pbqp.portfolio_primal` against the sequential default. `pbqp.dfs_bab_wdeg_edac_ls` meets it except for pairwise time to best-known. Chosen for promotion in pbqp-078: `pbqp.fusion` and `pbqp.dfs_bab_wdeg_edac_ls`. Both choices rest on margins that load could flip. LNS leads fusion on every load-independent count, so a load-free compiler rerun may choose it ([primal-and-proofs.md](primal-and-proofs.md)) |
| S5b: further bounds and search | Restricted DEE, with its dominance proof step; VACε at the root and to a depth limit on a scaled instance; VAC-based branching and RASPS upper bounds; the LAP clique bound with its proof (pbqp-100, pbqp-137); decomposition during search (DDS), with the root component split as its depth-0 case (user, 2026-11-23; [decomposition-during-search.md](decomposition-during-search.md)), as an optional experiment; from question 15, dynamic interchangeable-register symmetry during DFS (pbqp-085, optional) and a stronger lower bound on the colouring core of flat register-allocation instances. CABS/DP is not built (2026-12-12) | Measured gap closure against toulbar2, ranked on the pairwise, compiler and layout tracks with equal weight, with the hard track as a separate stress report (pbqp-089) |
| S7: later | The hard-track diagnosis first (pbqp-095, not waiting for S5b; done 2026-12-24: root gaps dominate, but TRW-S does not beat root VAC, so no TRW-S step is built); parked behind it: DFS work stealing by path replay (delayed from S3), listener-based incremental reuse across edits, sparse and structured matrices if measurements justify them, and merging parallel proofs; OpenGM hdf5 awaits the user's decision (2026-12-12) | Chosen per item |

## D16: the S2 baseline and the gap measured after S2

The S2 baseline is hard propagation, NC with buckets and AC* with residual
supports, plus on-the-fly R0, RE and RI. The path after it, in order of value
per effort, is FDAC and EDAC with a budget (S5a), then restricted DEE, VACε,
and VAC-based branching and upper-bound heuristics (S5b).

**Measured after S2** ([toulbar2-gap.md](toulbar2-gap.md)). The
gap to toulbar2 is in node count, not node speed. In plain depth-first
search, EDAC instead of AC* cuts toulbar2's nodes on CELAR6-SUB0 from 1.1
million to 154 and proves cap131 and example, which AC* does not within
60 s. Campion's AC* root bound equals toulbar2's. Per-node cost differs by
about 1.3–4×. This confirms FDAC and EDAC as the first bound steps. DEE,
dichotomic branching and HBFS each gave at most about 2× once EDAC was on.

Detail: [propagation-and-bounds.md](propagation-and-bounds.md)
§§1–3 and §5.

## D16: the LAP clique slot as settled by pbqp-100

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

## D17: measured choices of configuration

These are the measurements behind each configuration that D17 names, with
the BAB integration text that introduced them. The ranking rule that
applies them stays in the brief.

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
    ([toulbar2-gap.md](toulbar2-gap.md) §5). Promoting it is a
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
    ([toulbar2-gap.md](toulbar2-gap.md) §7).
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
    ([toulbar2-gap.md](toulbar2-gap.md) §6).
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
    ([parallel-speedup.md](parallel-speedup.md)).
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
    ([primal-and-proofs.md](primal-and-proofs.md)). Promotion is
    pbqp-078.

## D17: beam and best-first search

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

## D19: the S6 plan in two steps

S6 starts with sequential DFS, in two steps (settled 2026-11-10). The first
logs everything that needs only `pol`, `soli` and RUP: Δ-certificates, UB
pruning, backtracking and RI, while proof mode refuses RII and RM. The second
adds the `red` proofs for RII and RM. VeriPB is the only checker we need. CakePB
shows that verified checking exists, but it is out of scope (user,
2026-11-11). No published method merges
parallel VeriPB proofs, so that is S7 research.

Detail: [primal-and-proofs.md](primal-and-proofs.md) Q1–Q3.

## Adjacent algorithms (2026-11-11), with measured outcomes

The roadmap note [roadmap-2026-11.md](../../_notes/roadmap-2026-11.md), section 8,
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
  [flows-and-cuts.md](../../graph/background/flows-and-cuts.md): QPBO only if the
  measurement shows binary instances matter.
- **Measured (pbqp-097, 2026-11-12)** in
  [persistency-measure.md](persistency-measure.md). Family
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
    ([persistency-measure.md §6](persistency-measure.md#6-improving-substitutions-in-campion-pbqp-101)).
  - DEE=2 (soft neighbourhood substitutability) removes far more than DEE=1
    on ProteinDesign, 2BE6 and cap131, so pbqp-079 should include it.
  - toulbar2's plain EDAC removed options beyond Campion's root (27% on
    5000194), with a higher bound on every instance with a nonzero bound
    except warehouse. pbqp-110 found the main cause: toulbar2's
    preprocessing always repeats the root propagation in the reverse and the
    original DAC order. `pbqp.dfs_bab_wdeg_edac_alt` does the same; its root
    equals or passes toulbar2's on 6 of the 14 study instances with a
    nonzero bound and is at most 1.6% below on the rest
    ([toulbar2-gap.md §6](toulbar2-gap.md#6-why-toulbar2s-edac-root-is-stronger-pbqp-110)).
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
  ([primal-and-proofs.md](primal-and-proofs.md#bucket-elimination-in-campion-pbqp-102)).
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

## Evaluation: the load rule before 2026-11-22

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
