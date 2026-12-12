//! Deterministic dense difference-logic traces. Run after building with
//! `cargo bench -p campion-path-search --bench difference_constraints --no-run`.
//! Each update iteration replays 400 attempts (300 accepted, 100 conflicts), then rolls
//! back to a fixed base. The base has a ring and about 25% of all directed pairs.
//! Weights are fixed potential differences plus nonnegative slack. Tightening uses
//! slack 0..5, redundant additions slack 40, and conflicts reverse an existing path.
//! Implication hosts report exactly old d(i,j)>B (including unreachable), new
//! d(i,j)<=B, with B=-3, using the same reversible flags. Sparse searches use the
//! old constraint prefix, current feasible potentials and the endpoint-dependent
//! candidate test; no oracle or matrix is used by the timed sparse host.
//! Larger points up to 512 nodes check the crossover beyond the requested 20–200 range.
//! Queries alternate historical success and failure at the shortest distance and one below it.
//! Fixture/oracle construction, agreement checks and capacity warming are untimed.
use campion_graph::FourAryHeap;
use campion_path_search::difference_constraints::{
    Addition, DenseAddition, DenseDifferenceConstraints, DifferenceConstraint, DifferenceConstraints, EdgeId, Mark,
    NodeId,
};
use divan::Bencher;
use std::hint::black_box;

const BOUND: i64 = -3;
const ATTEMPTS: usize = 400;

fn node(i: usize) -> NodeId {
    NodeId::new(i as u32)
}

fn edge(i: usize, j: usize, weight: i64) -> DifferenceConstraint {
    DifferenceConstraint {
        from: node(i),
        to: node(j),
        weight,
    }
}

fn potential(i: usize) -> i64 {
    -3 * (i % 7) as i64
}

#[derive(Clone, Copy)]
struct Query {
    source: NodeId,
    target: NodeId,
    bound: i64,
}

struct Fixture {
    nodes: usize,
    base: Vec<DifferenceConstraint>,
    attempts: Vec<DifferenceConstraint>,
    queries: Vec<Query>,
    flags: Vec<bool>,
}

impl Fixture {
    fn new(nodes: usize) -> Self {
        let mut base = Vec::new();
        for i in 0..nodes {
            for j in 0..nodes {
                if i != j && ((i * 73 + j * 31) % 4 == 0 || j == (i + 1) % nodes) {
                    base.push(edge(
                        i,
                        j,
                        potential(j) - potential(i) + 6 + ((i * 13 + j * 7) % 20) as i64,
                    ));
                }
            }
        }
        let mut dense = DenseDifferenceConstraints::new(nodes as u32, 100).unwrap();
        for &e in &base {
            assert!(matches!(dense.add(e).unwrap(), DenseAddition::Accepted { .. }));
        }
        let mut flags = vec![false; nodes * nodes];
        for i in 0..nodes {
            for j in 0..nodes {
                flags[i * nodes + j] = dense.distance(node(i), node(j)).is_some_and(|d| d <= BOUND);
            }
        }
        let mut attempts = Vec::new();
        let mut queries = Vec::new();
        for k in 0..ATTEMPTS {
            let i = (k * 17 + 3) % nodes;
            let j = (i + 1 + k % (nodes - 1)) % nodes;
            let weight = match k % 4 {
                0 | 3 => potential(j) - potential(i) + (k % 6) as i64,
                1 => potential(j) - potential(i) + 40,
                _ => -dense.distance(node(j), node(i)).unwrap() - 1,
            };
            let e = edge(i, j, weight);
            let distance = dense.distance(node(i), node(j)).unwrap();
            // Every query is historical once this or later additions are accepted.
            queries.push(Query {
                source: node(i),
                target: node(j),
                bound: distance - (k % 2) as i64,
            });
            dense.add(e).unwrap();
            attempts.push(e);
        }
        Self {
            nodes,
            base,
            attempts,
            queries,
            flags,
        }
    }
}

struct Flags {
    set: Vec<bool>,
    trail: Vec<usize>,
    output: Vec<usize>,
}

