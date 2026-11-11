+++
schema_version = 1
id = "scheduling-035"
key = "johnson"
area = "scheduling"
status = "open"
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

- [ ] Johnson's rule agrees with the oracle on small generated two-machine flow shops.
- [ ] Other shop types and more than two machines are refused with typed errors.
- [ ] `campion shop` runs it on a native file, and `benchmarks/shop-johnson.toml` holds at least three generated instances of rising size and runs through `campion-bench`.
- [ ] It has a page, and with its feature on `campion::shop_scheduling` reaches the crate, which stays out of the facade's defaults.
- [ ] `campion shop` refuses the two-instance fixture from `shop-formats` with a typed error.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/shop-johnson.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-shop`.
