//! How cost tokens and scales convert between a file and a cost type.

use std::io;
use std::num::{IntErrorKind, ParseIntError};
use std::str::FromStr;

use campion_core::{Cost, HeapLex, Lex};

use super::{ReadError, ReadErrorKind};
use crate::formats::DEFAULT_DIGITS;
use crate::{BuildError, Instance, InstanceBuilder};

pub(super) const INFINITY_TOKEN: &str = "inf";

/// The most fraction digits that an exact `i128` value can use, as 10 to this
/// power is the highest power of ten that fits it.
const MAX_EXACT_DIGITS: usize = 38;

/// 2^63. Every whole `f64` of smaller magnitude fits in `i64`.
const I64_LIMIT: f64 = 9_223_372_036_854_775_808.0;

/// 2^127. Every whole `f64` of smaller magnitude fits in `i128`.
const I128_LIMIT: f64 = 170_141_183_460_469_231_731_687_303_715_884_105_728.0;

/// A cost type that instance files can hold: `i64`, `i128`, `f64`, [`Lex`]
/// or [`HeapLex`]. Only the `.pbqp` format holds the two lexicographic types.
pub trait FileCost: Cost + Conversion {}

impl FileCost for i64 {}
impl FileCost for i128 {}
impl<const K: usize> FileCost for Lex<K> {}
impl FileCost for HeapLex {}
impl FileCost for f64 {}

/// How a file writes its costs. In a `.pbqp` file, `cost int` and `cost decimal 0`
/// allow the same costs, but only decimal and float costs scale to the default
/// digits. Lexicographic costs are vectors of `width` integers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CostFormat {
    Int,
    Decimal { digits: u32 },
    Float,
    Lex { width: usize },
}

impl CostFormat {
    /// Returns the most fraction digits a scalar exact cost may have, or
    /// `None` if costs are floats. Lexicographic costs have no scalar form.
    fn max_fraction(self) -> Result<Option<u32>, ReadErrorKind> {
        match self {
            Self::Int => Ok(Some(0)),
            Self::Decimal { digits } => Ok(Some(digits)),
            Self::Float => Ok(None),
            Self::Lex { width } => Err(ReadErrorKind::LexCosts { width }),
        }
    }
}

/// The conversions behind [`FileCost`]. This trait sits in a private module, so
/// nothing outside the crate can implement `FileCost`.
pub trait Conversion: Cost {
    /// Returns the scale of an instance read from `format`, where `requested`
    /// is the scale the caller asked for.
    fn target_digits(format: CostFormat, requested: Option<u32>) -> u32;

    /// Refuses a file whose costs `format` describes if this type cannot hold
    /// them: a scalar type refuses `cost lex` files, both lexicographic types
    /// refuse scalar files, and `Lex` also refuses wider vectors.
    fn check_format(format: CostFormat) -> Result<(), ReadErrorKind> {
        format.max_fraction().map(|_| ())
    }

    /// Starts an instance with the scale from [`target_digits`](Self::target_digits).
    fn builder(digits: u32) -> Result<InstanceBuilder<Self>, BuildError>;

    /// Adds two finite costs, or returns `None` if this type cannot hold the
    /// sum as a finite cost.
    fn finite_sum(self, other: Self) -> Option<Self>;

    /// Converts a finite cost token to this type at the scale `digits`.
    fn parse_finite(token: &str, format: CostFormat, digits: u32) -> Result<Self, ReadErrorKind>;

    /// Converts a finite float to this type at the scale `digits`. `token` names
    /// the entry of the file that gave the float.
    fn from_float(value: f64, token: &str, digits: u32) -> Result<Self, ReadErrorKind>;

    /// Returns the scale with which a writer writes `instance`'s costs: its
    /// digits, or for lexicographic costs the width that [`write_finite`](Self::write_finite) writes.
    fn written_scale(instance: &Instance<Self>) -> u32 {
        instance.digits()
    }

    /// Returns the cost line of an instance with the scale `digits`.
    fn cost_line(digits: u32) -> String;

    /// Writes a finite cost at the scale `digits`.
    fn write_finite(&self, digits: u32, out: &mut impl io::Write) -> io::Result<()>;

    /// Returns a finite cost as an integer, if it is one. An `f64` must also
    /// be below 2⁶³ in magnitude.
    fn to_integer(&self) -> Option<i128>;
}

