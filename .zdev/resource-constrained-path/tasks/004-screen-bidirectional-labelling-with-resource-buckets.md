+++
schema_version = 1
id = "resource-constrained-path-004"
key = "bucket-screening"
area = "resource-constrained-path"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["resource-constrained-path-002"]
+++
# Screen bidirectional labelling with resource buckets

## Outcome

The bidirectional solver of resource-constrained-path-002 can switch on resource-bucket screening in the style of Sadykov, Uchoa and Pessoa, which skips dominance, extension or join comparisons it can prove unnecessary and leaves results unchanged.

## Context

The user's agreed plan for this area (brief.md, 2026-11-13) includes resource buckets among the smarter algorithms. The external review of 2026-12-12 (section 4D) split them from the exact bidirectional join so that the join is correct and measured first, with buckets disabled, and screening is then measured against it. Read the "Labelling rules" in brief.md, the bidirectional solver and its label, dominance and join counters from resource-constrained-path-002, and Sadykov, Uchoa and Pessoa's bucket-graph labelling paper with the ESPPRC and cspy bucket code named in the brief. Buckets index labels by resource intervals so that a comparison against a whole bucket can be skipped when the interval bounds prove it cannot dominate or join. Zero resource increments and large single-arc jumps are allowed by the model, so every screening rule must hold for them.

## Boundaries

- Screening only removes comparisons; the join rule, dominance rule, status semantics and checker stay as resource-constrained-path-002 left them.
- No bucket-arc elimination by reduced cost, SRI pricing, time windows or parallel execution.

## Done when

- [ ] Bucket screening is a switch on the bidirectional solver; with it off, the solver and its counters behave exactly as before.
- [ ] The module docs state each screening rule and why it is sound under the model's assumptions, including zero increments and large jumps.
- [ ] With screening on, completed results agree with the simple solver and the oracle on the brief's testing cases, and returned paths pass the checker.
- [ ] A short note in the module docs or the task result compares label, dominance and join counts with screening off and on over the shared seeded cases.

## Validation

- Run `just check`.
- Run the shared oracle comparisons with screening off and on.
