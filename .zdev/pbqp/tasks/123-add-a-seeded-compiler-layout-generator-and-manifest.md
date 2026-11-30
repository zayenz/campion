+++
schema_version = 1
id = "pbqp-123"
key = "layout-generator"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
slice = "corpus"
blocked_by = []
+++
# Add a seeded compiler-layout generator and manifest

## Outcome

campion-pbqp's generators module has a seeded `layout` generator modelled on compiler layout selection. Each node picks a layout mode, and unary and pairwise costs are small priority vectors that a stated encoding turns into one cost. campion-bench materialises it, and benchmarks/pbqp-layout.toml runs it at three sizes.

## Context

On 2026-11-22 an outside user reported on campion against layout-selection PBQPs from a transformer-model compiler (Loom). Their instance files are not public and stay out of the repository, so this generator reproduces their measured structure instead:

- **Shape:** each case is mostly chains. About 85% of nodes have degree 2, and a few hubs have degree up to 17, 64 or 1572.
- **Domains:** non-singleton nodes have 2 to 64 options, median 8. Separately, the largest case has 1,745 single-option nodes out of 17,472.
- **Components:** once its single-option nodes are fixed, the largest case splits into 30 components, and the 3,200-variable case into 10. The largest component has 12,024 nodes. Repeatedly removing nodes of degree at most 2 leaves a core of about 160 nodes with min-degree width about 7.
- **Repeated tables:** few distinct pairwise tables, because model layers repeat (47 for 638 edges, 604 for 3,991, and 843 for 21,612).
- **Violations:** 32 to 40% of pairwise cells carry a violation in the first priority.
- **Sizes:** 476, 872, 3,200 and 17,472 variables.
- **Costs:** native costs are six small integers compared in priority order: violations, penalty, bandwidth up to about 1.2e9, then three counters up to about 4,100.

Main proves the 476- and 872-node cases optimal in under a second, so the small size is a regression size, and the 3,000- and 17,000-node sizes are the interesting ones. Folding the six priorities into one cost reaches about 6.6e27 in the full encoding, beyond i64. Brief D2 records the user's decision to add i128 and lexicographic costs, and the follow-up tasks build from this generator's priority-vector stream.

Two encodings are needed:

- **full:** weights fold the priorities so that the folded cost orders complete assignments exactly as their priority vectors do;
- **feasible:** a positive first priority becomes ∞, and the rest are folded.

The existing generators (regalloc, grid and isel in crates/campion-pbqp/src/generators.rs) take `to_cost: impl Fn(i64) -> C`. Copying that interface would lose large folded values before a wider cost type sees them, so the folding must happen in wide integers with a checked narrowing to the target. See the generators' campion-bench sources (families.rs, cache.rs, manifest.rs) and the checksum rule for generated manifests that benchmarks/pbqp-generated.toml states. benchmarks/toulbar2_crosscheck.py exits unsuccessfully on `UNPROVEN` and on `INEXACT`, and large folded costs can cause both.

## Boundaries

- Deterministic per seed on every platform, and behind the generators feature (D11).
- No instance file from the report enters the repository, and nothing beyond the statistics above describes the user's models.
- No solver change.

## Done when

- [x] `generators::layout` is documented. Its parameters cover: layer count and repeated block; singleton-node share; the domain-size range of non-singleton nodes; hub count and degree; size of the pairwise-table library, counted as the generator's original tables before the builder interns or normalises them; share of violating pairwise cells; priority order; and encoding.
- [x] The generator exposes the priority vectors of every unary and pairwise entry. Folding derives each weight from bounds on the complete-assignment totals of the lower priorities, counting a repeated table once per edge that uses it. The docs state the priority order and component ranges. Weight calculation, folding and narrowing are checked: an overflow returns the builder's typed range error and never wraps or turns a finite cost into ∞.
- [x] Tests pin the output of a fixed seed and check the default parameters against stated tolerances: the domain median and range, the share of degree-2 nodes, hub degrees, the table-library limit and the violating-cell share. A fixed-seed preset shows that fixing its single-option nodes leaves several components.
- [x] A brute-force test on small instances shows that the full encoding orders assignments as their priority vectors do lexicographically, and that the feasible encoding forbids exactly the assignments with a positive first priority.
- [x] campion-bench reads `layout` sources. benchmarks/pbqp-layout.toml lists every size and encoding combination at about 500, 3,000 and 17,000 variables, either as a checksummed runnable entry or, in its comment, as a range refusal that a test confirms. Known optima appear only where toulbar2 and a campion configuration independently agree; when the large entries cannot show that agreement, small representable generated fixtures do.
- [x] The task result records the default configuration's status, cost and time per runnable entry at the manifest's limit, and the cross-check's `UNPROVEN` and `INEXACT` entries separately.

## Validation

- Run `just check`.
- Run `just bench benchmarks/pbqp-layout.toml` and `just crosscheck-toulbar2 benchmarks/pbqp-layout.toml` from a clean checkout, one run at a time, as the brief's load rule allows. Record the cross-check's verdict per entry: `MISMATCH` and unexpected conversion or execution failures fail validation, and expected `UNPROVEN` and `INEXACT` verdicts are reported separately.

## Result

Seeded compiler-layout PBQP generator (generators::layout) with priority vectors folded into one i64 cost, documented and tested structure tolerances, and benchmarks/pbqp-layout.toml with three sizes in full and feasible variants. campion-bench materialises the generated instances by checksum and refuses an instance whose encoding leaves i64. All five runnable entries solve to optimality in at most 3.02 s (measured under load); toulbar2 agrees on three, refuses two with a cost overflow (reported INEXACT), and no entry mismatches.

Validation:

- Verifier-2 PASS (verifier-1 FAIL fixed: tolerance docs, narrowed overflow matcher). cargo fmt, cargo doc -D warnings --all-features, layout and campion-bench tests, clippy, ruff, git diff --check, zdev check; just check exit 0; just bench and crosscheck-toulbar2 evidence archived under campion-evidence/pbqp-123.
