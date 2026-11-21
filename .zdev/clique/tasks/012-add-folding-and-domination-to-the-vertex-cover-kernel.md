+++
schema_version = 1
id = "clique-012"
key = "vertex-cover-reductions"
area = "clique"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["clique-003"]
+++
# Add folding and domination to the vertex-cover kernel

## Outcome

The kernel for independent set and vertex cover applies degree-2 folding, domination and twin reductions with lifting, and the share of PACE 2019 instances whose kernel fits the solver is recorded.

## Context

`crates/campion-clique/src/kernel.rs` applies only degree 0 and 1, triangle and Nemhauser-Trotter rules, and its documentation leaves degree-2 folding out. `independent_set.rs` then complements each kernel component and returns `ComponentTooLarge` above `MAX_COMPONENT_NODES = 2048`. WeGotYouCovered, the PACE 2019 winner the roadmap cites, runs clique on the complement only after much stronger reductions (https://arxiv.org/abs/1908.06795), so the review expects most sparse PACE instances in `clique-008`'s manifest to hit the size error. This was reasoned from the code, not run: measure first, on the public instances of the PACE 2019 exact vertex-cover track (linked from https://pacechallenge.org/2019/vc/), fetched into `target/` and read with `clique-003`'s reader. If the measurement shows that the kernels already fit, record that and add no rule. The brief's scope says "simple degree reductions"; amend that line when rules are added. Folding changes the graph, so the lifted solution and the kernel's certificate must still check against the input. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Done when

- [x] The task result records, before and after, how many public PACE 2019 instances reduce to components within the size limit.
- [x] Each new rule preserves the optimum against the brute-force oracle on small generated graphs, and the lifted cover checks against the input graph.
- [x] Independent set and vertex cover still refuse proof requests with their typed error, as the brief states.
- [x] If rules were added, the brief's scope line names them.

## Validation

- Run `just rust`.

## Result

The independent set and vertex cover kernel now applies degree-2 folding, domination and twin reductions (fold and take) alongside degree 0 and 1, triangle and Nemhauser-Trotter rules, and lifts the kernel solution back to the input. Kernel replaces the public Reduction, reduce_degrees and nemhauser_trotter API. PACE 2019 vc-exact public instances (100) whose kernel components fit the 2048-node limit: 97 before (vc-exact_175, _179 and _189 too large at 4000, 7405 and 2784 nodes), 99 after (only vc-exact_175 remains, at 4000 nodes). The brief's scope line names the new rules.

Validation:

- just rust passed (fmt, clippy -D warnings, workspace tests, clustering feature, rustdoc)
- Each rule alone and all together match the brute-force oracle on generated G(n,p) graphs; lifted sets check as independent sets and their complements as vertex covers of the input
- Independent set and vertex cover still refuse proof requests with their typed error
- PACE 2019 vc-exact public set measured with the CLI before and after: 97/100 and 99/100 fit
