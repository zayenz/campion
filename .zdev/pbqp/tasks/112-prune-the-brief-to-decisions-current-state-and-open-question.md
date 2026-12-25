+++
schema_version = 1
id = "pbqp-112"
key = "brief-restructure"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "low"
blocked_by = []
+++
# Prune the brief to decisions, current state and open questions

## Outcome

`brief.md` holds the binding decisions, a table of what each stage has built, measured and made default, links to the measurements in `background/`, and only the questions that are still open.

## Context

The brief is about 1,450 lines and is loaded for every task. Stale parts found by the review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`): the D14 table marks S6 "first step done" although the RII, RM, HBFS and restart proofs have landed, and S3 has no progress marker; "Open questions" begins with questions the brief itself calls settled; the Diplomat closure detail belongs to the structure area; the Objective names benchmark families that are not what the manifests measure.

The extension decision is settled (decided 2026-12-12 after the external review, now in D5, D6 and D13): the public extension surface is the concrete `exact::Config` with its named ids and text form, assumptions, warm starts, limits, the typed `Observer` (`crates/campion-pbqp/src/exact.rs`, around lines 1755–1850, the only public trait there) and the portfolio interface. There are no user propagation kernels or foreign branchers. Text elsewhere in the brief that still describes plug-in traits, a `dyn` adapter or custom branchers as built (for example the S2 row of the D14 table, "plug-in traits (D5, D6)", and D17's "variable-ordering plug-ins") must follow that decision. `Config` is PBQP's established name for named preset configurations (pbqp-139).

Move measurement narratives and the history of finished stages into `background/`, and link them from the decision they support. Keep every decision that still binds, with its number, because tasks cite D-numbers.

## Boundaries

- Change no decision. Where the brief and the code disagree, state what the code does and list the point for the user.

## Done when

- [x] Every D-number cited by an open task still resolves to a heading in the brief.
- [x] The stage table states, per stage, what is built, measured and default, checked against `algorithms.toml` and the task index.
- [x] No text in the brief describes a plug-in trait, `dyn` adapter or custom brancher as built; it matches the public surface of `exact.rs`.
- [x] "Open questions" contains no question that the brief or a done task answers.
- [x] Moved text is in an indexed background file, linked from the decision it supports, not deleted.

## Validation

- Run `zdev check pbqp --format json`.
- Run `git diff --check`.

## Result

brief.md is down from 1,545 to about 1,120 lines and states what is decided, built and open. The plan's history and the settled questions moved to background/plan-history.md and background/settled-questions.md, linked from the decisions they support. Statements were checked against the code, algorithms.toml and the task index; three points where the brief and the code disagree (a bare upper bound as solve input, epsilon as a parameter, the restoration rerun after VAC) are marked as open for the user.

Validation:

- git diff --check
- zdev check pbqp --format json
- independent review: PASS after one correction round