/// Refuses a target that cannot hold the costs of a file in `format`, as
/// [`Conversion::check_format`] does, before any cost is read. A file of
/// infinite costs alone, or of none, gets the same refusal as any other.
pub(super) fn check_target<C: FileCost>(format: CostFormat) -> Result<(), ReadError> {
    C::check_format(format).map_err(|kind| ReadError { line: None, kind })
}

/// Converts a cost token, which may be infinity, to `C` at the scale `digits`.
pub(super) fn parse_cost<C: FileCost>(token: &str, format: CostFormat, digits: u32) -> Result<C, ReadErrorKind> {
    if token == INFINITY_TOKEN {
        return Ok(C::INFINITY);
    }
    C::parse_finite(token, format, digits)
}

/// Writes a cost, which may be infinity, at the scale `digits`.
pub(super) fn write_cost<C: FileCost>(cost: &C, digits: u32, out: &mut impl io::Write) -> io::Result<()> {
    if cost.is_infinite() {
        return write!(out, "{INFINITY_TOKEN}");
    }
    cost.write_finite(digits, out)
}

/// Returns the fraction digits of an exact cost token, without trailing zeros.
pub(super) fn fraction_digits(token: &str) -> Result<u32, ReadErrorKind> {
    let fraction = ExactToken::parse(token, u32::MAX)?.fraction.trim_end_matches('0');
    if fraction.len() > MAX_EXACT_DIGITS {
        return Err(out_of_range(token));
    }
    Ok(fraction.len() as u32)
}

/// Returns an exact cost token as an integer that counts units of 10 to the
/// power of `-digits`, whatever the target cost type.
pub(super) fn exact_value(token: &str, digits: u32) -> Result<i128, ReadErrorKind> {
    ExactToken::parse(token, u32::MAX)?.scaled(token, digits)
}

/// Writes `value`, which counts units of 10 to the power of `-digits`.
pub(super) fn write_scaled(value: i128, digits: u32, out: &mut impl io::Write) -> io::Result<()> {
    if digits == 0 {
        return write!(out, "{value}");
    }
    let sign = if value < 0 { "-" } else { "" };
    let digits = digits as usize;
    // One digit more than the fraction, so that the whole part is never empty.
    let magnitude = format!("{:0width$}", value.unsigned_abs(), width = digits + 1);
    let (whole, fraction) = magnitude.split_at(magnitude.len() - digits);
    write!(out, "{sign}{whole}.{fraction}")
}

impl Conversion for i64 {
    fn target_digits(format: CostFormat, requested: Option<u32>) -> u32 {
        integer_target_digits(format, requested)
    }

    fn builder(digits: u32) -> Result<InstanceBuilder<Self>, BuildError> {
        let mut builder = Instance::<Self>::builder();
        builder.set_digits(digits)?;
        Ok(builder)
    }

    fn finite_sum(self, other: Self) -> Option<Self> {
        self.checked_add(other).filter(|sum| !Cost::is_infinite(sum))
    }

    fn parse_finite(token: &str, format: CostFormat, digits: u32) -> Result<Self, ReadErrorKind> {
        match format.max_fraction()? {
            Some(max_fraction) => below_sentinel(ExactToken::parse(token, max_fraction)?.scaled(token, digits)?, token),
            None => Self::from_float(parse_float(token)?, token, digits),
        }
    }

    fn from_float(value: f64, token: &str, digits: u32) -> Result<Self, ReadErrorKind> {
        below_sentinel(rounded(value, token, digits, I64_LIMIT)? as i64, token)
    }

    fn cost_line(digits: u32) -> String {
        integer_cost_line(digits)
    }

    fn write_finite(&self, digits: u32, out: &mut impl io::Write) -> io::Result<()> {
        write_scaled((*self).into(), digits, out)
    }

    fn to_integer(&self) -> Option<i128> {
        Some((*self).into())
    }
}

/// Mirrors `i64`, with the wider range and the same scale rules.
impl Conversion for i128 {
    fn target_digits(format: CostFormat, requested: Option<u32>) -> u32 {
        integer_target_digits(format, requested)
    }

