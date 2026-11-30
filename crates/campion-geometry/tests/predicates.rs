//! The predicates against an exact-rational oracle, on generated `i64` and
//! `f64` inputs that favour collinear, touching, zero-length and nearly
//! collinear cases.

use std::cmp::Ordering;

use campion_geometry::{
    BoundingBox, Coordinate, CoordinateError, LineSegment, MAX_F64_MAGNITUDE, MAX_I64_COORDINATE, MIN_F64_MAGNITUDE,
    Orientation, Point, orientation,
};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{Signed, Zero};
use proptest::prelude::*;

/// A coordinate type with its exact rational value.
trait Exact: Coordinate {
    fn rational(self) -> BigRational;
}

impl Exact for i64 {
    fn rational(self) -> BigRational {
        BigRational::from_integer(BigInt::from(self))
    }
}

impl Exact for f64 {
    fn rational(self) -> BigRational {
        BigRational::from_float(self).expect("accepted coordinates are finite")
    }
}

/// A point with exact rational coordinates.
#[derive(Clone, PartialEq)]
struct RationalPoint {
    x: BigRational,
    y: BigRational,
}

impl RationalPoint {
    fn of<T: Exact>(point: Point<T>) -> Self {
        Self {
            x: point.x().rational(),
            y: point.y().rational(),
        }
    }

    fn minus(&self, other: &Self) -> Self {
        Self {
            x: &self.x - &other.x,
            y: &self.y - &other.y,
        }
    }

    fn cross(&self, other: &Self) -> BigRational {
        &self.x * &other.y - &self.y * &other.x
    }

    fn dot(&self, other: &Self) -> BigRational {
        &self.x * &other.x + &self.y * &other.y
    }
}

fn oracle_orientation<T: Exact>(a: Point<T>, b: Point<T>, c: Point<T>) -> Orientation {
    let (a, b, c) = (RationalPoint::of(a), RationalPoint::of(b), RationalPoint::of(c));
    match b.minus(&a).cross(&c.minus(&a)).cmp(&BigRational::zero()) {
        Ordering::Less => Orientation::Clockwise,
        Ordering::Equal => Orientation::Collinear,
        Ordering::Greater => Orientation::CounterClockwise,
    }
}

/// Returns whether `point` lies on the segment from `start` to `end`.
fn oracle_on_segment(point: &RationalPoint, start: &RationalPoint, end: &RationalPoint) -> bool {
    let along = end.minus(start);
    let offset = point.minus(start);
    if along.x.is_zero() && along.y.is_zero() {
        return point == start;
    }
    let projection = offset.dot(&along);
    offset.cross(&along).is_zero() && !projection.is_negative() && projection <= along.dot(&along)
}

/// Decides intersection by solving for the crossing point's parameters, and
/// by end points lying on the other segment when the segments are parallel.
fn oracle_intersects<T: Exact>(first: LineSegment<T>, second: LineSegment<T>) -> bool {
    let (p1, p2) = (RationalPoint::of(first.start()), RationalPoint::of(first.end()));
    let (q1, q2) = (RationalPoint::of(second.start()), RationalPoint::of(second.end()));
    let (r, s, offset) = (p2.minus(&p1), q2.minus(&q1), q1.minus(&p1));
    let denominator = r.cross(&s);
    if !denominator.is_zero() {
        let unit = |value: BigRational| !value.is_negative() && value <= BigRational::from_integer(1.into());
        return unit(offset.cross(&s) / &denominator) && unit(offset.cross(&r) / &denominator);
    }
    oracle_on_segment(&q1, &p1, &p2)
        || oracle_on_segment(&q2, &p1, &p2)
        || oracle_on_segment(&p1, &q1, &q2)
        || oracle_on_segment(&p2, &q1, &q2)
}

fn oracle_squared_distance<T: Exact>(bounds: BoundingBox<T>, point: Point<T>) -> BigRational {
    let gap = |value: T, min: T, max: T| {
        let (value, min, max) = (value.rational(), min.rational(), max.rational());
        if value < min {
            min - value
        } else if value > max {
            value - max
        } else {
            BigRational::zero()
        }
    };
    let dx = gap(point.x(), bounds.min().x(), bounds.max().x());
    let dy = gap(point.y(), bounds.min().y(), bounds.max().y());
    &dx * &dx + &dy * &dy
}

