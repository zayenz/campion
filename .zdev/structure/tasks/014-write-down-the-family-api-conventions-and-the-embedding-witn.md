+++
schema_version = 1
id = "structure-014"
key = "api-conventions"
area = "structure"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Write down the family API conventions and the embedding witnesses

## Outcome

`docs/architecture.md` has a section of API conventions for family crates, and its embedding section says which witness each embeddable workspace returns.

## Context

Eight families were written by parallel agents without a written convention, and the review found the same choices made differently. The dominant practice, which the section should record as the rule for new code: a free `solve(&instance, ...)` entry point, or a descriptive verb where one family has several problems; an `XWorkspace` with the same verb when the algorithm is embeddable; polynomial algorithms return a family outcome enum that carries its certificates and takes no `Limits`; search and heuristic solvers take `Limits` and return core's `Report`; checks are `model.check_<certificate>()` methods beside the `SolutionChecker` impl; settings are a struct named `Options`; the feature set is `formats` (default), `runner`, `generators` and `proof`, each declared only when it gates code; a solver id is `<family>.<algorithm>`. Known deviations to list, not fix: `Config` in pbqp, free `check` functions in project-scheduling, id prefixes `stable.` and `project.`, `flow::bipartite::Outcome` shadowing core's name, `closure.rs` fixed to `i64`. Two points are unsettled and are recorded as open, not decided: what `Limits::nodes` counts in a heuristic (the scheduling brief settles that one iteration is one node; "Parallelism" and the solver notes in the clustering brief settle that `Limits.nodes` is not reinterpreted as iterations, and `campion-clustering/src/lloyd.rs` uses `Options::max_iterations`), and cancellation, which the architecture lists in core although `campion-core/src/solve.rs` has only `time` and `nodes`. For embedding, the architecture's list has four bullets and none on witnesses, although lazy-clause-generation hosts need one per inference; the workspaces are in `campion-graph` (matching, assignment, Dinic, SCC, triangles, truss), `campion-path-search` (Dijkstra, contraction-hierarchy query) and `campion-flow` (SSP). Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Boundaries

- Documentation only: rename or change no code.
- Record the dominant practice; where the code is evenly split, state both and mark the point open instead of deciding.

## Done when

- [x] The architecture has a "Family API conventions" section stating each rule above, with the known deviations listed by path.
- [x] The section records both settled positions on `Limits::nodes` in heuristics, with their briefs, as an open point for the user.
- [x] The core section says cancellation is not built yet, without stating when it arrives.
- [x] The embedding section has a witness bullet and a table of each existing workspace with its infeasibility or optimality witness, with gaps marked.

## Validation

- Run `git diff --check`.

## Result

docs/architecture.md now has a Family API conventions section with rules, known deviations by path and open points (Limits::nodes in heuristics, cancellation), the core section notes cancellation is not built yet, and the embedding section has a witness bullet and a table of all 20 workspaces with their witnesses and gaps.

Validation:

- git diff --check passes
- Independent verification pass at snapshot W44678929cfb9f50f