impl Flags {
    fn new(f: &Fixture) -> Self {
        Self {
            set: f.flags.clone(),
            trail: Vec::new(),
            output: Vec::new(),
        }
    }

    fn begin(&mut self) {
        self.output.clear();
    }

    fn imply(&mut self, i: usize) {
        if !self.set[i] {
            self.set[i] = true;
            self.trail.push(i);
            self.output.push(i);
        }
    }

    fn rollback(&mut self) {
        for i in self.trail.drain(..) {
            self.set[i] = false;
        }
    }
}

struct DenseHost {
    system: DenseDifferenceConstraints,
    flags: Flags,
}

impl DenseHost {
    fn new(f: &Fixture) -> Self {
        let mut system = DenseDifferenceConstraints::new(f.nodes as u32, 100).unwrap();
        for &e in &f.base {
            system.add(e).unwrap();
        }
        Self {
            system,
            flags: Flags::new(f),
        }
    }

    fn add(&mut self, e: DifferenceConstraint, implications: bool, nodes: usize) -> bool {
        self.flags.begin();
        match self.system.add(e).unwrap() {
            DenseAddition::Accepted { changes } => {
                for change in changes {
                    black_box(change);
                    if implications && change.distance <= BOUND {
                        self.flags.imply(change.from.index() * nodes + change.to.index());
                    }
                }
                true
            }
            DenseAddition::Rejected { path } => {
                for id in path {
                    black_box(id);
                }
                false
            }
        }
    }

    fn replay(&mut self, f: &Fixture, implications: bool) {
        let start = self.system.mark();
        for &e in &f.attempts {
            self.add(e, implications, f.nodes);
            black_box(&self.flags.output);
        }
        self.system.rollback(start);
        self.flags.rollback();
    }
}

fn consume(path: Option<&[EdgeId]>) {
    if let Some(path) = path {
        for id in path {
            black_box(id);
        }
    } else {
        black_box(false);
    }
}

/// One backward and one forward reduced-cost Dijkstra, with reusable heap/labels.
struct ImplicationSearch {
    heap: FourAryHeap<(i64, NodeId)>,
    backward: Vec<i64>,
    forward: Vec<i64>,
    sources: Vec<usize>,
    targets: Vec<usize>,
}

impl ImplicationSearch {
    fn new(n: usize) -> Self {
        Self {
            heap: FourAryHeap::new(),
            backward: vec![i64::MAX; n],
            forward: vec![i64::MAX; n],
            sources: Vec::with_capacity(n),
            targets: Vec::with_capacity(n),
        }
    }

    fn run(&mut self, system: &DifferenceConstraints, e: DifferenceConstraint, mark: Mark, flags: &mut Flags) {
        let p = system.potentials();
        let reduced = e.weight + p[e.from.index()] - p[e.to.index()];
        let span = p.iter().max().unwrap() - p.iter().min().unwrap();
        // The two reduced path lengths sum to at most BOUND + p[i] - p[j]
        // minus the new edge's reduced weight. Use the span until both ends are known.
        let budget = BOUND + span - reduced;
        if budget < 0 {
            return;
        }
        for reverse in [true, false] {
            self.heap.clear();
            self.heap.reserve(mark.constraint_count() + 1);
            let (labels, reached, root) = if reverse {
                (&mut self.backward, &mut self.sources, e.from)
            } else {
                (&mut self.forward, &mut self.targets, e.to)
            };
            labels.fill(i64::MAX);
            reached.clear();
            labels[root.index()] = 0;
            self.heap.push((0, root));
            while let Some((distance, u)) = self.heap.pop() {
                if distance != labels[u.index()] {
                    continue;
                }
                reached.push(u.index());
                let mut relax = |id: EdgeId| {
                    if id.index() >= mark.constraint_count() {
                        return;
                    }
                    let arc = system.constraints()[id.index()];
                    let v = if reverse { arc.from } else { arc.to };
                    let next = distance + arc.weight + p[arc.from.index()] - p[arc.to.index()];
                    if next <= budget && next < labels[v.index()] {
                        labels[v.index()] = next;
                        self.heap.push((next, v));
                    }
                };
                if reverse {
                    for id in system.incoming(u) {
                        relax(id);
                    }
                } else {
                    for id in system.outgoing(u) {
                        relax(id);
                    }
                }
            }
        }
        for &i in &self.sources {
            for &j in &self.targets {
                if self.backward[i] + reduced + self.forward[j] - p[i] + p[j] <= BOUND {
                    flags.imply(i * p.len() + j);
                }
            }
        }
    }
}