fn oracle_box_intersects<T: Exact>(first: BoundingBox<T>, second: BoundingBox<T>) -> bool {
    let overlaps = |min1: T, max1: T, min2: T, max2: T| {
        min1.rational().max(min2.rational()) <= max1.rational().min(max2.rational())
    };
    overlaps(first.min().x(), first.max().x(), second.min().x(), second.max().x())
        && overlaps(first.min().y(), first.max().y(), second.min().y(), second.max().y())
}

fn oracle_box_contains<T: Exact>(outer: BoundingBox<T>, inner: BoundingBox<T>) -> bool {
    let within = |value: T, min: T, max: T| min.rational() <= value.rational() && value.rational() <= max.rational();
    [inner.min(), inner.max()].iter().all(|corner| {
        within(corner.x(), outer.min().x(), outer.max().x()) && within(corner.y(), outer.min().y(), outer.max().y())
    })
}

/// Checks every predicate on the four points against the oracle.
fn check_predicates<T: Exact>(points: [Point<T>; 4]) -> Result<(), TestCaseError> {
    let [a, b, c, d] = points;
    prop_assert_eq!(orientation(a, b, c), oracle_orientation(a, b, c));
    prop_assert_eq!(orientation(a, b, d), oracle_orientation(a, b, d));

    let (first, second) = (LineSegment::new(a, b), LineSegment::new(c, d));
    prop_assert_eq!(first.intersects(&second), oracle_intersects(first, second));
    prop_assert_eq!(second.intersects(&first), oracle_intersects(first, second));

    let (first_box, second_box) = (BoundingBox::new(a, b), BoundingBox::new(c, d));
    prop_assert_eq!(
        first_box.intersects(&second_box),
        oracle_box_intersects(first_box, second_box)
    );
    prop_assert_eq!(
        first_box.contains(&second_box),
        oracle_box_contains(first_box, second_box)
    );
    prop_assert_eq!(
        first_box.contains_point(c),
        oracle_box_contains(first_box, BoundingBox::new(c, c))
    );
    prop_assert_eq!(
        first_box.squared_distance(c).cmp(&second_box.squared_distance(a)),
        oracle_squared_distance(first_box, c).cmp(&oracle_squared_distance(second_box, a))
    );
    Ok(())
}

fn point<T: Coordinate>(x: T, y: T) -> Point<T> {
    Point::new(x, y).expect("generated coordinates are accepted")
}

fn four_points<T: Coordinate>(coordinate: impl Strategy<Value = T> + Clone) -> impl Strategy<Value = [Point<T>; 4]> {
    let one = (coordinate.clone(), coordinate).prop_map(|(x, y)| point(x, y));
    [one.clone(), one.clone(), one.clone(), one]
}

/// Accepted `f64` values over the whole exponent range, and zero.
fn wide_f64() -> impl Strategy<Value = f64> + Clone {
    prop_oneof![
        1 => Just(0.0),
        9 => (-1.0..1.0f64, -478..=478i32)
            .prop_map(|(mantissa, exponent)| mantissa * 2f64.powi(exponent))
            .prop_filter("accepted", |value| value.validate().is_ok()),
    ]
}

/// Returns `value` moved `steps` units in the last place.
fn nudged(value: f64, steps: i8) -> f64 {
    let step = |value: f64| if steps < 0 { value.next_down() } else { value.next_up() };
    (0..steps.unsigned_abs()).fold(value, |value, _| step(value))
}

