//! Known costs of manifest entries, and the check of a run against them.

use std::cmp::Ordering;
use std::fmt::{self, Display, Formatter};

use campion_core::{Direction, Status};
use campion_flow::runner::proves_unbounded;
use campion_runner::{CostRole, CostValue, RunRecord};
use serde::{Deserialize, Serialize};

/// The most fraction digits of a [`Decimal`], which is also the most digits an
/// instance can have.
const MAX_FRACTION_DIGITS: usize = 18;

/// The relative difference within which an `f64` cost equals a known value.
/// It is far above the rounding error of summing benchmark-sized `f64` costs,
/// and far below a difference in solution quality worth reporting.
const F64_RELATIVE_TOLERANCE: f64 = 1e-9;

/// What a manifest knows about the cost of an instance, and what that value
/// establishes. Each kind holds a real cost, so a check divides a record's
/// costs by the record's scale first.
///
/// An `i64` or `i128` cost is compared with the value exactly. An `f64` cost equals the
/// value when they differ by at most 1e-9 relative to the larger magnitude, so
/// that rounding in the solver's arithmetic is no contradiction. An `f64`
/// known value is best written with at least ten significant digits, so that
/// the value itself is not rounded beyond the tolerance. A lexicographic cost
/// is compared with a [`Value::Lex`] exactly, as [`Value`] describes.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Known {
    /// The proven optimal cost.
    Optimum(Value),
    /// The best known feasible cost: that of the best solution known. It is an
    /// upper bound on the optimum of a minimising problem and a lower bound on
    /// that of a maximising one. Older manifests write it as `best_bound`.
    #[serde(rename = "best_known", alias = "best_bound")]
    BestFeasible(Value),
    /// A cost that the manifest's own solver produced at an earlier commit, or
    /// any known value of a summary cost, such as a count from another tool. It
    /// establishes nothing about the optimum, so a run is compared with it for
    /// equality only, to catch a change in the solver's result.
    Regression(Value),
}

/// How a run disagrees with its entry's known value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Disagreement {
    /// The run contradicts an optimum or a best known feasible cost, as the
    /// message says.
    Contradiction(String),
    /// The run's cost differs from a regression value, as the message says.
    ChangedRegression(String),
}

impl Known {
    /// Returns whether this value can describe a cost of `role`. A summary has
    /// no optimum, so only a regression value applies to it.
    pub fn applies_to(&self, role: CostRole) -> bool {
        matches!((self, role), (Self::Regression(_), _) | (_, CostRole::Objective))
    }

    /// Describes how `record` disagrees with this value, if it does: a
    /// contradiction of an optimum or a best known feasible cost, as defined
    /// below, or a cost other than a regression value.
    ///
    /// # Panics
    ///
    /// Panics if this value does not [apply](Self::applies_to) to the record's
    /// cost role, which a manifest check refuses before anything runs.
    pub fn disagreement<A, W>(&self, record: &RunRecord<A, W>) -> Option<Disagreement> {
        assert!(
            self.applies_to(record.cost_role),
            "the {self} does not apply to a summary cost"
        );
        match self {
            Self::Regression(value) => regression_change(value, record).map(Disagreement::ChangedRegression),
            Self::Optimum(_) | Self::BestFeasible(_) => self.contradiction(record).map(Disagreement::Contradiction),
        }
    }