struct SparseHost {
    system: DifferenceConstraints,
    search: ImplicationSearch,
    flags: Flags,
}

impl SparseHost {
    fn new(f: &Fixture) -> Self {
        let mut system = DifferenceConstraints::new(f.nodes as u32, 100).unwrap();
        for &e in &f.base {
            system.add(e).unwrap();
        }
        Self {
            system,
            search: ImplicationSearch::new(f.nodes),
            flags: Flags::new(f),
        }
    }

    fn add(&mut self, e: DifferenceConstraint, implications: bool) -> bool {
        self.flags.begin();
        let before = self.system.mark();
        match self.system.add(e).unwrap() {
            Addition::Accepted => {
                // The repaired potentials also satisfy the older prefix. Both
                // searches exclude the new edge and use the exact same bound.
                if implications {
                    self.search.run(&self.system, e, before, &mut self.flags);
                }
                true
            }
            Addition::Rejected { path } => {
                for id in path {
                    black_box(id);
                }
                false
            }
        }
    }

    fn replay(&mut self, f: &Fixture, implications: bool) {
        let start = self.system.mark();
        for &e in &f.attempts {
            self.add(e, implications);
            black_box(&self.flags.output);
        }
        self.system.rollback(start);
        self.flags.rollback();
    }
}

fn assert_walk(edges: &[DifferenceConstraint], path: &[EdgeId], s: NodeId, t: NodeId, bound: i64) {
    let mut at = s;
    let mut weight = 0i128;
    for id in path {
        let e = edges[id.index()];
        assert_eq!(e.from, at);
        at = e.to;
        weight += i128::from(e.weight);
    }
    assert_eq!(at, t);
    assert!(weight <= i128::from(bound));
}

