#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Compares Campion's resource-constrained path solvers with ESPPRC on shared instances.

This is the external reference of docs/algorithms/resource-constrained-path-espprc.md. It
runs four solvers on the same instances and the same series of repriced costs:

- `labelling`, `bidirectional` and `bucket-screened`: the Campion workspaces, through the
  example `espprc_reference` of campion-resource-constrained-path;
- `espprc`: ESPPRC's BiDirectional solver, through benchmarks/espprc/driver.cc.

The instances are ESPPRC's bundled fixtures that Campion supports, converted to integers
with their floor-cost (SRI) terms dropped, and seeded generated instances. Every instance
has a pricing sequence of several rounds of costs, which every solver solves in order.
Both drivers time the solve of each round alone, without reading the file or building
or repricing the graph.

The script first validates: it solves each instance once with every solver, and with
Campion's exhaustive enumeration where it can list the paths, then once more with
ESPPRC's counters on, which slow it, for those counters alone. It checks every returned
path itself, independently of both solvers, and requires all complete runs to agree on
each round's cost. Then it times the instances that
agreed: each repetition runs every solver once on each instance, in an order that
rotates, and sums the seconds of the rounds.

Usage: espprc_reference.py CAMPION_DRIVER ESPPRC_DRIVER ESPPRC_SOURCE [--out DIR]
[--match REGEX] [--repeats N] [--timeout SECONDS].
`just espprc-reference` clones ESPPRC at the pinned revision, builds both drivers and runs
it. DIR, target/espprc/results by default, receives the instance files and
validation.jsonl and timing.jsonl, one record per solver run. A solver run that exceeds
the timeout is incomplete: the rounds it printed stand and the rest have no result,
which is not infeasibility.

It prints the load average at the start and end, the unsupported fixtures, a validation
line per instance and a timing line per agreeing instance: each solver's median
milliseconds with the fastest and slowest in brackets, and the medians of the paired
ratios of each Campion solver's time to ESPPRC's (below 1, Campion was faster).
"""

import argparse
import hashlib
import itertools
import json
import math
import os
import random
import re
import statistics
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Any, TextIO

CAMPION_SOLVERS = ("labelling", "bidirectional", "bucket-screened")
SOLVERS = (*CAMPION_SOLVERS, "espprc")
ROUNDS = 4
CAMPION_COUNTERS = ("labels", "dominance_checks", "join_checks", "bucket_checks")
ESPPRC_COUNTERS = (("extension", "labels_processed"), ("dominance", "label_pairs"), ("joining", "label_pairs"))
MAX_NODES = 64
"""Campion's limit on the nodes of an instance."""

Record = dict[str, Any]


@dataclass(frozen=True)
class Edge:
    tail: int
    head: int
    consumption: tuple[int, ...]


@dataclass(frozen=True)
class Case:
    """A shared instance: the graph, budgets and every round's costs that both sides solve."""

    name: str
    nodes: int
    source: int
    sink: int
    budgets: tuple[int, ...]
    edges: tuple[Edge, ...]
    round_costs: tuple[tuple[int, ...], ...]
    critical_resource: int
    """The resource that ESPPRC splits the search on; Campion's buckets always use resource 0."""


@dataclass(frozen=True)
class Run:
    """One driver process: the records of the rounds it finished, and whether it finished all."""

    records: list[Record]
    complete: bool


@dataclass(frozen=True)
class Validation:
    """The validation of one instance: its printed line, whether every solver completed every
    round with agreeing, checked results, and the solvers' runs."""

    line: str
    agrees: bool
    runs: dict[str, Run]
    profiled: Run
    """ESPPRC's run with its counters on, which slow it, so it is neither timed nor compared."""


