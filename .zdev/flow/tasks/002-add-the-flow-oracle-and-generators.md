+++
schema_version = 1
id = "flow-002"
key = "oracle"
area = "flow"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["flow-001"]
+++
# Add the flow oracle and generators

## Outcome

`campion_flow::brute_force` solves small networks by cycle cancelling, with certificates the checker accepts, and seeded generators give small random networks and NETGEN-like benchmark networks.

## Context

The brief's "Boundaries and non-goals" allow cycle cancelling as the oracle only. The oracle is trusted because its results pass the checker from `network`, so it may be simple and slow. One way: find a feasible flow, for example by a max flow from a super source with `campion_graph::flow`, then cancel negative residual cycles found with `campion_path_search::bellman_ford`, and take the final distances as potentials. An infeasible network gives the Hoffman cut, and unboundedness the feasible base flow with a negative cycle of infinite-capacity arcs. Unboundedness follows the brief's contract: the library returns a distinct Unbounded outcome with its certificate; the runner adapter and the `campion flow` command report it as an error ("unbounded"), with the same non-zero exit and JSON error shape as invalid input; `campion_core::Status` is not extended; and manifests hold no unbounded instances. Follow `campion_path_search::brute_force` for the module's place, its adapter and its experimental registry entry; this one is `flow.brute_force`. Generators sit behind the `generators` feature, as in `campion_graph::generators`. The small generators must also produce infeasible and unbounded networks, lower bounds, infinite capacities, negative costs, finite negative cycles and self-loops with zero supplies, and disconnected components, so that later solvers meet every outcome. The NETGEN-like generator follows NETGEN's idea (sources, sinks, transshipment nodes, a skeleton that keeps the network feasible, random costs and capacities) and need not reproduce NETGEN's stream. Write it from that description rather than porting NETGEN's code, whose licence this area has not checked.

## Done when

- [x] Every oracle result on small generated networks, whether optimal, infeasible or unbounded, passes the checker, and each of the three outcomes occurs in the generated set.
- [x] The generators are deterministic for a seed, and a NETGEN-like network has the requested node, arc, source and sink counts and is feasible.
- [x] `flow.brute_force` has an adapter that reads `p min` files and reports an unbounded network as the contract says, and an experimental entry in `algorithms.toml`; its module is checked in `crates/campion/tests/registry.rs`.

## Validation

- Run `just rust`.

## Result

campion_flow::brute_force solves small networks by cycle cancelling with checker-accepted optimal, infeasible and unbounded certificates; seeded small and NETGEN-like generators sit behind the generators feature; flow.brute_force has a p min runner adapter that reports unbounded as an error and an experimental registry entry.

Validation:

- just rust passed, including tests, doctests and cargo doc with warnings as errors
- Independent verification passed with no findings against snapshot W87698c70f16df9c8
