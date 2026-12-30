# Settled questions of the PBQP brief

The brief's "Open questions" once listed questions 1 to 16. pbqp-112 moved
the settled ones here on 2026-12-25, keeping their numbers, so a citation
such as "brief question 15" leads to the heading of the same number. The
text is as the brief had it. Questions 9 and 12 are still open and stay in
[brief.md](../brief.md#open-questions). Read a question when a task cites
it or reopens it.

## Structure and workspace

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

## Question 1: Crate placement

Settled; see above.

## Question 2: Shared search infrastructure

Settled for now by D17.

## Question 3: Bindings

Settled; see above.

## Question 4: Diplomat callbacks

Settled for Diplomat 0.17.0 and diplomat-runtime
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

D5 (decided 2026-12-12) withdrew custom branchers and heuristics, so the
last paragraph's stretch goal no longer applies.

## Question 5: Corpus storage

Settled on 2026-11-10: large corpora, starting with
the compiler suite of S0c, live in a separate data repository, published
as release assets with a checksummed manifest that records provenance and
licence per program. Campion manifests fetch from it.

## Question 6: State restoration

Settled on 2026-11-09 in D17, after the study in
[state-restoration.md](state-restoration.md). Rerun on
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

## Question 7: i64 details

Settled in D2.

## Question 8: f64 bound tolerance

Settled on 2026-11-08: an f64 solve prunes only
when a bound reaches UB + ε·max(1, |UB|), where ε is a solver parameter
with default 1e-9. Rounding in cost moves then cannot prune the optimum.
f64 results stay uncertified (D2).

## Question 9: Hames & Scholz bounds

Still open; see [brief.md](../brief.md#open-questions).

## Question 10: HBFS with work stealing

Settled: the HBFS open list is the work pool
(D12).

## Question 11: VeriPB details

Answered by pbqp-051 with VeriPB 3.0.2
([primal-and-proofs.md](primal-and-proofs.md) Q1, Q2 and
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

## Question 12: toulbar2 in CI

Still open; see [brief.md](../brief.md#open-questions).

## Question 13: RII during search

Answered by pbqp-045: RII stays behind its flag
and out of the default. With `pbqp.dfs_bab_wdeg_edac` on the mid-sized
and compiler instances it cuts nodes by 37–69% on regalloc and grid and
by 19% on the compiler track, but the node rate falls by 19–32%. It
proves nothing more, its PAR2 score is 0.2% lower, a tie under the
selection rule, and the incumbents at the limit on the unproved compiler
instances do not change ([toulbar2-gap.md](toulbar2-gap.md)
§5). Reopened on 2026-11-23: on the second Loom report's 12,024-node
chain component the default stops at 60 s with a 45% gap while RII
proves it at the root in 1.9 s
([decomposition-during-search.md](decomposition-during-search.md)
§1); a task re-evaluates RII for the default on the generated layout
track.
Re-evaluated by pbqp-133 ([toulbar2-gap.md](toulbar2-gap.md)
§12), measured under load (load 90–326 on 10 cores). It adds
`pbqp.dfs_bab_wdeg_edac_rii_root`, which runs RII only in the root's
first propagation. That ran beside the default, RII at every node and
VAC to depth 2 on the pairwise, compiler and layout tracks at 60 s. The
default ranks first. All four prove 43/43, 25/30 and every layout entry
they run. VAC to depth 2 (0.2% behind) and RII at the root (0.5%) are
ties, and RII at every node is 1.1% behind. These margins are inside
pbqp-067's 7% load noise, and no task yet reruns them on a quiet
machine; pbqp-089 ranked them again, also under load.
VAC refuses two layout entries for its cost scaling, and counting those
as unproved puts it last. RII at the root keeps the default's search and
avoids RII's 24% pairwise slowdown, but it costs 0.01–0.44 s per layout
entry and 1.2 s on `sqlite3VdbeExec.1`. On these tracks it proves
nothing the default does not: the default proves every generated layout
entry in under a second, so the track lacks the outside chain component.
RII stays out of the default. pbqp-089 ranked both variants behind the LAP
clique bound, its choice for the new default ([toulbar2-gap.md](toulbar2-gap.md)
§13).

## Question 14: Deterministic parallel mode

Settled on 2026-11-10 with the S3 order:
bulk-synchronous HBFS rounds (D12). A fixed up-front decomposition is no
longer planned.

## Question 15: Flat-cost register allocation

Answered by pbqp-045 on the 30
compiler instances: ∞ propagation and the reductions do not suffice, and
symmetry handling belongs in S5b. Every edge holds only 0 and ∞, register
options carry at most two unary cost levels, and colour refinement finds a
class of two or more candidate-interchangeable options at every node with
two live options, 15 options on average. On the five unproved instances
every configuration ends at the root lower bound, which FDAC and EDAC do
not raise, so a stronger bound on the colouring core is needed as well
([toulbar2-gap.md](toulbar2-gap.md) §5).

- **Interchangeable registers.** Answered by pbqp-085
  ([toulbar2-gap.md](toulbar2-gap.md) §9): the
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
  ([toulbar2-gap.md](toulbar2-gap.md) §10): the LAP clique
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

## Question 16: Shared removals in a live state

Answered by pbqp-064 and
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
  ([portfolio lessons](portfolio-lessons.md) §2). A fork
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
