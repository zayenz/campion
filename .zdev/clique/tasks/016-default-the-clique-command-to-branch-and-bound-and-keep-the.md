+++
schema_version = 1
id = "clique-016"
key = "default-bnb-challenge-set"
area = "clique"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = []
+++
# Default the clique command to branch and bound and keep the hard cases in a challenge set

## Outcome

`campion clique solve` runs preview branch and bound unless `--algorithm brute-force` is given, and challenge manifests keep the maximum-clique and vertex-cover instances the solvers do not finish, reporting status, best incumbent, certified bound and nodes for each.

## Context

`crates/campion-cli/src/clique.rs` (lines 41–46) defaults `--algorithm` to `CliqueAlgorithm::BruteForce`, the experimental oracle that takes graphs of at most 32 nodes, so the plain command fails on any real instance. Brute force stays available by name.

`docs/algorithms/clique-max-clique.md` (around lines 236–240) says the manifest leaves out `MANN_a27`, `p_hat300-3`, `san200_0.9_1`, `san200_0.9_2` and `san200_0.9_3`, where the solver stopped at the limit below the optimum. Without them, no benchmark can show stronger pruning. Put them in a separate maximum-clique challenge manifest with their known clique numbers and a time limit, so that the existing manifest stays a set the solver finishes.

For vertex cover, `benchmarks/clique-min-vertex-cover.toml` already holds `vc-exact_017` and `vc-exact_019`, which stop `Feasible` at the optimal size after 6,639,517 and 11,570,032 nodes in 60 s (`docs/algorithms/clique-min-vertex-cover.md`, around lines 173–174); it leaves out `vc-exact_009`, whose optimum is unknown. `clique-012` measured the later, renumbered 100-instance PACE 2019 set and found `vc-exact_175` still has a 4,000-node kernel component, above `MAX_COMPONENT_NODES = 2048`; `vertex_cover::solve` returns `ComponentTooLarge`, which the runner reports as a failed solve. A vertex-cover challenge manifest holds 017, 019 and 009 (with no known value), and 175 if a pinned, fetchable copy exists (the runner does not open archives; PACE publishes under CC BY 4.0). Otherwise the documentation page records 175's capacity refusal from a local run. Instance files stay out of git.

## Boundaries

- A capacity refusal stays a refusal; it is never reported as infeasible.
- Do not change the solvers or the existing manifests' known values.

## Done when

- [x] `campion clique solve` without `--algorithm` runs branch and bound, the help says so, and a CLI test covers both the default and explicit brute force.
- [x] A maximum-clique challenge manifest holds the five instances above with their known clique numbers and a time limit.
- [x] A vertex-cover challenge manifest holds 009, 017 and 019, and 175 or a documented reason why it is recorded from a local run.
- [x] The clique documentation pages give, for each challenge instance, its status, best incumbent, certified bound and nodes from a release run, and note that old invocations relying on the brute-force default now need `--algorithm brute-force`.

## Validation

- `just rust`
- A release run of each challenge manifest with `just bench`.

## Result

campion clique solve defaults to branch and bound. Two challenge manifests keep the maximum-clique and vertex-cover instances the solvers do not finish, with vc-exact_175 recorded as a capacity refusal, and the clique pages record a release run of each.

Validation:

- just rust passed
- just bench on the maximum-clique challenge manifest exited 0 without contradictions
- just bench on the vertex-cover challenge manifest wrote three records, then exited 1 on the documented refusal of vc-exact_175
- Independent verifier passed with snapshot W3d3094161f2ac52e
