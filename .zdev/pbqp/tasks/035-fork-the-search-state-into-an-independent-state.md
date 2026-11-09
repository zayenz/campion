+++
schema_version = 1
id = "pbqp-035"
key = "complete-fork"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
priority = "high"
slice = "exact"
blocked_by = ["pbqp-025"]
+++
# Fork the search state into an independent state

## Outcome

`SearchState::fork` returns a complete, independent state without history, with its own engine and explicitly rebound session services, and its cost is measured.

## Context

D17 (settled 2026-11-09) makes the complete fork the snapshot primitive for frontier search and stealing. Read D17 in `.zdev/pbqp/brief.md` and §5.4 of [state restoration](../background/state-restoration.md), which lists what a fork must own, keep, share and rebind. Today `WorkingGraph` derives `Clone` over its trail and observer (`crates/campion-pbqp/src/working.rs`, around lines 268–306), and `Engine` owns queues and a fixpoint mark (`propagation.rs`, around lines 147–171), so copying the graph is not a fork. Matrices created by RII and RM live in a per-worker arena released on undo (D4); a fork shares immutable matrices through `Arc` and owns its own handle list and offsets. The DFS-only compact copy in the throwaway prototype on branch `t3/28f6ca25` shares frozen data within one worker and is not a fork. The flat-storage task records a layout-only graph-copy baseline; this task measures the complete operation.

## Boundaries

- No copy-on-write pages, persistent arenas or snapshot cache; the snapshot cache comes with the first frontier consumer.
- The derived `Clone` must not serve as the snapshot primitive.

## Done when

- [ ] A fork is unaffected by later changes, undo or drop of its parent and by changes to sibling forks, including created edges, RII/RM matrices, frozen reconstruction data and disconnected-edge Δ, checked by reconstructing and independently checking assignments after parent undo or drop and sibling mutation. From the same state it propagates to the same result as its parent.
- [ ] A fork has no inherited undo history or pending changes, owns independent engine queues and residue arrays, and explicitly rebinds the observer and worker and session services; a focused observer test distinguishes parent and fork events and shows the parent's observer and history were not cloned.
- [ ] Supported i64 certificates extract equivalently after fork and after undo and pass the independent check; states with created edges still return `None`.
- [ ] Fork refuses a partial state, and checkpoints of the parent are not valid on the fork.
- [ ] Release-build latency of the complete fork, including engine setup, residue copying and service rebinding, is recorded in the task result on the uniform n = 1000, d = 16 and regalloc cases used by the flat-storage task, with generator parameters, seed, sampled state, propagation configuration, cutoff, repetitions and spread.

## Validation

- Run `just check`.
- Run `just msrv`.