fn oracle_distance(nodes: usize, edges: &[DifferenceConstraint], query: Query) -> Option<i128> {
    let mut distances = vec![None; nodes];
    distances[query.source.index()] = Some(0i128);
    for _ in 1..nodes {
        let mut changed = false;
        for edge in edges {
            if let Some(prefix) = distances[edge.from.index()] {
                let next = prefix + i128::from(edge.weight);
                if distances[edge.to.index()].is_none_or(|old| next < old) {
                    distances[edge.to.index()] = Some(next);
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    distances[query.target.index()]
}

fn verify(f: &Fixture) {
    let mut dense = DenseHost::new(f);
    let mut sparse = SparseHost::new(f);
    let mut accepted = 0;
    let mut changed = 0;
    let mut marks = Vec::new();
    for &e in &f.attempts {
        // Derive the exact implication set from distances before and after the addition.
        let old: Vec<_> = (0..f.nodes * f.nodes)
            .map(|i| dense.system.distance(node(i / f.nodes), node(i % f.nodes)))
            .collect();
        marks.push((dense.system.mark(), sparse.system.mark()));
        let d = dense.add(e, true, f.nodes);
        let s = sparse.add(e, true);
        assert_eq!(d, s);
        accepted += usize::from(d);
        let expected: Vec<_> = (0..old.len())
            .filter(|&i| {
                let new = dense.system.distance(node(i / f.nodes), node(i % f.nodes));
                if old[i] != new {
                    changed += 1;
                }
                !old[i].is_some_and(|d| d <= BOUND) && new.is_some_and(|d| d <= BOUND)
            })
            .collect();
        dense.flags.output.sort_unstable();
        sparse.flags.output.sort_unstable();
        assert_eq!(dense.flags.output, expected);
        assert_eq!(sparse.flags.output, expected);
    }
    // Query the completed systems, as in the timed batches. Each mark belongs
    // to the workspace that recorded it, including on rejected attempts.
    for (&query, (dense_mark, sparse_mark)) in f.queries.iter().zip(marks) {
        let Query { source, target, bound } = query;
        let edges = &dense.system.constraints()[..dense_mark.constraint_count()];
        let expected = oracle_distance(f.nodes, edges, query).is_some_and(|d| d <= i128::from(bound));
        let path = sparse.system.bounded_path(source, target, bound, sparse_mark);
        assert_eq!(path.is_some(), expected);
        if let Some(path) = path {
            assert_walk(edges, path, source, target, bound);
        }
        let path = dense.system.bounded_path(source, target, bound, dense_mark);
        assert_eq!(path.is_some(), expected);
        if let Some(path) = path {
            assert_walk(
                &sparse.system.constraints()[..sparse_mark.constraint_count()],
                path,
                source,
                target,
                bound,
            );
        }
    }
    assert_eq!(accepted, 300);
    eprintln!(
        "fixture n={} base={} attempts={} accepted={} changed={} implied={} B={}",
        f.nodes,
        f.base.len(),
        f.attempts.len(),
        accepted,
        changed,
        dense.flags.trail.len(),
        BOUND
    );
}

fn main() {
    // Verify every fixture once before Divan starts timing anything.
    for n in [20, 50, 100, 200, 300, 400, 512] {
        verify(&Fixture::new(n));
    }
    divan::main();
}

#[divan::bench(args = [20, 50, 100, 200, 300, 400, 512], sample_count = 100, sample_size = 1)]
fn dense_updates(b: Bencher, n: usize) {
    dense_bench(b, n, false);
}

#[divan::bench(args = [20, 50, 100, 200, 300, 400, 512], sample_count = 100, sample_size = 1)]
fn dense_implications(b: Bencher, n: usize) {
    dense_bench(b, n, true);
}

fn dense_bench(b: Bencher, n: usize, implications: bool) {
    let f = Fixture::new(n);
    let mut h = DenseHost::new(&f);
    h.replay(&f, implications);
    b.bench_local(|| h.replay(&f, implications));
}

#[divan::bench(args = [20, 50, 100, 200, 300, 400, 512], sample_count = 100, sample_size = 1)]
fn sparse_updates(b: Bencher, n: usize) {
    sparse_bench(b, n, false);
}

#[divan::bench(args = [20, 50, 100, 200, 300, 400, 512], sample_count = 100, sample_size = 1)]
fn sparse_implications(b: Bencher, n: usize) {
    sparse_bench(b, n, true);
}

fn sparse_bench(b: Bencher, n: usize, implications: bool) {
    let f = Fixture::new(n);
    let mut h = SparseHost::new(&f);
    h.replay(&f, implications);
    b.bench_local(|| h.replay(&f, implications));
}

#[divan::bench(args = [20, 50, 100, 200, 300, 400, 512], sample_count = 100, sample_size = 1)]
fn dense_queries(b: Bencher, n: usize) {
    let f = Fixture::new(n);
    let mut h = DenseHost::new(&f);
    let mut marks = Vec::new();
    for &e in &f.attempts {
        marks.push(h.system.mark());
        h.add(e, false, n);
    }
    let mut batch = || {
        for (q, &mark) in f.queries.iter().zip(&marks) {
            consume(h.system.bounded_path(q.source, q.target, q.bound, mark));
        }
    };
    batch();
    b.bench_local(batch);
}

#[divan::bench(args = [20, 50, 100, 200, 300, 400, 512], sample_count = 100, sample_size = 1)]
fn sparse_queries(b: Bencher, n: usize) {
    let f = Fixture::new(n);
    let mut h = SparseHost::new(&f);
    let mut marks = Vec::new();
    for &e in &f.attempts {
        marks.push(h.system.mark());
        h.add(e, false);
    }
    let mut batch = || {
        for (q, &mark) in f.queries.iter().zip(&marks) {
            consume(h.system.bounded_path(q.source, q.target, q.bound, mark));
        }
    };
    batch();
    b.bench_local(batch);
}
