//! The R-tree's two orders against each other: building and querying it over all
//! n(n-1)/2 edges of a random Euclidean point set, the original use, and over
//! uniform and clustered 2-D points.
//!
//! Run it with `cargo bench -p campion-geometry`. The edge workload builds the tree
//! over the bounding boxes of the 12,720 edges of 160 integer points and queries the
//! box of every edge, as the dominated-edge search of the half-checking propagators
//! does. The point workloads hold 100,000 `f64` points, either uniform in a square or
//! in 50 dense square clusters, and query the first 10,000 of them by radius, as
//! DBSCAN does, and by box.

use std::sync::LazyLock;

use campion_geometry::{BoundingBox, Order, Point, RTree, Radius};
use campion_random::SplitMix64;
use divan::Bencher;

const ORDERS: [Order; 2] = [Order::WidthFirst, Order::Centre];

const EDGE_POINTS: usize = 160;
const POINTS: usize = 100_000;
const QUERIES: usize = 10_000;
const SIDE: f64 = 1000.0;
/// The query radius, which reaches about 8 uniform neighbours.
const RADIUS: f64 = 5.0;

static EDGES: LazyLock<Vec<BoundingBox<i64>>> = LazyLock::new(|| {
    let mut random = SplitMix64::new(1);
    let points: Vec<Point<i64>> = (0..EDGE_POINTS)
        .map(|_| {
            let mut coordinate = || random.below(1_000_000) as i64;
            Point::new(coordinate(), coordinate()).unwrap()
        })
        .collect();
    let mut edges = Vec::new();
    for (index, &start) in points.iter().enumerate() {
        for &end in &points[index + 1..] {
            edges.push(BoundingBox::new(start, end));
        }
    }
    edges
});

static UNIFORM: LazyLock<Vec<Point<f64>>> = LazyLock::new(|| {
    let mut random = SplitMix64::new(2);
    (0..POINTS)
        .map(|_| Point::new(unit(&mut random) * SIDE, unit(&mut random) * SIDE).unwrap())
        .collect()
});

/// Points uniform in 50 squares of side 40 with uniform centres, about 300 times
/// as dense as `UNIFORM` inside a cluster.
static CLUSTERED: LazyLock<Vec<Point<f64>>> = LazyLock::new(|| {
    const CLUSTERS: usize = 50;
    const CLUSTER_SIDE: f64 = 40.0;
    let mut random = SplitMix64::new(3);
    let centres: Vec<(f64, f64)> = (0..CLUSTERS)
        .map(|_| (unit(&mut random) * SIDE, unit(&mut random) * SIDE))
        .collect();
    (0..POINTS)
        .map(|index| {
            let (x, y) = centres[index % CLUSTERS];
            let mut offset = || (unit(&mut random) - 0.5) * CLUSTER_SIDE;
            Point::new(x + offset(), y + offset()).unwrap()
        })
        .collect()
});

/// Returns a draw uniform in [0, 1) with 53 random bits.
fn unit(random: &mut SplitMix64) -> f64 {
    (random.next_u64() >> 11) as f64 / (1u64 << 53) as f64
}

fn main() {
    LazyLock::force(&EDGES);
    LazyLock::force(&UNIFORM);
    LazyLock::force(&CLUSTERED);
    divan::main();
}

fn point_tree(points: &[Point<f64>], order: Order) -> RTree<usize, f64> {
    RTree::with_order(
        0..points.len(),
        |&index| BoundingBox::new(points[index], points[index]),
        order,
    )
}

/// Returns how many items the box query around each query point finds.
fn box_queries(tree: &RTree<usize, f64>, points: &[Point<f64>]) -> usize {
    let mut found = 0;
    for &centre in &points[..QUERIES] {
        let corner = |sign: f64| Point::new(centre.x() + sign * RADIUS, centre.y() + sign * RADIUS).unwrap();
        tree.visit(&BoundingBox::new(corner(-1.0), corner(1.0)), |_| found += 1);
    }
    found
}

/// Returns how many items the radius query around each query point finds.
fn radius_queries(tree: &RTree<usize, f64>, points: &[Point<f64>]) -> usize {
    let radius = Radius::new(RADIUS).unwrap();
    let mut found = 0;
    for &centre in &points[..QUERIES] {
        tree.visit_within(centre, &radius, |_| found += 1);
    }
    found
}

#[divan::bench(args = ORDERS, sample_count = 20)]
fn edges_build(bencher: Bencher, order: Order) {
    bencher.bench(|| RTree::with_order(0..EDGES.len(), |&index| EDGES[index], order));
}

#[divan::bench(args = ORDERS, sample_count = 10, sample_size = 1)]
fn edges_query_every_edge(bencher: Bencher, order: Order) {
    let tree = RTree::with_order(0..EDGES.len(), |&index| EDGES[index], order);
    bencher.bench(|| {
        let mut found = 0usize;
        for edge in EDGES.iter() {
            tree.visit(edge, |_| found += 1);
        }
        found
    });
}

#[divan::bench(args = ORDERS, sample_count = 20)]
fn uniform_build(bencher: Bencher, order: Order) {
    bencher.bench(|| point_tree(&UNIFORM, order));
}

#[divan::bench(args = ORDERS, sample_count = 20)]
fn uniform_box_queries(bencher: Bencher, order: Order) {
    let tree = point_tree(&UNIFORM, order);
    bencher.bench(|| box_queries(&tree, &UNIFORM));
}

#[divan::bench(args = ORDERS, sample_count = 20)]
fn uniform_radius_queries(bencher: Bencher, order: Order) {
    let tree = point_tree(&UNIFORM, order);
    bencher.bench(|| radius_queries(&tree, &UNIFORM));
}

#[divan::bench(args = ORDERS, sample_count = 20)]
fn clustered_build(bencher: Bencher, order: Order) {
    bencher.bench(|| point_tree(&CLUSTERED, order));
}

#[divan::bench(args = ORDERS, sample_count = 20)]
fn clustered_box_queries(bencher: Bencher, order: Order) {
    let tree = point_tree(&CLUSTERED, order);
    bencher.bench(|| box_queries(&tree, &CLUSTERED));
}

#[divan::bench(args = ORDERS, sample_count = 20)]
fn clustered_radius_queries(bencher: Bencher, order: Order) {
    let tree = point_tree(&CLUSTERED, order);
    bencher.bench(|| radius_queries(&tree, &CLUSTERED));
}
