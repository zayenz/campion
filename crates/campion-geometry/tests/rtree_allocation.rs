//! Shows that R-tree queries allocate nothing. This binary installs the
//! counting allocator, so it holds only what needs it.

use campion_geometry::{BoundingBox, Coordinate, Order, Point, RTree, Radius};
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

fn point<T: Coordinate>(x: T, y: T) -> Point<T> {
    Point::new(x, y).unwrap()
}

#[test]
fn queries_do_not_allocate() {
    let integer_points: Vec<_> = (0..1000).map(|index| point(index % 37, index / 37)).collect();
    let float_points: Vec<_> = integer_points
        .iter()
        .map(|integer| point(integer.x() as f64 / 3.0, integer.y() as f64 / 3.0))
        .collect();
    for order in [Order::WidthFirst, Order::Centre] {
        let integer_tree = RTree::with_order(&integer_points, |&&point| BoundingBox::new(point, point), order);
        let float_tree = RTree::with_order(&float_points, |&&point| BoundingBox::new(point, point), order);
        let integer_query = BoundingBox::new(point(3, 3), point(20, 9));
        let float_query = BoundingBox::new(point(1.0, 1.0), point(6.5, 3.0));
        let integer_radius = Radius::new(5).unwrap();
        let float_radius = Radius::new(1.7).unwrap();
        let mut found = 0;

        let allocations = allocations_in(|| {
            integer_tree.visit(&integer_query, |_| found += 1);
            integer_tree.visit_within(point(10, 10), &integer_radius, |_| found += 1);
            float_tree.visit(&float_query, |_| found += 1);
            float_tree.visit_within(point(3.3, 3.3), &float_radius, |_| found += 1);
        });

        assert_eq!(allocations, 0, "{order:?}");
        assert!(found > 0);
    }
}
