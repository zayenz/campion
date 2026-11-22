+++
schema_version = 1
id = "pbqp-120"
key = "shared-root-regions"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
slice = "parallel"
blocked_by = ["pbqp-064"]
+++
# Share closed root regions between portfolio workers

## Outcome

A multi-worker portfolio shares the root regions its DFS workers close: SearchState takes guarded restrictions through a queue that it imposes again after every undo and replay past them, DFS and Luby workers without dead-end elimination publish each closed region on their right spine to a per-solve board, and every worker adopts what others publish. The gain is measured on both tracks.

## Context

Open question 16 in brief.md (answered by pbqp-064) settles the mechanism, the guard handling and the producer, and records the measured effect; D12 sets the authority rules for shared items. The prototype is the local branch probe/pbqp-064 (commit 5870814), a reference only: it reads an environment variable, prints counts to stderr and keeps the board reader inside IncumbentView, none of which belongs in the tree. Start from SearchState in crates/campion-pbqp/src/search.rs and search/replay.rs (restriction queue, guard refusal, in-force counts on Root and Record), search/dfs.rs (spine frames, closures, adoption before each propagation, covered Assign branches, the Luby restart propagating the root under adopted restrictions) and exact/portfolio.rs (the board's lifetime is one portfolio::run). Scope in working/explanation.rs leaves cfg(test) and Reason/Explanation gain a Shared variant; the proof log's arm is unreachable because proof mode refuses more than one worker. pbqp-064 could not measure the 8-thread compiler instances that run 30 s or more (17, 24, 25, 27, 28): such a run lifts the one-minute load by about 9, so it met the old load rule only from a load near 1. The user relaxed the rule on 2026-11-22: record the load and compare in CPU time as well, as the brief's Evaluation section says.

## Boundaries

- Proof mode keeps refusing more than one worker; no proof-logged state ever adopts a restriction.
- Workers with dead-end elimination and HBFS dives publish nothing; every worker may adopt.
- Deterministic HBFS, parallel HBFS and DFS work stealing are untouched; their sharing is later work.
- The board stays free of PBQP types, like Incumbent.
- No new public statistics unless a test needs them.
- Sharing is on by default for multi-worker portfolios only if the rerun is a clean win on both tracks; otherwise it is a portfolio-level setting in the text form, chosen by the user.
- One-thread solves keep their node counts (CELAR6-SUB1 171171).

## Done when

- [ ] State tests cover: an undo past an adoption imposes the restriction again; replay imposes restrictions and skips one whose node is eliminated while still refusing a decision on it; a bound above a guard is refused; a fork keeps the restrictions.
- [ ] The exact-search oracle and stress portfolio tests pass with sharing at 2 and 4 threads, and a test shows that a worker adopts a peer's closed region.
- [ ] One-thread node counts are unchanged.
- [ ] The gap and compiler portfolio manifests at 4 and 8 threads are rerun with sharing under the load rule, their optima agree with toulbar2, and the figures are recorded in brief.md question 16.

## Validation

- Run just check.
- Run just bench on benchmarks/pbqp-{gap,compiler}-portfolio-{4,8}.toml from a clean checkout under the load rule.
- Run just crosscheck-toulbar2 on those manifests and confirm 0 MISMATCH.