def main() -> int:
    parser = argparse.ArgumentParser(description="Compare Campion's resource-constrained path solvers with ESPPRC.")
    parser.add_argument("campion", help="the espprc_reference example of campion-resource-constrained-path")
    parser.add_argument("espprc", help="the driver built from benchmarks/espprc")
    parser.add_argument("source", type=Path, help="the ESPPRC checkout, for its fixtures")
    parser.add_argument("--out", type=Path, default=Path("target/espprc/results"), help="for instances and records")
    parser.add_argument("--match", help="run only the instances whose name this regular expression matches")
    parser.add_argument("--repeats", type=int, default=5)
    parser.add_argument("--timeout", type=float, default=60.0, help="seconds per solver run of all rounds")
    args = parser.parse_args()

    args.out.mkdir(parents=True, exist_ok=True)
    print(f"load average at start: {load()}", flush=True)
    cases, unsupported = fixture_cases(args.source)
    cases += generated_cases()
    if args.match:
        cases = [case for case in cases if re.search(args.match, case.name)]
    for name, reason in unsupported:
        print(f"unsupported fixture {name}: {reason}")
    paths = {case.name: write_case(case, args.out) for case in cases}
    drivers = {"campion": args.campion, "espprc": args.espprc}

    print("validation: instance: nodes, edges; per round cost or none; enumerated rounds; agree or problems")
    print("  counts: per Campion solver labels/dominance/join/bucket checks; espprc labels/dominance/join pairs")
    agreeing = []
    with open(args.out / "validation.jsonl", "w") as log:
        for case in cases:
            validation = validate(case, paths[case.name], drivers, args.timeout, log)
            print(validation.line, flush=True)
            print(f"  counts: {counts(validation)}", flush=True)
            if validation.agrees:
                agreeing.append(case)

    if args.repeats > 0:
        print("timing: instance: labelling | bidirectional | bucket-screened | espprc median [min, max] ms;")
        print("  labelling/espprc, bidirectional/espprc, bucket-screened/espprc median [min, max]")
        with open(args.out / "timing.jsonl", "w") as log:
            for index, case in enumerate(agreeing):
                line = time_case(case, index, paths[case.name], drivers, args.repeats, args.timeout, log)
                print(line, flush=True)
    print(f"load average at end: {load()}")
    return 0


def fixture_cases(source: Path) -> tuple[list[Case], list[tuple[str, str]]]:
    """Converts ESPPRC's bundled fixtures in manifest order. Returns the supported cases and
    the name and reason of each unsupported fixture."""
    data = source / "python" / "espprc" / "data"
    manifest = json.loads((data / "manifest.json").read_text())
    cases, unsupported = [], []
    for name, entry in manifest.items():
        raw = (data / entry["file"]).read_bytes()
        if hashlib.sha256(raw).hexdigest() != entry["sha256"]:
            raise RuntimeError(f"fixture {name} does not match its checksum")
        fixture = json.loads(raw)
        if len(fixture["nodes"]) > MAX_NODES:
            reason = f"{len(fixture['nodes'])} nodes, more than Campion's {MAX_NODES}"
            unsupported.append((name, reason))
        elif any(minimum != 0 for minimum in fixture["options"]["min_res"]):
            unsupported.append((name, "it sets lower resource bounds, which Campion does not model"))
        else:
            cases.append(fixture_case(name, fixture))
    return cases, unsupported


def fixture_case(name: str, fixture: Record) -> Case:
    """Converts one fixture. Each resource and the costs are multiplied by the least integer
    that makes all their values whole, which keeps every comparison; a resource's budget is
    multiplied by the same factor and rounded down, which keeps every integer sum within it.
    The floor-cost coefficients `cg_cut_pi` are dropped. The fixture's costs are the first
    round; later rounds subtract seeded node prices from them."""
    options = fixture["options"]
    index = {node: position for position, node in enumerate(fixture["nodes"])}
    rows = fixture["edges"]
    resources = len(options["max_res"])
    resource_scales = [integer_scale([row[3][resource] for row in rows]) for resource in range(resources)]
    cost_scale = integer_scale([row[2] for row in rows])
    edges = tuple(
        Edge(
            index[tail],
            index[head],
            tuple(round(used * scale) for used, scale in zip(consumption, resource_scales, strict=True)),
        )
        for tail, head, _, consumption in rows
    )
    budgets = tuple(
        math.floor(budget * scale + 1e-9) for budget, scale in zip(options["max_res"], resource_scales, strict=True)
    )
    costs = tuple(round(row[2] * cost_scale) for row in rows)
    nodes = len(fixture["nodes"])
    return Case(
        name=name,
        nodes=nodes,
        source=index[options["source"]],
        sink=index[options["sink"]],
        budgets=budgets,
        edges=edges,
        round_costs=repriced(name, edges, nodes, costs),
        critical_resource=options.get("critical_res", 0),
    )


