+++
schema_version = 1
id = "scheduling-035"
key = "johnson"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-034"]
+++
# Add Johnson's rule with the shop command

## Outcome

Johnson's rule solves F2‖Cmax, as `shop.johnson`, with `campion shop`, a manifest and a page.

## Context

This task carries the family through the command line, harness and facade (`campion::shop_scheduling`, off by default), copying `path-search-001` as `cpm` does, with a generator `Source` variant in `crates/campion-bench/src`. The command follows the graph brief's "Command line", with `--algorithm` where a problem has several. Ties are broken by job id.

## Done when

- [x] Johnson's rule agrees with the oracle on small generated two-machine flow shops.
- [x] Other shop types and more than two machines are refused with typed errors.
- [x] `campion shop` runs it on a native file, and `benchmarks/shop-johnson.toml` holds at least three generated instances of rising size and runs through `campion-bench`.
- [x] It has a page, and with its feature on `campion::shop_scheduling` reaches the crate, which stays out of the facade's defaults.
- [x] `campion shop` refuses the two-instance fixture from `shop-formats` with a typed error.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/shop-johnson.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-shop`.

## Result

Added campion_shop_scheduling::johnson, PermutationSchedule and ClassError, the shop.johnson adapter, campion shop solve with johnson and brute-force, a generated shop benchmark source and manifest, the shop-johnson page and the shop-scheduling facade feature, off by default.

Validation:

- just check passed on commit dade9442 before a wording fix and the final rebase
- cargo test for campion-shop-scheduling, campion-cli and campion-bench and clippy passed after the fix
- Independent verifier: PASS; 20,000 random shops match an exhaustive search over permutations
