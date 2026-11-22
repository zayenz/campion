+++
schema_version = 1
id = "pbqp-075"
key = "beam-rn"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
slice = "primal"
blocked_by = ["pbqp-069"]
+++
# Add beam RN

## Outcome

The heuristic can run a beam of W early-decision RN runs, keeping the W best children per RN step by a documented ranking key, where width 1 gives exactly `pbqp.rn_early_llvm`'s solutions, as benchmark configuration `pbqp.rn_beam`.

## Context

D10 and D17 (Beam and best-first search) in `brief.md` put beam RN in S4. Early-decision RN is in `crates/campion-pbqp/src/heuristic.rs`: it applies R0, RE, RI, RII and RM until none applies, lets the selection rule (`heuristic/selection.rs`) pick a node on the reduced graph, and `early_choice` picks the option a minimising s(a) = c̃(a) + Σ_b min_o (C̃(a, o) + c̃_b(o)) over the node's live edges, the first such option on ties; the node is folded into its neighbours and the graph reduced again. Beam RN keeps that loop per beam entry: each entry reduces, selects its own node by the same rule, and expands every live option. Rank a child by g + s(a), where g is the sum of c̃(aₜ) at the time of each earlier RN decision of that entry, with ties by the parent's rank and then option index. Since g is common to one entry's children, width 1 picks what `early_choice` picks. The key is a heuristic estimate, not a bound: do not use `SearchState::child_bound`, which is the total bound c₀ + c̃(a) (search.rs:560–568), and do not add `prefix_cost` to it. A layer is one RN step, entries finish by backpropagation, and the cheapest checked solution is reported. Each entry needs its own working graph, by cloning or by replaying its decisions from the reduced root; the documentation states which. Beam RN differs from CABS (search slice): it applies reductions, lets each entry choose its node, merges no states and proves nothing, while CABS assigns along a fixed order without reductions and drops dominated states by boundary keys. Read the [primal slice](../slices/primal.md).

## Boundaries

- Width 1 reproduces `pbqp.rn_early_llvm`'s assignments and costs exactly.
- Heuristic only: dropping a candidate because the beam is full proves nothing, and the status is `Feasible`, `Unknown` or, when the reductions alone solve the instance, what early RN reports.

## Done when

- [x] `pbqp.rn_beam` runs with a documented width, ranking key and node-selection policy.
- [x] A property test on generated i64 and dyadic f64 instances shows width 1 returns the same assignment and cost as `pbqp.rn_early_llvm`, and the fixtures of `crates/campion-pbqp/tests/heuristic_results.rs` agree.
- [x] Every reported solution passes the checker, and manifests run it on the gap, mid-sized and compiler manifests with the task result comparing cost and time against the RN configurations for several widths.

## Validation

- Run `just check`.
- Run `just bench` on the new manifests from a clean checkout, on the M1 Max with one run at a time.

## Result

Added pbqp.rn_beam, a beam of early-decision RN runs keyed g + s(a) with cloned per-entry working graphs; width 1 reproduces pbqp.rn_early_llvm exactly, including f64 keys that round together. Measured under load, width 16 lowers early RN's mean primal gap from 0.206 to 0.130 (gap) and 0.0897 to 0.0638 (compiler); late-decision rn_llvm still wins on the compiler track.

Validation:

- just check passed; heuristic property tests, width-1 regression, heuristic_results fixtures (48 Beam lines), clippy, registry test pass; checker accepted 379 solutions; width-16 rerun identical; codex re-verifier PASS after a tie-order fix; zdev check ok; git diff --check clean.
