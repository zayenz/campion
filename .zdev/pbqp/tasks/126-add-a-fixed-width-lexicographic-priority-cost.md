+++
schema_version = 1
id = "pbqp-126"
key = "lexicographic-costs"
area = "pbqp"
status = "done"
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

User decisions of 2026-12-02:

- The lexicographic layout entries go in a new benchmarks/pbqp-layout-lex.toml, run with `--cost-type lex`; benchmarks/pbqp-layout.toml stays an i64 manifest, and benchmarks/pbqp-layout-i128.toml gains layout-470-full so the two pair entry for entry.
- The per-component range rule is a typed builder error, normalisation included. During a solve, trailing-component overflow beyond the rule's headroom is caught by a debug assertion that the property tests exercise; the docs call the headroom an engineering margin, not a proof.
- The CLI and bench ship widths 2, 4 and 8.

## Boundaries

- i64 and i128 keep their behaviour and speed.
- `Cost` keeps its `Copy` requirement in this task.
- The bindings are not extended.

## Done when

- [x] `Lex<K>` implements what the exact, heuristic, checker, format and runner paths need. Its docs state the order, ∞, the per-component range rule, which covers normalisation and intermediate cost moves, and how DFS's relative bound-improvement rule treats it.
- [x] Property tests on generated layout instances show lexicographic solves agree with i128 solves of the full folded encoding, with the same status and the same optimal priority vector. They cover both priority orders the layout generator offers, ties, negative trailing components, and a typed error for overflow in a trailing component.
- [x] The format is documented, its reader and writer round-trip, and the CLI pads to the smallest shipped K. `campion pbqp convert` refuses to write lexicographic costs into a scalar format unless folding is requested.
- [x] Proof mode with lexicographic costs returns a typed refusal before writing any file.
- [x] The layout generator emits the lexicographic encoding, a new benchmarks/pbqp-layout-lex.toml holds those entries, and the task result compares lexicographic and i128 solve times on them.

## Validation

- Run `just check`.
- Run `just bench` on the new pbqp-layout entries from a clean checkout, one run at a time, as the brief's load rule allows.

## Result

Added Lex<K>, a fixed-width lexicographic cost in campion-core (exact per-component arithmetic, canonical infinity, K >= 1), with a builder range rule (BuildError::ComponentRange, 2^47 per component), exact lexicographic spill ratios, rises_enough in place of to_f64, a 'cost lex W' .pbqp format with header-level cross-refusals, an exact fold to i128 (lex::fold, convert --fold), per-file CLI and per-entry bench dispatch to Lex<2>, Lex<4> or Lex<8>, CostValue::Lex records, proof and VAC refusals, the layout generator's lex encoding and benchmarks/pbqp-layout-lex.toml.

Validation:

- Third independent review PASS after two FAIL rounds (eight findings fixed). fmt, workspace clippy -D warnings, campion-core/pbqp/bench/cli/runner tests, workspace rustdoc -D warnings, git diff --check and zdev check pass. i64 and i128 records identical to base; Lex and i128 node counts match, Lex 2.7-5.3x slower (measured under load).