/// Four points where the last two lie on, or a few units in the last place
/// off, the line through the first two: at an end point, between the end
/// points or beyond them.
fn nearly_collinear_points() -> impl Strategy<Value = [Point<f64>; 4]> {
    let coordinate = -1000.0..1000.0f64;
    let parameter = prop_oneof![Just(0.0), Just(1.0), -2.0..2.0f64];
    let on_line = (parameter, -2..=2i8);
    (
        [coordinate.clone(), coordinate.clone(), coordinate.clone(), coordinate],
        on_line.clone(),
        on_line,
    )
        .prop_map(|([ax, ay, bx, by], (t1, nudge1), (t2, nudge2))| {
            let along = |t: f64, nudge: i8| point(nudged(ax + t * (bx - ax), nudge), ay + t * (by - ay));
            [point(ax, ay), point(bx, by), along(t1, nudge1), along(t2, nudge2)]
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    fn small_integer_grids_match_the_oracle(points in four_points(-3..=3i64)) {
        check_predicates(points)?;
    }

    #[test]
    fn integers_up_to_the_bound_match_the_oracle(points in four_points(-MAX_I64_COORDINATE..=MAX_I64_COORDINATE)) {
        check_predicates(points)?;
    }

    #[test]
    fn integers_at_the_bound_match_the_oracle(points in four_points(prop::sample::select(vec![
        -MAX_I64_COORDINATE, -MAX_I64_COORDINATE + 1, 0, MAX_I64_COORDINATE - 1, MAX_I64_COORDINATE,
    ]))) {
        check_predicates(points)?;
    }

    #[test]
    fn small_float_grids_match_the_oracle(points in four_points((-6..=6i32).prop_map(|half| f64::from(half) / 2.0))) {
        check_predicates(points)?;
    }

    #[test]
    fn nearly_collinear_floats_match_the_oracle(points in nearly_collinear_points()) {
        check_predicates(points)?;
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    // Rationals of up to a thousand bits make these cases slow.
    #[test]
    fn floats_of_every_magnitude_match_the_oracle(points in four_points(wide_f64())) {
        check_predicates(points)?;
    }
}

#[test]
fn i64_coordinates_are_accepted_up_to_the_bound() {
    assert_eq!(MAX_I64_COORDINATE, (1 << 62) - 1);
    for accepted in [MAX_I64_COORDINATE, -MAX_I64_COORDINATE, 0] {
        assert_eq!(Point::new(accepted, accepted).map(Point::x), Ok(accepted));
    }
    for rejected in [MAX_I64_COORDINATE + 1, -MAX_I64_COORDINATE - 1, i64::MAX, i64::MIN] {
        assert_eq!(Point::new(0, rejected), Err(CoordinateError::OutOfRange));
    }
}

#[test]
fn extreme_i64_points_are_answered_exactly() {
    let (low, high) = (-MAX_I64_COORDINATE, MAX_I64_COORDINATE);
    let corners = [point(low, low), point(high, high), point(low, high), point(high, low)];
    let span = u128::from(high.abs_diff(low));
    assert_eq!(corners[0].squared_distance(corners[1]), 2 * span * span);
    assert_eq!(
        orientation(corners[0], corners[1], corners[2]),
        Orientation::CounterClockwise
    );
    assert!(LineSegment::new(corners[0], corners[1]).intersects(&LineSegment::new(corners[2], corners[3])));
    let far_box = BoundingBox::new(corners[1], corners[1]);
    assert_eq!(far_box.squared_distance(corners[0]), 2 * span * span);
}

#[test]
fn f64_constructors_reject_nan_infinite_and_out_of_range_values() {
    for rejected in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(Point::new(rejected, 0.0), Err(CoordinateError::NotFinite));
        assert_eq!(Point::new(0.0, rejected), Err(CoordinateError::NotFinite));
    }
    for rejected in [
        MAX_F64_MAGNITUDE.next_up(),
        -MAX_F64_MAGNITUDE.next_up(),
        MIN_F64_MAGNITUDE.next_down(),
        -MIN_F64_MAGNITUDE.next_down(),
        f64::MAX,
        f64::MIN_POSITIVE,
    ] {
        assert_eq!(Point::new(rejected, 0.0), Err(CoordinateError::OutOfRange));
    }
    for accepted in [
        0.0,
        -0.0,
        MAX_F64_MAGNITUDE,
        -MAX_F64_MAGNITUDE,
        MIN_F64_MAGNITUDE,
        -MIN_F64_MAGNITUDE,
    ] {
        assert!(Point::new(accepted, accepted).is_ok());
    }
}

#[test]
fn extreme_f64_points_match_the_oracle() {
    let values = [
        -MAX_F64_MAGNITUDE,
        -MIN_F64_MAGNITUDE,
        0.0,
        MIN_F64_MAGNITUDE,
        MAX_F64_MAGNITUDE,
    ];
    for &ax in &values {
        for &by in &values {
            for &cx in &values {
                let a = point(ax, MIN_F64_MAGNITUDE);
                let b = point(MAX_F64_MAGNITUDE, by);
                let c = point(cx, -MIN_F64_MAGNITUDE);
                let d = point(MIN_F64_MAGNITUDE, -MAX_F64_MAGNITUDE);
                check_predicates([a, b, c, d]).expect("extreme points match the oracle");
            }
        }
    }
}

#[test]
fn equal_squared_distances_compare_equal() {
    let bounds = BoundingBox::new(point(-0.1, -0.1), point(0.1, 0.1));
    let left = bounds.squared_distance(point(-0.3, 0.0));
    let right = bounds.squared_distance(point(0.3, 0.0));
    assert_eq!(left, right);
    assert!(left > bounds.squared_distance(point(0.2, 0.0)));
}