    /// Describes how `record` contradicts this optimum or best known feasible
    /// cost, if it does, in the record's direction.
    ///
    /// A recorded cost is always the problem's objective value, such as a
    /// clique's size, so a maximised objective is not negated. The record's
    /// bound lies on the side the solver cannot pass: a lower bound when it
    /// minimises and an upper bound when it maximises. A proven optimum is its
    /// own bound either way.
    ///
    /// A run contradicts the value if it proves infeasibility, proves the cost
    /// unbounded, as a flow network's evidence does, proves optimal a cost worse
    /// than the value, finds a cost better than an optimum, or proves a bound
    /// worse than the value. A solution better than a best known
    /// feasible cost is a new best, and a run that stopped with a worse solution
    /// has only failed to reach the value. Neither is a contradiction.
    ///
    /// A lexicographic cost against a scalar value, or a scalar cost against
    /// a lexicographic value, is a contradiction too.
    fn contradiction<A, W>(&self, record: &RunRecord<A, W>) -> Option<String> {
        let (Self::Optimum(value) | Self::BestFeasible(value) | Self::Regression(value)) = self;
        let (digits, direction) = (record.costs.digits, record.direction);
        let compared = |cost: &CostValue| compare(cost, digits, value);
        let mut costs = record
            .solution
            .iter()
            .map(|solution| &solution.cost)
            .chain(&record.bound);
        if let Some(cost) = costs.find(|&cost| compared(cost).is_none()) {
            return Some(format!(
                "the run recorded the cost {cost}, which cannot be compared with the {self}"
            ));
        }
        let badness_of = |cost: &CostValue| by_badness(direction, compared(cost).expect("the costs were compared"));

        if record.status == Status::Infeasible {
            return Some(format!("the run proved infeasibility, but the manifest gives {self}"));
        }
        if proves_unbounded(record) {
            return Some(format!(
                "the run proved the cost unbounded, but the manifest gives {self}"
            ));
        }
        if let Some(solution) = &record.solution {
            let cost = real_cost(&solution.cost, digits);
            let badness = badness_of(&solution.cost);
            if record.status == Status::Optimal && badness == Ordering::Greater {
                let worse = worse_side(direction);
                return Some(format!("the run proved {cost} optimal, {worse} the {self}"));
            }
            if matches!(self, Self::Optimum(_)) && badness == Ordering::Less {
                let better = better_side(direction);
                return Some(format!("the run found the cost {cost}, {better} the {self}"));
            }
        }
        if let Some(bound) = &record.bound
            && badness_of(bound) == Ordering::Greater
        {
            let (name, worse) = (bound_name(direction), worse_side(direction));
            let bound = real_cost(bound, digits);
            return Some(format!("the run proved the {name} {bound}, {worse} the {self}"));
        }
        None
    }
}

impl Display for Known {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Optimum(value) => write!(formatter, "optimum {value}"),
            Self::BestFeasible(value) => write!(formatter, "best known feasible cost {value}"),
            Self::Regression(value) => write!(formatter, "regression value {value}"),
        }
    }
}

/// Describes how the cost of `record`'s solution differs from the regression
/// value `value`, if it does. Only the solution's cost counts, so a run
/// without a solution differs too, and its bound and status do not.
fn regression_change<A, W>(value: &Value, record: &RunRecord<A, W>) -> Option<String> {
    let Some(solution) = &record.solution else {
        return Some(format!("the run found no solution, not the regression value {value}"));
    };
    let digits = record.costs.digits;
    if compare(&solution.cost, digits, value) == Some(Ordering::Equal) {
        return None;
    }
    let cost = real_cost(&solution.cost, digits);
    Some(format!(
        "the run found the cost {cost}, not the regression value {value}"
    ))
}

/// Orders a cost after a value by how much worse it is in `direction`:
/// `Greater` means worse than the value, and `Less` better.
fn by_badness(direction: Direction, order: Ordering) -> Ordering {
    match direction {
        Direction::Minimise => order,
        Direction::Maximise => order.reverse(),
    }
}

/// Returns the word that places a worse cost relative to a value.
fn worse_side(direction: Direction) -> &'static str {
    match direction {
        Direction::Minimise => "above",
        Direction::Maximise => "below",
    }
}

/// Returns the word that places a better cost relative to a value.
fn better_side(direction: Direction) -> &'static str {
    match direction {
        Direction::Minimise => "below",
        Direction::Maximise => "above",
    }
}

/// Returns the name of the proven bound that a record in `direction` holds.
fn bound_name(direction: Direction) -> &'static str {
    match direction {
        Direction::Minimise => "lower bound",
        Direction::Maximise => "upper bound",
    }
}

