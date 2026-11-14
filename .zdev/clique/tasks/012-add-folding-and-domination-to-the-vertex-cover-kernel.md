+++
schema_version = 1
id = "clique-012"
key = "vertex-cover-reductions"
area = "clique"
status = "open"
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

- [ ] The task result records, before and after, how many public PACE 2019 instances reduce to components within the size limit.
- [ ] Each new rule preserves the optimum against the brute-force oracle on small generated graphs, and the lifted cover checks against the input graph.
- [ ] Independent set and vertex cover still refuse proof requests with their typed error, as the brief states.
- [ ] If rules were added, the brief's scope line names them.

## Validation

- Run `just rust`.
