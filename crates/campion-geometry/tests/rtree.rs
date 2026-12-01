//! The R-tree's box and radius queries against a brute-force scan, on
//! generated `i64` and `f64` inputs in both orders, including empty,
//! single-item and many-duplicate inputs.

use campion_geometry::{BoundingBox, Coordinate, Order, Point, RTree, Radius};
use campion_testkit::property_config;
use proptest::prelude::*;

const ORDERS: [Order; 2] = [Order::WidthFirst, Order::Centre];

/// Returns the indices of `boxes` that the box query `query` finds in a tree
/// over them built in `order`, sorted.
fn tree_hits<T: Coordinate>(boxes: &[BoundingBox<T>], order: Order, query: &BoundingBox<T>) -> Vec<usize> {
    let tree = RTree::with_order(0..boxes.len(), |&index| boxes[index], order);
    let mut hits: Vec<usize> = tree.collect(query).into_iter().copied().collect();
    hits.sort_unstable();
    hits
}

/// Returns the indices of `boxes` within `radius` of `centre` that a tree over
/// them built in `order` visits, sorted.
fn tree_neighbours<T: Coordinate>(
    boxes: &[BoundingBox<T>],
    order: Order,
    centre: Point<T>,
    radius: &Radius<T>,
) -> Vec<usize> {
    let tree = RTree::with_order(0..boxes.len(), |&index| boxes[index], order);
    let mut neighbours = Vec::new();
    tree.visit_within(centre, radius, |&index| neighbours.push(index));
    neighbours.sort_unstable();
    neighbours
}

fn scan_hits<T: Coordinate>(boxes: &[BoundingBox<T>], query: &BoundingBox<T>) -> Vec<usize> {
    (0..boxes.len())
        .filter(|&index| boxes[index].intersects(query))
        .collect()
}

fn scan_neighbours<T: Coordinate>(boxes: &[BoundingBox<T>], centre: Point<T>, radius: T) -> Vec<usize> {
    // Independent of `Coordinate::square`, which `Radius` uses.
    let origin = Point::new(T::ZERO, T::ZERO).unwrap();
    let squared_radius = Point::new(radius, T::ZERO).unwrap().squared_distance(origin);
    (0..boxes.len())
        .filter(|&index| boxes[index].squared_distance(centre) <= squared_radius)
        .collect()
}

fn assert_queries_match_scan<T: Coordinate>(
    boxes: &[BoundingBox<T>],
    query: &BoundingBox<T>,
    centre: Point<T>,
    radius: T,
) {
    let expected_hits = scan_hits(boxes, query);
    let expected_neighbours = scan_neighbours(boxes, centre, radius);
    for order in ORDERS {
        assert_eq!(tree_hits(boxes, order, query), expected_hits, "box query in {order:?}");
        assert_eq!(
            tree_neighbours(boxes, order, centre, &Radius::new(radius).unwrap()),
            expected_neighbours,
            "radius query in {order:?}"
        );
    }
}

/// Integer coordinates on a grid of `side` values, which repeat often when
/// `side` is small.
fn grid_point(side: i64) -> impl Strategy<Value = Point<i64>> {
    (0..side, 0..side).prop_map(|(x, y)| Point::new(x, y).unwrap())
}

fn grid_box(side: i64) -> impl Strategy<Value = BoundingBox<i64>> {
    (grid_point(side), grid_point(side)).prop_map(|(corner, opposite)| BoundingBox::new(corner, opposite))
}

/// Floating-point coordinates on a grid of quarters, so that boxes touch and
/// distances land exactly on the radius, with off-grid values mixed in.
fn float_point() -> impl Strategy<Value = Point<f64>> {
    let coordinate = prop_oneof![(0..40i32).prop_map(|quarters| f64::from(quarters) / 4.0), 0.0..10.0];
    (coordinate.clone(), coordinate).prop_map(|(x, y)| Point::new(x, y).unwrap())
}

fn float_box() -> impl Strategy<Value = BoundingBox<f64>> {
    (float_point(), float_point()).prop_map(|(corner, opposite)| BoundingBox::new(corner, opposite))
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn integer_queries_match_a_scan(
        (boxes, query, centre, radius) in prop_oneof![Just(3i64), Just(1000)].prop_flat_map(|side| (
            prop::collection::vec(grid_box(side), 0..200),
            grid_box(side),
            grid_point(side),
            0..side,
        )),
    ) {
        assert_queries_match_scan(&boxes, &query, centre, radius);
    }

    #[test]
    fn float_queries_match_a_scan(
        boxes in prop::collection::vec(float_box(), 0..200),
        query in float_box(),
        centre in float_point(),
        radius in prop_oneof![(0..20i32).prop_map(|quarters| f64::from(quarters) / 4.0), 0.0..5.0],
    ) {
        assert_queries_match_scan(&boxes, &query, centre, radius);
    }
}

#[test]
fn an_empty_tree_finds_nothing() {
    let everything = BoundingBox::new(Point::new(-10, -10).unwrap(), Point::new(10, 10).unwrap());
    assert_queries_match_scan(&[], &everything, Point::new(0, 0).unwrap(), 100);
}

#[test]
fn a_single_item_is_found_on_its_boundary() {
    let item = BoundingBox::new(Point::new(0.0, 0.0).unwrap(), Point::new(1.0, 1.0).unwrap());
    let touching = BoundingBox::new(Point::new(1.0, 1.0).unwrap(), Point::new(2.0, 2.0).unwrap());
    assert_queries_match_scan(&[item], &touching, Point::new(4.0, 1.0).unwrap(), 3.0);
    assert_eq!(tree_hits(&[item], Order::default(), &touching), [0]);
}

#[test]
fn many_duplicates_are_all_found() {
    let point = Point::new(5, 5).unwrap();
    let boxes = vec![BoundingBox::new(point, point); 100];
    assert_queries_match_scan(&boxes, &BoundingBox::new(point, point), Point::new(5, 8).unwrap(), 3);
    assert_eq!(
        tree_neighbours(&boxes, Order::WidthFirst, point, &Radius::new(0).unwrap()).len(),
        100
    );
}

#[test]
fn a_radius_must_be_a_nonnegative_accepted_coordinate() {
    assert!(Radius::new(-1).is_err());
    assert!(Radius::new(f64::NAN).is_err());
    assert!(Radius::new(f64::INFINITY).is_err());
    assert!(Radius::new(0.0).is_ok());
}
