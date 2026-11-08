//! Queries through a contraction hierarchy against Dijkstra's algorithm stopped at the
//! target, on the same 1,000 seeded pairs of a 317 × 317 grid, 100,489 nodes, whose arcs
//! run both ways with weights from 1 to 1000. Also times the build of the hierarchy.
//!
//! Run it with `cargo bench -p campion-path-search`. The fixture is built, and the two
//! searches are confirmed to agree on every pair, before anything is timed. Each query
//! is one sample, so each pair is timed once.

use std::hint::black_box;
use std::sync::LazyLock;

use campion_graph::generators::{fill_weights, grid_digraph};
use campion_graph::{Digraph, FourAryHeap, NodeId};
use campion_path_search::contraction_hierarchy::{ContractionHierarchy, QueryWorkspace};
use divan::Bencher;

const SIDE: u32 = 317;
const PAIRS: usize = 1000;

static FIXTURE: LazyLock<Fixture> = LazyLock::new(Fixture::new);

fn main() {
    LazyLock::force(&FIXTURE);
    divan::main();
}

struct Fixture {
    graph: Digraph,
    weights: Vec<i64>,
    hierarchy: ContractionHierarchy,
    pairs: Vec<(NodeId, NodeId)>,
}

impl Fixture {
    fn new() -> Self {
        let graph = grid_digraph(SIDE, SIDE).unwrap();
        let mut weights = vec![0; graph.edge_count() as usize];
        fill_weights(&mut weights, 1..=1000, 1).unwrap();
        let hierarchy = ContractionHierarchy::build(&graph, &weights).unwrap();
        let last = i64::from(graph.node_count()) - 1;
        let (mut sources, mut targets) = (vec![0; PAIRS], vec![0; PAIRS]);
        fill_weights(&mut sources, 0..=last, 2).unwrap();
        fill_weights(&mut targets, 0..=last, 3).unwrap();
        let node = |id: i64| NodeId::new(id as u32);
        let pairs = sources
            .into_iter()
            .zip(targets)
            .map(|(s, t)| (node(s), node(t)))
            .collect();
        let fixture = Self {
            graph,
            weights,
            hierarchy,
            pairs,
        };
        fixture.assert_agreement();
        fixture
    }

    fn assert_agreement(&self) {
        let mut workspace = QueryWorkspace::new();
        let mut dijkstra = DijkstraToTarget::new(&self.graph, &self.weights);
        for &(source, target) in &self.pairs {
            workspace.query(&self.hierarchy, source, target).unwrap();
            assert_eq!(workspace.distance(), dijkstra.distance(source, target));
        }
    }
}

#[divan::bench(sample_count = PAIRS as u32, sample_size = 1)]
fn hierarchy(bencher: Bencher) {
    let fixture = &*FIXTURE;
    let mut workspace = QueryWorkspace::new();
    let mut next = 0;
    bencher.bench_local(|| {
        let (source, target) = fixture.pairs[next % PAIRS];
        next += 1;
        workspace.query(&fixture.hierarchy, source, target).unwrap();
        black_box(workspace.distance())
    });
}

#[divan::bench(sample_count = PAIRS as u32, sample_size = 1)]
fn dijkstra(bencher: Bencher) {
    let fixture = &*FIXTURE;
    let mut dijkstra = DijkstraToTarget::new(&fixture.graph, &fixture.weights);
    let mut next = 0;
    bencher.bench_local(|| {
        let (source, target) = fixture.pairs[next % PAIRS];
        next += 1;
        black_box(dijkstra.distance(source, target))
    });
}

#[divan::bench(sample_count = 5, sample_size = 1)]
fn preprocessing(bencher: Bencher) {
    let fixture = &*FIXTURE;
    bencher.bench_local(|| ContractionHierarchy::build(&fixture.graph, &fixture.weights).unwrap());
}

/// Dijkstra's algorithm from a source that stops when it settles the target, reusing its
/// buffers as the library's `DijkstraWorkspace` does. The library has no such search,
/// so the baseline lives here.
struct DijkstraToTarget<'a> {
    graph: &'a Digraph,
    weights: &'a [i64],
    distances: Vec<i64>,
    touched: Vec<NodeId>,
    heap: FourAryHeap<(i64, NodeId)>,
}

impl<'a> DijkstraToTarget<'a> {
    fn new(graph: &'a Digraph, weights: &'a [i64]) -> Self {
        Self {
            graph,
            weights,
            distances: vec![i64::MAX; graph.node_count() as usize],
            touched: Vec::new(),
            heap: FourAryHeap::new(),
        }
    }

    fn distance(&mut self, source: NodeId, target: NodeId) -> Option<i64> {
        for node in self.touched.drain(..) {
            self.distances[node.index()] = i64::MAX;
        }
        self.heap.clear();
        self.distances[source.index()] = 0;
        self.touched.push(source);
        self.heap.push((0, source));
        while let Some((distance, node)) = self.heap.pop() {
            if node == target {
                return Some(distance);
            }
            if distance > self.distances[node.index()] {
                continue;
            }
            for &arc in self.graph.out_arcs(node) {
                let head = self.graph.head(arc);
                let candidate = distance + self.weights[arc.edge().index()];
                if candidate < self.distances[head.index()] {
                    if self.distances[head.index()] == i64::MAX {
                        self.touched.push(head);
                    }
                    self.distances[head.index()] = candidate;
                    self.heap.push((candidate, head));
                }
            }
        }
        None
    }
}
