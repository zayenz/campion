+++
schema_version = 1
id = "clustering-024"
key = "ground-truth-agreement"
area = "clustering"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["clustering-023"]
+++
# Report agreement with ground-truth labels in clustering benchmarks

## Outcome

A clustering benchmark run on an instance with ground-truth labels records ARI and NMI against those labels.

## Context

Fränti's clustering benchmark sets ship ground-truth partitions, and the brief's "Agreement metrics" asks clustering benchmarks to report agreement with them. Read labels in the brief's clustering format (one label per line). Find how a manifest instance can name its ground-truth file, following "Benchmarking" in `docs/architecture.md`, and how a family adds fields to its run records without changing the shared schema for other families; record ARI and NMI only when labels are present. Add ground-truth files to the Fränti manifests that have them.

## Boundaries

- Reporting only: agreement does not change any recorded cost or the solver's result.

## Done when

- [ ] A manifest instance with a ground-truth file yields run records with ARI and NMI against it; one without gives records without them.
- [ ] A ground-truth file of the wrong length is reported as an error naming the instance.
- [ ] At least one Fränti manifest names its ground-truth files and a bench run shows the values.

## Validation

- Run `just rust`.
- Run a Fränti manifest with `campion-bench` and show the recorded agreement.
