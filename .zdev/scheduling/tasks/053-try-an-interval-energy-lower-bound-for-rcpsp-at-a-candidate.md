+++
schema_version = 1
id = "scheduling-053"
key = "interval-energy"
area = "scheduling"
status = "done"
complexity = "advanced"
afk = true
priority = "low"
blocked_by = ["scheduling-051"]
+++
# Try an interval-energy lower bound for RCPSP at a candidate horizon

## Outcome

An experiment shows whether an interval-energy test at a candidate horizon raises the RCPSP lower bound above max(LB0, LB1) on the PSPLIB sets, and the bound is kept in `lower_bounds`, with a replayable witness, only if it closes meaningful gaps.

## Context

LB0 and LB1 (`crates/campion-project-scheduling/src/lower_bounds.rs`) leave many j60 and j120 gaps open (`docs/algorithms/project-forward-backward.md:199-202`). The test: for a candidate horizon H, compute earliest starts est and latest finishes lct from the precedence relaxation (CPM with deadline H). In a window [a, b), each activity of duration p must process at least max(0, p - max(0, a - est) - max(0, lct - b)) inside it. Weight that by the activity's demand on a resource; a sum above capacity × (b - a) proves that no schedule finishes by H, so H + 1 is a lower bound. Raise H from max(LB0, LB1) while some window rejects it. Store the resource, the window and the contributing activities with their amounts, so that a checker can replay the rejection from the project alone. Start with a few windows on bottleneck resources: a scan over all endpoint pairs with per-activity recomputation is cubic. This is the energetic reasoning the brief lists as later work; the full bound waits on this result.

## Boundaries

- Keep it a bound: do not adjust start times or add propagation, which is vallmo's.
- If the bound closes no meaningful gap, record the measurement on the lower-bounds page and the task Result, and remove the code.

## Done when

- [x] On small generated projects the bound never exceeds the oracle's optimum.
- [x] Each rejection carries a witness that a checker written independently of the bound replays from the project alone, and the checker rejects a tampered witness.
- [x] The task Result and the lower-bounds page report on j30, j60 and j120 how many instances' bounds rose, by how much, and what the bound costs in time, and state whether the code was kept.

## Validation

- Run `just rust`.

## Result

lower_bounds::interval_energy bounds a project's makespan by the energy its activities need inside a window, and returns a witness that Project::check_energy_witness replays. The experiment kept it: it rises above max(LB0, LB1) on 433 of 1,080 j60 and j120 instances and closes 24.9% of the summed gap to the reference values, at 5.5 times the time of forward-backward improvement on j120. No heuristic, command or binding uses it yet.

Validation:

- just rust passed before the rebase; on the current main, workspace clippy, docs and the crate's 169 tests passed
- Independent verifier: PASS; its own implementation gave the same value and witness on 6,000 random projects and all 1,560 PSPLIB instances