/// Compares a recorded cost at the scale `digits` with a known value, or
/// returns `None` if one is lexicographic and the other is not.
fn compare(cost: &CostValue, digits: u32, value: &Value) -> Option<Ordering> {
    Some(match (cost, value) {
        (CostValue::Infinite, _) => Ordering::Greater,
        (&CostValue::Integer(mantissa), &Value::Scalar(value)) => Decimal { mantissa, digits }.compare(value),
        (&CostValue::Float(cost), Value::Scalar(value)) => compare_float(cost, value.to_f64()),
        (CostValue::Lex(cost), Value::Lex(value)) => compare_padded(cost, value),
        _ => return None,
    })
}

/// Compares two lexicographic costs as if the shorter had zeros up to the
/// length of the longer.
fn compare_padded(cost: &[i64], value: &[i64]) -> Ordering {
    let component = |components: &[i64], index: usize| components.get(index).copied().unwrap_or(0);
    (0..cost.len().max(value.len()))
        .map(|index| component(cost, index).cmp(&component(value, index)))
        .find(|order| order.is_ne())
        .unwrap_or(Ordering::Equal)
}

/// Compares two finite floats, which are equal within [`F64_RELATIVE_TOLERANCE`].
fn compare_float(cost: f64, value: f64) -> Ordering {
    if (cost - value).abs() <= F64_RELATIVE_TOLERANCE * cost.abs().max(value.abs()) {
        return Ordering::Equal;
    }
    cost.partial_cmp(&value).expect("recorded and known costs are finite")
}

/// Returns the real value of a recorded cost at the scale `digits`.
fn real_cost(cost: &CostValue, digits: u32) -> String {
    match *cost {
        CostValue::Integer(mantissa) => Decimal { mantissa, digits }.to_string(),
        _ => cost.to_string(),
    }
}

/// A known cost, which a manifest writes as a TOML string: a [`Decimal`],
/// such as `"-1.75"`, or a lexicographic cost, its integer components most
/// important first and separated by commas, such as `"0,1,23,0,0,1"`.
///
/// A lexicographic value has at least two components, so that it cannot be
/// read as a decimal. It is compared with a recorded cost as if the shorter
/// of the two had zeros up to the length of the longer, so the value need not
/// have the solver's K components.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub enum Value {
    /// An exact real cost.
    Scalar(Decimal),
    /// A lexicographic cost.
    Lex(Vec<i64>),
}

impl TryFrom<String> for Value {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        if !text.contains(',') {
            return Decimal::try_from(text).map(Self::Scalar);
        }
        let components = text.split(',').map(|component| component.parse::<i64>());
        let components: Vec<i64> = components
            .collect::<Result<_, _>>()
            .map_err(|_| format!("'{text}' is not a lexicographic cost"))?;
        Ok(Self::Lex(components))
    }
}

impl From<Value> for String {
    fn from(value: Value) -> Self {
        value.to_string()
    }
}

impl Display for Value {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Scalar(value) => value.fmt(formatter),
            Self::Lex(components) => CostValue::Lex(components.as_slice().into()).fmt(formatter),
        }
    }
}

/// An exact real cost, which a manifest writes as a TOML string such as
/// `"-1.75"`, because a TOML float would round it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct Decimal {
    mantissa: i128,
    digits: u32,
}

impl Decimal {
    /// Compares two values exactly. Scaling a whole mantissa to the finer
    /// scale could overflow, so it compares the whole parts first and then
    /// the fractions, each below 10¹⁸ and so below 10³⁶ at the finer scale.
    fn compare(self, other: Self) -> Ordering {
        let digits = self.digits.max(other.digits);
        self.whole()
            .cmp(&other.whole())
            .then_with(|| self.fraction_at(digits).cmp(&other.fraction_at(digits)))
    }

    /// Returns the integer part, rounded down.
    fn whole(self) -> i128 {
        self.mantissa.div_euclid(10_i128.pow(self.digits))
    }

    /// Returns the non-negative fraction in units of 10 to the power of
    /// `-digits`, which is at least this value's digits.
    fn fraction_at(self, digits: u32) -> i128 {
        self.mantissa.rem_euclid(10_i128.pow(self.digits)) * 10_i128.pow(digits - self.digits)
    }

