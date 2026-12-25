# 0012. Generic costs, exact integers first

## Status

Accepted, 2026-11-04.

## Context

VeriPB proofs need exact integer coefficients, while some users, such as
register allocators and MRF inference, have floating-point costs
([campion-core](../architecture.md#campion-core)).

## Decision

Core defines a `Cost` trait: ordered, additive, with an explicit infinity and
defined overflow behaviour. It is implemented for exact integers (`i64`, and
later `i128` or arbitrary precision) and `f64`. Families are generic over
`Cost`. Exact integers are the primary choice. The bindings expose fixed
instantiations, such as `i64` and `f64`. A fixed-width lexicographic cost,
`Lex<K>` of `K` `i64` components, later joined them as an exact cost, for
PBQP objectives whose priorities no weight may trade off. Its proofs fold it
into exact integers.

`Lex<K>` saturates only its leading component. A trailing component that leaves
`i64` panics rather than clamps, since a clamped component would make the sum
wrong without a trace. An algorithm whose correctness rests on a bound on the
magnitudes of scalar costs therefore accepts only costs whose `components()` is
`None`, or bounds each component itself and reports a trailing component that
would leave its range as a typed failure of the solve.

### Amendment, 2026-12-25

`Cost` first required `Copy`. It now requires `Clone`, so that a
lexicographic cost whose width is chosen at run time can keep its components
on the heap. The `Cost` documentation fixes how such costs behave: `ZERO` and
`INFINITY` have no width, building an instance with mixed widths is a typed
error, and two widths that meet later panic. Working state is updated in
place, so a solver's moves, trail and incumbent allocate no cost storage once
warm. Code written for small scalar costs states `Copy` as an extra bound.

## Consequences

Both exact and floating-point users are served, but family code is generic, and
proofs are available only with exact costs. Each family that accepts `Lex<K>`
owns the range of its trailing components.

## Alternatives considered

Exact integers only, and numeric types chosen per family.
