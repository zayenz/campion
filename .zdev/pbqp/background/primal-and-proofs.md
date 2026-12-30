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
- **Precision (VeriPB 3.0.2).** The grammar (`docs/grammar.tex`, Integers)
  defines integers as digit strings with no size bound, and neither the
  README nor `proof_format_overview.md` states a precision or resource
  limit *(doc)*. The parser stores each constraint with i64, i128 or
  malachite BigInt coefficients, the smallest that fits, and
  `veripb-formula` 0.1.2 promotes on overflow. The objective, `pol` factors
  and conclusion bounds are BigInt; only constraint ids and similar
  positions must fit 64 bits *(source)*. So Campion's writer types are the
  limits, not VeriPB: `OpbWriter` takes i64 coefficients, `Pol` u128
  factors, `rup` and `red` i128 terms, and `Bound` is i128. CakePB was not
  checked; it is out of scope.
- **Measured (pbqp-051).** The tier-2 test
  `veripb_checks_costs_at_the_ends_of_the_i64_range` solves two instances
  with costs of i64::MAX − 1 = 9223372036854775806 (FORBIDDEN − 1) under
  `dfs-bab` and `dfs-bab-wdeg-edac`. One has optimum i64::MAX − 1 from an
  edge [T 0; 0 T] whose ends forbidden pairs force to agree; the other has
  optimum −(i64::MAX − 1) from a unary [−T, 0]. Each proof has a `pol` with
  four factors of T on constraints of degree at least 1, so the running sum
  leaves i64. VeriPB verifies all four, each in under 0.01 s with 3.8 MB
  peak RSS. With the first factor T lowered to T − 1 it rejects the proof
  (the next `rup` is not implied), also in under 0.01 s and 3.8 MB. On a
  hand model, min T·xa + T·xb with xa + xb ≥ 1, `pol 1 T * 2^65 * 2^65 d`
  passes through about 3.4·10³⁸, past i128::MAX, divides back exactly and
  proves the bound T; lowering the degree by 2^65 before dividing is
  rejected. VeriPB therefore does not bound a scaling factor such as VAC's
  K (pbqp-083); Campion's u128 and i128 types do.
- **OPB `=` gets two ids**, the ≥ half first and then the ≤ half
  *(Measured, pbqp-051)*. Campion's encoder writes two `>=` lines anyway.

## Measured proof overhead (pbqp-054)

*(Measured, pbqp-054)*: one `just proof-check` run over
`benchmarks/pbqp-proof.toml` at commit 16a19c2 from a clean checkout, on an
M1 Max with nothing else heavy running; rustc 1.98.1, VeriPB 3.0.2, 600 s
VeriPB timeout. All 18 proofs were accepted. Times are wall-clock seconds;
"solve" is without proofs, "logged" with them. Proof and OPB sizes are on
disk in `target/proofs`; the OPB is the same for both solvers.

| Instance | Solver | Status | Solve s | Logged s | Proof | OPB | VeriPB s |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| warehouse.wcsp | dfs-bab | optimal | 0.21 | 0.01 | 6.2 KB | 30.6 KB | 0.01 |
| warehouse.wcsp | wdeg-edac | optimal | 0.01 | 0.01 | 3.2 KB | 30.6 KB | 0.01 |
| example.wcsp | dfs-bab | feasible (10 s limit) | 10.01 | 10.02 | 655.8 MB | 99.7 KB | 22.63 |
| example.wcsp | wdeg-edac | optimal | 0.04 | 0.09 | 3.4 MB | 99.7 KB | 0.21 |
| smallLibfirmGraph.json | dfs-bab | optimal | 0.01 | 0.01 | 0.7 KB | 396.6 KB | 0.01 |
| smallLibfirmGraph.json | wdeg-edac | optimal | 0.01 | 0.01 | 0.7 KB | 396.6 KB | 0.01 |
| problematic.json | dfs-bab | optimal | 0.01 | 0.01 | 0.6 KB | 274.2 KB | 0.01 |
| problematic.json | wdeg-edac | optimal | 0.01 | 0.01 | 0.6 KB | 274.2 KB | 0.01 |
| CELAR6-SUB0.wcsp | dfs-bab | optimal | 0.61 | 3.19 | 141.1 MB | 5.7 MB | 111.37 |
| CELAR6-SUB0.wcsp | wdeg-edac | optimal | 0.26 | 0.36 | 2.1 MB | 5.7 MB | 65.41 |
| regalloc-10-1.pbqp | dfs-bab | optimal | 0.01 | 0.01 | 97.3 KB | 12.9 KB | 0.01 |
| regalloc-10-1.pbqp | wdeg-edac | optimal | 0.01 | 0.01 | 9.9 KB | 12.9 KB | 0.01 |
| uniform-16-1.pbqp | dfs-bab | optimal | 0.01 | 0.01 | 17.6 KB | 22.2 KB | 0.01 |
| uniform-16-1.pbqp | wdeg-edac | optimal | 0.01 | 0.01 | 9.2 KB | 22.2 KB | 0.01 |
| grid-4x4-1.pbqp | dfs-bab | optimal | 0.01 | 0.01 | 11.4 KB | 15.9 KB | 0.01 |
| grid-4x4-1.pbqp | wdeg-edac | optimal | 0.00 | 0.01 | 1.9 KB | 15.9 KB | 0.00 |
| isel-12-1.pbqp | dfs-bab | optimal | 0.00 | 0.01 | 5.8 KB | 12.2 KB | 0.00 |
| isel-12-1.pbqp | wdeg-edac | optimal | 0.00 | 0.01 | 1.5 KB | 12.2 KB | 0.00 |

"wdeg-edac" is `pbqp.dfs_bab_wdeg_edac`; "dfs-bab" is `pbqp.dfs_bab`. Node
counts with and without proofs match on every instance that finished.

- **Logging.** Most instances finish in about 10 ms either way, below the
  timer's resolution. The two instances with real search pay more than the
  published under 14%: CELAR6-SUB0 is 5.2× slower with dfs-bab (0.61 →
  3.19 s, 141 MB of proof) and 1.4× with wdeg-edac (0.26 → 0.36 s);
  example.wcsp wdeg-edac is about 2×, at small absolute times. That is
  within the 2–10× reported for smart-table CP propagators.
- **Time-limited case.** example.wcsp dfs-bab stops at its 10 s limit either
  way. It explores 924,580 nodes without proofs and 201,032 with them, so
  logging cuts the node rate by about 78% (4.6×), and writes 656 MB of proof
  that VeriPB checks in 22.6 s.
- **Checking.** VeriPB time grows with proof and OPB size, not with solve
  time. CELAR6-SUB0 takes 111 s for dfs-bab (180× the plain solve) and 65 s
  for wdeg-edac, whose proof is only 2.1 MB. *(Corrected, pbqp-109)*: the
  OPB alone checks in 0.07 s; the eight solution checks take most of it. That is far above the 1.4× reported for graph colouring. Apart from
  CELAR6-SUB0 and the time-limited example.wcsp dfs-bab run above, every
  proof checks in well under a second.

## Measured HBFS proof overhead (pbqp-060)

*(Measured, pbqp-060)*: one `just proof-check` run over
`benchmarks/pbqp-proof.toml` on the pbqp-060 working tree, based on 93ffdf0,
on the M1 Max. rustc 1.98.1, VeriPB 3.0.2, 600 s VeriPB timeout. The fix made
after the run touches only a proof path that no manifest instance reaches.
The run accepted 64 proofs, rejected none and had one timeout, CELAR6-SUB0
under `dfs-bab-wdeg-edac-rii`, which was already known. Load was 15 at the
start and rose to about 617 from other sessions, so the two CELAR6-SUB0 VeriPB
times below are probably inflated, and so is the ratio between them. A
re-time found no quiet window. "HBFS" is `pbqp.hbfs_wdeg_edac`, and "DFS" is
`pbqp.dfs_bab_wdeg_edac`. Every row is optimal under both, and node counts
with and without proofs match.

| Instance | Solver | Solve s | Logged s | Nodes | Proof bytes | VeriPB s |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| example.wcsp | DFS | 0.07 | 0.12 | 915 | 3,433,316 | 0.25 |
| example.wcsp | HBFS | 0.05 | 0.10 | 763 | 2,941,366 | 0.19 |
| CELAR6-SUB0.wcsp | DFS | 0.32 | 0.48 | 116 | 2,098,199 | 99.89 |
| CELAR6-SUB0.wcsp | HBFS | 0.36 | 0.65 | 227 | 5,189,346 | 583.90 |
| regalloc-10-1.pbqp | DFS | 0.01 | 0.01 | 23 | 19,670 | 0.01 |
| regalloc-10-1.pbqp | HBFS | 0.01 | 0.01 | 23 | 26,049 | 0.01 |
| uniform-16-1.pbqp | DFS | 0.01 | 0.01 | 8 | 9,381 | 0.01 |
| uniform-16-1.pbqp | HBFS | 0.01 | 0.01 | 8 | 9,456 | 0.01 |
| mbedtls_to_psa_error.0 | DFS | 0.04 | 0.17 | 1 | 14,096,916 | 2.16 |
| mbedtls_to_psa_error.0 | HBFS | 0.03 | 0.15 | 1 | 14,096,916 | 0.89 |

The other eight instances (warehouse.wcsp, smallLibfirmGraph.json,
problematic.json, grid-4x4-1, isel-12-1, generateSortTail.1, str_lower.0 and
sqlite3SrcListDelete.0) take one or three nodes. They write the same proof
under both solvers, and each checks in at most 0.05 s.

- **Logging.** HBFS's logging overhead is close to DFS's: example.wcsp goes
  from 0.05 to 0.10 s under HBFS and from 0.07 to 0.12 s under DFS, and
  CELAR6-SUB0 from 0.36 to 0.65 s against 0.32 to 0.48 s.
- **Proof size.** The two strategies explore different trees, so compare
  bytes per node. example.wcsp writes 3.9 KB per node under HBFS and 3.8 KB
  under DFS. CELAR6-SUB0 writes 22.9 KB per node under HBFS and 18.1 KB under
  DFS. The extra comes from re-deriving a restored node's state from the root
  and from the closing walk. On CELAR6-SUB0, HBFS also needs twice the nodes,
  so its proof is 2.5× larger.
- **Checking.** CELAR6-SUB0 dominates again. HBFS's 5.2 MB proof checked in
  584 s, just under the 600 s timeout, against 100 s for DFS's 2.1 MB proof.
  Both ran under heavy load. Recheck on a quiet machine before relying on
  CELAR6-SUB0 fitting the timeout under HBFS.
- **Coverage.** Tier-1 tests check HBFS proofs of brute-forceable generated
  instances, and of stopped solves at node limits whose proved bounds equal
  the reported ones. They also include a hand-built event stream for the
  floor prune justified through parked ancestors, which no generated solve
  reached. Tier-2 VeriPB tests accept all of them.

## Measured DEE proof overhead (pbqp-080)

*(Measured under load, pbqp-080)*: one `just proof-check` run over
`benchmarks/pbqp-proof.toml` in a snapshot worktree of the pbqp-080 working
tree, based on c85fd05. The run used the M1 Max, rustc 1.98.1, VeriPB 3.0.2
and a 600 s VeriPB timeout. The one-minute load was 193 at the start and 60
at the end, so every time below was measured under load. The run accepted
all 104 proofs, eight solvers on 13 instances, and rejected none, with no
timeouts and no errors. "DEE" is `pbqp.dfs_bab_wdeg_edac_dee`, and "EDAC"
is `pbqp.dfs_bab_wdeg_edac` from the same run. Every DEE row is optimal, and
node counts with and without proofs match.

| Instance | Solver | Nodes | Solve s | Logged s | Proof MB | VeriPB s | Dominance steps |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| example.wcsp | EDAC | 915 | 0.03 | 0.17 | 3.4 | 0.22 | |
| example.wcsp | DEE | 567 | 0.03 | 0.11 | 3.1 | 0.79 | 586 |
| CELAR6-SUB0.wcsp | EDAC | 116 | 0.25 | 0.36 | 2.1 | 57.59 | |
| CELAR6-SUB0.wcsp | DEE | 111 | 0.24 | 0.97 | 31.7 | 153.98 | 67 |
| warehouse.wcsp | DEE | 2 | 0.01 | 0.01 | 0.0 | 0.01 | 6 |
| regalloc-10-1.pbqp | DEE | 23 | 0.01 | 0.01 | 0.0 | 0.01 | |
| uniform-16-1.pbqp | DEE | 5 | 0.01 | 0.01 | 0.0 | 0.01 | |

"Dominance steps" counts the proof's `red` steps with a subproof: the
removals that move the objective. Removals that leave the objective alone
use a plain `red`, and removals that find no partner below the top use a
plain RUP. The other eight instances take one node and write the same proof
as EDAC.

- **Logging.** On example.wcsp, DEE's logged solve is faster than EDAC's:
  0.03 → 0.11 s against 0.03 → 0.17 s, over 38% fewer nodes. On CELAR6-SUB0,
  logging takes DEE from 0.24 to 0.97 s (4×), against 1.4× for EDAC.
- **Proof size.** Each dominance step writes a `pol` over the marginals of
  every pair of the node and its RI region, and a hinted RUP, once for the
  objective goal and once per logged solution. On CELAR6-SUB0, a dense
  instance, 67 steps make the proof 31.7 MB against EDAC's 2.1 MB. On
  example.wcsp, 586 steps cost less than the 348 nodes that DEE saves.
- **Checking.** VeriPB takes 154 s on CELAR6-SUB0 against 58 s for EDAC, well
  inside the timeout but under load. On example.wcsp it takes 0.79 s against
  0.22 s, since each `red` checks its goals against the core.
- **Coverage.** Tier-1 tests check DEE proofs over every soft consistency,
  binary and d-way, with and without the seed, on brute-forceable generated
  instances. One generator spreads unary costs wider than edge costs so that
  DEE fires often. A fixed instance has a removal below the root whose
  witness moves an RI leaf. The tier-2 VeriPB tests accept all of these
  configurations, the fixture solves under both DEE ids and the generated
  solves. Proof mode still refuses DEE with Luby restarts, under HBFS, and
  with RII or RM.

## Measured VAC proof overhead (pbqp-083)

*(Measured under load, pbqp-083)*: one `just proof-check` run over
`benchmarks/pbqp-proof.toml` in a detached snapshot worktree of the pbqp-083
working tree (stash commit 37a3054 on a03a17b). The run used the M1 Max,
rustc 1.98.1, VeriPB 3.0.2 and a 600 s VeriPB timeout. The one-minute load
was 84 at the start and 98 at the end, so every time below was measured
under load. The run accepted 129 of the 130 proofs, ten solvers on 13
instances, rejected none and had no errors. The one timeout is
`dfs-bab-rii` on CELAR6-SUB0, a stopped solve with a 1.3 GB proof that
pbqp-080's run did not include. "VAC root" is `pbqp.dfs_bab_wdeg_vac_root`,
"VAC D=2" is `pbqp.dfs_bab_wdeg_vac`, both at K = 1000, and "EDAC" is
`pbqp.dfs_bab_wdeg_edac` from the same run. Every VAC row is optimal, and
node counts with and without proofs match. "Root" is the lower bound that
the solver reports after the root, from `campion-bench` runs of the same
binary with `node_limit = 1`.

| Instance | Solver | Nodes | Solve s | Logged s | Proof MB | VeriPB s | Root |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| example.wcsp | EDAC | 915 | 0.12 | 0.30 | 3.4 | 0.26 | 15 |
| example.wcsp | VAC root | 110 | 0.07 | 0.20 | 0.5 | 0.14 | 24 |
| example.wcsp | VAC D=2 | 71 | 0.08 | 0.19 | 0.3 | 0.10 | 24 |
| CELAR6-SUB0.wcsp | EDAC | 116 | 0.25 | 0.36 | 2.1 | 131.20 | 0 |
| CELAR6-SUB0.wcsp | VAC root | 116 | 0.30 | 0.46 | 2.4 | 68.63 | 0 |
| CELAR6-SUB0.wcsp | VAC D=2 | 101 | 0.42 | 0.57 | 1.9 | 83.67 | 0 |

