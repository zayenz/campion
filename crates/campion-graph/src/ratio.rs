use std::fmt::{self, Display, Formatter};

/// An exact rational number with `i128` parts, in lowest terms with a positive
/// denominator, so that two equal values compare equal.
///
/// ```
/// use campion_graph::Ratio;
///
/// let half = Ratio::new(-3, -6).unwrap();
/// assert_eq!((half.numerator(), half.denominator()), (1, 2));
/// assert_eq!(half.to_f64(), 0.5);
/// assert_eq!(Ratio::new(1, 0), None);
/// assert_eq!(Ratio::new(0, i128::MIN), Some(Ratio::from_integer(0)));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Ratio {
    numerator: i128,
    denominator: i128,
}

impl Ratio {
    /// Returns `numerator / denominator` in lowest terms, or `None` if the
    /// denominator is zero, or if a part of the reduced value is `i128::MIN`, whose
    /// sign cannot be moved to the numerator.
    pub fn new(numerator: i128, denominator: i128) -> Option<Self> {
        if denominator == 0 {
            return None;
        }
        if numerator == 0 {
            return Some(Self::from_integer(0));
        }
        // The divisor is at least 1, and at most the magnitude of the denominator. It
        // fits in an `i128` unless both parts are `i128::MIN`, whose ratio is 1.
        let divisor = gcd(numerator.unsigned_abs(), denominator.unsigned_abs());
        let Ok(divisor) = i128::try_from(divisor) else {
            return Some(Self::from_integer(1));
        };
        let (numerator, denominator) = (numerator / divisor, denominator / divisor);
        if denominator > 0 {
            return Some(Self { numerator, denominator });
        }
        Some(Self {
            numerator: numerator.checked_neg()?,
            denominator: denominator.checked_neg()?,
        })
    }

    /// Returns `value / 1`.
    pub const fn from_integer(value: i128) -> Self {
        Self {
            numerator: value,
            denominator: 1,
        }
    }

    /// Returns the numerator, which carries the sign.
    pub const fn numerator(self) -> i128 {
        self.numerator
    }

    /// Returns the denominator, which is positive.
    pub const fn denominator(self) -> i128 {
        self.denominator
    }

    /// Returns the nearest `f64` to each part, divided, which can differ from the
    /// nearest `f64` to the value by rounding.
    pub fn to_f64(self) -> f64 {
        self.numerator as f64 / self.denominator as f64
    }
}

/// Writes `n/d`, or just `n` when the denominator is 1.
impl Display for Ratio {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        if self.denominator == 1 {
            write!(formatter, "{}", self.numerator)
        } else {
            write!(formatter, "{}/{}", self.numerator, self.denominator)
        }
    }
}

/// Returns the greatest common divisor by Euclid's algorithm, with `gcd(0, b) = b`.
fn gcd(mut first: u128, mut second: u128) -> u128 {
    while second != 0 {
        (first, second) = (second, first % second);
    }
    first
}
