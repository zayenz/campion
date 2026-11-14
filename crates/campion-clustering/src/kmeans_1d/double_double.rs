//! Double-double arithmetic: a value held as the unevaluated sum of two `f64`, which
//! carries about 106 bits of precision.
//!
//! The algorithms are those of Hida, Li and Bailey's QD library ("Library for
//! double-double and quad-double arithmetic", 2007): addition by error-free `two_sum`
//! and multiplication by a fused multiply-add.

use std::ops::{Add, Mul, Neg, Sub};

/// A value `high + low`, where `low` is at most half an ulp of `high`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct DoubleDouble {
    high: f64,
    low: f64,
}

impl DoubleDouble {
    pub(super) const ZERO: Self = Self { high: 0.0, low: 0.0 };

    /// Returns `first × second` exactly, unless it overflows or underflows.
    pub(super) fn product(first: f64, second: f64) -> Self {
        let high = first * second;
        let low = first.mul_add(second, -high);
        Self { high, low }
    }

    /// Returns the nearest `f64`.
    pub(super) fn to_f64(self) -> f64 {
        self.high
    }

    /// Returns `high + low` with `low` within half an ulp of `high`, assuming that
    /// `|high| ≥ |low|`.
    fn normalised(high: f64, low: f64) -> Self {
        let sum = high + low;
        Self {
            high: sum,
            low: low - (sum - high),
        }
    }
}

impl From<f64> for DoubleDouble {
    fn from(value: f64) -> Self {
        Self { high: value, low: 0.0 }
    }
}

/// Returns `first + second` as a rounded sum and its exact rounding error.
fn two_sum(first: f64, second: f64) -> (f64, f64) {
    let sum = first + second;
    let second_part = sum - first;
    let error = (first - (sum - second_part)) + (second - second_part);
    (sum, error)
}

impl Add for DoubleDouble {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        let (high, high_error) = two_sum(self.high, other.high);
        let (low, low_error) = two_sum(self.low, other.low);
        let partial = Self::normalised(high, high_error + low);
        Self::normalised(partial.high, partial.low + low_error)
    }
}

impl Neg for DoubleDouble {
    type Output = Self;

    fn neg(self) -> Self {
        Self {
            high: -self.high,
            low: -self.low,
        }
    }
}

impl Sub for DoubleDouble {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        self + -other
    }
}

impl Mul for DoubleDouble {
    type Output = Self;

    fn mul(self, other: Self) -> Self {
        let product = Self::product(self.high, other.high);
        let cross = self.high * other.low + self.low * other.high;
        Self::normalised(product.high, product.low + cross)
    }
}