    /// Returns the nearest `f64`, which parsing the decimal text gives.
    fn to_f64(self) -> f64 {
        self.to_string().parse().expect("a decimal's text is a float")
    }
}

impl TryFrom<String> for Decimal {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let invalid = || format!("'{text}' is not a decimal cost");
        let unsigned = text.strip_prefix('-').unwrap_or(&text);
        let (whole, fraction) = match unsigned.split_once('.') {
            Some((_, "")) => return Err(invalid()),
            Some(parts) => parts,
            None => (unsigned, ""),
        };
        let are_digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
        if whole.is_empty() || !are_digits(whole) || !are_digits(fraction) {
            return Err(invalid());
        }
        if fraction.len() > MAX_FRACTION_DIGITS {
            return Err(format!("'{text}' has more than {MAX_FRACTION_DIGITS} fraction digits"));
        }
        let sign = if unsigned.len() < text.len() { "-" } else { "" };
        let mantissa = format!("{sign}{whole}{fraction}").parse().map_err(|_| invalid())?;
        Ok(Self {
            mantissa,
            digits: fraction.len() as u32,
        })
    }
}

impl From<Decimal> for String {
    fn from(value: Decimal) -> Self {
        value.to_string()
    }
}

/// Places the decimal point in the text of the integer, because a float would
/// round a large one.
impl Display for Decimal {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        if self.digits == 0 {
            return write!(formatter, "{}", self.mantissa);
        }
        let sign = if self.mantissa < 0 { "-" } else { "" };
        let digits = self.digits as usize;
        // One digit more than the fraction, so that the whole part is never empty.
        let magnitude = format!("{:0width$}", self.mantissa.unsigned_abs(), width = digits + 1);
        let (whole, fraction) = magnitude.split_at(magnitude.len() - digits);
        write!(formatter, "{sign}{whole}.{fraction}")
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use campion_core::{Bound, Direction, Lex, Limits, Outcome, Report, Solution, Statistics};
    use campion_runner::{Adapter, FamilyError, RecordedCost, SolverInfo, run};

    use super::*;

    fn decimal(text: &str) -> Decimal {
        Decimal::try_from(text.to_owned()).unwrap()
    }

    fn order(cost: impl Into<i128>, digits: u32, value: &str) -> Ordering {
        compare(&CostValue::Integer(cost.into()), digits, &Value::Scalar(decimal(value))).unwrap()
    }

    #[test]
    fn parsing_keeps_the_exact_value() {
        assert_eq!(decimal("-531").to_string(), "-531");
        assert_eq!(decimal("1.750").to_string(), "1.750");
        assert_eq!(decimal("-0.025").to_string(), "-0.025");
        assert_eq!(decimal("9.223372036854775807").to_string(), "9.223372036854775807");
        assert_eq!(decimal("-9.223372036854775808").to_string(), "-9.223372036854775808");
    }

    #[test]
    fn parsing_refuses_anything_but_a_plain_decimal() {
        for text in [
            "",
            "-",
            ".5",
            "1.",
            "1.2.3",
            "+1",
            "1e3",
            "inf",
            "--1",
            "1 ",
            "0.1234567890123456789",
        ] {
            assert!(Decimal::try_from(text.to_owned()).is_err(), "{text}");
        }
        assert!(Decimal::try_from("170141183460469231731.687303715884105728".to_owned()).is_err());
    }

    #[test]
    fn comparison_is_exact_across_scales() {
        assert_eq!(order(1_750_000, 6, "1.75"), Ordering::Equal);
        assert_eq!(order(1_750_000, 6, "1.7500001"), Ordering::Less);
        assert_eq!(order(1_750_001, 6, "1.75"), Ordering::Greater);
        assert_eq!(order(-175, 2, "-1.750000000000000000"), Ordering::Equal);
        assert_eq!(order(i64::MAX, 18, "9.223372036854775807"), Ordering::Equal);
        assert_eq!(order(i64::MIN, 18, "-9.223372036854775808"), Ordering::Equal);
        assert_eq!(order(i64::MAX, 0, "0.000000000000000001"), Ordering::Greater);
        assert_eq!(order(i64::MIN, 0, "9.223372036854775807"), Ordering::Less);
    }

