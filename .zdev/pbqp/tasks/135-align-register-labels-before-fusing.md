+++
schema_version = 1
id = "pbqp-135"
key = "fusion-label-alignment"
area = "pbqp"
status = "open"
complexity = "standard"
afk = true
priority = "low"
slice = "primal"
blocked_by = ["pbqp-134"]
+++
# Align register labels before fusing

Parked: no measurement yet shows that label mismatch, rather than pool diversity or the node cap, is what limits fusion (external review, 2026-12-12). Reconsider when pbqp-134 has landed the production register-class finder and a measurement with it on the compiler track, such as how many failed fusions have inputs that differ only by same-class relabelling, shows that label mismatch limits fusion.

## Outcome

Before each fusion, `pbqp.fusion` renames the second input's registers within each register class of the instance to agree with the first input as far as possible, at the same cost, and the task result measures whether this raises the share of fusions that improve on both inputs and lowers the compiler primal integral.

## Context

pbqp-098 measured fusion on the compiler track (.zdev/pbqp/background/primal-and-proofs.md, section 'Measured fusion against LNS and tabu search (pbqp-098)'). Per instance, 83-100% of the nodes where two pool solutions disagree carry two registers of the same class. The inputs disagree on 49-88% of the movable nodes, and fusions settle at the root in 1.2 nodes on average with only 1.6% improving on both inputs. A class (pbqp-085: fragments of options joined by one-to-one infinite entries, over the same nodes, whose swaps are exact automorphisms) admits any permutation of its fragments at the same cost, so a renamed input is an equally good solution. Choose, per class, the permutation sigma of fragments that maximises the number of nodes where sigma(b) agrees with a: an assignment problem whose weight for fragment pair (f, g) counts the nodes where b uses f and a uses g. Apply sigma to b, keep it in the pool order by D18, and fuse a with sigma(b). pbqp-134 (register symmetry during DFS) owns the production class finder, starting from pbqp-085's scratch prototype (target/pbqp-085/symmetry.patch in the pbqp-085 checkout); this task reuses that finder rather than writing its own. Measure with the pbqp-098 counters and manifests.

## Boundaries

- Change only how fusion prepares its inputs; keep the pool, pair draws, node cap, solution-only result and determinism (D18) of pbqp-098.
- Use only exact automorphisms, so a renamed input keeps its cost and passes the checker.
- Symmetry breaking inside exact search stays with pbqp-134.

## Done when

- [ ] Fusion renames the second input within register classes to maximise agreement with the first before each fusion, and a focused test shows that the renamed input has the same cost, passes the checker and agrees with the first input on at least as many nodes.
- [ ] Repeated seeded runs under a node budget stay identical, and a fusion still never returns a solution worse than the better of its inputs.
- [ ] The task result reports, on the compiler track, the share of fusions that improve on both inputs and the share of disagreements that are same-class label differences, before and after alignment, and the primal integral and time to best-known on the gap, mid and compiler manifests against pbqp-098's figures.

## Validation

- Run `just check`.
- Run `just bench` with `--solver` and the fusion configuration on the gap, mid and compiler manifests from a clean checkout, one run at a time, recording the one-minute load.