On the other eleven instances, both VAC solvers take the same nodes as
EDAC and write a proof of the same size to within 0.1 MB.

- **Logging.** On example.wcsp, VAC's higher root bound (24 against 15)
  cuts the search to 110 or 71 nodes, and the logged solve is faster than
  EDAC's: 0.20 and 0.19 s against 0.30 s. On CELAR6-SUB0, logging takes
  VAC root from 0.30 to 0.46 s (1.5×) and VAC D=2 from 0.42 to 0.57 s
  (1.4×), against 1.4× for EDAC.
- **Proof size.** The steps in the search need no division, so VAC adds
  only K·D₀ and the root's division step to what EDAC writes. On
  CELAR6-SUB0, VAC root has the same 116 nodes as EDAC and writes two
  more constraints, 22701 against 22699, but 2.4 MB against 2.1 MB: K adds
  three digits to every residual coefficient. There the division step is a
  bare `pol D 1000 d`, since every residual is a multiple of K. On
  example.wcsp, the nodes that VAC saves outweigh the wider coefficients.
- **Checking.** VeriPB takes 69 s for VAC root and 84 s for VAC D=2 on
  CELAR6-SUB0, against 131 s for EDAC in the same run and 58 s for EDAC in
  pbqp-080's run. Under load, the spread between runs is larger than any
  cost of the K-scaled coefficients, so this run shows no slowdown from
  K = 1000, whose coefficients still fit VeriPB's i64 or i128 storage.
- **Coverage.** Tier-1 tests check VAC proofs at the root, at depth 2 and
  at every depth, with K = 1000 and K = 3, with DEE and with Luby
  restarts, on brute-forceable generated instances, and stopped solves
  prove the root's bound. A fixed instance of three frustrated triangles
  has a root bound that VAC raises and whose division needs the axioms.
  The tier-2 VeriPB test accepts all of these configurations on that
  fixture, finished and stopped after one node, and on 100 generated
  solves, every third stopped. Planner scratch proofs with K = 2³² − 1 and
  2⁶² also check, so proof mode refuses no K that the solve accepts.
- **Refusal.** Proof mode refuses VAC with RII or RM with
  `ProofError::VirtualArcConsistency`, on soundness grounds rather than
  from a rejected proof. RII and RM introduce triple literals that carry
  no residuals, so the root's division cannot round their coefficients to
  multiples of K. With the refusal lifted, 300 generated tier-1 cases still
  checked: EDAC moves on scaled costs are multiples of K, so the gap needs
  RII to fold a residual that a VAC move at the root left off a multiple
  of K, which those cases did not hit.

## Measured proof-check scaling (pbqp-109)

*(Measured under load, pbqp-109)*: VeriPB 3.0.2 on proofs of
CELAR6-SUB0.wcsp written by the pbqp-109 working tree, based on cb6c805, on
the M1 Max with rustc 1.98.1. The instance has 16 nodes; its OPB has 94,384
variables and 9,280 constraints (5.7 MB). "DFS" is
`dfs-bab-wdeg-edac` (116 nodes), "HBFS" is `hbfs-wdeg-edac` (227 nodes) and
"dfs-bab" is `dfs-bab` (5,739 nodes). Every variant ran in three interleaved
rounds; figures are the median with the range in brackets. The one-minute
load, recorded before and after every run, ranged from 10 to 390, so every
reading is measured under load unless a load is given. Scripts and raw
results stayed outside git, under the task's scratch directory.

**Step mix at cb6c805.**

| Config | Proof | `rup` (hint-free) | `pol` | `del` | `soli` |
| --- | ---: | ---: | ---: | ---: | ---: |
| DFS | 2.1 MB | 10,844 (15) | 2,567 | 1,320 | 8 |
| HBFS | 5.2 MB | 20,319 (14) | 5,339 | 2,740 | 14 |
| dfs-bab | 141.1 MB | 398,915 (13) | 107,930 | 55,295 | 9 |

**Time by step kind.** VeriPB reports no time per kind, so each kind was
replaced by an unchecked assumption, and the table gives the difference to
the unchanged proof within each round. "soli" turns each `soli` into an
assumed objective bound `a … ≥ …` one below its cost, concluding with no upper
bound; "RUP" turns every `rup` into `a`; "hint-free RUP" only the `rup`s
without hints. The OPB with an empty proof checks in 0.07 s.

| Config | Check s | soli | RUP | hint-free RUP |
| --- | --- | --- | --- | --- |
| DFS | 73.1 [58.7–108.8] | 68.1 [47.6–98.8] | 13.9 [−7.9–44.3] | 18.9 [−36.2–19.9] |
| HBFS | 201.0 [123.9–245.5] | 185.3 [116.7–235.4] | 31.7 [22.9–56.7] | 8.1 [−17.0–98.0] |
| dfs-bab | 158.9 [124.0–214.7] | 15.0 [8.4–140.1] | 51.3 [25.3–108.5] | 14.9 [−64.1–96.7] |

- **Solutions dominate DFS and HBFS**, at 80–94% of each round's check.
  VeriPB 3.0.2 first tests whether the logged literals alone satisfy every
  constraint, and if they do, accepts the solution without propagating. A
  `soli` that lists only `x` leaves the `y` literals and clause pairs
  unassigned and always misses this fast path, so VeriPB propagates it
  through the model and every derived constraint alive at that point. A
  solution's cost therefore grows with the proof before it. Prefixes of the DFS proof that end just
  before and just after a `soli` give 0.07 → 0.12 s for the first (line 3),
  0.42 → 8.59 s for the second (line 556) and 98.2 → 114.1 s for the eighth
  (line 4769).
- **The OPB does not dominate.** It checks alone in 0.07 s, against
  pbqp-054's reading that the 5.7 MB model dominated the DFS check.
- **dfs-bab is different.** Its nine solutions and 13 hint-free RUPs take a
  smaller share; hinted RUPs take about a third, and `pol`, deletion and
  parsing the rest. The RUP split at cb6c805 is within the load noise; the
  changed proofs below resolve it on DFS and HBFS.
- VeriPB's `-u` mode, which skips checking, processed every proof, but 3.0.2
  then refuses the conclusion ("No solution has been logged"), so it gave
  timings only and is left out of the table.

**Changes tried.**

- **A. Full-assignment solutions (adopted).** A `soli` now lists a literal
  for every variable the proof knows by then: every `x`, the `y` of every
  model pair and introduced clause pair, and the RII `z` and `t`. The literals
  agree with the solution, so the fast path holds and VeriPB propagates
  nothing. On DFS the check drops from 58.7 s (load 15–22) to 5.24 s
  (load 72–76), single low-load readings. Each `soli` grows from about
  110 bytes to 1.02 MB (94,384 literals, one per OPB variable). DFS's
  proof grows from 2.1 to 10.3 MB, HBFS's from 5.2 to 19.5 MB and
  dfs-bab's from 141.1 to 150.3 MB.
- **B. Hints on the last hint-free search RUPs (adopted).** After A, the
  hint-free RUPs of leaves and of closes that pruned by the bound cost 5.91 s
  [5.76–6.22] of DFS's 11.30 s [11.03–11.76] check and 2.04 s [1.13–2.34] of
  HBFS's 16.14 s [13.04–16.94], at load 340–370. A leaf now hints the
  exactly-one constraints of its fixed nodes. For each entry with a positive
  residual whose two nodes are fixed to it, it also hints the row's
  `at_least` marginal and the other columns' `at_most` marginals. A close
  that pruned by the bound adds its C. Within each round, B saves 6.06 s
  [5.96–6.14] on DFS and 2.67 s [0.58–3.63] on HBFS. Only the root's
  `rup >= 0` stays hint-free. It adds 11 KB to DFS's proof.
- **Deleting the stale C before each `soli` (not adopted).** Paired with
  the unchanged proof, it took 58.5 s [57.4–84.7] against 60.8 s
  [57.6–72.6], within-round difference 0.13 s [−23.9–14.1]: no gain.
- **No deletions (not adopted).** Every `rup` assumed and every `del`
  dropped timed out at 600 s in one round, against 64.5 s with the
  deletions kept. The deletions keep propagation affordable.

After A and B, at load 316–370, DFS checks in 5.34 s [4.98–5.63], of which
hinted RUPs take 1.93 s [1.27–1.97] and solutions −0.17 s [−0.34–0.46],
that is nothing. HBFS checks in 12.50 s [12.45–14.27], with hinted RUPs at
2.94 s [2.55–3.32] and solutions at −0.01 s [−0.69–0.88]. The rest is
`pol`, deletion and parsing, where 8.2 MB of DFS's 10.3 MB are `soli`
lines.

**RII and the `t` literals.** The plan's default rule was to list every
variable, `t` included, unless that makes a manifest proof check slower or
more than doubles its size. Neither happened, so solutions list `t`. Below,
"without t" is the changed proof with its `t` literals stripped from every
`soli`.

| Instance | Config | Proof MB cb6c805 → with t (without t) | VeriPB s cb6c805 / with t / without t |
| --- | --- | --- | --- |
| example.wcsp | `dfs-bab-wdeg-edac-rii` | 24.4 → 25.2 (24.5) | 1.78 / 1.64 / 1.71 |
| psa_crypto (compiler) | `dfs-bab-rii` | 47.36 → 47.38 | 3.22 / 3.06 / – |
| generateSortTail (compiler) | `dfs-bab-rii` | 30.23 → 30.27 | 1.63 / 1.57 / – |
| CELAR6-SUB0, stopped at 10 s | `dfs-bab-rii` | 969.1 (868.7) | – / 306.7 / 730.3 |
| CELAR6-SUB0, stopped at 10 s | `dfs-bab-wdeg-edac-rii` | 889.9 (810.8) | – / 222.9 / 470.5 |

psa_crypto's solutions precede its triangles, so it has no `t` to list. The
two stopped CELAR6-SUB0 solves reach a different node each time (76 nodes
at cb6c805 against 62 with the change, and 28 against 23), so they compare
the changed proof with and without `t`, in one round each. Their solutions
list up to 2.06 million literals.
Before, these proofs took over 400 s or timed out (pbqp-055, pbqp-083).

**Against solve time.** Each binary solved and checked in three paired,
interleaved rounds. DFS and HBFS ran in a quieter window, VeriPB at load 10
to 170 and the solves at load 21; dfs-bab ran VeriPB at load 11 to 345 and
the solves at load 10. "Logged" is the logged solve's wall time, which
matches the "Logged s" of earlier tables, and "elapsed" its
`elapsed_seconds`. Node counts with and without proofs are equal everywhere.

| Config | Version | Proof MB | Logged s | Elapsed s | VeriPB s | ÷ logged | ÷ elapsed |
| --- | --- | ---: | ---: | ---: | --- | ---: | ---: |
| DFS | cb6c805 | 2.1 | 0.375 | 0.084 | 71.3 [57.8–78.2] | 190 | 849 |
| DFS | A + B | 10.3 | 0.505 | 0.226 | 2.40 [2.38–4.41] | 4.8 | 10.6 |
| HBFS | cb6c805 | 5.2 | 0.589 | 0.266 | 105.3 [103.9–138.4] | 179 | 396 |
| HBFS | A + B | 19.5 | 0.810 | 0.512 | 7.16 [6.67–8.61] | 8.8 | 14.0 |
| dfs-bab | cb6c805 | 141.1 | 3.142 | 2.853 | 116.9 [99.6–183.9] | 37.2 | 41.0 |
| dfs-bab | A + B | 150.4 | 3.289 | 2.992 | 72.9 [71.4–104.1] | 22.2 | 24.4 |

Within each round, A and B save 68.9 s [55.4–73.8] on DFS, 96.7 s
[96.7–131.8] on HBFS and 44.0 s [28.3–79.7] on dfs-bab. An earlier paired
batch at load 110 to 390 gave the same picture: DFS 129.1 → 4.50 s against
logged solves of 0.749 and 0.742 s, and HBFS 188.9 → 11.79 s against 0.926
and 1.084 s. The plain solve took 0.25–0.28 s wall (0.017 s elapsed) on DFS
and 0.25 s (0.029–0.030 s) on HBFS with either binary, and 0.41–0.43 s
(0.19 s) on dfs-bab. Writing the longer solutions costs about 18 ms of
elapsed time per `soli` (DFS 0.084 → 0.226 s for 8, HBFS 0.266 → 0.512 s
for 14).

**Proof size for LNS and fusion.** `solve_lns` and `solve_fusion` write
proofs of `soli` lines alone, with no derived constraints, so their
solutions checked cheaply before (the first DFS solution above, 0.12 s) and
gain no speed from A. Each improving solution they log now costs as many
literals as the model has variables: 1.02 MB on CELAR6-SUB0, so a run that
logs 1,000 improvements writes about 1 GB, against about 110 KB before.

**Ten times the logged solve.**

- **By wall time (primary).** Reached on CELAR6-SUB0 under DFS at 4.8× and
  under HBFS at 8.8×, from 190× and 179× at cb6c805. dfs-bab falls from
  37.2× to 22.2× and does not reach it.
- **By elapsed time.** Not reached: 10.6× under DFS, 14.0× under HBFS and
  24.4× on dfs-bab. What remains on DFS and HBFS is hinted RUPs, `pol`,
  deletion and parsing, with `soli` lines making up most of the bytes
  parsed. Closing the rest needs shorter solution lines, which lose the
  fast path unless VeriPB checks a partial assignment without propagating,
  or cheaper hinted RUPs.
- **At scale.** dfs-bab writes about 70 hinted RUPs and 19 `pol`s per node,
  and after A and B its solutions no longer matter. Reaching 10× needs about
  2.5× less work per node: one D/C `pol` per propagation fixpoint instead of
  one per bound removal, and fewer or cheaper hinted RUPs.

**Manifest run.** One `just proof-check` run over `benchmarks/pbqp-proof.toml`
with the changed logger, 600 s VeriPB timeout, at load 94 falling to 8,
accepted all 143 proofs, with none rejected, no timeouts and no errors. On
CELAR6-SUB0, the DFS proof (10.3 MB) checked in 2.32 s against a 0.46 s
logged solve, HBFS (19.5 MB) in 6.47 s against 0.65 s and dfs-bab
(150.4 MB) in 72.0 s against 5.65 s. The Luby, alternating-DAC and VAC
configurations checked in 2.2 to 2.4 s. The stopped RII solves, which
timed out before, checked in 189 s (`dfs-bab-rii`, 1158.7 MB) and 161 s
(`dfs-bab-wdeg-edac-rii`, 1197.7 MB). DEE stays slow, at 131.7 s for a
37.9 MB proof; this task did not measure where its time goes.

## Measured per-node proof work (pbqp-138)

*(Measured, partly under load, pbqp-138)*: VeriPB 3.0.2 on the `dfs-bab`
proof of CELAR6-SUB0.wcsp (5,739 nodes, optimum 159), written by the
release build of commit 0e2b67ed, on the M1 Max (10 cores) with rustc
1.98.1. The one-minute load, recorded before and after every run, was 174
to 364 for the baseline's rounds. In the three rounds after the change it
was 4 to 9 in the first and up to 141 in the other two. So every reading of
the baseline's rounds, and those of the later rounds from the second
round's first check on, are measured under load. At a load above 170 a
single-threaded run's wall time stretches two to three times and varies
with the load, so the primary timing is CPU time, user plus system from
`/usr/bin/time -l`, for the check and the logged solve alike; wall times
are in the evidence. Each variant ran in three rounds, interleaved in a
fixed order, and each run took the shared measurement lock; figures are the
median with the range in brackets. The counts are deterministic and are the
primary evidence. The scripts (counts, ablation, profile split, timing
harness) and the raw results are in the task's evidence directory, outside
git.