    #[test]
    fn comparison_is_exact_for_i128_mantissas() {
        let large = 10_i128.pow(25);
        assert_eq!(order(large, 0, "10000000000000000000000000"), Ordering::Equal);
        assert_eq!(order(large + 1, 0, "10000000000000000000000000.5"), Ordering::Greater);
        assert_eq!(order(large, 6, "10000000000000000000.000000"), Ordering::Equal);
        assert_eq!(order(-large, 6, "-10000000000000000000.000001"), Ordering::Greater);
        assert_eq!(order(i128::MAX - 1, 0, "0.000000000000000001"), Ordering::Greater);
        assert_eq!(
            order(i128::MAX - 1, 18, "170141183460469231731.687303715884105726"),
            Ordering::Equal
        );
    }

    #[test]
    fn infinity_is_above_every_value() {
        let value = Value::Scalar(decimal("9223372036854775807"));
        assert_eq!(compare(&CostValue::Infinite, 0, &value), Some(Ordering::Greater));
        let value = Value::try_from("0,5".to_owned()).unwrap();
        assert_eq!(compare(&CostValue::Infinite, 0, &value), Some(Ordering::Greater));
    }

    /// An adapter whose solve returns a fixed outcome at fixed digits, in a
    /// fixed direction.
    struct Fixed<C> {
        outcome: Outcome<C, ()>,
        digits: u32,
        direction: Direction,
    }

    impl<C: RecordedCost> Adapter for Fixed<C> {
        type Instance = ();
        type Cost = C;
        type Assignment = ();
        type Witness = ();

        fn direction(&self) -> Direction {
            self.direction
        }

        fn solver(&self) -> SolverInfo {
            SolverInfo {
                id: "fixed".to_owned(),
                configuration: Default::default(),
                seed: None,
            }
        }

        fn read(&self, _format: &str, _bytes: &[u8]) -> Result<(), FamilyError> {
            Ok(())
        }

        fn digits(&self, _instance: &()) -> u32 {
            self.digits
        }

        fn solve(&self, _instance: &(), _limits: Limits) -> Result<Report<C, ()>, FamilyError> {
            Ok(Report {
                outcome: self.outcome.clone(),
                statistics: Statistics::default(),
            })
        }
    }

    /// Records a minimised `i64` outcome at two digits.
    fn record(outcome: Outcome<i64, ()>) -> RunRecord<()> {
        record_at(outcome, 2, Direction::Minimise)
    }

    /// Records a minimised `f64` outcome, which always has zero digits.
    fn float_record(outcome: Outcome<f64, ()>) -> RunRecord<()> {
        record_at(outcome, 0, Direction::Minimise)
    }

    /// Records a maximised `i64` outcome at two digits.
    fn maximised_record(outcome: Outcome<i64, ()>) -> RunRecord<()> {
        record_at(outcome, 2, Direction::Maximise)
    }

