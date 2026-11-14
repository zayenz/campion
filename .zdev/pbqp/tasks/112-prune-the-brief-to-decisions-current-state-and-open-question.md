+++
schema_version = 1
id = "pbqp-112"
key = "brief-restructure"
area = "pbqp"
status = "open"
complexity = "standard"
afk = true
priority = "low"
blocked_by = []
+++
# Prune the brief to decisions, current state and open questions

## Outcome

`brief.md` holds the binding decisions, a table of what each stage has built, measured and made default, and only the questions that are still open.

## Context

The brief is about 1,100 lines and is loaded for every task. Stale parts found by the review: the D14 table marks S6 "first step done" although the RII, RM, HBFS and restart proofs have landed, and S3 has no progress marker; D5, D6 and D13 describe plug-in traits, a dyn adapter and Python custom branchers as built where only `&mut dyn Observer` exists; "Open questions" begins with questions the brief itself calls settled; the Diplomat closure detail belongs to the structure area; the Objective names benchmark families that are not what the manifests measure. Move measurement narratives and the history of finished stages into `background/`, and keep every decision that still binds, with its number, because tasks cite D-numbers. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Boundaries

- Change no decision. Where the brief and the code disagree, state what the code does and list the point for the user.

## Done when

- [ ] Every D-number cited by an open task still resolves to a heading in the brief.
- [ ] The stage table states, per stage, what is built, measured and default, checked against `algorithms.toml` and the task index.
- [ ] "Open questions" contains no question that the brief or a done task answers.
- [ ] Moved text is in an indexed background file, not deleted.

## Validation

- Run `zdev check pbqp --format json`.
- Run `git diff --check`.
