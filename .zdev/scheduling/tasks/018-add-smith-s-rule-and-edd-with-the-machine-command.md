+++
schema_version = 1
id = "scheduling-018"
key = "smith-edd"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["scheduling-017"]
+++
# Add Smith's rule and EDD with the machine command

## Outcome

Smith's WSPT rule solves 1‖ΣwjCj and Jackson's EDD rule solves 1‖Lmax, each refusing instances outside its class, as `machine.smith` and `machine.edd`, with `campion machine`, manifests and pages.

## Context

This task carries the family through the command line, harness and facade (`campion::machine_scheduling`, off by default), copying `path-search-001` as `cpm` does, with a generator `Source` variant in `crates/campion-bench/src`. Each algorithm checks its preconditions and returns a typed error otherwise (brief, "No α|β|γ dispatcher"). The problem is in the file, so settle a command shape such as `campion machine solve <file> --algorithm <name>`, following the graph brief's "Command line"; later tasks add their algorithms to it. Ties are broken by job id. The recorded cost is the objective value (brief, "Recorded cost").

## Done when

- [x] Both rules agree with the oracle on small generated instances, and permuting the input order leaves the optimal value unchanged.
- [x] Each rule refuses release dates, precedences, other machine environments and other objectives with a typed error naming the reason.
- [x] Smith's order has non-increasing wj/pj, with ties broken by job id.
- [x] `campion machine` runs both rules on a native file. `benchmarks/machine-smith.toml` and `benchmarks/machine-edd.toml` each hold at least three generated instances of rising size and run through `campion-bench`.
- [x] Each rule has a page in `docs/algorithms/`, and with its feature on `campion::machine_scheduling` reaches the crate, which stays out of the facade's defaults.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/machine-smith.toml`, `benchmarks/machine-edd.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-machine`.

## Result

Added Smith's rule for 1||sum wjCj and EDD for 1||Lmax with a shared single-machine sequencing module, typed out-of-class refusals, the campion machine solve command, generated 100/1,000/10,000-job benchmark manifests, algorithm docs and facade feature wiring.

Validation:

- just rust passed (fmt, clippy -D warnings, all tests, docs)
- just bench ran machine-smith and machine-edd manifests with no contradictions
- Independent verification against snapshot Wb502134e36d34121 passed with no findings