    fn record_at<C: RecordedCost>(outcome: Outcome<C, ()>, digits: u32, direction: Direction) -> RunRecord<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../campion-pbqp/tests/fixtures/tiny.pbqp");
        let adapter = Fixed {
            outcome,
            digits,
            direction,
        };
        run(&adapter, &path, Limits::default()).unwrap()
    }

    fn solution<C: RecordedCost>(cost: C) -> Solution<C, ()> {
        Solution::new((), cost).unwrap()
    }

    fn feasible<C: RecordedCost>(cost: C, bound: Option<C>) -> Outcome<C, ()> {
        Outcome::Feasible {
            solution: solution(cost),
            bound: bound.map(Bound::from),
        }
    }

    fn optimal<C: RecordedCost>(cost: C) -> Outcome<C, ()> {
        Outcome::Optimal {
            solution: solution(cost),
            witness: (),
        }
    }

    const OPTIMUM: Known = Known::Optimum(Value::Scalar(Decimal {
        mantissa: 175,
        digits: 2,
    }));
    const BEST_FEASIBLE: Known = Known::BestFeasible(Value::Scalar(Decimal {
        mantissa: 175,
        digits: 2,
    }));

    #[test]
    fn a_matching_run_contradicts_nothing() {
        let run = record(optimal(175));
        assert_eq!(OPTIMUM.contradiction(&run), None);
        assert_eq!(BEST_FEASIBLE.contradiction(&run), None);
    }

    #[test]
    fn infeasibility_contradicts_either_kind() {
        let run = record(Outcome::Infeasible);
        for known in [OPTIMUM, BEST_FEASIBLE] {
            let message = known.contradiction(&run).unwrap();
            assert!(message.contains("infeasibility"), "{message}");
        }
    }

    #[test]
    fn an_unbounded_flow_network_contradicts_either_kind() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../campion-flow/tests/fixtures/unbounded.dimacs");
        let run = run(&campion_flow::runner::Ssp::default(), &path, Limits::default()).unwrap();
        for known in [OPTIMUM, BEST_FEASIBLE] {
            let message = known.contradiction(&run).unwrap();
            assert!(message.contains("unbounded"), "{message}");
        }
    }

    #[test]
    fn a_proven_optimum_above_the_value_contradicts_either_kind() {
        let run = record(optimal(176));
        for known in [OPTIMUM, BEST_FEASIBLE] {
            let message = known.contradiction(&run).unwrap();
            assert!(message.contains("1.76"), "{message}");
        }
    }

    #[test]
    fn a_lower_bound_above_the_value_contradicts_either_kind() {
        let run = record(feasible(200, Some(176)));
        for known in [OPTIMUM, BEST_FEASIBLE] {
            let message = known.contradiction(&run).unwrap();
            assert!(message.contains("lower bound 1.76"), "{message}");
        }

        let run = record(Outcome::Unknown {
            bound: Some(Bound::from(i64::MAX)),
        });
        let message = OPTIMUM.contradiction(&run).unwrap();
        assert!(message.contains("lower bound inf"), "{message}");
    }

    #[test]
    fn a_cost_below_the_value_contradicts_only_an_optimum() {
        for run in [record(feasible(174, None)), record(optimal(174))] {
            let message = OPTIMUM.contradiction(&run).unwrap();
            assert!(message.contains("1.74"), "{message}");
            assert_eq!(BEST_FEASIBLE.contradiction(&run), None);
        }
    }

    #[test]
    fn stopping_at_a_worse_cost_is_no_contradiction() {
        let stopped = [
            record(feasible(200, None)),
            record(feasible(200, Some(100))),
            record(Outcome::Unknown { bound: None }),
        ];
        for run in &stopped {
            assert_eq!(OPTIMUM.contradiction(run), None);
            assert_eq!(BEST_FEASIBLE.contradiction(run), None);
        }
    }

    /// 1.75 off by `relative_error` times its magnitude.
    fn near_value(relative_error: f64) -> f64 {
        1.75 * (1.0 + relative_error)
    }

    #[test]
    fn an_f64_optimum_within_the_tolerance_contradicts_nothing() {
        for error in [0.0, 5e-10, -5e-10] {
            let run = float_record(optimal(near_value(error)));
            assert_eq!(OPTIMUM.contradiction(&run), None, "{error}");
            assert_eq!(BEST_FEASIBLE.contradiction(&run), None, "{error}");
        }
    }

    #[test]
    fn an_f64_optimum_beyond_the_tolerance_above_contradicts_either_kind() {
        let run = float_record(optimal(near_value(1e-8)));
        for known in [OPTIMUM, BEST_FEASIBLE] {
            let message = known.contradiction(&run).unwrap();
            assert!(message.contains("above the"), "{message}");
        }
    }

    #[test]
    fn an_f64_cost_beyond_the_tolerance_below_contradicts_only_an_optimum() {
        let run = float_record(feasible(near_value(-1e-8), None));
        let message = OPTIMUM.contradiction(&run).unwrap();
        assert!(message.contains("below the"), "{message}");
        assert_eq!(BEST_FEASIBLE.contradiction(&run), None);

        let run = float_record(feasible(near_value(-5e-10), None));
        assert_eq!(OPTIMUM.contradiction(&run), None);
    }

    #[test]
    fn a_worse_f64_heuristic_cost_is_no_contradiction() {
        let run = float_record(feasible(9.5, None));
        assert_eq!(OPTIMUM.contradiction(&run), None);
        assert_eq!(BEST_FEASIBLE.contradiction(&run), None);
    }

    #[test]
    fn an_f64_lower_bound_counts_only_beyond_the_tolerance() {
        let run = float_record(feasible(9.5, Some(near_value(1e-8))));
        let message = OPTIMUM.contradiction(&run).unwrap();
        assert!(message.contains("lower bound"), "{message}");

        let run = float_record(feasible(9.5, Some(near_value(5e-10))));
        assert_eq!(OPTIMUM.contradiction(&run), None);
        assert_eq!(BEST_FEASIBLE.contradiction(&run), None);
    }

    #[test]
    fn a_maximised_matching_run_contradicts_nothing() {
        let run = maximised_record(optimal(175));
        assert_eq!(OPTIMUM.contradiction(&run), None);
        assert_eq!(BEST_FEASIBLE.contradiction(&run), None);
    }

    #[test]
    fn a_maximised_infeasibility_contradicts_either_kind() {
        let run = maximised_record(Outcome::Infeasible);
        for known in [OPTIMUM, BEST_FEASIBLE] {
            let message = known.contradiction(&run).unwrap();
            assert!(message.contains("infeasibility"), "{message}");
        }
    }

    #[test]
    fn a_maximised_stopped_run_below_the_value_is_no_contradiction() {
        let stopped = [
            maximised_record(feasible(174, None)),
            maximised_record(Outcome::Unknown { bound: None }),
        ];
        for run in &stopped {
            assert_eq!(OPTIMUM.contradiction(run), None);
            assert_eq!(BEST_FEASIBLE.contradiction(run), None);
        }
    }

    #[test]
    fn a_maximised_size_above_the_value_contradicts_only_an_optimum() {
        for run in [maximised_record(feasible(176, None)), maximised_record(optimal(176))] {
            let message = OPTIMUM.contradiction(&run).unwrap();
            assert!(message.contains("1.76, above the optimum"), "{message}");
            assert_eq!(BEST_FEASIBLE.contradiction(&run), None);
        }
    }

    #[test]
    fn a_maximised_proven_optimum_below_the_value_contradicts_either_kind() {
        let run = maximised_record(optimal(174));
        for known in [OPTIMUM, BEST_FEASIBLE] {
            let message = known.contradiction(&run).unwrap();
            assert!(message.contains("proved 1.74 optimal, below the"), "{message}");
        }
    }

    #[test]
    fn a_maximised_upper_bound_below_the_value_contradicts_either_kind() {
        let run = maximised_record(feasible(100, Some(174)));
        for known in [OPTIMUM, BEST_FEASIBLE] {
            let message = known.contradiction(&run).unwrap();
            assert!(message.contains("upper bound 1.74, below the"), "{message}");
        }

        for bound in [175, 200, i64::MAX] {
            let run = maximised_record(feasible(100, Some(bound)));
            assert_eq!(OPTIMUM.contradiction(&run), None, "{bound}");
            assert_eq!(BEST_FEASIBLE.contradiction(&run), None, "{bound}");
        }
    }

    const REGRESSION: Known = Known::Regression(Value::Scalar(Decimal {
        mantissa: 175,
        digits: 2,
    }));

    #[test]
    fn a_regression_value_is_compared_for_equality_only() {
        for run in [record(optimal(175)), record(feasible(175, Some(176)))] {
            assert_eq!(REGRESSION.disagreement(&run), None);
        }

        for (run, cost) in [
            (record(optimal(176)), "1.76"),
            (record(optimal(174)), "1.74"),
            (record(feasible(200, None)), "2.00"),
        ] {
            let Some(Disagreement::ChangedRegression(message)) = REGRESSION.disagreement(&run) else {
                panic!("{cost} is no changed regression value");
            };
            assert_eq!(
                message,
                format!("the run found the cost {cost}, not the regression value 1.75")
            );
        }

        let run = record(Outcome::Infeasible);
        let Some(Disagreement::ChangedRegression(message)) = REGRESSION.disagreement(&run) else {
            panic!("infeasibility is no changed regression value");
        };
        assert!(message.contains("no solution"), "{message}");
    }

    #[test]
    fn the_other_kinds_disagree_by_contradiction() {
        let run = record(optimal(176));
        for known in [OPTIMUM, BEST_FEASIBLE] {
            let disagreement = known.disagreement(&run);
            assert_eq!(disagreement, known.contradiction(&run).map(Disagreement::Contradiction));
            assert!(disagreement.is_some());
        }
    }

    #[test]
    fn a_best_bound_reads_as_the_best_known_feasible_cost() {
        let known: Known = serde_json::from_str(r#"{ "best_bound": "-13" }"#).unwrap();
        assert!(matches!(known, Known::BestFeasible(_)));
        assert_eq!(known.to_string(), "best known feasible cost -13");
        assert_eq!(
            serde_json::to_value(&known).unwrap(),
            serde_json::json!({ "best_known": "-13" })
        );
    }

    fn value(text: &str) -> Value {
        Value::try_from(text.to_owned()).unwrap()
    }

    /// Records a minimised lexicographic outcome, which has zero digits.
    fn lex_record(outcome: Outcome<Lex<4>, ()>) -> RunRecord<()> {
        record_at(outcome, 0, Direction::Minimise)
    }

    #[test]
    fn values_read_and_write_as_a_manifest_holds_them() {
        assert_eq!(value("0,-1,23"), Value::Lex(vec![0, -1, 23]));
        assert_eq!(value("0,-1,23").to_string(), "0,-1,23");
        assert_eq!(value("-1.75"), Value::Scalar(decimal("-1.75")));
        for text in ["1,", ",1", "1,x", "1.5,2", "1, 2"] {
            assert!(Value::try_from(text.to_owned()).is_err(), "{text}");
        }
    }

    #[test]
    fn a_lex_cost_is_compared_with_a_value_padded_with_zeros() {
        let run = lex_record(optimal(Lex::new([0, 1, 23, 0])));
        assert_eq!(Known::Optimum(value("0,1,23")).contradiction(&run), None);
        assert_eq!(Known::BestFeasible(value("0,1,23,0,0")).contradiction(&run), None);

        let message = Known::Optimum(value("0,1,22")).contradiction(&run).unwrap();
        assert!(
            message.contains("proved 0,1,23,0 optimal, above the optimum 0,1,22"),
            "{message}"
        );
        let message = Known::Optimum(value("0,1,23,1")).contradiction(&run).unwrap();
        assert!(message.contains("found the cost 0,1,23,0, below"), "{message}");

        let run = lex_record(feasible(Lex::new([1, 0, 0, 0]), Some(Lex::new([0, 2, 0, 0]))));
        let message = Known::BestFeasible(value("0,1,9")).contradiction(&run).unwrap();
        assert!(message.contains("lower bound 0,2,0,0"), "{message}");
    }

    #[test]
    fn a_lex_cost_and_a_scalar_value_contradict_each_other() {
        let run = lex_record(optimal(Lex::new([0, 1, 0, 0])));
        let message = OPTIMUM.contradiction(&run).unwrap();
        assert!(message.contains("0,1,0,0, which cannot be compared"), "{message}");

        let run = record(feasible(175, Some(100)));
        let message = Known::Optimum(value("1,75")).contradiction(&run).unwrap();
        assert!(
            message.contains("cannot be compared with the optimum 1,75"),
            "{message}"
        );
    }
}
