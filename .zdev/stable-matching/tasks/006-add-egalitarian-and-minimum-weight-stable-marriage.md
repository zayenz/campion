+++
schema_version = 1
id = "stable-matching-006"
key = "optimal"
area = "stable-matching"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["stable-matching-005", "graph-014"]
+++
# Add egalitarian and minimum-weight stable marriage

## Outcome

An egalitarian or a minimum-weight stable marriage comes from the rotation poset as a minimum-weight closed set, solved by a `campion-graph` min cut, with a certificate checked from the input. It is reached as `campion stable-matching optimal`, with a manifest and a documentation page.

## Context

Use the rotation poset from `rotations`. Give each rotation the change in cost that eliminating it causes, and solve the minimum-weight closed set as an s-t min cut with `campion_graph::flow::FlowWorkspace`. Precedence arcs get infinite capacity, which the `graph` brief's "Infinity" says may not be cut. The certificate has three parts: the flows and source-side flags that `campion_graph::flow::Instance::check_cut` requires; the mapping from the closed set to the matching, which the blocking-pair checker then accepts; and a validation of the rotation network against the original preferences, so that a wrong rotation or precedence arc cannot pass unnoticed. The egalitarian cost, the sum of both sides' ranks, is the default mode, which the manifest measures. Minimum weight uses the pair weights from the format and is a flag (the `graph` brief's "Modes"). Hospitals/residents optimisation is out of scope.

## Boundaries

- Stable marriage only, with incomplete lists allowed; a capacity above one gives a typed error.

## Done when

- [ ] The egalitarian cost and the minimum weight equal the oracle's minimum over all stable matchings on small generated instances, with complete and incomplete lists.
- [ ] Every result's cut passes `check_cut`, its closed set maps to the reported matching, that matching passes the blocking-pair checker, and its rotation network validates against the preferences.
- [ ] A tampered cut, a tampered rotation and a tampered precedence arc are each rejected.
- [ ] Ranks or weights whose sums could overflow give an error, and an instance with a capacity above one gives the typed error.
- [ ] A property test shows that relabelling the agents leaves the optimal cost unchanged.
- [ ] `campion stable-matching optimal` works on a file in both modes, and `benchmarks/stable-matching-optimal.toml` and `docs/algorithms/stable-matching-optimal.md` exist.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/stable-matching-optimal.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-stable`.