def integer_scale(values: list[float]) -> int:
    """Returns the least factor up to 1000 that makes every value whole."""
    for scale in range(1, 1001):
        if all(abs(value * scale - round(value * scale)) < 1e-6 for value in values):
            return scale
    raise RuntimeError("no factor up to 1000 makes these values whole")


def repriced(name: str, edges: tuple[Edge, ...], nodes: int, costs: tuple[int, ...]) -> tuple[tuple[int, ...], ...]:
    """Returns the pricing sequence: `costs`, then rounds that subtract from each edge a
    seeded price of its head, up to the median absolute cost, as new duals would."""
    spread = max(1, round(statistics.median(abs(cost) for cost in costs)))
    rounds = [costs]
    for round_index in range(1, ROUNDS):
        rng = random.Random(f"{name}-{round_index}")
        prices = [rng.randint(0, spread) for _ in range(nodes)]
        rounds.append(tuple(cost - prices[edge.head] for edge, cost in zip(edges, costs, strict=True)))
    return tuple(rounds)


def generated_cases() -> list[Case]:
    """Returns seeded depot instances over a grid of size, density, budget tightness and
    the level of the node prices, which sets how many costs are negative."""
    cases = []
    for customers in (8, 20, 40, 62):
        for density in (0.3, 1.0):
            for tightness in ("tight", "loose"):
                for prices in ("low", "high"):
                    cases.append(generated_case(customers, density, tightness, prices))
    return cases


def generated_case(customers: int, density: float, tightness: str, prices: str) -> Case:
    """Builds a vehicle-routing pricing instance. Node 0 is the depot as the source, and the
    last node is its copy as the sink. The source has an edge to every customer, every
    customer one to the sink, and each ordered pair of customers an edge with probability
    `density`. Resource 0, the critical resource, is the travel time between random points,
    at least 1. Resource 1 is the load: an edge consumes its head customer's demand, and an
    edge into the sink consumes nothing. Tight budgets fit about 3 customers on a route and
    loose ones about 5. Each round's edge cost is its travel time minus a seeded price of
    its head, drawn up to half the mean travel time for low prices and up to twice it for
    high ones."""
    name = f"g{customers}-d{density}-{tightness}-{prices}"
    rng = random.Random(name)
    sink = customers + 1
    points = [(rng.uniform(0, 100), rng.uniform(0, 100)) for _ in range(customers + 1)]
    points.append(points[0])
    demands = [0] + [rng.randint(1, 10) for _ in range(customers)] + [0]
    pairs = [(0, customer) for customer in range(1, sink)] + [(customer, sink) for customer in range(1, sink)]
    pairs += [(u, v) for u in range(1, sink) for v in range(1, sink) if u != v and rng.random() < density]
    times = [1 + round(math.dist(points[u], points[v])) for u, v in pairs]
    edges = tuple(Edge(u, v, (time, demands[v])) for (u, v), time in zip(pairs, times, strict=True))
    stops = 3 if tightness == "tight" else 5
    mean_time = statistics.mean(times)
    budgets = (round(stops * mean_time), round(stops * 5.5))
    ceiling = round(mean_time * (0.5 if prices == "low" else 2.0))
    round_costs = []
    for _ in range(ROUNDS):
        node_prices = [0] + [rng.randint(0, ceiling) for _ in range(customers)] + [0]
        round_costs.append(tuple(time - node_prices[edge.head] for edge, time in zip(edges, times, strict=True)))
    return Case(name, customers + 2, 0, sink, budgets, edges, tuple(round_costs), critical_resource=0)


