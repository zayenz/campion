# Portfolio lessons from Gecode

Read this for D12, D19, the shared incumbent, DFS pruning and any S3 task. It
records what Gecode's portfolio work found about organising parallel search,
sharing and proofs, and what campion adopts from it.

**Source.** Branch `feature/portfolio` of the Gecode checkout at
`~/gecode/gecode`, commit `ec572a656deac22fb8101b3514c116dc88c222fb`, read on
9 November 2026: the zdev area `.zdev/portfolio` (`brief.md` and
`background/portfolio-designs-survey.md`), `docs/portfolio-review-2026-10-28.md`,
`docs/worker-control.md` and `gecode/search/portfolio.hpp`. That brief covers a
general constraint solver with LNS, FDS, softened models and MiniZinc. Only the
parts that carry over to an exact PBQP solver are kept here.

## 1. Sharing and proofs

**Optimality is a conclusion from coverage, never a worker's label.** Gecode's
portfolio derives unsatisfiability and optimality from certified coverage and
evidence across all workers. The simplest basis is one exhausted, globally
complete search. Certified partitions, bounds and inferences may also combine,
but only when the combination is explicit and checked.

**Its false-optimality defect is the lesson.** The 28 October review records
two ways the portfolio could close on a wrong optimum:

- An FDS asset dropped the solutions it found (`publish_solutions=false`) but
  still reported exhaustion under the bound those solutions had set. The
  coordinator could then close around a worse current solution, or around none.
- In the parallel engine, a thief took work after the donor released its mutex
  but before it marked itself busy. The busy count could reach zero while work
  was in flight, and `next()` took zero to mean exhaustion.

For campion this means:

- **Offer before you prune.** An exhausted search proves "nothing cheaper than
  the cutoff it pruned with". That proves the incumbent optimal only if every
  cutoff was read from the incumbent, so that the incumbent never costs more
  than any cutoff in use. A worker that finds a solution offers it to the
  incumbent first, then reads the new bound back. A private bound that was
  never offered must not prune.
- **Termination detection in the work pool is a proof step.** Test it under
  adversarial interleavings (for example with `loom`), not only on end-to-end
  optima.
- **Work limits add up across workers.** Gecode's live limits let workers
  overwrite one per-asset slot, so an aggregate limit could be exceeded while
  its observed total went down.

**Shared items carry their authority.** Each item a Gecode asset publishes says
whether it is certified, conditional under an explicit guard, speculative or
advisory. Only certified items, or guarded items whose guard still holds, may
prune or count towards closure. Advisory items may steer ordering, never
domains. The guard is the current-solution epoch. In campion the guards already
exist as the cutoff and assumption scope of D17 (state-restoration.md §5.5 and
§5.6):

- A removal derived under upper bound u stays valid at every cutoff ≤ u.
- Removals under assumptions hold only under those assumptions.

In PBQP the items worth sharing are incumbent solutions, global lower bounds
and root option removals.

**The current solution has a version.** A serial coordinator accepts or
rejects each transition of the current solution, and the epoch numbers the
accepted ones. Workers adopt a new solution at their next safe point by
comparing epochs; no global barrier is needed. Guarded restrictions name the
epoch they depend on.

**Validate before accepting.** Candidates become solutions only after
validation against the original model, unless the asset holds an explicit
trusted contract. In PBQP, evaluating an assignment against the original
instance costs O(n + m), so the cost an offer carries comes from the checker.
It is never the search's running c₀ sum.

## 2. Organising workers

- **Long-lived workers keep their state.** Selected assets keep their search
  state and learned statistics while compute moves between them. A zero-worker
  request parks an asset without destroying it (`WorkerControl::request(0)`).
  The coordinator owns the allocation policy, a soft CPU target. One-thread and
  many-thread runs use the same mechanisms; one thread may time-slice.
- **Import at safe boundaries without losing state.** Gecode delivered
  restrictions to a non-restart complete worker by replacing its engine, which
  threw away its search tree. The review suspects this explains neutral or
  harmful sharing results (tasks 136, 157 and 167). The fix keeps restrictions
  pending until a restart boundary, and adopts a new current solution through
  the engine's constrain, so learned heuristic state survives both.

  In campion, a tighter cutoff is already accepted by a live `SearchState`. How
  a live state takes in a root removal learned elsewhere is open: assumptions
  are fixed for a state's lifetime, so one route is a guarded restriction
  applied at a checkpoint or replay boundary.
- **Describe a portfolio as an ordered list of worker values, truncated by
  thread count.** Each value names its mechanism and options, its phase
  eligibility and the smallest thread count that includes it. Experiments read
  the list from a text form instead of a rebuild. CP-SAT, Choco and Gecode-Par
  all work this way.

  Gecode's own anti-pattern was hard-coded plan modes plus an experiment enum.
  Every new composition needed a recompile, and `portfolio.hpp` grew to 62 enum
  classes. In campion the list is a value in the D6 registry
  with a serde text form. Do not add an enum per experiment.
- **Diversity comes from restart policy and value choice more than seeds.**
  The strongest is solution-guided values, preferring the incumbent's option.
  Last-conflict variable selection is standard in the compared solvers. In
  Chuffed, best-solution phase saving with activity search and Luby restarts
  raised its score from 94.25 to 126.12 (Demirović et al. 2018). It does not
  help proofs.

  Splitting (work stealing) wins proofs, while portfolios win anytime quality
  (Ehlers and Stuckey 2016; Amadini et al. 2014). So the incumbent's assignment
  must be cheap to read for value ordering and as the LNS source.
- **One current solution, plus an optional elite pool.** The coordinator keeps
  exactly one current solution with strict improvement. With D18 ties, that
  means a strictly smaller (cost, assignment). An LNS worker may keep a bounded
  pool of validated source solutions, including equal-cost ones:
  - CP-SAT keeps three, kept diverse by Hamming distance and drawn with a rank
    bias.
  - Lewander et al. (CP 2026) use an elite set of up to three.

  Capacity one is the plain behaviour.
- **Keep candidate discovery separate from worker allocation.** For example,
  which LNS neighbourhoods exist is decided independently of how many workers
  run.

## 3. Evidence discipline

- An invalid experiment supplies no conclusion.
- A valid negative result limits the tested configuration. It does not rule
  out the mechanism.
- Keep a sound optional mechanism with a credible use case even when no small
  experiment shows a gain. Making it a default is a separate, held-out
  decision.
- Saved-start improvement is evidence about a component, not a portfolio gain.
- Hold the allocator fixed within a comparison and report RSS alongside time.

## 4. What campion does not adopt

- Gecode's asset taxonomy of seven orthogonal enums, its LNS descriptor
  volume and its plan modes. PBQP needs only the authority rule above and a
  worker list.
- FDS, softened or non-failing models, and MiniZinc-specific grouping. These
  answer constraint-programming problems that PBQP does not have.
- The term "current solution". Campion keeps "incumbent", the usual term in
  branch and bound and PBQP, with the versioned semantics above.