    fn builder(digits: u32) -> Result<InstanceBuilder<Self>, BuildError> {
        let mut builder = Instance::<Self>::builder();
        builder.set_digits(digits)?;
        Ok(builder)
    }

    fn finite_sum(self, other: Self) -> Option<Self> {
        self.checked_add(other).filter(|sum| !Cost::is_infinite(sum))
    }

    fn parse_finite(token: &str, format: CostFormat, digits: u32) -> Result<Self, ReadErrorKind> {
        match format.max_fraction()? {
            Some(max_fraction) => below_sentinel(ExactToken::parse(token, max_fraction)?.scaled(token, digits)?, token),
            None => Self::from_float(parse_float(token)?, token, digits),
        }
    }

    fn from_float(value: f64, token: &str, digits: u32) -> Result<Self, ReadErrorKind> {
        below_sentinel(rounded(value, token, digits, I128_LIMIT)? as i128, token)
    }

    fn cost_line(digits: u32) -> String {
        integer_cost_line(digits)
    }

    fn write_finite(&self, digits: u32, out: &mut impl io::Write) -> io::Result<()> {
        write_scaled(*self, digits, out)
    }

    fn to_integer(&self) -> Option<i128> {
        Some(*self)
    }
}

fn integer_target_digits(format: CostFormat, requested: Option<u32>) -> u32 {
    requested.unwrap_or(match format {
        CostFormat::Int | CostFormat::Lex { .. } => 0,
        CostFormat::Decimal { .. } | CostFormat::Float => DEFAULT_DIGITS,
    })
}

fn integer_cost_line(digits: u32) -> String {
    match digits {
        0 => "cost int".into(),
        digits => format!("cost decimal {digits}"),
    }
}

impl Conversion for f64 {
    fn target_digits(_format: CostFormat, _requested: Option<u32>) -> u32 {
        0
    }

    fn builder(_digits: u32) -> Result<InstanceBuilder<Self>, BuildError> {
        Ok(Instance::builder())
    }

    fn finite_sum(self, other: Self) -> Option<Self> {
        let sum = self + other;
        sum.is_finite().then_some(sum)
    }

    fn parse_finite(token: &str, format: CostFormat, _digits: u32) -> Result<Self, ReadErrorKind> {
        if let Some(max_fraction) = format.max_fraction()? {
            ExactToken::parse(token, max_fraction)?;
        }
        parse_float(token)
    }

    fn from_float(value: f64, _token: &str, _digits: u32) -> Result<Self, ReadErrorKind> {
        Ok(value)
    }

    fn cost_line(_digits: u32) -> String {
        "cost float".into()
    }

    fn write_finite(&self, _digits: u32, out: &mut impl io::Write) -> io::Result<()> {
        write!(out, "{self}")
    }

    fn to_integer(&self) -> Option<i128> {
        (self.fract() == 0.0 && self.abs() < I64_LIMIT).then_some(*self as i128)
    }
}

/// Lexicographic costs, which only `cost lex W` files hold: a finite cost
/// is one token of `W` comma-separated integers, padded with zeros up to
/// `K`. The scale is the width `W`, and no costs are ever scaled.
impl<const K: usize> Conversion for Lex<K> {
    fn target_digits(_format: CostFormat, _requested: Option<u32>) -> u32 {
        0
    }

    fn builder(_digits: u32) -> Result<InstanceBuilder<Self>, BuildError> {
        Ok(Instance::builder())
    }

    fn check_format(format: CostFormat) -> Result<(), ReadErrorKind> {
        match format {
            CostFormat::Lex { width } if width > K => Err(ReadErrorKind::LexWidth { width, capacity: K }),
            CostFormat::Lex { .. } => Ok(()),
            _ => Err(ReadErrorKind::ScalarCosts),
        }
    }

    fn finite_sum(self, other: Self) -> Option<Self> {
        let (first, second) = (self.to_array(), other.to_array());
        let mut sum = [0; K];
        for (component, (a, b)) in sum.iter_mut().zip(first.into_iter().zip(second)) {
            *component = a.checked_add(b)?;
        }
        Some(Lex::new(sum)).filter(|sum| !sum.is_infinite())
    }