def write_case(case: Case, out: Path) -> Path:
    """Writes the instance file that both drivers read and returns its path."""
    lines = [f"{case.nodes} {len(case.edges)} {len(case.budgets)} {case.source} {case.sink}", join(case.budgets)]
    lines += [f"{edge.tail} {edge.head} {join(edge.consumption)}" for edge in case.edges]
    lines += [str(len(case.round_costs))] + [join(costs) for costs in case.round_costs]
    path = out / "instances" / f"{case.name}.txt"
    path.parent.mkdir(exist_ok=True)
    path.write_text("\n".join(lines) + "\n")
    return path


def join(values: tuple[int, ...]) -> str:
    return " ".join(map(str, values))


def validate(case: Case, path: Path, drivers: dict[str, str], timeout: float, log: TextIO) -> Validation:
    """Solves every round with each solver and the enumeration, checks every path and
    compares the costs."""
    runs = {solver: solve(solver, case, path, drivers, timeout) for solver in SOLVERS}
    enumeration = solve("enumeration", case, path, drivers, timeout)
    profiled = solve("espprc", case, path, drivers, timeout, profile=True)
    for solver, run in [*runs.items(), ("enumeration", enumeration), ("espprc-profiled", profiled)]:
        log.write(
            json.dumps({"instance": case.name, "solver": solver, "complete": run.complete, "rounds": run.records})
        )
        log.write("\n")
    problems = [
        f"{solver} incomplete after {len(run.records)} rounds" for solver, run in runs.items() if not run.complete
    ]
    round_costs = []
    for round_index in range(len(case.round_costs)):
        found = {}
        for solver, run in [*runs.items(), ("enumeration", enumeration)]:
            if round_index >= len(run.records) or run.records[round_index].get("status") == "too-many-paths":
                continue
            record = run.records[round_index]
            error = check(case, round_index, record)
            if error:
                problems.append(f"round {round_index} {solver}: {error}")
            found[solver] = record["cost"]
        distinct = set(found.values())
        if len(distinct) > 1:
            problems.append(f"round {round_index} costs differ: {found}")
        round_costs.append(describe_cost(distinct))
    listed = sum(1 for record in enumeration.records if record["status"] != "too-many-paths")
    summary = f"{case.name}: {case.nodes}, {len(case.edges)}; {' '.join(round_costs)}; enumerated {listed} rounds"
    line = f"{summary}; {'; '.join(problems) if problems else 'agree'}"
    return Validation(line, not problems, runs, profiled)


def describe_cost(distinct: set[float | None]) -> str:
    """Describes the costs that the complete runs of one round found."""
    if len(distinct) != 1:
        return "differ" if distinct else "unsolved"
    cost = distinct.pop()
    return "none" if cost is None else f"{cost:g}"


def counts(validation: Validation) -> str:
    """Returns each solver's search counters summed over the rounds it finished, with the
    number of those rounds when it did not finish all: Campion's labels stored, dominance
    tests, join pairs and bucket tests, and from ESPPRC's profiled run its labels extended,
    label pairs compared for dominance and label pairs joined."""
    parts = []
    for solver in CAMPION_SOLVERS:
        run = validation.runs[solver]
        totals = [sum(record[key] for record in run.records) for key in CAMPION_COUNTERS]
        parts.append(f"{solver} {'/'.join(map(str, totals))}{rounds_note(run)}")
    run = validation.profiled
    totals = [round(sum(record[group][key] for record in run.records)) for group, key in ESPPRC_COUNTERS]
    parts.append(f"espprc {'/'.join(map(str, totals))}{rounds_note(run)}")
    return " | ".join(parts)


def rounds_note(run: Run) -> str:
    return "" if run.complete else f" ({len(run.records)} rounds)"


