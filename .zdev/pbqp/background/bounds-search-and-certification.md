# Bounds, search and certification

Read this when you design the exact solver (S2, S3, S5), the state
restoration abstraction or proof logging (S6).

Provenance: *(KB)* marks the local cpkb corpus at
`/Users/zayenz/lab/knowledge/cpkb`. *(doc)* marks toulbar2's documentation
and *(paper)* the cited publication. *Inference* marks our own reasoning, which
no source states.

## PBQP is a pairwise weighted CSP

PBQP is a cost function network, or weighted CSP, whose cost functions have
arity at most 2. It is also MAP inference in a pairwise MRF with energies
−log p. This means WCSP lower bounds, search methods and benchmarks carry
over unchanged.

The PBQP reductions are cases of variable elimination:

- RI eliminates a degree-1 variable.
- RII eliminates a degree-2 variable, which creates or updates a binary
  function.
- RM eliminates a functional variable.

toulbar2 eliminates variables up to a given degree during search (`-e`) and
also eliminates functional variables (`-f`) *(doc: toulbar2 user
documentation)*.

## Soft arc consistency in toulbar2

- toulbar2 provides the hierarchy NC, AC*, DAC, FDAC and EDAC (`-k`,
  default EDAC), plus VAC (`-A`), restricted dead-end elimination (`-dee`,
  default on), TRW-S preprocessing, and HBFS and BTD-HBFS search *(doc)*.
- All of these are equivalence-preserving transformations (EPTs). They move
  cost between functions, so the problem's cost of every assignment is
  unchanged. The constant term c₀ is a lower bound. *Inference:* this is why
  Campion's per-edge Δ representation supports them without copying
  matrices.
- OSAC is the optimum of the local-polytope LP and is strictly stronger than
  VAC. VAC is much cheaper and solves submodular problems (Cooper et al., AIJ
  2010, <https://miat.inrae.fr/degivry/Cooper10a.pdf>) *(paper)*. TRW-S and
  MPLP approximate the same LP bound.
- Dlask, Werner & de Givry, CP 2021, introduced super-reparametrisation
  bounds. With the AC propagator these reduce to VAC, and SAC-based bounds
  were better on many instance groups
  (<https://doi.org/10.4230/LIPIcs.CP.2021.23>) *(KB:
  `2021-dlask-bounds-on-weighted-csps-using-constraint-propaga`)*.
- De Givry, Prestwich & O'Sullivan, CP 2013, adapted dead-end elimination
  from protein design to WCSP *(KB:
  `2013-givry-dead-end-elimination-for-weighted-csp`)*.
- Allouche et al. 2015 introduced HBFS, a hybrid of best-first and
  depth-first search. Its open nodes are stored as decision paths and
  restored by recomputation (*inference* from toulbar2's design, to be
  checked against the paper).

## What works on pairwise benchmarks

From Hurley et al., *Constraints* 2016
(<https://miat.inrae.fr/degivry/Hurley16b.pdf>) *(paper)*:

- toulbar2 (VAC + DEE + HBFS) clearly dominates on CELAR, ProteinDesign and
  Pedigree, and solved all 715 SceneDecomp instances at about 0.07 s each.
- CPLEX with the local-polytope (tuple) encoding is competitive when
  n·d ≲ 20k.
- Kappes et al. (OpenGM2, <https://arxiv.org/abs/1404.0533>) found LP and
  combinatorial hybrids such as CombiLP strong on second-order models
  *(paper)*.

## State restoration

The user's direction is to lean towards trailing without deciding yet, and
to apply Gecode's experience. The relevant KB sources are:

- Schulte, "Comparing Trailing and Copying for Constraint Programming" (ICLP
  1999) *(KB: `1999-schulte-comparing-trailing-and-copying-for-constraint-pr`)*.
- Reischuk, Schulte, Stuckey & Tack, "Maintaining State in Propagation
  Solvers" (CP 2009) *(KB: `2009-reischuk-maintaining-state-in-propagation-solvers`)*.
- Schulte, "Programming Constraint Services" (2000), which covers
  recomputation and parallel search *(KB:
  `2000-schulte-programming-constraint-services`)*.

The PBQP-specific factors are as follows.

- **Small state.** Matrices are interned and immutable, so the mutable state
  is the Δ vectors, unary costs, degrees and adjacency, and c₀. That favours
  copying more than in a typical CP solver.
- **Structural change.** On-the-fly RI and RII change the graph's structure,
  and the trail has to record that.
- **Path-based work.** HBFS and work stealing both need a node to be
  restorable from its decision path, which is recomputation.

Copying, trailing and hybrid variants must all be implementable behind the
state abstraction, so the choice can be made by measurement.

## Certification and proof logging

- We found no VeriPB certification for WCSP, cost function networks or
  toulbar2. The search was not exhaustive, so treat this absence as
  **unverified**. The PB25 competition has certified tracks, but we found no
  certified toulbar2 entry.
- The closest analogue is Demirović, McCreesh, McIlree, Nordström, Oertel &
  Sidorov, CP 2024, which certifies dynamic programming and decision diagrams
  through pseudo-Boolean reasoning about states and transitions *(KB:
  `2024-demirovi-pseudo-boolean-reasoning-about-states-and-transi`)*.
- Other related certified work covers MaxSAT
  (`2024-berg-certifying-without-loss-of-generality-reasoning`, *KB*) and
  optimal planning with lower-bound certificates (ICAPS 2025,
  <https://arxiv.org/abs/2504.18443>).
- *Inference:* a final reparametrisation is an LP-dual certificate, so a
  set of Δ vectors with every reparametrised cost non-negative proves c₀ as
  a lower bound in polynomial time. Elimination (RI, RII, RM) is dynamic
  programming. Certified PBQP solving therefore looks like an open research
  contribution.