    fn parse_finite(token: &str, format: CostFormat, _digits: u32) -> Result<Self, ReadErrorKind> {
        let CostFormat::Lex { width } = format else {
            return Err(ReadErrorKind::ScalarCosts);
        };
        if width > K {
            return Err(ReadErrorKind::LexWidth { width, capacity: K });
        }
        let components = parse_components(token, width)?;
        let cost = Self::padded(&components).expect("the width fits K");
        below_sentinel(cost, token)
    }

    fn from_float(_value: f64, _token: &str, _digits: u32) -> Result<Self, ReadErrorKind> {
        Err(ReadErrorKind::ScalarCosts)
    }

    /// Returns the smallest width that holds every finite cost's nonzero
    /// components, at least 1, so the file does not depend on `K`.
    fn written_scale(instance: &Instance<Self>) -> u32 {
        let used = |cost: &Self| {
            cost.to_array()
                .iter()
                .rposition(|&component| component != 0)
                .map_or(1, |last| last + 1)
        };
        original_costs(instance)
            .filter(|cost| !cost.is_infinite())
            .map(used)
            .max()
            .unwrap_or(1) as u32
    }

    fn cost_line(width: u32) -> String {
        format!("cost lex {width}")
    }

    fn write_finite(&self, width: u32, out: &mut impl io::Write) -> io::Result<()> {
        write_components(&self.to_array()[..width as usize], out)
    }

    fn to_integer(&self) -> Option<i128> {
        None
    }
}

/// Lexicographic costs of a run-time width, which only `cost lex W` files
/// hold: a finite cost has the file's `W` components, for any `W`. The scale
/// is the width `W`, and no costs are ever scaled.
impl Conversion for HeapLex {
    fn target_digits(_format: CostFormat, _requested: Option<u32>) -> u32 {
        0
    }

    fn builder(_digits: u32) -> Result<InstanceBuilder<Self>, BuildError> {
        Ok(Instance::builder())
    }

    fn check_format(format: CostFormat) -> Result<(), ReadErrorKind> {
        match format {
            CostFormat::Lex { .. } => Ok(()),
            _ => Err(ReadErrorKind::ScalarCosts),
        }
    }

    fn finite_sum(self, other: Self) -> Option<Self> {
        match (self.components()?, other.components()?) {
            ([], _) => Some(other),
            (_, []) => Some(self),
            (first, second) => {
                let sum = (first.iter().zip(second))
                    .map(|(a, b)| a.checked_add(*b))
                    .collect::<Option<Vec<i64>>>()?;
                Some(Self::new(sum)).filter(|sum| !sum.is_infinite())
            }
        }
    }

    fn parse_finite(token: &str, format: CostFormat, _digits: u32) -> Result<Self, ReadErrorKind> {
        let CostFormat::Lex { width } = format else {
            return Err(ReadErrorKind::ScalarCosts);
        };
        below_sentinel(Self::new(parse_components(token, width)?), token)
    }

    fn from_float(_value: f64, _token: &str, _digits: u32) -> Result<Self, ReadErrorKind> {
        Err(ReadErrorKind::ScalarCosts)
    }

    /// Returns the width that the instance's finite costs share, or 1 if none
    /// has a width.
    fn written_scale(instance: &Instance<Self>) -> u32 {
        original_costs(instance)
            .filter(|cost| !cost.is_infinite())
            .filter_map(Cost::components)
            .map(<[i64]>::len)
            .find(|&width| width > 0)
            .unwrap_or(1) as u32
    }

    fn cost_line(width: u32) -> String {
        format!("cost lex {width}")
    }

    fn write_finite(&self, width: u32, out: &mut impl io::Write) -> io::Result<()> {
        match self.components() {
            Some(components @ [_, ..]) => write_components(components, out),
            _ => write_components(&vec![0; width as usize], out),
        }
    }

    fn to_integer(&self) -> Option<i128> {
        None
    }
}

/// Returns the original costs of `instance`: those of its nodes, then those of
/// its edges.
fn original_costs<C: Cost>(instance: &Instance<C>) -> impl Iterator<Item = &C> {
    let vectors = (instance.nodes().iter()).map(|node| instance.vector(node.original_costs()));
    let matrices = (instance.edges().iter()).map(|edge| instance.matrix(edge.original_matrix()).costs());
    vectors.chain(matrices).flatten()
}

