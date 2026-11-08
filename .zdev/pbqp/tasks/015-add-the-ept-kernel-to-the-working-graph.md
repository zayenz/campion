+++
schema_version = 1
id = "pbqp-015"
key = "ept-kernel"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
slice = "core"
blocked_by = ["pbqp-014"]
+++
# Add the EPT kernel to the working graph

## Outcome

The working graph carries Δ, the reparametrised unary costs and c₀, which change only through a small set of trailed kernel operations, each emitting a typed event.

## Context

Read D4, D16, D18 and D19 in `.zdev/pbqp/brief.md` and §1 and §3 of [propagation and bounds](../background/propagation-and-bounds.md). The kernel operations are: project an edge row onto a unary cost, extend a unary cost into an edge, project a unary minimum into c₀, remove an option with a reason (∞, decision or bound), and disconnect an edge. They are the only writers of costs and domains. A reparametrised entry is ∞ when the base ∞ mask says so, not when a subtraction saturates. Costs are i64 or f64 through `campion_core::Cost`, in the instance's normalised scale. Each operation emits a typed event to an observer that is a type parameter of the kernel, statically dispatched, with a zero-sized default (D19). The kernel can list the Δ changes made since a mark, which the certificate and proof work need (D9, D19), and carries a worker id for events (D12).

## Boundaries

- Do not add reductions, propagation or search.

## Done when

- [x] A property test applies random kernel operation sequences to generated i64 instances and checks that every complete assignment within the current domains keeps its normalised cost: c₀ plus reparametrised unary and edge costs equals the sum from the normalised tables.
- [x] The same property holds exactly on f64 instances whose costs are dyadic (`draw / 8.0`).
- [x] `undo_to(mark)` restores Δ, unary costs, c₀ and domains to their value at the mark, compared against a clone.
- [x] A test observer receives one typed event per kernel write, each removal carrying its reason, and the default observer is zero-sized (checked with `size_of`).
- [x] Listing Δ since a mark returns exactly the changes made after it.
- [x] Every event carries the worker id the kernel was created with.

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

WorkingGraph is now the EPT kernel. It keeps trailed Δ per edge endpoint, cached unary costs with a per-node projected amount, and c₀. Five kernel operations are the only mutators: project_edge, extend_edge, project_unary, remove_option and disconnect. Each records one trail entry holding the values it overwrote, so undo is exact, and emits one worker-tagged event to a statically dispatched observer; the default NoObserver is zero-sized. moves_since lists the cost moves made since a mark. Edge moves that would saturate Δ or a unary cost are rejected before any change, in every build. Exactness of reparametrised costs is guaranteed for i64; f64 results round.

Validation:

- just check
- just msrv
- zdev check pbqp --format json
- git diff --check
- independent verification and focused rechecks (codex gpt-6.1-sol)
