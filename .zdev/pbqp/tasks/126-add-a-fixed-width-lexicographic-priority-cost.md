+++
schema_version = 1
id = "pbqp-126"
key = "lexicographic-costs"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
blocked_by = ["pbqp-124"]
+++
# Add a fixed-width lexicographic priority cost

## Outcome

PBQP accepts native lexicographic costs: a fixed-width `Lex<K>` of i64 components compared in priority order, with ∞. The exact solvers, heuristics, checker, run records, CLI and bench support it, and a documented file format carries it. Multi-priority problems such as compiler layout selection solve without folding their priorities into one number. Proof mode refuses it until the lexicographic-proofs task.

## Context

Brief D2 records the user's decisions of 2026-11-22. The cost type and its storage are generic, and `Lex<K>` is the fixed-width `Copy` form. Library code chooses any K. The CLI and bench ship a few sizes (for example 2, 4 and 8) and pick the smallest that holds an instance's priorities, padding the missing trailing components with zeros. A heap-allocated form follows in its own task. crates/campion-bench/src/known.rs stores known costs as i64 mantissas and needs a vector form. The layout generator (see the layout-generator task) supplies the priority vectors, and i128 solves of its full encoding are the reference.

Bounded components need their own range rule. The instance builder's `checked_offset` reasons about lexicographic minima and maxima with scalar saturation. It does not bound every trailing component, and a trailing component can overflow during normalisation or a cost move even when the first does not. Negative trailing components are legal. `ExactCost::to_f64`, used by DFS's relative bound-improvement rule, needs a definition for vectors or a documented replacement. `HalvableCost` is not needed.

None of the formats carries vectors: .pbqp, .wcsp and .cfn hold one number per entry. Design a format, for example a `cost lex K` header in the .pbqp text format, and document it with the other formats. The Loom native JSON Lines is one real example of the shape: a header with cost fields and a priority order, variable records with unary vectors, and matrix records with row-major vectors. Reading it directly is not required.

## Boundaries

- i64 and i128 keep their behaviour and speed.
- `Cost` keeps its `Copy` requirement in this task.
- The bindings are not extended.

## Done when

- [ ] `Lex<K>` implements what the exact, heuristic, checker, format and runner paths need. Its docs state the order, ∞, the per-component range rule, which covers normalisation and intermediate cost moves, and how DFS's relative bound-improvement rule treats it.
- [ ] Property tests on generated layout instances show lexicographic solves agree with i128 solves of the full folded encoding, with the same status and the same optimal priority vector. They cover both priority orders the layout generator offers, ties, negative trailing components, and a typed error for overflow in a trailing component.
- [ ] The format is documented, its reader and writer round-trip, and the CLI pads to the smallest shipped K. `campion pbqp convert` refuses to write lexicographic costs into a scalar format unless folding is requested.
- [ ] Proof mode with lexicographic costs returns a typed refusal before writing any file.
- [ ] The layout generator emits the lexicographic encoding, benchmarks/pbqp-layout.toml gains those entries, and the task result compares lexicographic and i128 solve times on them.

## Validation

- Run `just check`.
- Run `just bench` on the new pbqp-layout entries from a clean checkout, one run at a time, as the brief's load rule allows.