**Per node at 0e2b67ed.** The proof is 150.35 MB. A C `pol` has the last
solution among its operands; a D `pol` adds the node's moves to the
previous D.

| Metric | Total | Per node |
| --- | ---: | ---: |
| Proof bytes | 150,350,343 | 26,198 |
| `pol` | 107,930 | 18.81 (6,838 B) |
| of them C `pol`s, D + K·S | 53,352 | 9.30 |
| of them D `pol`s | 54,577 | 9.51 |
| Hinted RUP | 398,914 | 69.51 (17,065 B) |
| of them hinted by one C | 393,214 | 68.52 |
| Hint-free RUP (the root's `rup >= 0`) | 1 | |
| `del` | 55,295 | 9.63 |
| `soli` | 9 | |
| VeriPB CPU s | 81.77 [80.98–82.91] | 14.2 ms |

A C has 71.9k nonzero coefficients on average and a D 49.1k; a D `pol`
adds 1.4k sparse terms to the previous D. The RUPs hinted by C read 2.81e10
C terms in all, 71.5k each. The hints number 602,377, 1.5 per RUP, with no
duplicates. Of the 393,202 removal clauses that rest on C, 159,723 (40.6%)
are read later: 197,615 times as hints and 784,065 times as `pol`
operands of cancellations.

**Time by step kind.** VeriPB 3.0.2 reports only its total time, so each
kind was turned into unchecked assumptions with the same constraint ids:
P_R assumes every hinted RUP (`a C ;`), P_RC also replaces every C `pol`
by `a >= 0 ;`, and P_RP every `pol`. Each variant is accepted with the
same conclusion as the proof, and inserting one more `a` line makes
VeriPB reject P_R, so the ids stay aligned. The shares are differences
within each round.

| Share | Computed as | CPU s | Share of the check |
| --- | --- | --- | --- |
| Hinted RUP | P0 − P_R | 30.52 [29.75–31.29] | 37.3% [36.7–37.7] |
| C `pol`s | P_R − P_RC | 25.87 [25.87–26.22] | 31.6% [31.6–32.0] |
| D `pol`s | P_RC − P_RP | 23.51 [23.46–23.64] | 28.8% [28.5–29.0] |
| Rest: parsing, `del`, `soli`, the OPB | P_RP | 1.87 [1.76–1.90] | 2.3% [2.1–2.4] |

The split has limits. RUP cost scales with the size of C, so a `pol`
change also changes RUP cost. A line's parsing is charged to its kind.
P_RC and P_RP keep fewer dense constraints alive, so cheaper deletions are
charged to the `pol`s. The per-RUP reset of the assignment is in the RUP
share. And the split does not predict a change's saving, since a change
reshapes the proof; only re-measuring does.

**Profile cross-check.** One `/usr/bin/sample` run on the proof, untimed,
put 58.0% of the samples in the `pol` rule's computation, 37.0% in the RUP
rule's, 4.0% in parsing and 0.1% in deletions, which agrees with the
ablation. Most `pol` samples are in adding two constraints. VeriPB 3.0.2
adds by merging the second operand's terms into a copy of the first, and
converts each coefficient of the second through a big integer on the way;
each operand that a `pol` names is first cloned from the database. A `pol`
therefore costs about the size of every operand and of each intermediate
sum, not the number of `pol` lines.

**No-gos from counts.**

- **Minimising hint lists.** Only 5,700 RUPs, one per node, have sparse
  hints; simulating VeriPB's hinted propagation, they read 5.88M terms
  against 5.48M for an ideal order, and every RUP hinted by C has that one
  hint. The bound is about 0.4M of 2.8e10 term reads, under 0.01%.
- **Reusing an earlier C unchanged.** The C before a batch of removals
  refutes 5,214 of 391,855 removals and all of only 660 of 53,340 batches
  (1.2%).
- **One D and C per propagation fixpoint.** The next C would refute 47,771
  of 50,473 batches (94.6%), but the rest need fallback derivations, and
  cancellations make the removal clauses circular, which needs snapshot
  and fallback machinery.
- **A smaller C.** Weakening about 72k terms per `pol` would write about
  37 GB of `w` steps; the sparse part of a D `pol` is only 1.4k terms.

**The change: one `pol` per removal by the bound.** The change that
carries the bound step through moves, on top of commit 0e2b67ed, keeps C
while S stays the same. Each bound step adds the moves since the last step
to the previous C by one `pol`. D takes the same moves in by one `pol` only
when a step reads D: when the node opens, when the root ends, or for a
clique-slot step. The search is unchanged. Plain and logged solves
visit 5,739 nodes before and after, and every proof of `just proof-check
benchmarks/pbqp-proof.toml 1800` is accepted (156 of 156), with equal
plain and logged node counts for every finished solve.

| Metric | 0e2b67ed | After the change | Per node after |
| --- | ---: | ---: | ---: |
| Proof bytes | 150,350,343 | 153,361,399 | 26,723 |
| `pol` | 107,930 | 55,532 | 9.68 (7,428 B) |
| of them C `pol`s | 53,352 | 53,352 | 9.30 |
| of them carried from the previous C | 0 | 50,878 | 8.87 |
| of them D `pol`s | 54,577 | 2,179 | 0.38 |
| `pol` operands | 3,087,805 | 3,364,577 | 586 |
| Hinted RUP | 398,914 | 398,914 | 69.51 |
| `del` | 55,295 | 55,291 | 9.63 |

The plan predicted a 33% saving: 0.55 times the 60.4% `pol` share. The
first build fell short because it wrote each sum the way 0e2b67ed did, the
terms left to right and the dense constraint last. In a single untimed
reading its check took 73.4 s of CPU, about 10% under the baseline
median. Its 2,180 D `pol`s, which add the moves since the node opened,
took 12.0 s (P_RC − P_RP). Each operand of a left-to-right sum is merged
into the growing sum, so the cost rises with the square of the terms
added. The change therefore writes the dense constraint first and adds
the sparse terms to it as one balanced sum, which
`Pol::balanced_sum` in campion-proof writes. The proof keeps the same
lines and the same size; only the order within each `pol` differs.

**Measured effect.** Three rounds, the baseline binary interleaved with
the change's, with the check's split taken from the change's proof:

| Run | 0e2b67ed, CPU s | After the change, CPU s |
| --- | ---: | ---: |
| VeriPB check | 75.74 [72.85–77.64] | 45.36 [44.84–48.07] |
| Logged solve | 5.87 [5.86–6.23] | 5.81 [5.79–5.93] |
| Plain solve | 0.41 [0.40–0.41] | 0.41 [0.40–0.43] |
| Check ÷ logged solve | 12.9× | 7.8× |

| Share after the change | CPU s | Share of the check |
| --- | --- | --- |
| Hinted RUP | 26.80 [26.40–29.91] | 59.1% [58.9–62.2] |
| C `pol`s | 15.87 [15.61–15.89] | 35.0% [32.5–35.4] |
| D `pol`s | 0.97 [0.95–0.99] | 2.2% [2.0–2.2] |
| Rest: parsing, `del`, `soli`, the OPB | 1.60 [1.58–1.70] | 3.5% [3.3–3.8] |

The check falls by 40%, and the ranges do not overlap. The first round, at
a load below 10, gave both check medians, 75.74 and 45.36 s. The fall beats
the predicted 33%, because the D `pol`s nearly vanish and the C `pol`s become
cheaper too. VeriPB's maximum resident size is 284 MB, against 282 MB. The
check now takes 7.8 times the logged solve's CPU time, against 12.9 times
in the same rounds and 12.3 times in the baseline's own rounds, so the
ten-times target is met.

The logged solve is not slower. The first balanced build built each sum
by nesting string copies and summed the lag of D in an ordered map. Its
logged solve retired 59.0e9 instructions against 54.2e9 for 0e2b67ed (+9%),
and took 6.56 s of CPU against 5.96 s in its rounds. The change writes
each balanced sum into one string, and sums the lag once, when a `pol`
reads it. It writes the same proof byte for byte and retires 52.4e9
instructions (−3%).

**Stopping rule.** G0 built the change: the predicted 33% exceeds 10%.
G1 kept it, since the check fell by 40% with no overlap. The check is
also within ten times the logged solve, so the rule stops here. The lazy
removal clauses (change B) were not built, although the hinted RUPs now
take 59.1% of the check and G2's estimate, 0.59 × 59.1% = 35%, would
have passed its gate.

## Measured merging of parallel HBFS proofs (pbqp-092)

**Answer.** Yes, for finished solves. A prototype merged the fragments of
parallel HBFS workers into one proof, and VeriPB 3.0.2 accepted it with up to
four workers' clauses in the derivation of the bound. The prototype is a
patch on 70403622, a Python merger and a run script, kept outside git.
Production proof mode is still sequential.

**Method.**

1. Each worker writes its own proof: the root section, then the leases it
   explores, each replayed from its own root. It logs no `soli`. Where a step
   needs objective ≤ u−1, it cites the reserved id m+1, m being the number of
   model constraints.
2. The worker also records, outside the proof, each closed path with its
   clause ¬P, and each parked node with its own bound c₀, its region's bound,
   its D, its exactly-one constraints and its children. The D of a parked node stays alive.
3. A node pruned only by the bound of its region gets a `floor` record and no
   clause, because the reason can lie at an ancestor that another worker
   parked.
4. The merger writes one `soli`, for the best solution, then each fragment in
   any order with its ids shifted and m+1 mapped to that `soli`.
5. It then walks the joint tree from the root. A parked node whose own
   bound c₀ reaches the optimum u* closes through its C. Any other closes from its
   children's clauses, and C covers the children pruned by their bound. A
   region with neither a clause nor a sufficient bound is an error.

**Why it is sound.** The optimum u* is at most every cutoff u that a worker
used, so objective ≤ u*−1 is at least as strong as each constraint that
m+1 stood for.

- D, hard supports and the introductions of pair and RII variables do not use
  the objective bound.
- C = D + K·(objective bound) only gets stronger, with the same left side.
- A hinted RUP (removal, failure, leaf, bound prune, close) still propagates
  to a conflict from stronger constraints. A leaf costs at least u*.
- Only clauses over the node variables cross between workers, so the order
  of the fragments is free. Children come before parents only in the walk.

**Results.** Four threads, release build; one-minute load 131 to 154 on 10 cores.
"Workers" counts those with a region clause in the backward cone of the
contradiction. `noseed` drops the RN seed, which gives larger trees. Every
proof below was accepted at the solver's optimum, which brute force confirmed
except on example.wcsp. The generated instances are dense (10 nodes, all
pairs joined, at most 4 options), wide (16 nodes, 60% of the pairs, at most
5) and regalloc (8 nodes); the number is the seed.

| Instance | Configuration | Nodes | Workers | Merged bytes |
| --- | --- | ---: | ---: | ---: |
| dense:5 | noseed | 63 | 4 | 113,107 |
| dense:5 | noseed, RII | 57 | 4 | 1,458,757 |
| dense:5 | noseed, RM | 66 | 4 | 4,073,330 |
| wide:5 | noseed, RM | 28 | 3 | 1,863,886 |
| regalloc:79 | default | 21 | 3 | 50,431 |
| regalloc:79 | noseed | 30 | 4 | 61,584 |
| example.wcsp | default | 777 | 4 | 2,866,030 |
| example.wcsp | noseed | 347 | 4 | 1,175,062 |

The sequential HBFS proof of example.wcsp takes 763 nodes and 2,925,077
bytes. The run merged 30 parallel proofs, and all were accepted: 14 with two or
more workers in the cone, 16 with one. The one-worker cases include
warehouse.wcsp, smallLibfirmGraph.json, problematic.json and both infeasible
fixtures. In a debug build with the log's assertions on, all 23 solves of
the generated fixtures gave accepted proofs. The author also reported 275 more
accepted runs, 141 of them with two or more workers in the cone; their output
was not kept, and they did not compare the bound with the solver's.

Only the wide:5 run needed a `floor` record, so that path rests on one proof.
Its fragments were kept from an earlier run and merged again, and no
debug run of it was kept.

**Controls**, on seven merged proofs:

| Change | Result |
| --- | --- |
| Steps of one contributing worker emptied, each worker in turn | all rejected, by RUP in the walk |
| A closed record dropped | the merger refuses; the forced proof is rejected, 7 of 7 |
| A cited clause written without one literal | rejected, 27 of 27 |
| A factor lowered in a cited `pol` | rejected, 11 of 28; the rest stay valid |
| A worse solution claimed optimal | rejected, 7 of 7 |
| All solutions first, in increasing cost | rejected at the second `soli`, 7 of 7 |
| All solutions first, in decreasing cost, citing the last | accepted, 7 of 7 |

Lowering a `pol` factor gives another valid inference, so its acceptance is no
fault in the checker: the later steps did not need the lost strength.

**Against the earlier sketch.** The best `soli` alone is enough. Renaming the
extension variables per worker was not needed: four proofs with 53 to 2,773
variables introduced by more than one worker were accepted without it. A
separate check, whose output was not kept, compared all 4,784 repeated
variables in the five retained sets that have any: each had the same
definition in every worker. VeriPB does not require the variable of a `red` to be new, only
that the witness works, so the repeats pass; a definition that differed
would not be sure to.

**Cost.** Every worker repeats the root section, which was byte for byte the
same in all workers of each run that got past its root. On wide:5 it takes
97 KB of each fragment. A
production version would write it once. Merging does not shorten checking,
because VeriPB checks the merged proof sequentially.

**Not covered.** Stopped solves, whose guard variable `lb` replaces the
objective bound; an infeasible instance with several workers in the cone;
deterministic HBFS; assumptions; d-way branching; i128 and lexicographic
costs; DEE, VAC, LAP, substitutions, symmetry and removals shared through the
board. CELAR6-SUB0, and RII on example.wcsp, were left out for size.

The patch, both scripts, the results and eight sets of fragments are in
`campion-evidence/campion/pbqp-092/`.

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

**Measured size (pbqp-051).** Method: `campion pbqp convert` writes each
instance as `.pbqp` and as `.opb`. A scratch script re-encodes the `.pbqp`
with the names, order and spacing of `encoding.rs`, and asserts that the
result equals Campion's `.opb` byte for byte, apart from the `* costs are
scaled` comment; all 34 instances passed. It then writes the variant, in
which every node pair whose finite entries all cost the same becomes one
clause `1 ~x_i_a 1 ~x_j_b >= 1` per forbidden pair, with no y literals and
no marginals. Variables are the literals; terms count every coefficient
occurrence, the objective included. The large-domain instance is generated
by campion-bench's grid source (seed 1, 6×6, 100 labels, max cost 100,
random pairwise costs; `grid-6x6-100-1.pbqp`, sha256
`a6bffa7ddf466d9cc94540307bc6633a76b95603e194a9d28d9a649f12e6f95b`). The
compiler track is the 30 instances of `benchmarks/pbqp-compiler.toml`.

| Instance | Nodes / pairs / max domain | Pure pairs | Variables | Constraints | Terms | Bytes |
|---|---|---|---|---|---|---|
| CELAR6-SUB0 | 16 / 57 / 44 | 0 | 94,384 | 9,280 | 449,536 | 5,663,876 |
| CELAR7-SUB0 | 16 / 70 / 44 | 0 | 120,962 | 11,644 | 564,537 | 7,139,623 |
| CELAR6-SUB1 | 14 / 75 / 44 | 0 | 145,816 | 13,228 | 705,774 | 9,091,716 |
| grid-6x6-100-1 | 36 / 60 / 100 | 0 | 603,600 | 24,072 | 3,028,868 | 37,065,676 |
| Compiler track (30) | — | 88,626 of 88,626 | 28,490,756 → 198,311 | 6,862,889 → 1,036,798 | 120,489,008 → 2,510,392 | 1,693,157,299 → 33,951,893 |
| sqlite3GenerateConstraintChecks.0 | 883 / 40,809 / 33 | all | 13,015,619 → 24,339 | 3,242,496 → 437,095 | 55,264,520 → 929,038 | 784,205,177 → 12,618,568 |
| sqlite3VdbeExec.1 | 4,118 / 28,170 / 33 | all | 11,342,491 → 120,796 | 2,447,601 → 370,976 | 47,614,665 → 1,012,203 | 676,965,981 → 13,827,913 |
| BZ2_compressBlock.2 | 1,900 / 13,662 / 17 | all | 2,704,043 → 30,579 | 794,115 → 164,992 | 11,554,556 → 391,972 | 157,157,954 → 5,355,946 |

- **CELAR and the grid** have no pure-constraint pair, so the variant
  changes nothing. They cost 59–63 bytes per finite entry. *Extrapolation:*
  a ProteinDesign-like complete graph of 30 nodes with 100 options each has
  4.35 M finite entries, about 270 MB.
- **Compiler track.** Every pair holds only 0 and ∞, with at least one ∞.
  The variant keeps 2.0% of the bytes; the median instance drops from
  743,600 to 29,103 bytes. The last three rows are the largest instances.
- **VeriPB load cost**, with a proof that concludes nothing
  (`/usr/bin/time -l`, M1 Max): the three largest D19 files take 7.8 s and
  8.5 GB, 5.9 s and 6.6 GB, and 1.4 s and 1.4 GB, about 11 bytes of memory
  per OPB byte before any proof step. Their variants take 0.20 s and
  211 MB, 0.23 s and 228 MB, and 0.08 s and 100 MB.

**Recommendation (pbqp-051).** Proof mode needs the per-edge variant for
the compiler track and gains nothing from it on CELAR or dense
large-domain instances. The variant: pure-constraint pairs as binary
clauses, with y literals and their marginals introduced by `red` only when
a Δ or an elimination touches the pair. The pair literals z of the RII
proof (Q2) are exactly such a late introduction, and their marginals
checked. How often EDAC puts a non-zero Δ on a 0/∞ pair was not measured.

**Adopted (pbqp-105).** The user amended D19 on 2026-11-12, and the
encoder now writes the variant. Purity is tested on the summed table of
each node pair, after parallel edges are added, and the clause pairs'
common costs go to the objective as one constant, which VeriPB 3.0.2 counts
in `soli` values and adds to a `conclusion BOUNDS` hint. A proof introduces
a clause pair's y literals and marginals by `red` (definitions y ⇔ x ∧ x,
moved to the core set so that VeriPB's `soli` propagation fixes y, which
it does not reliably over derived constraints after a deletion; then each
at-most marginal by one `pol` step and each at-least marginal by hinted
RUP) before the normalisation step when the common cost exceeds the
pair's shift, and otherwise at the first cost move on the pair. ∞-support
removals on a clause pair are hinted with its clauses, so they need no
introduction. The compiler track's models measure 33,951,893 bytes, as
predicted above, and four compiler instances joined the proof manifest.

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
  A hinted RUP costs about 0.06 ms, and the check takes 108 s. Hinted RUPs
  take about a third of it, solutions little, and `pol`, deletion and parsing
  the rest (pbqp-109). Summing the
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
  Σₐ t = z_{b,c}), by RUP where it works and by `pol` otherwise (measured
  below). A `pol` then gives Σ cᵢx_{i,·} + Σ C_ij·y_ij + Σ C_ik·y_ik ≥
  Σ C′(b,c)·z_{b,c} with C′(b,c) = minₐ(…). Proof size is O(dᵢdⱼdₖ), the
  same as the RII computation.
- **Measured RII proofs (pbqp-051, VeriPB 3.0.2).** The instance has
  three nodes; i = 0 (costs 1 0 2) has neighbours j = 1 (0 3 1) and k = 2
  (2 0), and there is no (j,k) edge. C_ij = [0 4 ∞; 2 0 1; 5 1 0] and
  C_ik = [1 0; ∞ 2; 0 3], so some triples are forbidden; the optimum is 1.
  `campion pbqp convert` wrote the model. z_{b,c} and t_{a,b,c} are
  introduced by `red`: a clause ¬v ∨ p per part with witness v → 0, then
  v ∨ ¬p ∨ … with witness v → 1. t exists only for triples where both
  y_ij(a,b) and y_ik(a,c) exist, and is defined over the three x literals.
  One proof per marginal and direction, holding the definitions and one
  hint-free `rup`:

  | Marginal | Σ t ≥ literal (coverage) | Σ t ≤ literal (at most) |
  |---|---|---|
  | M1: Σ_{b,c} t vs x_{i,a} | 1/3 | 0/3 |
  | M2: Σ_c t vs y_{ij,a,b} | 8/8 | 3/8 |
  | M3: Σ_b t vs y_{ik,a,c} | 5/5 | 0/5 |
  | M4: Σₐ t vs z_{b,c} | 6/6 | 1/6 |

  - Coverage M2, M3 and M4 always pass. Coverage M1 passed only where one
    incident row has a single finite entry; otherwise it needs a case
    split.
  - The at-most direction passed exactly for the four one-term sums. Unit
    propagation gets nothing from a cardinality constraint with two or more
    open literals.
  - The definition matters. With t ⇔ y_ij ∧ y_ik, coverage M4 drops to
    1/6; with t ⇔ y_ij ∧ y_ik ∧ z nearly everything fails. t over the x
    literals, or as y_ij ∧ x_k, gives the table above.
- **Recipe 1: `pol` fallbacks (checked).** (1) Derive ¬t ∨ r by `rup`, with
  r = y_ij, y_ik or z. (2) Build an at-most-one Σ ¬t ≥ n − 1 over the n
  terms by `pol`: the EO at-most constraint of the node summed over, plus
  each definition clause ¬t ∨ x of that node, plus the literal axiom x for
  every option of that node without a t. (3) `pol AMO n−1 * C1 + … Cn + n d`
  gives Σ ¬t + r ≥ n, that is Σ t ≤ r. Coverage M1 for a is the sum of the
  coverage M2 for that a plus the at-least half of the ij row marginal of a;
  at-most M1 is the same sum over the at-most halves. Neither needs
  division.
- **Recipe 2: at-most marginals by `red` (checked).** Write the ¬t ∨ x
  definition clauses first, then introduce every at-most marginal, M1 to
  M4, by `red` with witness t₁ → 0, t₂ → 0, … over its terms, and only then
  the t ∨ ¬x ∨ ¬x ∨ ¬x clauses with witness t → 1. VeriPB proves every
  `red` goal itself, with no subproof, and the coverage results stay as in
  the table. This needs no `pol` for the at-most direction; it was checked
  on this one instance only.
- **End-to-end (Recipe 1).** A proof with the `soli` of the optimum and 180
  steps (70 `red`, 61 `rup`, 49 `pol`) derives every triangle marginal in
  both directions; the RII bound with C′ = minₐ over finite triples, from
  at-most M1–M3, coverage M4 and literal axioms for the slack; the z
  marginals (coverage by `rup`, at most by Recipe 1) and Σ z ≥ 1. It ends
  `conclusion BOUNDS 1`, and VeriPB prints `s VERIFIED BOUNDS 1 <= obj <= 1`
  in under 0.01 s with 4 MB peak RSS. Two wrong variants without a `soli`,
  so that only the derivation can prove the bound, are rejected with
  "Expected constraint is not syntactically implied by the constraint at
  the hint": one claims the bound 2, the other overstates every C′ by 1 as
  a wrong elimination would.
- **Not covered.** Reusing an existing y_jk in place of z is untested
  (*Inference*: it behaves the same). Hint lists for these `rup` steps are
  left to pbqp-055; hint-free RUP will be slow on large databases (pbqp-053,
  pbqp-104).
- **Logged RII (pbqp-055).** The proof log uses the y-form t ⇔ y_ij ∧ x_k,
  and a z_bc ⇔ x_jb ∧ x_kc only where {j, k} has no pair; if it has one, that
  pair's literals serve as z. The facts are cached per (i, j, k) and reused
  by every later elimination of the same triangle. They are the definitions,
  Eq2 (Σ_c t = y_ij), Eq3 (Σ_b t = y_ik) and Eq4 (Σₐ t = z), all with hints.
  One elimination adds, read before any is added: row a's at-most marginal
  × r̂(a), Eq2 × (r̂(a) + R(y_ij)), Eq3 × R(y_ik) and Eq4 × M′(b, c). Here
  M′ is the finite matrix cost less R(z_bc), and r̂(a) is the largest
  M′ − R(y_ij) − R(y_ik) over a's triples, or 0. An entry at ∞ gets a
  hinted RUP clause ¬P ∨ ¬z_bc. A later step that needs it as a support
  hints it, and if r̂(a) would exceed R(x_ia) for a live a, it first takes
  in the excess. Supports for a created edge come from its endpoints'
  literal set. The log no longer deletes the previous solution's bound:
  a core deletion is checked against the whole core, which took about
  300 s once CELAR's t definitions were in core.
- **Measured cost of logged RII (pbqp-055, M1 Max, VeriPB 3.0.2).** Under
  the manifest's 10 s limit, `just proof-check` accepts all 52 proofs.
  These rows compare each RII config against the same config without RII:

  | Instance | Config | Proof MB | VeriPB s |
  |---|---|---|---|
  | example.wcsp | wdeg-edac → +rii | 3.4 → 24.4 | 0.20 → 0.84 |
  | psa_crypto (compiler) | dfs-bab → +rii | 14.1 → 47.4 | 0.43 → 1.36 |
  | generateSortTail (compiler) | dfs-bab → +rii | 0.7 → 30.2 | 0.03 → 1.01 |
  | CELAR6-SUB0, stopped at 10 s | dfs-bab → +rii | 141.1 → 1282.5 | 99 → 406 |
  | CELAR6-SUB0, stopped at 10 s | wdeg-edac → +rii | 2.1 → 1326.2 | 59 → 426 |

  - Without proofs, both RII configs finish CELAR6-SUB0 in under a second.
    With proofs they stop at 10 s: dfs-bab-rii after 115 of the 5701 nodes
    it needs, so their proofs show only the root bound 0.
  - Finished CELAR6-SUB0 runs, with no limit, do not fit in 600 s.
    wdeg-edac-rii writes 1.71 GB in 13.1 s, and dfs-bab-rii writes 3.91 GB
    in 36.9 s. VeriPB times out on both at 600 s, at 13.7 GB and 13.0 GB
    RSS. That was before pbqp-109's full-assignment solutions, which brought
    the stopped 10 s proofs to 223 s and 307 s under load; the finished
    proofs were not rechecked. A facts-only wdeg-edac-rii proof checked in 253 s.
  - Most triangles recur: about 45 eliminations reuse each of CELAR's 144
    triangles, so introducing the facts lazily would still need nearly
    every triple.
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
  2023-bogaerts-…)*. *Inference.* pbqp-080 logs DEE this way under
  `strengthening_to_core` in DFS without restarts, RII or RM. Its witness
  also moves the nodes that RI folded into i to their best responses. See
  the measured overhead above.

### HBFS, CABS and parallel search

- Every derived constraint is a nogood over decision literals, so
  derivations are path-local. Sequential HBFS logs clauses as nodes close; a
  suspended node's parent clause follows once its children close. *Built in
  pbqp-060.* The log keeps a parked tree that mirrors the open list. Each
  parked node keeps its clauses and its moves as sparse terms, while its D is
  deleted from the proof. A restored node is logged as a new node below the
  root, re-derived by its replay. Discarded nodes are covered at the end by
  a closing walk that re-derives the D's it needs, one path at a time. A
  stopped solve proves exactly its reported lower bound L. A guard literal
  `lb` is introduced by two `red` steps, the parked tree is closed under
  objective ≤ L−1, and the resulting unit gives objective ≥ L. Measured
  overhead is in the pbqp-060 section above.
- **Parallel.** Each worker writes a fragment deriving ¬P for each closed
  path P. A merger writes the best `soli` first, shifts the ids of each
  fragment, and closes the joint tree children-before-parent, ending with the
  root. A `pol` or `rup` that cited an older soli constraint stays valid when
  it cites the final, strongest one. *Prototyped in pbqp-092* on finished
  HBFS solves; see its section above. This mirrors DRAT cube-and-conquer
  concatenation (Heule et al., SAT 2016, *from memory*). Unpublished for
  VeriPB.
- **S6 v1:** sequential DFS only. Parallel HBFS proofs exist only as the
  pbqp-092 prototype.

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

## Measured tabu search against descent (pbqp-072)

`pbqp.ls_tabu` runs tabu search on the gain vectors of `pbqp.ls_descent`,
from the same RN start. Each iteration makes the allowed move of least
resulting score among the moves of paying nodes, those whose current option
has a gain other than zero, with ties drawn from the seeded generator. A moved
node may not move again for L + ⌊0.6 · F⌋ iterations, with L uniform in 0–9
and F the number of paying nodes (TabuCol's tenure), and a tabu move is
allowed when it reaches a score below every score reached (aspiration).
TabuCol makes only the node's old option tabu. With that rule, a trial at a
fixed move count on CELAR6-SUB0 stalled at 307 against the optimum 159: a few
nodes walked among options of equal gain without end. Making the whole node
tabu reached 159, and it also did better on cap131 and
sqlite3GenerateConstraintChecks. λ of 0.3 and 0.6, and L up to 9 or 19, gave
no consistent order on one seed, so TabuCol's values stay.

Method: a throwaway snapshot commit of the pbqp-072 working tree (3fc0474,
over 2d714b1) in a detached worktree, built with the default release profile,
ran `benchmarks/pbqp-{gap,mid,compiler}-ls-tabu.toml` and the matching
`-ls-descent` manifests one run at a time, with tabu and descent back to back
on each track. Seed 0, 60 s limit, Apple M1 Max, wall time only. The figures
come from `benchmarks/pbqp_primal.py`: the mean primal integral over the
limit, and the mean time to best-known, where a run that never reaches it
counts as 120 s. Every figure is **measured under load**. The one-minute load
was 112.5 → 107.7 (tabu) and 107.7 → 103.5 (descent) on gap, 103.5 → 30.9 and
30.9 → 58.6 on mid, and 58.6 → 379.2 and 379.2 → 220.0 on compiler. The
checker accepted all 106 final solutions, and two runs of the gap manifest at
200 000 moves gave identical solutions, move counts and traces.

| Track | Configuration | Primal integral | Time to best-known (s) | Best-known reached |
|---|---|---:|---:|---:|
| gap (8) | `pbqp.ls_tabu` | 4.067 | 30.04 | 6/8 |
| gap (8) | `pbqp.ls_descent` | 0.104 | 15.00 | 7/8 |
| mid (15 with a reference) | `pbqp.ls_tabu` | 0.0589 | 11.32 | 14/15 |
| mid (15 with a reference) | `pbqp.ls_descent` | 0.0083 | 0.31 | 15/15 |
| compiler (30) | `pbqp.ls_tabu` | 0.647 | 4.55 | 29/30 |
| compiler (30) | `pbqp.ls_descent` | 0.270 | 0.76 | 30/30 |

Tabu search ends with a lower cost than descent on no instance and a higher
one on five: CELAR7-SUB0 (20306 against the optimum 10310, which accounts for
most of the gap figure), cap131 (8344484 against 8037454; the optimum is
7934385), regalloc-30-1 (−741 against −749), BZ2_compressBlock.2 (27 against
26) and sqlite3GenerateConstraintChecks (1025.525460 against 1009.202750; both
are below the manifest's best_bound 1060.46903). It reaches the best-known
first on 2 gap, 10 mid and 14 compiler instances, and descent on 5, 5 and 16.
Most of those wins are on grid and regalloc instances and are worth
milliseconds. Tabu's late runs weigh more: isel-64-2 took 48.2 s against
descent's 0.0004 s, and sqlite3VdbeExec 11.0 s against 4.7 s. Descent with
restarts is the better standalone method on all three tracks. Tabu search
has no restarts and stays near its start (cap131, CELAR7-SUB0), and each
iteration scans every option of every paying node, O(Σ d), where descent
looks at O(d) entries per node it takes from its worklist.

## Measured LNS against tabu search and wdeg-edac (pbqp-074)

`pbqp.lns` is UDGVNS (Ouali et al. 2020; toulbar2 `-vns`) with toulbar2's
defaults. It starts from RN and one descent, and its clusters are the min-fill
bags restricted to movable nodes. Each neighbourhood is repaired by
`pbqp.dfs_bab_wdeg_edac`, with the incumbent as warm start, every other movable
node fixed by an assumption, and a discrepancy limit. k grows by Add1 and then
jumps to every movable node; the discrepancy limit grows by Mult2. The search
stops when a repair of every movable node ends optimal or infeasible, since
that repair cut no branch. `campion_pbqp::lns` documents the rules.

Method: a throwaway snapshot commit of the pbqp-074 working tree (3a55247,
over 4b51e51) in a detached worktree, built with the default release profile.
It ran `benchmarks/pbqp-{gap,mid,compiler}-lns.toml`, the matching `-ls-tabu`
manifests, and scratch copies of the LNS manifests with
`solver = "pbqp.dfs_bab_wdeg_edac"`. The runs went one at a time, with the
three solvers back to back on each track. Seed 0, 60 s limit, Apple M1 Max,
wall time only. The figures come from `benchmarks/pbqp_primal.py`: the mean
primal integral over the limit, and the mean time to best-known, where a run
that never reaches it counts as 120 s. Every figure is **measured under
load**. The one-minute load per segment (LNS, tabu, wdeg-edac):

- gap: 56.0 → 37.1, 37.1 → 22.1 and 22.1 → 18.1;
- mid: 18.1 → 15.5, 15.5 → 65.4 and 65.4 → 63.3;
- compiler: 63.3 → 48.3, 48.3 → 29.5 and 29.5 → 48.0.

The solution checker, run by a scratch program, accepted all 175 final
solutions. Only uniform-32-2 has none: LNS ends Unknown there, and the other
two prove it infeasible. Two runs of the gap manifest under a 20 000-node
limit gave identical statuses, solutions, node counts and traces.

| Track | Configuration | Primal integral | Time to best-known (s) | Best-known reached |
|---|---|---:|---:|---:|
| gap (8) | `pbqp.lns` | 0.0307 | 0.43 | 8/8 |
| gap (8) | `pbqp.ls_tabu` | 4.067 | 30.04 | 6/8 |
| gap (8) | `pbqp.dfs_bab_wdeg_edac` | 0.0136 | 0.05 | 8/8 |
| mid (15 with a reference) | `pbqp.lns` | 0.0016 | 0.03 | 15/15 |
| mid (15 with a reference) | `pbqp.ls_tabu` | 0.0589 | 11.61 | 14/15 |
| mid (15 with a reference) | `pbqp.dfs_bab_wdeg_edac` | 0.0021 | 0.02 | 15/15 |
| compiler (30) | `pbqp.lns` | 0.0842 | 0.11 | 30/30 |
| compiler (30) | `pbqp.ls_tabu` | 0.157 | 4.07 | 29/30 |
| compiler (30) | `pbqp.dfs_bab_wdeg_edac` | 0.0824 | 0.08 | 30/30 |

- **Against tabu search.** LNS reaches the best-known on every instance with
  a reference. Its final cost is lower than tabu's on five instances and
  never higher:
  - CELAR7-SUB0: 10310 against 20306;
  - cap131: 7934385, the optimum, against 8344484;
  - regalloc-30-1: −749 against −741;
  - BZ2_compressBlock.2: 26 against 27;
  - sqlite3GenerateConstraintChecks: 1009.064720 against 1019.232200.

  LNS is ahead on every track's primal integral and time to best-known.
  Tabu search reaches the best-known first on 5 instances, all small and by
  at most 0.1 s.
- **Against wdeg-edac.** The exact solver proves 8/8 gap, 15/16 mid and 25/30
  compiler instances optimal. It reaches the best-known first on 6 gap, 6 mid
  and 25 compiler instances, where LNS does on 2, 5 and 4. The primal
  integrals are close:
  - gap: wdeg-edac 0.0136, LNS 0.0307. Four fifths of LNS's figure comes from
    cap131, which LNS needs 3.2 s to solve.
  - compiler: wdeg-edac 0.0824, LNS 0.0842. Both figures come mostly from the
    first second and a half on sqlite3VdbeExec.1, before any solution.
  - mid: LNS 0.0016, wdeg-edac 0.0021.

  The final costs agree everywhere except on sqlite3GenerateConstraintChecks.
  There LNS ends at 1009.064720 and wdeg-edac at 1060.469030, the manifest's
  best_bound.
- **Stopping.** LNS ends early on all 8 gap and 16 mid instances and on 24
  of the 30 compiler instances. On 13 of them it runs no repair: RN and
  descent already prove the start optimal (cost 0) on 2 gap and 10 compiler
  instances, and on uniform-32-2 (mid) the start proves the instance
  infeasible and LNS returns Unknown at once. The other early stops come from an
  exhausted repair of every movable node. Every early stop on an instance
  with a reference ends at it; uniform-32-2 has none. The six compiler runs to the limit
  are ecjpake_zkp_write, mpi_miller_rabin, convertToWithoutRowidTable,
  sqlite3GenerateConstraintChecks, BZ2_compressBlock.2 and sqlite3VdbeExec.1.
  LNS is the clear primal method of the two local ones. Against the exact
  solver it gains only where exact search stalls, as on
  sqlite3GenerateConstraintChecks.

**Setup share.** `lns::Solved::setup` sums, over the repairs, the time from
the start of each repair to the end of its root's propagation. That covers
building the assumptions and the search graph and propagating the root, so
it bounds the assumption setup from above. A scratch program on the snapshot
ran `lns::solve` with seed 0 and a 10 s limit on every instance of the three
tracks, read as i64 the way campion-bench reads it, and printed setup over
elapsed time. Load was 48.0 → 59.2 (gap), 59.2 → 83.4 (mid) and 83.4 → 111.0
(compiler), so these figures are **measured under load** too.

| Track | Instances with repairs | Repairs | Setup / elapsed, pooled | Median share | Range |
|---|---:|---:|---:|---:|---:|
| gap | 6 of 8 | 1757 | 3.33 / 13.77 s = 0.24 | 0.71 | 0.02–0.85 |
| mid | 15 of 16 | 3111 | 0.44 / 19.69 s = 0.02 | 0.52 | 0.003–0.79 |
| compiler | 20 of 30 | 1663 | 22.42 / 61.03 s = 0.37 | 0.62 | 0.002–0.86 |

Each repair builds the search graph of the whole instance and propagates its
root, so it pays a set-up cost that grows with the instance and not with the
neighbourhood. That cost dominates when the repairs are small:

- 0.85 on cap131;
- 0.86 on generateSortTail.1;
- 0.77 on sqlite3GenerateConstraintChecks, with 102 repairs in 10 s;
- 0.75 on BZ2_compressBlock.2;
- 0.57 on sqlite3VdbeExec.1.

Where repairs search long, the share is negligible: 0.002 on
ecjpake_zkp_write (2.4 million nodes) and 0.003 on regalloc-30-2.
*Inference:* reusing one search graph across repairs and changing only the
assumptions would speed up the large compiler instances most. At a share of
0.75, it could at most quadruple the repair rate.

## Measured beam RN against the RN configurations (pbqp-075)

`pbqp.rn_beam` (`campion_pbqp::heuristic::beam`) keeps a beam of W
early-decision RN runs. A layer is one RN step. Each entry reduces its own
graph, picks its node by LLVM's rule, and makes a child for each live option
a of finite unary cost. The beam keeps the W children of least g + s(a),
where s(a) is the score early RN chooses by and g is the sum of c̃ of the
entry's earlier decisions. Ties go to the parent's rank and then to the
option. A kept child forks its parent's graph and engine, and the last kept
child of a parent takes the parent itself. Width 1 therefore never forks and
reproduces `pbqp.rn_early_llvm`. A property test on generated i64 and dyadic
f64 instances checks this, and the fixture of `tests/heuristic_results.rs`
checks it on the 24 fixture instances. The default width is 16.

Method: a throwaway snapshot commit of the pbqp-075 working tree (c02c57d,
over fffce3d) in a detached worktree, built with the default release profile,
so the records say `dirty: false`. Scratch copies of
`benchmarks/pbqp-{gap,mid,compiler}-rn-beam.toml` set widths 1, 4, 16 and 64:
1 to check that it matches early RN, then steps of four. 256 was dropped after
a probe at 64 took 515 s on sqlite3VdbeExec.1. Further scratch copies ran
`pbqp.rn_llvm`, `pbqp.rn_early_llvm` and `pbqp.rn_early_ratio`, since only
the compiler track has a committed RN manifest. The runs went one at a time,
with the seven configurations back to back on each track. Apple M1 Max, wall
time only. Every figure is **measured under load**. The one-minute load was
92.5 → 92.7 over the gap segments, 92.6 throughout the mid segments, and on
the compiler track 92.6 → 82.2 over the RN configurations and width 1, then
82.2 → 64.1 (width 4), 64.1 → 37.0 (16) and 37.0 → 54.2 (64). Gap is the
final primal gap of `benchmarks/pbqp_primal.py` against the manifest's
reference, averaged over the instances that have one. A scratch checker
accepted all 379 final solutions. The 7 runs without one are uniform-32-2,
which is infeasible, under each configuration. Two runs of the gap track at
width 16 gave identical statuses, solutions and RN step counts.

| Track | Configuration | Mean gap | Reference reached | Lower / higher cost than `rn_early_llvm` | Wall time, total (s) |
|---|---|---:|---:|---:|---:|
| gap (8) | `pbqp.rn_llvm` | 0.335 | 2/8 | 0 / 6 | 0.018 |
| gap (8) | `pbqp.rn_early_llvm` | 0.206 | 2/8 | — | 0.027 |
| gap (8) | `pbqp.rn_early_ratio` | 0.214 | 2/8 | 3 / 1 | 0.027 |
| gap (8) | `pbqp.rn_beam`, W = 1 | 0.206 | 2/8 | 0 / 0 | 0.028 |
| gap (8) | `pbqp.rn_beam`, W = 4 | 0.199 | 3/8 | 3 / 2 | 0.091 |
| gap (8) | `pbqp.rn_beam`, W = 16 | 0.130 | 3/8 | 5 / 1 | 0.344 |
| gap (8) | `pbqp.rn_beam`, W = 64 | 0.135 | 3/8 | 5 / 1 | 1.395 |
| mid (15 with a reference) | `pbqp.rn_llvm` | 0.214 | 0/15 | 4 / 11 | 0.003 |
| mid (15 with a reference) | `pbqp.rn_early_llvm` | 0.133 | 0/15 | — | 0.003 |
| mid (15 with a reference) | `pbqp.rn_early_ratio` | 0.154 | 1/15 | 5 / 9 | 0.003 |
| mid (15 with a reference) | `pbqp.rn_beam`, W = 1 | 0.133 | 0/15 | 0 / 0 | 0.004 |
| mid (15 with a reference) | `pbqp.rn_beam`, W = 4 | 0.110 | 3/15 | 10 / 4 | 0.012 |
| mid (15 with a reference) | `pbqp.rn_beam`, W = 16 | 0.085 | 2/15 | 9 / 5 | 0.042 |
| mid (15 with a reference) | `pbqp.rn_beam`, W = 64 | 0.069 | 4/15 | 9 / 4 | 0.160 |
| compiler (30) | `pbqp.rn_llvm` | 0.0012 | 29/30 | 9 / 0 | 2.64 |
| compiler (30) | `pbqp.rn_early_llvm` | 0.0897 | 21/30 | — | 2.93 |
| compiler (30) | `pbqp.rn_early_ratio` | 0.0742 | 25/30 | 4 / 4 | 0.75 |
| compiler (30) | `pbqp.rn_beam`, W = 1 | 0.0897 | 21/30 | 0 / 0 | 3.05 |
| compiler (30) | `pbqp.rn_beam`, W = 4 | 0.0730 | 22/30 | 1 / 0 | 29.7 |
| compiler (30) | `pbqp.rn_beam`, W = 16 | 0.0638 | 23/30 | 2 / 2 | 143.9 |
| compiler (30) | `pbqp.rn_beam`, W = 64 | 0.0655 | 23/30 | 2 / 4 | 593.9 |

- **Width 1.** On all 54 instances it gives the same status, solution and RN
  step count as `pbqp.rn_early_llvm`, in about the same time.
- **Cost.** A wider beam lowers the mean gap of early RN on every track, but
  not monotonically. A beam keeps the W best children of the whole layer, so
  the child that a narrower beam keeps can be crowded out. On gap, width 16
  is lowest, at 0.130 against 0.206 for early RN. CELAR7-SUB0 drops from
  20314 to 11011 (optimum 10310) and CELAR6-SUB0 from 414 to 322 (159). On
  mid, width 64 is lowest, at 0.069 against 0.133, and wins mostly on regalloc
  and uniform instances: regalloc-30-2 goes from −453 to −741 (−846). On
  compiler, the late-decision baseline `pbqp.rn_llvm` stays far ahead (gap
  0.0012, 29/30) of every early-decision configuration. Beam narrows the
  distance only a little: 0.0638 at width 16 against 0.0897. It still ends at
  162.5–164.5 on BZ2_compressBlock.2 (reference 26; `rn_llvm` 27) and at
  1168.88 on sqlite3GenerateConstraintChecks at every width (`rn_llvm`
  1060.47). `pbqp.lns` and `pbqp.dfs_bab_wdeg_edac` reached the reference
  on every instance with one, on all three tracks (pbqp-074).
- **Time.** Each layer forks up to W working graphs, and a fork copies the
  graph's state, whose size grows with edges × options. On the gap and mid
  instances the cost stays under 0.7 s per instance at width 64. On compiler,
  width 4 takes 21.5 s on sqlite3VdbeExec.1 (4118 nodes; early RN takes 3997
  RN steps there),
  width 16 takes 106 s and width 64 takes 438 s. At width 64, BZ2_compressBlock.2
  (66 s) and sqlite3GenerateConstraintChecks (87 s) also pass the 60 s
  limit, which beam RN, like RN, does not read. Width 1 never forks, so it
  costs what early RN costs.
- **Default.** Width 16 has the lowest mean gap on gap and compiler and is
  second on mid. Wider beams cost four times as much without a consistent
  gain. *Inference:* beam RN is useful as a stronger construction heuristic
  on small and mid-sized instances. On the large compiler graphs it is
  dominated by `pbqp.rn_llvm`, both in cost and in time.

## Measured fusion against LNS and tabu search (pbqp-098)

`pbqp.fusion` (`campion_pbqp::fusion`) is LNS over a pool of solutions,
with fusion moves (Lempitsky, Rother, Roth and Blake, TPAMI 2010) as the
neighbourhood. A fusion of solutions a and b fixes every movable node where
they agree and restricts every other movable node to its options in a and b,
by D7 assumptions. It then runs the LNS repair (`pbqp.dfs_bab_wdeg_edac`,
warm start the better input) under a cap of 1,000 nodes, so the restricted
instance needs no QPBO step. The pool holds at most 8 distinct solutions,
ordered by D18. It starts from RN, descent and tabu search (10,000 moves
each) and beam RN at width 4. When every pair is fused, a refill runs
descent or tabu search from a random start. The search stops after 32
refills in a row that leave the incumbent unimproved. The module
documentation gives the replacement rule and pair draws.

Method: a snapshot of the pbqp-098 working tree on the local branch
`pbqp-098-measure`, in a detached worktree, built with the default release
profile. The branch has three commits over 5705f0d:

- fd71a06, the task;
- 1ae7ee2, scratch counters that print only when `PBQP098_COUNTERS` is set;
- 5819803, a fix to the LNS doc links.

Every run is from 5819803 and has `dirty: false`. `just bench` ran
`benchmarks/pbqp-{gap,mid,compiler}-fusion.toml` and the matching `-lns` and
`-ls-tabu` manifests, one run at a time, with the three solvers back to back
on each track. A last run repeated the compiler fusion manifest with the
counters on. Seed 0, 60 s limit, Apple M1 Max, wall time only. The figures
come from `benchmarks/pbqp_primal.py`, as in pbqp-074. A run that never
reaches the best-known counts as 120 s.

The one-minute load before and after each run follows. A run is
**measured under load** when either reading is above 10.

| Run | Load before | Load after | Under load |
|---|---:|---:|---|
| determinism 1 (gap, 200,000 nodes) | 76.96 | 67.16 | yes |
| determinism 2 (gap, 200,000 nodes) | 67.16 | 62.18 | yes |
| gap `pbqp.fusion` | 62.18 | 54.98 | yes |
| gap `pbqp.lns` | 54.98 | 28.44 | yes |
| gap `pbqp.ls_tabu` | 28.44 | 116.99 | yes |
| mid `pbqp.fusion` | 116.99 | 108.02 | yes |
| mid `pbqp.lns` | 108.02 | 67.78 | yes |
| mid `pbqp.ls_tabu` | 67.78 | 10.28 | yes |
| compiler `pbqp.fusion` | 10.28 | 9.82 | yes |
| compiler `pbqp.lns` | 9.82 | 8.85 | no |
| compiler `pbqp.ls_tabu` | 8.85 | 27.21 | yes |
| compiler `pbqp.fusion`, counters | 27.21 | 6.93 | yes |

The first readings follow a `just check` that had just finished. The cause
of the later peaks was not recorded.

A scratch checker accepted all 205 final solutions. Only uniform-32-2 (mid)
has none: fusion and LNS end Unknown there, and tabu search proves it
infeasible. Two runs of the gap fusion manifest under a 200,000-node limit
gave identical statuses, solutions, node counts and trace costs. The limit
bound on 6 of the 8 instances; RN settles the other 2 at once.

| Track | Configuration | Primal integral | Time to best-known (s) | Best-known reached | Wall time, total (s) |
|---|---|---:|---:|---:|---:|
| gap (8) | `pbqp.fusion` | 0.0271 | 15.01 | 7/8 | 8.3 |
| gap (8) | `pbqp.lns` | 0.0314 | 0.44 | 8/8 | 56.0 |
| gap (8) | `pbqp.ls_tabu` | 4.066 | 30.03 | 6/8 | 360.0 |
| mid (15 with a reference) | `pbqp.fusion` | 0.0015 | 0.02 | 15/15 | 3.3 |
| mid (15 with a reference) | `pbqp.lns` | 0.0018 | 0.03 | 15/15 | 28.0 |
| mid (15 with a reference) | `pbqp.ls_tabu` | 0.0528 | 10.43 | 14/15 | 900.0 |
| compiler (30) | `pbqp.fusion` | 0.0997 | 0.49 | 30/30 | 133.3 |
| compiler (30) | `pbqp.lns` | 0.0916 | 0.12 | 30/30 | 360.5 |
| compiler (30) | `pbqp.ls_tabu` | 0.168 | 4.08 | 29/30 | 1200.0 |

- **Against LNS.** The primal integrals are close. Fusion is slightly lower
  on gap and mid and higher on compiler. It is first to the best-known on 5
  gap, 6 mid and 24 compiler instances; LNS is first on 2, 3 and 4, with ties
  counted for each. Most of fusion's early leads are its start sources
  reporting at once. Fusion is behind in two places:
  - **cap131.** Fusion stops by the refill rule after 4.3 s at 7948427,
    0.18% above the optimum 7934385. LNS reaches the optimum at 3.2 s. This
    one miss gives fusion's gap time to best-known of 15.01 s. Its primal
    integral there is still lower than LNS's (0.141 against 0.199), because
    it gets close sooner.
  - **BZ2_compressBlock.2.** Fusion stays at 27 until 12.4 s and then
    reaches 26. LNS reaches 26 at 1.2 s. The integral on this instance is
    0.701 against 0.295, and it accounts for fusion's higher compiler
    figures.

  On sqlite3GenerateConstraintChecks both beat the manifest's best_bound of
  1060.469030: fusion ends at 1009.076000 and LNS at 1009.064720. Fusion
  stops early on every instance, by the refill rule or because a source
  proves its start optimal. Its longest runs are 55.1 s
  (sqlite3VdbeExec.1), 45.5 s (sqlite3GenerateConstraintChecks) and 20.6 s
  (BZ2_compressBlock.2), so its wall time is a third of LNS's on compiler.
- **Against tabu search.** As LNS did in pbqp-074, fusion is ahead on every
  track's figures. It ends below tabu search on CELAR7-SUB0, cap131,
  regalloc-30-1, BZ2_compressBlock.2 and sqlite3GenerateConstraintChecks.
  It never ends above.

**Fusion counters (compiler).** In the counters run, 20 of the 30 compiler
instances reached the fusion loop; on the other 10 a source proved the start
optimal. Final costs matched the timed run on all 30. That run made 4,967
fusions and 680 refills. A fusion *improves on both* when its result is
cheaper than each input. Every fusion exhausted its restricted instance, in
1.2 nodes on average (4,773 used at most one), so the root propagation
nearly always settles it.

| Agreement share of the movable nodes | Fusions | Improve on both | Exact renaming |
|---|---:|---:|---:|
| [0, 0.5) | 4,250 | 49 (1.2%) | 363 (8.5%) |
| [0.5, 0.75) | 411 | 2 (0.5%) | 111 (27.0%) |
| [0.75, 0.9) | 199 | 22 (11.1%) | 48 (24.1%) |
| [0.9, 1] | 107 | 5 (4.7%) | 5 (4.7%) |
| all | 4,967 | 78 (1.6%) | 527 (10.6%) |

The raw count of agreeing movable nodes mostly tracks instance size. Only
the largest instances have hundreds of agreeing nodes, and nearly all
improvements come from them:

| Agreeing movable nodes | Fusions | Improve on both | Exact renaming |
|---|---:|---:|---:|
| 0–4 | 910 | 0 (0%) | 114 (12.5%) |
| 5–19 | 2,348 | 1 (0.04%) | 392 (16.7%) |
| 20–99 | 554 | 10 (1.8%) | 21 (3.8%) |
| 100–999 | 986 | 56 (5.7%) | 0 |
| 1,000 or more | 169 | 11 (6.5%) | 0 |

By the number of disagreeing nodes, no fusion with 10 or fewer
disagreements improved on both inputs (0 of 908). Fusions with 11 to 20
disagreements improved in 1 of 918 cases, and those with more than 20 in 77
of 3,141. Fusion set a new incumbent 11 times: 10 times on
sqlite3GenerateConstraintChecks and once on BZ2_compressBlock.2. A refill
did so once. Every other final cost came from the start sources.

**Renaming test.** The register classes are those of pbqp-085: fragments
of options joined by one-to-one ∞ entries, grouped into classes whose swaps
are exact automorphisms. The pbqp-085 finder, copied into the snapshot,
computes them for the whole instance. Inputs a and b are an *exact
renaming* when a permutation σ of fragments within classes maps a to b. Let
D be the set of nodes where a and b differ. The test holds when:

- at every node i in D, the options aᵢ and bᵢ lie in fragments of the same
  class;
- the map from the fragment of aᵢ to the fragment of bᵢ is a well-defined
  injection;
- no fragment used at an agreeing node is in its domain or range.

σ then extends to a permutation of each class that fixes the agreeing
nodes.

The test held for 527 of the 4,967 fusions (10.6%), and for 14.5% of the
3,632 pairs of equal cost. Exact renamings are concentrated where few nodes
disagree: 57.5% of fusions with one or two disagreements, against 5.3% of
those with more than 20. The sharper figure is per node. Of all 1,800,577
disagreeing nodes, 91.5% are *same-class label differences*: aᵢ and bᵢ are
two registers of the same class. The per-instance share ranges from 0.83
(BZ2_compressBlock.2) to 1.00. The inputs disagree on 49–88% of the movable
nodes on average, per instance. *Inference:* two pool solutions mostly
place the same values in different but interchangeable registers. A fusion
that mixes them meets an interference conflict at the first mixed node, so
propagation drives it back to one input. That explains the single-node,
exhausted fusions and the rare improvements. Aligning b's register labels
to a's before fusing would turn label differences into agreements and
leave the real differences free. The renaming risk is material.

**Reproduction.** Every figure is backed by a retained file under
`target/pbqp-098/`. `driver.sh` ran the segments from the snapshot
worktree. To recreate the worktree, run
`git worktree add --detach target/pbqp-098/tree 5705f0d` and then
`git switch pbqp-098-measure` in it. Link `tree/target/bench-cache` to the
main `target/bench-cache`, since the run records name cached instances
relative to the snapshot. `figures.py` imports `pbqp_primal.py` from that
worktree. The driver writes:

- `<segment>.jsonl` and `<segment>.err` for each segment;
- the load log `loads.csv`, the exit codes `exits.txt` and the snapshot
  commit `snapshot.commit`.

`manifests/pbqp-gap-fusion-nodes.toml` is the determinism manifest.
`python3 figures.py > summary.txt` gives the tables, per-instance costs and
times, the determinism comparison and the counters; `labels.py` gives the
per-instance label shares (`labels.txt`). `solutions.py` lists the final
solutions (`solutions.tsv`), and `scratch/check_records.rs`, built as an
example of the snapshot and run from it, checked them (`checker.txt`).
`check.log` and `check.status` hold `just check`, and `veripb.log` and
`veripb.status` the VeriPB acceptance tests of LNS and fusion.

## Measured primal workers (pbqp-076)

pbqp-076 adds two benchmark ids. `pbqp.dfs_bab_wdeg_edac_ls`
(`exact::Config::DFS_BAB_WDEG_EDAC_LS`) is the default solver with a
local-search seed. Descent improves RN's solution within 10,000 moves, with
seed 0, before the root, and every improvement goes to the incumbent.
`pbqp.portfolio_primal` (`exact::Portfolio::primal`) runs
`pbqp.dfs_bab_wdeg_edac` with `pbqp.lns`, `pbqp.ls_descent` and
`pbqp.fusion` as primal workers. They share the incumbent: each offers its
solutions, and each adopts the incumbent's solution when it is new. Descent
adopts at a restart, LNS before a repair, and fusion into its pool before a
fusion. They run until the last exact worker ends.

Method: a snapshot of the pbqp-076 working tree, committed as d4fdd10 on the
local branch `pbqp-076-measure` over 7dfc0be, in a detached worktree, built
with the default release profile. Every record has `dirty: false` and no
contradiction. `just bench` ran the four new manifests and their baselines
one at a time, back to back:

- `benchmarks/pbqp-{gap,compiler}-ls-seed.toml` against the same entries
  under `pbqp.dfs_bab_wdeg_edac`, the unseeded search, from two scratch
  manifests;
- `benchmarks/pbqp-{gap,compiler}-portfolio-primal-4.toml` against
  `pbqp-{gap,compiler}-portfolio-4.toml`.

All runs used a 60 s limit on the Apple M1 Max and recorded wall time only.
Figures come from `benchmarks/pbqp_primal.py`. PAR2 counts an unproved
entry as 120 s. The raw records, the load log, the driver and the analysis
scripts are in `target/pbqp-076/` of the pbqp-108 worktree
(`raw/*.jsonl`, `raw/load.log`, `run-benches.sh`, `analyse.py`,
`figures.txt`, `integrals.py`, `integrals.txt`, `spot-vdbeexec.txt`).

The one-minute load before and after each run follows. A run is **measured
under load** when either reading is above 10. Every run was, so the times
below support no claim that holds independent of load. The node counts,
proved counts and final costs do not depend on time, except in runs that
stopped at the limit.

| Run | Load before | Load after | Under load |
|---|---:|---:|---|
| gap `pbqp.dfs_bab_wdeg_edac_ls` | 130.11 | 104.63 | yes |
| gap `pbqp.dfs_bab_wdeg_edac` | 104.63 | 82.77 | yes |
| compiler `pbqp.dfs_bab_wdeg_edac_ls` | 82.77 | 40.83 | yes |
| compiler `pbqp.dfs_bab_wdeg_edac` | 40.83 | 30.58 | yes |
| gap `pbqp.portfolio_primal`, 4 threads | 30.58 | 26.44 | yes |
| gap `pbqp.portfolio`, 4 threads | 26.44 | 23.10 | yes |
| compiler `pbqp.portfolio_primal`, 4 threads | 23.10 | 10.75 | yes |
| compiler `pbqp.portfolio`, 4 threads | 10.75 | 37.05 | yes |
| sqlite3VdbeExec.1 spot runs (command line) | 34.35 | 26.09 | yes |

The cause of the load was not recorded.

| Track | Configuration | Proved | PAR2 (s) | Primal integral | Time to best-known (s) | Best-known reached |
|---|---|---:|---:|---:|---:|---:|
| gap (8) | `pbqp.dfs_bab_wdeg_edac_ls` | 8 | 1.91 | 0.0039 | 0.02 | 8/8 |
| gap (8) | `pbqp.dfs_bab_wdeg_edac` | 8 | 2.24 | 0.0141 | 0.05 | 8/8 |
| compiler (30) | `pbqp.dfs_bab_wdeg_edac_ls` | 25 | 20.12 | 0.1145 | 0.12 | 30/30 |
| compiler (30) | `pbqp.dfs_bab_wdeg_edac` | 25 | 20.06 | 0.0858 | 0.09 | 30/30 |
| gap (8) | `pbqp.portfolio_primal`, 4 threads | 8 | 1.87 | 0.0036 | 0.01 | 8/8 |
| gap (8) | `pbqp.portfolio`, 4 threads | 8 | 1.92 | 0.0058 | 0.06 | 8/8 |
| compiler (30) | `pbqp.portfolio_primal`, 4 threads | 25 | 20.18 | 0.1174 | 0.12 | 30/30 |
| compiler (30) | `pbqp.portfolio`, 4 threads | 25 | 20.07 | 0.0986 | 0.10 | 30/30 |

- **The seed's nodes.** Both configurations prove the same 8 gap and 25
  compiler entries, with the same optima. On the gap set the seeded search
  needs 130,210 nodes in all against 173,107. It needs fewer nodes on 6
  entries and the same on the other 2: CELAR7-SUB0 39 against 320,
  CELAR6-SUB0 57 against 116, example 359 against 915, cap131 349 against
  580, CELAR6-SUB1 129,403 against 171,171, and warehouse 1 against 3. On
  every proved compiler entry both prove the optimum at the root, in one
  node, so the seed can save nothing there.
- **The seed's cost.** On the five unproved compiler entries, the seeded
  search ends with the same cost on four. On sqlite3GenerateConstraintChecks
  it ends at 1009.202750 against 1060.469030, below the manifest's
  best_bound. The compiler integral is higher with the seed (0.1145 against
  0.0858), mostly because of sqlite3VdbeExec.1 (2.578 against 1.752). In the
  bench run its first solution, RN's 321, arrived at 2.58 s against 1.75 s.
  Three spot runs of each configuration from the same snapshot put RN's
  solution at the same time in both (1.92 to 2.03 s). The seed then spends
  about 0.6 s on descent before the proof (2.61 to 2.67 s against 1.96 to
  2.07 s in all). So the later first solution was load noise, and the extra
  0.6 s is the seed's cost on an instance that RN already solves.
- **The primal portfolio.** It proves the same entries as the default
  portfolio at 4 threads, with the same optima. On the gap set it reaches
  the best-known sooner on CELAR6-SUB1 (0.010 s against 0.416 s) and on
  CELAR7-SUB0. It is later on cap131 (0.072 s against 0.025 s). On compiler
  it ends sqlite3GenerateConstraintChecks at 1009.064720, the cost that LNS
  reached alone in pbqp-098, against 1060.469030; the other four unproved
  entries end at the same costs. Its node counts sum the exact worker's
  nodes and the LNS and fusion repair nodes, while the default portfolio's
  sum the nodes of four exact workers. The totals (296,720 against 656,155
  on gap) therefore do not compare work.
- **Primal workers that outlive the proof.** On sqlite3VdbeExec.1, where RN
  is optimal and the root proves it, the primal portfolio takes 5.15 s
  against 2.18 s. Each primal worker first runs its own RN, and fusion also
  runs beam RN. LNS's start descent and its min-fill decomposition run too.
  None of these is interruptible, so the solve waits for them after the
  exact worker has proved the optimum. The higher compiler integral (0.1174
  against 0.0986) has the same source plus the timing noise above.

Findings and follow-ups:

- The seed helps where branch and bound searches: every gap entry with more
  than a few nodes needs fewer. It costs a descent on the compiler entries
  that RN and the root already settle. A seed that skips descent when the
  root bound meets RN's cost would need the root before the seed, which the
  current order does not have.
- Primal workers should check the stop inside RN, beam RN and LNS's start,
  or skip them once the incumbent is proved. Until then a primal portfolio
  can end later than its exact worker.
- An LNS worker could keep a small elite pool of incumbents, as
  portfolio-lessons §2 suggests, in place of adopting only the latest.
- Primal workers ignore assumptions, and solutions that break one are
  dropped. Assumption-aware primal workers would need assumptions in local
  search and in LNS's fixed nodes.
- With primal workers, repairs in flight can pass the summed node limit by
  more than the number of workers less one, since each repair is capped by
  the nodes left at its start.

Reproduce from a clean checkout of the snapshot:

```sh
just bench benchmarks/pbqp-gap-ls-seed.toml > gap-ls-seed.jsonl
just bench benchmarks/pbqp-compiler-ls-seed.toml > compiler-ls-seed.jsonl
just bench benchmarks/pbqp-gap-portfolio-primal-4.toml > gap-portfolio-primal-4.jsonl
just bench benchmarks/pbqp-gap-portfolio-4.toml > gap-portfolio-4.jsonl
just bench benchmarks/pbqp-compiler-portfolio-primal-4.toml > compiler-portfolio-primal-4.jsonl
just bench benchmarks/pbqp-compiler-portfolio-4.toml > compiler-portfolio-4.jsonl
```

The unseeded baselines are the ls-seed manifests with
`solver = "pbqp.dfs_bab_wdeg_edac"`, kept as
`target/pbqp-076/manifests/pbqp-{gap,compiler}-wdeg-edac.toml`;
`target/pbqp-076/run-benches.sh` runs all eight with the load readings,
from a snapshot worktree made with
`git worktree add --detach target/pbqp-076/snapshot pbqp-076-measure`. Then
run `python3 target/pbqp-076/analyse.py` and
`python3 target/pbqp-076/integrals.py` from the repository root.

## Measured primal side on both tracks (pbqp-077)

pbqp-077 compares the S4 configurations by primal integral and time to
best-known on the two tracks of D17. The pairwise track is
`benchmarks/pbqp-{gap,dfs-bab,mid}.toml`, with 42 of its 43 entries holding a
reference (uniform-32-2 is infeasible). The compiler track is
`benchmarks/pbqp-compiler.toml`, with 30 entries. The generated layout track
of D17 (pbqp-123) has no manifest yet, so this study uses the two existing
tracks.

The candidates and their settings were listed before the runs. They are the
defaults of a campion-bench entry without options, and
`benchmarks/pbqp_study.py` records them in `CONFIGURATIONS`:

| Id | Kind | Seed | Width | Budget | Workers |
|---|---|---:|---:|---|---|
| `pbqp.rn_llvm` | heuristic, baseline | – | – | one pass | – |
| `pbqp.rn_beam` | heuristic | – | 16 | one pass | – |
| `pbqp.ls_descent` | heuristic | 0 | – | no move cap; restarts until the limit | – |
| `pbqp.ls_tabu` | heuristic | 0 | – | no move cap; TabuCol tenure | – |
| `pbqp.lns` | heuristic | 0 | – | no node cap; k from 4 (Add1, Jump), discrepancy limit from 1 (Mult2) | – |
| `pbqp.fusion` | heuristic | 0 | – | pool of 8; 1,000 nodes per fusion; RN, descent and tabu (10,000 moves each) and beam RN (width 4) as sources; stops after 32 unimproved refills | – |
| `pbqp.dfs_bab_wdeg_edac` | exact, the default | – | – | EDAC budget of 10,000 repairs | – |
| `pbqp.dfs_bab_wdeg_edac_ls` | exact, seeded | 0 (descent) | – | descent improves the RN seed within 10,000 moves | – |
| `pbqp.portfolio@4` | exact, 4 threads | – | – | – | `pbqp.dfs_bab_wdeg_edac`, `pbqp.hbfs_wdeg_edac(seed=pbqp.rn_early_llvm)`, `pbqp.dfs_bab_wdeg_edac_luby(seed=pbqp.rn_early_ratio)`, `pbqp.dfs_bab_wdeg_fdac(seed=none)` |
| `pbqp.portfolio_primal@4` | exact, 4 threads | 0 (primal workers) | – | – | `pbqp.dfs_bab_wdeg_edac`, `pbqp.lns`, `pbqp.ls_descent`, `pbqp.fusion` |

`pbqp_study.py` now holds the heuristic and primal ids. Standalone heuristics
are marked as such and kept out of the D17 ranking, since they prove nothing
as a rule. The tie-break key gains a last component, the primal component:
none before a local-search seed before primal workers. A second ranking orders
every solver by its primal score, then its time score. Each score is the mean
over the two tracks of `pbqp_primal.py`'s per-track mean, and the first
standalone heuristic in that ranking is the chosen heuristic. The record check
also compares each run's seed and beam width with the entry.

Method: the runs come from a detached worktree at 6bc2f24, built with the
default release profile. Every one of the 730 records has `dirty: false`. The
solver code is unchanged by this task. The study script used for the summary
is committed on the local branch `pbqp-077-measure` (fb5327a over 6bc2f24).
`just bench` ran each derived manifest one at a time. On each track manifest
the ten configurations ran back to back, in the order of the table above. All
runs used a 60 s limit on the Apple M1 Max, wall time only. A run that never
reaches the reference counts as 120 s, as in pbqp_primal.py. All 40 runs
exited 0, so campion-bench found no contradiction.

**Load.** Every run is **measured under load**: each reading is above 10, on
10 cores. The one-minute load before and after each run follows.

| Manifest | Configuration | Load before | Load after |
|---|---|---:|---:|
| gap | `pbqp.rn_llvm` | 43.21 | 39.99 |
| gap | `pbqp.rn_beam` | 39.99 | 39.99 |
| gap | `pbqp.ls_descent` | 23.76 | 11.61 |
| gap | `pbqp.ls_tabu` | 11.61 | 11.45 |
| gap | `pbqp.lns` | 11.45 | 13.34 |
| gap | `pbqp.fusion` | 13.34 | 14.44 |
| gap | `pbqp.dfs_bab_wdeg_edac` | 14.44 | 26.92 |
| gap | `pbqp.dfs_bab_wdeg_edac_ls` | 26.92 | 34.00 |
| gap | `pbqp.portfolio@4` | 34.00 | 45.37 |
| gap | `pbqp.portfolio_primal@4` | 45.37 | 52.82 |
| dfs-bab | `pbqp.rn_llvm` | 52.82 | 52.82 |
| dfs-bab | `pbqp.rn_beam` | 52.82 | 52.82 |
| dfs-bab | `pbqp.ls_descent` | 52.82 | 145.02 |
| dfs-bab | `pbqp.ls_tabu` | 145.02 | 122.48 |
| dfs-bab | `pbqp.lns` | 122.48 | 122.48 |
| dfs-bab | `pbqp.fusion` | 122.48 | 126.77 |
| dfs-bab | `pbqp.dfs_bab_wdeg_edac` | 126.77 | 126.77 |
| dfs-bab | `pbqp.dfs_bab_wdeg_edac_ls` | 126.77 | 126.77 |
| dfs-bab | `pbqp.portfolio@4` | 126.77 | 135.75 |
| dfs-bab | `pbqp.portfolio_primal@4` | 135.75 | 135.75 |
| mid | `pbqp.rn_llvm` | 135.75 | 135.75 |
| mid | `pbqp.rn_beam` | 135.75 | 135.75 |
| mid | `pbqp.ls_descent` | 135.75 | 179.33 |
| mid | `pbqp.ls_tabu` | 179.33 | 31.03 |
| mid | `pbqp.lns` | 31.03 | 129.96 |
| mid | `pbqp.fusion` | 129.96 | 143.73 |
| mid | `pbqp.dfs_bab_wdeg_edac` | 143.73 | 139.50 |
| mid | `pbqp.dfs_bab_wdeg_edac_ls` | 139.50 | 129.53 |
| mid | `pbqp.portfolio@4` | 129.53 | 134.02 |
| mid | `pbqp.portfolio_primal@4` | 134.02 | 159.27 |
| compiler | `pbqp.rn_llvm` | 159.27 | 164.55 |
| compiler | `pbqp.rn_beam` | 164.55 | 177.32 |
| compiler | `pbqp.ls_descent` | 177.32 | 41.61 |
| compiler | `pbqp.ls_tabu` | 41.61 | 38.57 |
| compiler | `pbqp.lns` | 38.57 | 183.97 |
| compiler | `pbqp.fusion` | 183.97 | 24.84 |
| compiler | `pbqp.dfs_bab_wdeg_edac` | 24.84 | 67.80 |
| compiler | `pbqp.dfs_bab_wdeg_edac_ls` | 67.80 | 31.40 |
| compiler | `pbqp.portfolio@4` | 31.40 | 169.60 |
| compiler | `pbqp.portfolio_primal@4` | 169.60 | 61.28 |

The cause of the load was not recorded. Proved counts, final costs and node
counts do not depend on load, except in runs stopped by the limit.

**Results.** The primal integral is in seconds, a mean over the track's
instances with a reference.

| Track | Configuration | Primal integral | Time to best-known (s) | Best-known reached |
|---|---|---:|---:|---:|
| pairwise (42) | `pbqp.rn_llvm` | 12.1442 | 85.71 | 12/42 |
| pairwise (42) | `pbqp.rn_beam` | 3.9259 | 54.29 | 23/42 |
| pairwise (42) | `pbqp.ls_descent` | 0.0295 | 3.14 | 41/42 |
| pairwise (42) | `pbqp.ls_tabu` | 1.5108 | 14.40 | 37/42 |
| pairwise (42) | `pbqp.lns` | 0.0066 | 0.095 | 42/42 |
| pairwise (42) | `pbqp.fusion` | 0.0070 | 2.88 | 41/42 |
| pairwise (42) | `pbqp.dfs_bab_wdeg_edac` | 0.0040 | 0.025 | 42/42 |
| pairwise (42) | `pbqp.dfs_bab_wdeg_edac_ls` | 0.0028 | 0.076 | 42/42 |
| pairwise (42) | `pbqp.portfolio@4` | 0.0012 | 0.008 | 42/42 |
| pairwise (42) | `pbqp.portfolio_primal@4` | 0.0019 | 0.009 | 42/42 |
| compiler (30) | `pbqp.rn_llvm` | 0.3399 | 4.25 | 29/30 |
| compiler (30) | `pbqp.rn_beam` | 7.1198 | 28.02 | 23/30 |
| compiler (30) | `pbqp.ls_descent` | 0.1017 | 0.41 | 30/30 |
| compiler (30) | `pbqp.ls_tabu` | 0.1677 | 4.09 | 29/30 |
| compiler (30) | `pbqp.lns` | 0.2572 | 0.29 | 30/30 |
| compiler (30) | `pbqp.fusion` | 0.1062 | 0.56 | 30/30 |
| compiler (30) | `pbqp.dfs_bab_wdeg_edac` | 0.3202 | 0.34 | 30/30 |
| compiler (30) | `pbqp.dfs_bab_wdeg_edac_ls` | 0.1057 | 0.11 | 30/30 |
| compiler (30) | `pbqp.portfolio@4` | 0.5369 | 0.54 | 30/30 |
| compiler (30) | `pbqp.portfolio_primal@4` | 0.1584 | 0.16 | 30/30 |

The primal ranking, with the scores averaged over the two tracks:

| Rank | Configuration | Primal score | Time score (s) |
|---:|---|---:|---:|
| 1 | `pbqp.dfs_bab_wdeg_edac_ls` | 0.0543 | 0.093 |
| 2 | `pbqp.fusion` | 0.0566 | 1.72 |
| 3 | `pbqp.ls_descent` | 0.0656 | 1.78 |
| 4 | `pbqp.portfolio_primal@4` | 0.0802 | 0.085 |
| 5 | `pbqp.lns` | 0.1319 | 0.19 |
| 6 | `pbqp.dfs_bab_wdeg_edac` | 0.1621 | 0.18 |
| 7 | `pbqp.portfolio@4` | 0.2691 | 0.27 |
| 8 | `pbqp.ls_tabu` | 0.8393 | 9.24 |
| 9 | `pbqp.rn_beam` | 5.5229 | 41.15 |
| 10 | `pbqp.rn_llvm` | 6.2420 | 44.98 |

The D17 ranking of the exact configurations:

| Rank | Configuration | Proved, pairwise and compiler | PAR2, pairwise and compiler (s) | PAR2 score (s) | Above the best |
|---:|---|---:|---:|---:|---:|
| 1 | `pbqp.dfs_bab_wdeg_edac_ls` | 43/43, 25/30 | 0.45, 20.11 | 10.28 | 0.0% |
| 2 | `pbqp.portfolio_primal@4` | 43/43, 25/30 | 0.63, 20.16 | 10.40 | 1.1% |
| 3 | `pbqp.dfs_bab_wdeg_edac` | 43/43, 25/30 | 0.74, 20.16 | 10.45 | 1.6% |
| 4 | `pbqp.portfolio@4` | 43/43, 25/30 | 0.60, 20.46 | 10.53 | 2.4% |

- **What load decides.** Three compiler instances carry nearly all of the
  compiler figures: sqlite3VdbeExec.1, sqlite3GenerateConstraintChecks and
  BZ2_compressBlock.2. On the first two, every configuration's first solution
  is RN's, at the same cost (321 and 1060.469030). Its arrival still ranges
  from 1.76 s (descent) to 5.05 s (RN alone) on sqlite3VdbeExec.1. It
  arrives at 13.57 s under `pbqp.portfolio@4`, where the load rose from 31 to
  170 during the run. pbqp-076 measured the same RN step at 1.92–2.03 s in
  spot runs. So on the compiler track, differences of a few tenths of a second
  in integral or time come from load, not from the method. Measured on
  identical work, this noise is larger than most compiler margins below. The
  pairwise figures are small, but they too are wall-clock figures under load.
- **Standalone heuristics against RN.** Descent, tabu search, LNS and fusion
  each improve both figures on both tracks against `pbqp.rn_llvm`. Beam RN
  improves them on pairwise but not on compiler. There it reaches 23 of 30
  references against RN's 29, and it ends at 162.5 on BZ2_compressBlock.2, as
  in pbqp-075. Tabu search trails descent on every figure, as in pbqp-072.
- **LNS, fusion and descent.** The rule ranks fusion first among the
  heuristics, on a primal score of 0.0566 against 0.0656 for descent and
  0.1319 for LNS. The margins that put fusion ahead of LNS are load-dependent:
  - LNS leads on pairwise, both on integral (0.0066 against 0.0070) and on
    time (0.095 s against 2.88 s). It also leads on compiler time (0.29 s
    against 0.56 s).
  - Fusion's lead comes from the compiler integral alone (0.1062 against
    0.2572). Of that gap, 4.0 s against 1.8 s on sqlite3VdbeExec.1 and
    3.37 s against 0.54 s on sqlite3GenerateConstraintChecks are the arrival
    times of the same RN solution. LNS's compiler run saw the load rise from
    39 to 184. At compiler load 10 to 9, pbqp-098 measured LNS ahead of
    fusion (0.0916 against 0.0997).
  - On counts that do not depend on load, LNS reaches the reference on all 72
    instances. Fusion misses cap131, where its refill rule stops it at
    7948427, 0.18% above the optimum, as in pbqp-098. Descent misses cap131 too
    (8037454).
  - The final costs on sqlite3GenerateConstraintChecks all beat the manifest's
    best_bound of 1060.469030: LNS 1009.065200, fusion 1009.076000, descent
    1009.197880, tabu search 1019.232200.

  A load-free rerun of the compiler segments of fusion and LNS could reverse
  their order. Measured under load, the choice between them is a tie.
- **The seeded default.** `pbqp.dfs_bab_wdeg_edac_ls` ranks first by D17.
  The primal portfolio's PAR2 score is 1.1% above it and the default's 1.6%,
  both past the 1% tie margin. Those margins lie within the 7% load noise of
  pbqp-067. Had load pushed the default under 1%, the tie would go to the
  default, which has fewer features. The seed's load-independent gains:
  - 311,170 nodes on pairwise against 357,222, with the same 43 proofs;
  - sqlite3GenerateConstraintChecks ends at 1009.202750 against 1060.469030.

  It lowers the primal integral on both tracks (0.0028 against 0.0040, and
  0.1057 against 0.3202) and the time to best-known on compiler (0.11 s
  against 0.34 s). On pairwise it reaches the best-known later on average
  (0.076 s against 0.025 s). Most of that comes from regalloc-30-1 (1.21 s
  against 0.18 s) and regalloc-30-2 (1.77 s against 0.09 s). There, search
  from the descent incumbent finds the optimum later: 51,960 nodes against
  42,134 on regalloc-30-1. It is earlier on 27 pairwise instances and later on
  15.
- **The primal portfolio.** Against the sequential default,
  `pbqp.portfolio_primal@4` improves both figures on both tracks. Against
  `pbqp.portfolio@4` it improves both on compiler (0.1584 against 0.5369),
  where it finds the cheaper sqlite3GenerateConstraintChecks solution, and
  trails slightly on pairwise (0.0019 against 0.0012). Its compiler lead
  includes `pbqp.portfolio@4`'s 13.57 s on sqlite3VdbeExec.1 under rising
  load. It uses four threads where the seeded default uses one.
- **S4 exit criterion.** The criterion is that primal integral and time to
  best-known improve on both tracks. It is met by the S4 standalone
  heuristics against RN (descent, LNS and fusion improve both figures on both
  tracks) and by the primal portfolio against the sequential default. The
  chosen exact configuration meets it on three of four counts: its pairwise
  time to best-known is later than the default's, as above. Every comparison
  is measured under load.
- **Chosen for promotion.** By the rules, `pbqp.fusion` as the standalone
  heuristic and `pbqp.dfs_bab_wdeg_edac_ls` as the exact configuration. Both
  choices rest on margins that load could flip. LNS is ahead of fusion on
  every count that does not depend on load, so a load-free rerun of the
  compiler segments may choose LNS instead. For the exact configuration, a
  margin under 1% would give the tie to the default.

**Reproduction.** Every figure is backed by a retained file under
`target/pbqp-077/` of the pbqp-108 worktree. `driver.sh` ran the runs from the
snapshot worktree, made with `git worktree add --detach target/pbqp-077/tree
6bc2f24` and with `tree/target/bench-cache` linked to the main
`target/bench-cache`. `derive.py` writes the manifests
(`runs/manifests/SOLVER/STEM.toml`, each a track manifest with its `solver`
line replaced and, for a portfolio, `threads = 4` in every entry). The driver
writes `runs/SOLVER/STEM.jsonl` and `.err`, the load log `loads.csv` and
`snapshot.commit`. From a checkout of `pbqp-077-measure`, run `python3
target/pbqp-077/figures.py benchmarks > target/pbqp-077/figures.txt`. It
writes `summary.md` and `summary.json`, through `pbqp_study.py summarize`,
and prints the S4 comparisons, the load table and the per-instance costs,
times and integrals. `check.log` and `check.status` hold `just check`. The
same summary comes from

```sh
uv run --script benchmarks/pbqp_study.py summarize target/pbqp-077/runs \
  pbqp.rn_llvm pbqp.rn_beam pbqp.ls_descent pbqp.ls_tabu pbqp.lns pbqp.fusion \
  pbqp.dfs_bab_wdeg_edac pbqp.dfs_bab_wdeg_edac_ls pbqp.portfolio@4 pbqp.portfolio_primal@4
```

## Min-fill widths of the gap and compiler manifests (pbqp-070)

`campion_pbqp::tree_decomposition::min_fill` gives campion-graph's min-fill
elimination order of an instance's interaction graph, with its bags as PBQP
nodes. The tables give the width of each instance of
`benchmarks/pbqp-gap.toml` and `benchmarks/pbqp-compiler.toml`, for LNS
cluster sizes and the bucket-elimination threshold (pbqp-102). The width is
the largest bag minus one, an upper bound on the treewidth. It is a function
of the graph and the tie rule (lowest node id first), so it does not depend
on load or on the cost type. "Joined pairs" counts the node pairs that edges
join; parallel edges, as in the CELAR instances, join a pair once.

Method: a scratch program, built on the pbqp-070 working tree over commit
384000a, read each cached manifest file (`.wcsp` and pbqp-papa `.json` with
the crate's readers, `.pbqpgraph.zst` decompressed with `zstd -d` first) as
an `f64` instance, ran `min_fill`, and checked every decomposition with
campion-graph's `check_tree_decomposition`; all 38 passed. The largest,
sqlite3VdbeExec.1, took 0.14 s on an Apple M1 Max.

Gap manifest:

| Instance | Nodes | Edges | Joined pairs | Width |
|---|---:|---:|---:|---:|
| CELAR6-SUB0.wcsp | 16 | 207 | 57 | 7 |
| CELAR7-SUB0.wcsp | 16 | 188 | 70 | 9 |
| warehouse.wcsp | 15 | 50 | 50 | 5 |
| smallLibfirmGraph.json | 42 | 31 | 31 | 5 |
| problematic.json | 45 | 69 | 69 | 6 |
| CELAR6-SUB1.wcsp | 14 | 300 | 75 | 9 |
| cap131.wcsp | 100 | 2500 | 2500 | 50 |
| example.wcsp | 25 | 63 | 63 | 8 |

Compiler manifest, named by function:

| Instance | Nodes | Edges | Joined pairs | Width |
|---|---:|---:|---:|---:|
| BZ2_bzlibVersion.0 | 1 | 0 | 0 | 0 |
| mbedtls_dhm_get_value.0 | 3 | 3 | 3 | 2 |
| mbedtls_x509write_crt_set_serial_raw.0 | 4 | 3 | 3 | 2 |
| typeNotSupported.0 | 5 | 6 | 6 | 3 |
| sqlite3VdbeIntValue.0 | 5 | 3 | 3 | 1 |
| sqlite3_str_append.0 | 6 | 12 | 12 | 4 |
| mbedtls_entropy_init.0 | 8 | 18 | 18 | 4 |
| sqlite3_bind_text64.0 | 8 | 28 | 28 | 7 |
| mbedtls_mpi_core_uint_le_mpi.0 | 10 | 30 | 30 | 5 |
| str_lower.0 | 11 | 20 | 20 | 3 |
| Move.0 | 12 | 30 | 30 | 5 |
| psa_generate_random.0 | 14 | 57 | 57 | 7 |
| sqlite3ResolveExprNames.0 | 16 | 52 | 52 | 5 |
| quickscan.0 | 18 | 68 | 68 | 6 |
| mbedtls_ssl_check_record.0 | 20 | 56 | 56 | 5 |
| CG.0 | 22 | 70 | 70 | 5 |
| utf8_width_print.1 | 25 | 172 | 172 | 11 |
| ecjpake_zkp_write.0 | 29 | 116 | 116 | 10 |
| sqlite3AddDefaultValue.1 | 32 | 116 | 116 | 7 |
| sqlite3SrcListDelete.0 | 37 | 149 | 149 | 5 |
| x509_get_crt_ext.1 | 43 | 143 | 143 | 7 |
| pragmaVtabConnect.0 | 56 | 321 | 321 | 10 |
| mbedtls_to_psa_error.0 | 67 | 74 | 74 | 4 |
| load_mats.1 | 84 | 497 | 497 | 11 |
| mpi_miller_rabin.0 | 116 | 1321 | 1321 | 19 |
| convertToWithoutRowidTable.0 | 167 | 1238 | 1238 | 16 |
| generateSortTail.1 | 361 | 1382 | 1382 | 9 |
| sqlite3GenerateConstraintChecks.0 | 883 | 40809 | 40809 | 88 |
| BZ2_compressBlock.2 | 1900 | 13662 | 13662 | 15 |
| sqlite3VdbeExec.1 | 4118 | 28170 | 28170 | 17 |

cap131's 100 nodes form a complete bipartite graph between 50 and 50 nodes,
whose treewidth is 50, so its width is exact. Most compiler graphs have
width at most 11; the exceptions are mpi_miller_rabin (19),
convertToWithoutRowidTable (16), BZ2_compressBlock.2 (15),
sqlite3VdbeExec.1 (17) and sqlite3GenerateConstraintChecks (88), whose
40809 edges on 883 nodes are dense.

## Bucket elimination in Campion (pbqp-102)

`pbqp.dfs_bab_wdeg_edac_be` (`Config::bucket_elimination`, `be=on`) solves
the residual problem R of the stable root by bucket elimination along
campion-graph's min-fill order when it is narrow: every message holds at most
2²⁰ costs and the bag tuples number at most 2²⁴, both computed exactly from
R's shape before any cost is copied. Nodes with one live option are
conditioned out first. The optimum, priced by the checker, ends the search at
the root with one node; above the threshold, or when a limit stops the
elimination, the search is the default's, event for event. The certificate
stays the root's Δ-certificate of c₀; the optimum rests on the elimination
being exact. HBFS and its parallel forms refuse it with
`SolveError::UnsupportedBucketElimination`, proof mode with
`ProofError::BucketElimination`. `docs/algorithms/pbqp-dfs-bab.md` describes
it in full.

**Measured** on 24 November 2026, all runs under load (one-minute load 26 to
148), from the clean snapshot 4df9a00 (local branch `pbqp-102-measure`) and,
for widths and times inside the pass, the instrumented snapshot 860c8fb
(`pbqp-102-instrumented`), at 60 s per instance:

| Track | Instances | Root branches | Narrow | Solved at the root where the default branched | Default s / BE s on the narrow ones |
|---|---:|---:|---:|---:|---|
| gap | 8 | 6 | 2 | 2 | 0.020 / 0.031 |
| mid | 16 | 14 | 8 | 8 | 0.055 / 0.163 |
| compiler | 30 | 5 | 0 | 0 | – |

- The narrow instances are warehouse and example (gap), and regalloc-20-1
  and -2, grid-8x8-1 and -2, uniform-32-1, isel-48-2, isel-64-1 and -2 (mid).
  The default proves all ten too, in at most 2,366 nodes and 0.037 s; the
  elimination takes at most 51 ms (regalloc-20-1). It is slower on seven and
  level to the millisecond on warehouse, isel-48-2 and isel-64-1.
  No instance that the default fails to prove is narrow.
- Both configurations prove the same 49 of 54 instances with the same optima;
  `just crosscheck-toulbar2` on the three `-be` manifests agrees on all 49 and
  reports the five compiler instances that neither solver proves as
  UNPROVEN.
- μ, over the 25 instances whose root branches: 2 in (0, 10], 8 in (10, 20],
  5 in (20, 30], 8 in (30, 60] and 2 above 60; median 23.8, largest 317.6
  (sqlite3GenerateConstraintChecks.0). The narrow ones have μ ≤ 20; grid-8x8
  sits at 20.0 exactly. CELAR6-SUB1, the slowest gap instance (17 s), has
  49.1, and regalloc-30-1 and -2 (1.4 s and 3.6 s) have 31.5 and 28.5.
- The gate takes at most 75 ms (sqlite3GenerateConstraintChecks.0), 11 ms on
  BZ2_compressBlock.2, 2.6 ms on cap131 and under 1 ms elsewhere, so it needs
  no early exit.

**Proof attempt.** A scratch VeriPB 3.0 proof eliminated one bucket of a
brute-forceable fixture (separators of two to six nodes, original
non-negative costs, no ∞ entries) by plan steps 1–5: `red` definitions
z_s ⇔ ∧ x and t_{i,s} ⇔ x_{v,i} ∧ z_s; at-most marginals x − Σ t ≥ 0 and
y − Σ t ≥ 0, each a `red` with an empty witness and a subproof of RUP steps;
coverage Σᵢ t − z ≥ 0 by RUP; and one `pol` giving B_v − Σ λ(s) z_s ≥ 0.
VeriPB accepted every step at every size, and rejected the proof without the
message. Proofs take 374 to 662 bytes per bag tuple, growing with the
separator, and their unhinted checks grow far faster than their size: 0.5 s
at 1,024 bag tuples, 15.5 s at 4,096 and 1,899 s at 16,384 (the last two
under load). At the 2²⁴ bag-tuple limit that is roughly 8 to 11 GB. The
attempt does not cover reparametrised costs inside the root's D/S/C scheme,
∞ entries, whose λ(s) = ∞ needs ¬z_s instead of a cost, or messages passed to
later buckets. The scripts and results stayed outside git, under the
task's scratch directory.

## Primal tail after a proof (pbqp-136)

pbqp-136 made the primal workers' setup stages and nested local searches
poll the portfolio's shared stop. The tail is the time from the proving
bound to the end of the solve. On sqlite3VdbeExec.1 (aarch64, 4118 nodes),
4 threads and a 60 s limit on an Apple M1 Max, the median tail of
`pbqp.portfolio_primal` fell from 2.62 s (5 runs at 16957c7) and 2.38 s
(3 repeat runs) to 0.10 s (5 runs at 149391c); the largest tail fell from
3.45 s and 10.04 s to 0.21 s. `pbqp.portfolio`, which has no primal
workers, kept tails between 0 and 0.7 s throughout (one base repeat run
reached 2.39 s). Every run was optimal at cost 321. The one-minute load
was 280 to 492, so elapsed times only show the tail's order of magnitude.
The script, the table and the per-run outputs are in the task's evidence
archive, outside git.

## Unverified or open items

Merged parallel proofs beyond what pbqp-092 checked; the two absences above; the "from memory"
citations; how often a Δ lands on a 0/∞ pair, which decides the cost of
the per-edge variant (Q1); RII when the (j,k) edge already exists; hint
lists for the RII steps (pbqp-055); and the speed of VeriPB's BigInt path
for large `pol` factors. At K = 1000 the coefficients stay in i64 or i128
and show no slowdown (pbqp-083), but no instance has been checked with a K
large enough to push them into BigInt.