/// Writes the components of a lexicographic cost as one token.
fn write_components(components: &[i64], out: &mut impl io::Write) -> io::Result<()> {
    for (index, component) in components.iter().enumerate() {
        if index > 0 {
            write!(out, ",")?;
        }
        write!(out, "{component}")?;
    }
    Ok(())
}

/// Parses the lexicographic cost `token`, which must have `width` components.
fn parse_components(token: &str, width: usize) -> Result<Vec<i64>, ReadErrorKind> {
    let components = token
        .split(',')
        .map(|component| parse_component(component, token))
        .collect::<Result<Vec<i64>, _>>()?;
    if components.len() != width {
        return Err(invalid(token));
    }
    Ok(components)
}

/// Parses one component of the lexicographic cost `token`.
fn parse_component(component: &str, token: &str) -> Result<i64, ReadErrorKind> {
    component.parse().map_err(|error: ParseIntError| match error.kind() {
        IntErrorKind::PosOverflow | IntErrorKind::NegOverflow => out_of_range(token),
        _ => invalid(token),
    })
}

/// A token of an exact cost format, split into its parts.
struct ExactToken<'a> {
    sign: &'a str,
    whole: &'a str,
    fraction: &'a str,
}

impl<'a> ExactToken<'a> {
    /// Splits `token`, which may have at most `max_fraction` fraction digits.
    fn parse(token: &'a str, max_fraction: u32) -> Result<Self, ReadErrorKind> {
        let unsigned = token.trim_start_matches(['+', '-']);
        let sign = &token[..token.len() - unsigned.len()];
        let (whole, fraction) = unsigned
            .split_once('.')
            .map_or((unsigned, None), |(whole, fraction)| (whole, Some(fraction)));
        let is_digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
        let is_valid = sign.len() <= 1
            && is_digits(whole)
            && fraction.is_none_or(|fraction| is_digits(fraction) && fraction.len() <= max_fraction as usize);
        if !is_valid {
            return Err(invalid(token));
        }
        Ok(Self {
            sign,
            whole,
            fraction: fraction.unwrap_or(""),
        })
    }

    /// Returns the cost times 10 to the power of `digits`, or an error if that
    /// is not an integer in the range of `T`. Nothing is rounded.
    fn scaled<T: FromStr>(&self, token: &str, digits: u32) -> Result<T, ReadErrorKind> {
        let digits = digits as usize;
        let fraction = self.fraction.trim_end_matches('0');
        if fraction.len() > digits {
            return Err(ReadErrorKind::CostPrecision { token: token.into() });
        }
        format!("{}{}{fraction:0<digits$}", self.sign, self.whole)
            .parse()
            .map_err(|_| out_of_range(token))
    }
}

/// Parses a finite float. `str::parse` also accepts words such as `nan`, which
/// the format does not.
pub(super) fn parse_float(token: &str) -> Result<f64, ReadErrorKind> {
    let is_numeric = token
        .bytes()
        .all(|byte| byte.is_ascii_digit() || matches!(byte, b'+' | b'-' | b'.' | b'e' | b'E'));
    if !is_numeric {
        return Err(invalid(token));
    }
    let value: f64 = token.parse().map_err(|_| invalid(token))?;
    if !value.is_finite() {
        return Err(out_of_range(token));
    }
    Ok(value)
}

/// Scales a float by 10 to the power of `digits` and rounds to the nearest
/// integer, which is whole and below `limit` in magnitude, so that it casts
/// exactly to the integer type whose limit that is.
fn rounded(value: f64, token: &str, digits: u32, limit: f64) -> Result<f64, ReadErrorKind> {
    let scaled = (value * 10_f64.powi(digits as i32)).round();
    if scaled.abs() >= limit {
        return Err(out_of_range(token));
    }
    Ok(scaled)
}

/// Refuses a finite cost that would turn into the infinity sentinel.
fn below_sentinel<C: Cost>(cost: C, token: &str) -> Result<C, ReadErrorKind> {
    if cost.is_infinite() {
        return Err(out_of_range(token));
    }
    Ok(cost)
}

fn invalid(token: &str) -> ReadErrorKind {
    ReadErrorKind::InvalidCost { token: token.into() }
}

fn out_of_range(token: &str) -> ReadErrorKind {
    ReadErrorKind::CostOutOfRange { token: token.into() }
}
