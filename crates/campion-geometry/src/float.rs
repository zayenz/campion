//! Exact `f64` predicates through floating-point expansions, after Shewchuk,
//! "Adaptive Precision Floating-Point Arithmetic and Fast Robust Geometric
//! Predicates" (Discrete & Computational Geometry 18, 1997).
//!
//! An expansion represents a number exactly as a sum of `f64` components that
//! do not overlap, smallest first, so its sign is the sign of its last
//! component. The sums and products below are exact because accepted
//! coordinates keep every product far from overflow and make its rounding
//! error representable (see [`MIN_F64_MAGNITUDE`](crate::MIN_F64_MAGNITUDE)).

use std::cmp::Ordering;

use crate::point::{Orientation, Point};

/// Returns the orientation of `c` relative to the line from `a` to `b`.
///
/// The rounded determinant decides when it exceeds Shewchuk's error bound,
/// which is nearly always; only nearly collinear points take the exact sum.
pub(crate) fn orientation(a: Point<f64>, b: Point<f64>, c: Point<f64>) -> Orientation {
    let left = (a.x() - c.x()) * (b.y() - c.y());
    let right = (a.y() - c.y()) * (b.x() - c.x());
    let determinant = left - right;
    // Shewchuk's ccwerrboundA: (3 + 16ε)ε with ε = 2^−53.
    const ERROR_BOUND_FACTOR: f64 = (3.0 + 16.0 * f64::EPSILON / 2.0) * f64::EPSILON / 2.0;
    if determinant.abs() > ERROR_BOUND_FACTOR * (left.abs() + right.abs()) {
        return Orientation::from_sign(sign(determinant));
    }
    exact_orientation(a, b, c)
}

/// Returns the orientation from the exact sum of the six products of the
/// expanded determinant.
fn exact_orientation(a: Point<f64>, b: Point<f64>, c: Point<f64>) -> Orientation {
    let mut determinant = Expansion::<12>::new();
    determinant.add_product(a.x(), b.y());
    determinant.add_product(-a.x(), c.y());
    determinant.add_product(-a.y(), b.x());
    determinant.add_product(a.y(), c.x());
    determinant.add_product(b.x(), c.y());
    determinant.add_product(-b.y(), c.x());
    Orientation::from_sign(determinant.sign())
}

/// Returns the exact squared distance between `a` and `b`.
pub(crate) fn squared_distance(a: Point<f64>, b: Point<f64>) -> SquaredF64 {
    let mut sum = Expansion::new();
    for (to, from) in [(b.x(), a.x()), (b.y(), a.y())] {
        // The gap is exactly high + low, so its square is high² + 2·high·low + low².
        let (high, low) = two_sum(to, -from);
        sum.add_product(high, high);
        sum.add_product(2.0 * high, low);
        sum.add_product(low, low);
    }
    SquaredF64 { sum }
}

/// Returns the exact square of `value`.
pub(crate) fn square(value: f64) -> SquaredF64 {
    let mut sum = Expansion::new();
    sum.add_product(value, value);
    SquaredF64 { sum }
}

/// An exact squared distance between two `f64` points, which compares exactly.
#[derive(Debug, Clone, Copy)]
pub struct SquaredF64 {
    sum: Expansion<12>,
}

impl Ord for SquaredF64 {
    fn cmp(&self, other: &Self) -> Ordering {
        let mut difference = Expansion::<24>::new();
        for &component in self.sum.components() {
            difference.add(component);
        }
        for &component in other.sum.components() {
            difference.add(-component);
        }
        difference.sign()
    }
}

impl PartialOrd for SquaredF64 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for SquaredF64 {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for SquaredF64 {}

/// A number held exactly as at most `N` nonzero, nonoverlapping components in
/// increasing magnitude; each [`add`](Self::add) adds at most one component.
#[derive(Debug, Clone, Copy)]
struct Expansion<const N: usize> {
    components: [f64; N],
    len: usize,
}

impl<const N: usize> Expansion<N> {
    fn new() -> Self {
        Self {
            components: [0.0; N],
            len: 0,
        }
    }

    fn components(&self) -> &[f64] {
        &self.components[..self.len]
    }

    /// Adds `value` exactly, by Shewchuk's GROW-EXPANSION with zero
    /// elimination.
    fn add(&mut self, value: f64) {
        let mut carry = value;
        let mut len = 0;
        for index in 0..self.len {
            let (sum, error) = two_sum(carry, self.components[index]);
            if error != 0.0 {
                self.components[len] = error;
                len += 1;
            }
            carry = sum;
        }
        if carry != 0.0 {
            self.components[len] = carry;
            len += 1;
        }
        self.len = len;
    }

    /// Adds the product `a` × `b` exactly.
    fn add_product(&mut self, a: f64, b: f64) {
        let product = a * b;
        self.add(a.mul_add(b, -product));
        self.add(product);
    }

    /// Returns the sign of the number, that of its largest component.
    fn sign(&self) -> Ordering {
        self.components()
            .last()
            .map_or(Ordering::Equal, |&largest| sign(largest))
    }
}

/// Returns the sign of `value`, which is finite.
fn sign(value: f64) -> Ordering {
    value.partial_cmp(&0.0).expect("the predicates form only finite values")
}

/// Returns the rounded sum of `a` and `b` and its exact rounding error, by
/// Knuth's TWO-SUM.
fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let sum = a + b;
    let b_rounded = sum - a;
    let a_rounded = sum - b_rounded;
    (sum, (a - a_rounded) + (b - b_rounded))
}