def check(case: Case, round_index: int, record: Record) -> str | None:
    """Checks a round's path on its own, independently of both solvers: it must run from the
    source along edges of the instance to the sink without repeating a node, keep every
    resource within budget, and cost what the solver reported. A run without a path
    passes, since only cost agreement can judge it."""
    nodes = record["path"]
    if record["cost"] is None:
        return "a path without a cost" if nodes else None
    if not nodes or nodes[0] != case.source or nodes[-1] != case.sink:
        return f"path {nodes} does not run from the source to the sink"
    if len(set(nodes)) != len(nodes):
        return f"path {nodes} repeats a node"
    index = {(edge.tail, edge.head): position for position, edge in enumerate(case.edges)}
    if any(pair not in index for pair in itertools.pairwise(nodes)):
        return f"path {nodes} takes a pair of nodes with no edge"
    taken = [index[pair] for pair in itertools.pairwise(nodes)]
    for resource, budget in enumerate(case.budgets):
        if sum(case.edges[edge].consumption[resource] for edge in taken) > budget:
            return f"path {nodes} exceeds the budget of resource {resource}"
    cost = sum(case.round_costs[round_index][edge] for edge in taken)
    if abs(cost - record["cost"]) > 1e-6:
        return f"path {nodes} costs {cost}, not the reported {record['cost']}"
    return None


def solve(solver: str, case: Case, path: Path, drivers: dict[str, str], timeout: float, profile: bool = False) -> Run:
    """Runs one driver on all rounds of an instance, within `timeout` seconds."""
    if solver == "espprc":
        command = [drivers["espprc"], str(path), str(case.critical_resource)] + (["--profile"] if profile else [])
    else:
        command = [drivers["campion"], solver, str(path)]
    try:
        output = subprocess.run(command, check=True, capture_output=True, text=True, timeout=timeout).stdout
        complete = True
    except subprocess.TimeoutExpired as expired:
        # The rounds printed before the timeout stand; the rest are incomplete, not infeasible.
        partial = expired.stdout or b""
        output = partial.decode() if isinstance(partial, bytes) else partial
        complete = False
    records = [json.loads(line) for line in output.splitlines() if line.endswith("}")]
    return Run(records, complete and len(records) == len(case.round_costs))


def time_case(
    case: Case, index: int, path: Path, drivers: dict[str, str], repeats: int, timeout: float, log: TextIO
) -> str:
    """Times every solver on all rounds of an agreeing instance, `repeats` times in a
    rotating order that starts at `index`, and returns its line."""
    seconds: dict[str, list[float]] = {solver: [] for solver in SOLVERS}
    for repeat in range(repeats):
        for offset in range(len(SOLVERS)):
            solver = SOLVERS[(index + repeat + offset) % len(SOLVERS)]
            run = solve(solver, case, path, drivers, timeout)
            log.write(json.dumps({"instance": case.name, "solver": solver, "repeat": repeat, "rounds": run.records}))
            log.write("\n")
            if not run.complete:
                return f"{case.name}: {solver} did not finish within {timeout} s in repeat {repeat}"
            seconds[solver].append(sum(record["seconds"] for record in run.records))
    times = " | ".join(milliseconds(seconds[solver]) for solver in SOLVERS)
    ratios = ", ".join(ratio(seconds[solver], seconds["espprc"]) for solver in CAMPION_SOLVERS)
    return f"{case.name}: {times}; {ratios}"


def milliseconds(seconds: list[float]) -> str:
    return f"{statistics.median(seconds) * 1e3:.3f} [{min(seconds) * 1e3:.3f}, {max(seconds) * 1e3:.3f}]"


def ratio(numerators: list[float], denominators: list[float]) -> str:
    """Returns the median of the paired ratios, with the least and greatest."""
    ratios = [numerator / denominator for numerator, denominator in zip(numerators, denominators, strict=True)]
    return f"{statistics.median(ratios):.3g} [{min(ratios):.3g}, {max(ratios):.3g}]"


def load() -> str:
    return " ".join(f"{average:.2f}" for average in os.getloadavg())


if __name__ == "__main__":
    sys.exit(main())
