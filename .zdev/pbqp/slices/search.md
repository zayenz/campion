+++
schema_version = 1
key = "search"
area = "pbqp"
title = "S5b: further bounds and search"
+++
# S5b: further bounds and search

## Objective

Close more of the gap with restricted DEE, VACε at the root and to a depth limit, VAC-based branching and RASPS upper bounds and the LAP clique bound with its proof, and settle the flat register-allocation follow-ups of pbqp-045: symmetry among interchangeable options and a stronger bound on the colouring core. The study (pbqp-089) ranks the default, LAP, RII at the root, RII throughout and VAC to depth 2 on the three equally weighted tracks; decomposition during search and register symmetry during DFS are optional experiments, and CABS/DP is not built (brief D14, decided 2026-12-12 after the external review).

## Boundaries

- Starts when S4 is complete; S5b is complete when s5b-promote is, and S7 waits for it (D14 order).
- An investigation's completion never counts as its implementation; an accepted follow-up becomes a blocker of s5b-study only if it produces a contender the study must rank. Optional experiments do not block it.
- Each new propagator or strategy carries its proof step, or proof mode refuses it explicitly (D9).
- Cost moves stay EPTs on the shared Δ state (D16); a bound outside that state needs a recorded brief decision first.
- Earlier configuration ids keep their meaning; a new default is a new id.
