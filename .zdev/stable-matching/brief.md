# Stable matching

This brief records the plan agreed with the user on 2026-11-11. The roadmap is
in [roadmap.md](../_notes/roadmap-2026-11.md). The graph brief had excluded
stable matching as "not a graph or `Cost` problem". That reason argues for a
family of its own, not for leaving it out. This brief is the authoritative
synthesis for the area.

## Objective

Add `campion-stable-matching`, a family crate for matching under preferences.

Observable success:

- From Rust, a caller gets a stable matching for stable marriage and
  hospitals/residents from Gale-Shapley, optimal for the proposing side.
- Irving's algorithm gives a stable matching for stable roommates, or reports
  that none exists.
- Egalitarian and minimum-weight stable matchings come from the rotation poset,
  solved as a minimum-weight closed set through a `campion-graph` min cut.
- Every result passes a blocking-pair checker and agrees with an enumeration
  oracle on small instances. Each solver is a preview algorithm with a command,
  a manifest, a documentation page and Python and C++ bindings.

## Boundaries and non-goals

- Strict, possibly incomplete preference lists.
- NP-hard variants are out of scope: ties with incomplete lists (SMTI),
  hospitals/residents with couples, and the maximum stable matching with ties.
- No preference-learning or market-design features.

## Terms and settled decisions

- **Model.** Agents with dense ids and ranked preference lists.
  - Two-sided instances have a proposer side and a receiver side, and receivers
    have capacities for hospitals/residents.
  - One-sided instances (roommates) have a single agent set.
  - The builder rejects asymmetric acceptability: if a lists b, b must list a.
  - With incomplete lists a stable matching may leave agents unmatched. Being
    unmatched ranks below every acceptable partner.
- **Optimal stable matchings** cover stable marriage only, with incomplete
  lists. Capacities above one are refused there; optimal hospitals/residents
  matchings are out of scope (decided 2026-11-11).
- **Format.** There is no standard file format, so Campion defines a small text
  format with an Iris spec in `crates/campion-stable-matching/formats/` and a
  hand-written writer.
- **Certificates.**
  - Stability: no blocking pair, checked in O(total list length).
  - Optimality of an egalitarian or minimum-weight matching: a min cut on the
    rotation-poset network, checked by the existing cut checker.
  - Non-existence for roommates: an enumeration oracle on small instances.
    A certificate via Tan's stable partitions is *Unverified*, and the task
    decides whether to provide one.
- **Recorded cost.**
  - Gale-Shapley and roommates: the number of matched agents.
  - Optimal stable matchings: the egalitarian cost (sum of ranks) or the weight.
- **Solver ids.** `stable.gale_shapley`, `stable.roommates`, `stable.optimal`
  and `stable.brute_force` (oracle).
- **Conventions.** The graph brief's "Settled decisions" apply where they
  concern a family: maturity straight to preview, one manifest per solver, the
  command line and licences.
- **Publishing.** The crate stays `publish = false` until its first algorithm
  reaches preview.
- **Finished for now** (decided 2026-12-12 after the external review). The
  family needs evidence, not new solvers: one benchmark over several
  preference cultures measures rotations, precedence arcs, solving and replay
  separately. Roommates rotation processing is optimised only if that
  measurement shows it material. SMTI and couples stay out of scope, and the
  rotation network keeps its own closure code unless `campion-graph`'s closure
  can return the same evidence.

## Open questions

None at creation.

## Testing

Broader regression coverage:

- the blocking-pair checker tested against unstable matchings;
- every solver against the enumeration oracle on small generated instances;
- proposer-optimality checked against the oracle's best stable matching for
  the proposing side;
- Tier 2 cross-checks against the R package matchingR where practical.

## Validation

Run `just rust` for changes confined to Rust, and `just check` for changes that
reach the bindings. For records, run `git diff --check` and
`zdev check --format json`.

## Sources

- Gale and Shapley 1962.
- Irving 1985: stable roommates.
- Irving, Leather and Gusfield 1987: optimal stable marriage through the
  rotation poset. The O(n⁴) bound is *Unverified*.
- cpkb `2017-siala-rotation-based-formulation-for-stable-matching`: rotation
  encodings and perturbed Irving-Leather instances.
- cpkb `2024-boehmer-a-map-of-diverse-synthetic-stable-matching-insta`: 460
  synthetic roommates instances over ten cultures.
- matchingR,
  https://search.r-project.org/CRAN/refmans/matchingR/html/roommate.html
