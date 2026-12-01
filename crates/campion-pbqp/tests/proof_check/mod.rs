//! A minimal VeriPB checker for tier-1 tests of proof logging. It replays only
//! what the PBQP log writes: `strengthening_to_core on`, `soli`, `rup`,
//! `pol`, `red` with a witness of constants and literals and an optional
//! subproof of `proofgoal`s, `core id`, `del id` and a `BOUNDS` conclusion,
//! over the model that `proof::write_opb` writes, whose objective may end in
//! a constant.
//!
//! Constraints are kept as `Σ a·x >= d` over plain variables, with each
//! negated literal `~x` rewritten as `1 - x`, in i128. A number outside
//! i128 fails the check, by an error in the steps' arithmetic and by the
//! test profile's overflow checks in propagation, and never wraps. A `pol`
//! step's factors and divisors are read as u128. RUP is unit propagation on the
//! negated claim and the live constraints, or, as VeriPB does for a `rup`
//! with hints `: id …`, only the hinted ones, which must be live. A `red`
//! step's goals are the constraint, every live constraint that mentions a
//! mapped variable, only core ones after `strengthening_to_core on`, and,
//! if the witness maps an objective variable, the objective goal `#2`, the
//! objective minus its image ≥ 0. A goal that a subproof's `proofgoal`
//! names must end in a contradiction, from its negation and the live
//! constraints with the negated constraint; every other goal must, under the
//! witness, follow from the live constraints and the negated constraint: by
//! RUP, or because it holds trivially or the negated constraint or a live
//! constraint implies it syntactically, as VeriPB also tries. A conclusion's
//! hint must leave no negative reparametrised cost, objective minus hint,
//! which is what VeriPB needs to read the bound off the hint, plus the
//! objective's constant.
//!
//! A `soli` solution is propagated over the core constraints only, the model
//! and those that `core id` moved, and must then satisfy every live
//! constraint. VeriPB also propagates over the derived constraints, but
//! VeriPB 3.0.2 does not do so reliably after a deletion, so a proof must not
//! depend on it.

use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Returns `value`, or an error if the operation that gave it left i128.
fn in_range(value: Option<i128>) -> Result<i128, String> {
    value.ok_or_else(|| "a number outside i128".to_owned())
}

/// A constraint `Σ terms >= degree` over plain variables.
#[derive(Debug, Clone, Default)]
struct Linear {
    terms: BTreeMap<String, i128>,
    degree: i128,
}

impl Linear {
    /// Parses `c₁ l₁ c₂ l₂ …` as the sum of the terms, with degree 0.
    fn parse_terms(tokens: &[&str]) -> Result<Self, String> {
        if !tokens.len().is_multiple_of(2) {
            return Err(format!("odd terms {tokens:?}"));
        }
        let mut linear = Self::default();
        for pair in tokens.chunks(2) {
            let coefficient: i128 = pair[0].parse().map_err(|_| format!("bad coefficient {}", pair[0]))?;
            match pair[1].strip_prefix('~') {
                Some(variable) => {
                    linear.add_term(variable, in_range(coefficient.checked_neg())?)?;
                    linear.degree = in_range(linear.degree.checked_sub(coefficient))?;
                }
                None => linear.add_term(pair[1], coefficient)?,
            }
        }
        Ok(linear)
    }

    fn add_term(&mut self, variable: &str, coefficient: i128) -> Result<(), String> {
        let entry = self.terms.entry(variable.to_owned()).or_default();
        *entry = in_range(entry.checked_add(coefficient))?;
        if *entry == 0 {
            self.terms.remove(variable);
        }
        Ok(())
    }

    fn scaled(&self, factor: i128) -> Result<Self, String> {
        let terms = self
            .terms
            .iter()
            .map(|(name, &a)| Ok((name.clone(), in_range(a.checked_mul(factor))?)))
            .collect::<Result<_, String>>()?;
        Ok(Self {
            terms,
            degree: in_range(self.degree.checked_mul(factor))?,
        })
    }

    fn plus(&self, other: &Self) -> Result<Self, String> {
        let mut sum = self.clone();
        for (name, &a) in &other.terms {
            sum.add_term(name, a)?;
        }
        sum.degree = in_range(sum.degree.checked_add(other.degree))?;
        Ok(sum)
    }

    /// Returns the constraint divided by `divisor`, rounding up, as VeriPB
    /// divides: in normal form, where each coefficient is positive on a
    /// literal.
    fn divided(&self, divisor: i128) -> Result<Self, String> {
        let rounded_up = |value: i128| value.div_euclid(divisor) + i128::from(value.rem_euclid(divisor) != 0);
        // A term a·x with a < 0 is |a|·~x - |a|.
        let negative = self
            .terms
            .values()
            .filter(|&&a| a < 0)
            .try_fold(0_i128, |sum, &a| sum.checked_add(a));
        let normal_degree = in_range(self.degree.checked_sub(in_range(negative)?))?;
        let mut divided = Self {
            terms: BTreeMap::new(),
            degree: rounded_up(normal_degree),
        };
        for (name, &a) in &self.terms {
            let coefficient = rounded_up(in_range(a.checked_abs())?);
            if a < 0 {
                divided.degree = in_range(divided.degree.checked_sub(coefficient))?;
            }
            divided.terms.insert(name.clone(), coefficient * a.signum());
        }
        Ok(divided)
    }

    /// Returns the constraint with each variable of `witness` replaced by its
    /// image, all at once.
    fn substituted(&self, witness: &HashMap<String, Image>) -> Result<Self, String> {
        let mut substituted = Self {
            terms: BTreeMap::new(),
            degree: self.degree,
        };
        for (name, &a) in &self.terms {
            match witness.get(name) {
                None => substituted.add_term(name, a)?,
                Some(Image::Constant(value)) => {
                    substituted.degree = in_range(substituted.degree.checked_sub(a * i128::from(*value)))?;
                }
                Some(Image::Literal {
                    name,
                    is_negated: false,
                }) => substituted.add_term(name, a)?,
                Some(Image::Literal { name, is_negated: true }) => {
                    substituted.add_term(name, in_range(a.checked_neg())?)?;
                    substituted.degree = in_range(substituted.degree.checked_sub(a))?;
                }
            }
        }
        Ok(substituted)
    }

    /// Returns whether no assignment falsifies the constraint.
    fn is_trivial(&self) -> bool {
        self.smallest(&HashMap::new()) >= self.degree
    }

    /// Returns whether no assignment satisfies the constraint.
    fn is_contradiction(&self) -> bool {
        self.largest(&HashMap::new()) < self.degree
    }

    /// Returns `Σ terms <= degree - 1`, the negation, as a `>=` constraint.
    fn negated(&self) -> Self {
        Self {
            terms: self.terms.iter().map(|(name, &a)| (name.clone(), -a)).collect(),
            degree: 1 - self.degree,
        }
    }

    /// Returns the largest value the left side can take under `values`.
    fn largest(&self, values: &HashMap<String, bool>) -> i128 {
        let term = |(name, &a): (&String, &i128)| match values.get(name) {
            Some(&value) => i128::from(value) * a,
            None => a.max(0),
        };
        self.terms.iter().map(term).sum()
    }

    /// Returns the smallest value the left side can take under `values`.
    fn smallest(&self, values: &HashMap<String, bool>) -> i128 {
        let term = |(name, &a): (&String, &i128)| match values.get(name) {
            Some(&value) => i128::from(value) * a,
            None => a.min(0),
        };
        self.terms.iter().map(term).sum()
    }

    /// Returns whether every assignment that satisfies `self` satisfies
    /// `other`, judged term by term: `self`'s degree, less what each term
    /// of `self` may exceed `other`'s by, reaches `other`'s degree.
    fn implies(&self, other: &Self) -> bool {
        let names: BTreeSet<&String> = self.terms.keys().chain(other.terms.keys()).collect();
        let coefficient = |linear: &Self, name: &String| linear.terms.get(name).copied().unwrap_or(0);
        let excess: i128 = names
            .into_iter()
            .map(|name| (coefficient(self, name) - coefficient(other, name)).max(0))
            .sum();
        self.degree - excess >= other.degree
    }
}

/// What a witness maps a variable to.
#[derive(Debug, Clone)]
enum Image {
    Constant(bool),
    Literal { name: String, is_negated: bool },
}

/// Unit propagation from `values` over `constraints`. Returns `None` on a
/// conflict, otherwise the propagated values.
fn propagate<'c>(
    constraints: impl Iterator<Item = &'c Linear> + Clone,
    mut values: HashMap<String, bool>,
) -> Option<HashMap<String, bool>> {
    let mut changed = true;
    while changed {
        changed = false;
        for constraint in constraints.clone() {
            let largest = constraint.largest(&values);
            if largest < constraint.degree {
                return None;
            }
            for (name, &a) in &constraint.terms {
                if !values.contains_key(name) && largest - a.abs() < constraint.degree {
                    values.insert(name.clone(), a > 0);
                    changed = true;
                }
            }
        }
    }
    Some(values)
}

/// A bound of a conclusion: `None` is `INF`.
pub type Bound = Option<i128>;

fn parse_bound(token: &str) -> Result<Bound, String> {
    if token == "INF" {
        return Ok(None);
    }
    token.parse().map(Some).map_err(|_| format!("bad bound {token}"))
}

/// Checks `proof` against the model `opb`, and returns the lower and upper
/// bound of its `BOUNDS` conclusion, or why it fails.
pub fn check(opb: &str, proof: &str) -> Result<(Bound, Bound), String> {
    let mut objective = Linear::default();
    let mut constant: i128 = 0;
    let mut model = Vec::new();
    for line in opb.lines() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        match tokens.as_slice() {
            ["*", ..] => {}
            ["min:", terms @ .., ";"] => {
                // An odd token count ends in the constant.
                let (terms, last) = match terms.len() % 2 {
                    1 => (&terms[..terms.len() - 1], terms.last()),
                    _ => (terms, None),
                };
                objective = Linear::parse_terms(terms)?;
                if let Some(last) = last {
                    constant = last.parse().map_err(|_| format!("bad constant in {line}"))?;
                }
            }
            [terms @ .., ">=", degree, ";"] => {
                let mut constraint = Linear::parse_terms(terms)?;
                constraint.degree += degree.parse::<i128>().map_err(|_| format!("bad degree in {line}"))?;
                model.push(constraint);
            }
            _ => return Err(format!("unexpected model line {line:?}")),
        }
    }
    let model_len = model.len() as u64;
    let mut checker = Checker {
        live: (1..).zip(model).collect(),
        core: (1..=model_len).collect(),
        next: model_len + 1,
        model_len,
        objective,
        constant,
        best: None,
        is_strengthening_to_core: false,
    };
    let mut lines = proof.lines();
    if lines.next() != Some("pseudo-Boolean proof version 3.0") {
        return Err("missing header".to_owned());
    }
    while let Some(line) = lines.next() {
        if let Some(bounds) = checker.step(line, &mut lines)? {
            return Ok(bounds);
        }
    }
    Err("no conclusion".to_owned())
}

/// The state of a check: the live constraints by id, which of them are in
/// the core set, and the last solution's value.
struct Checker {
    live: BTreeMap<u64, Linear>,
    core: BTreeSet<u64>,
    next: u64,
    model_len: u64,
    objective: Linear,
    constant: i128,
    best: Bound,
    is_strengthening_to_core: bool,
}

/// A goal of a `red` step: `#n` or a constraint id.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Goal {
    Internal(u64),
    Constraint(u64),
}

impl Checker {
    /// Adds `constraint` as the next id and returns it.
    fn derive(&mut self, constraint: Linear) -> u64 {
        let id = self.next;
        self.live.insert(id, constraint);
        self.next += 1;
        id
    }

    /// Checks one line, reading a `red` step's subproof from `lines`, and
    /// returns the bounds of a conclusion.
    fn step<'l>(
        &mut self,
        line: &str,
        lines: &mut impl Iterator<Item = &'l str>,
    ) -> Result<Option<(Bound, Bound)>, String> {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        match tokens.as_slice() {
            ["strengthening_to_core", "on", ";"] => self.is_strengthening_to_core = true,
            ["soli", literals @ .., ":", value, ";"] => {
                let value: i128 = value.parse().map_err(|_| format!("bad value in {line}"))?;
                let constraint = self
                    .solution(literals, value)
                    .map_err(|error| format!("{line}: {error}"))?;
                self.best = Some(value);
                let id = self.derive(constraint);
                self.core.insert(id);
            }
            ["rup", step @ .., ";"] => {
                let claim = self.rup(step).map_err(|error| format!("{line}: {error}"))?;
                self.derive(claim);
            }
            ["pol", steps @ .., ";"] => {
                let sum = polynomial(&self.live, steps).map_err(|error| format!("{line}: {error}"))?;
                self.derive(sum);
            }
            ["red", step @ ..] => {
                let claim = self
                    .redundant(step, lines)
                    .map_err(|error| format!("{line}: {error}"))?;
                let id = self.derive(claim);
                if self.is_strengthening_to_core {
                    self.core.insert(id);
                }
            }
            ["core", "id", ids @ .., ";"] => {
                for id in ids {
                    let id: u64 = id.parse().map_err(|_| format!("bad id in {line}"))?;
                    if !self.live.contains_key(&id) {
                        return Err(format!("{line}: cannot move {id}"));
                    }
                    self.core.insert(id);
                }
            }
            ["del", "id", ids @ .., ";"] => {
                for id in ids {
                    let id: u64 = id.parse().map_err(|_| format!("bad id in {line}"))?;
                    if id <= self.model_len || self.live.remove(&id).is_none() {
                        return Err(format!("{line}: cannot delete {id}"));
                    }
                    self.core.remove(&id);
                }
            }
            ["output", "NONE", ";"] | ["end", "pseudo-Boolean", "proof", ";"] => {}
            ["conclusion", "BOUNDS", lower, ":", hint, upper, ";"] => {
                return self
                    .conclusion(lower, hint, upper)
                    .map(Some)
                    .map_err(|error| format!("{line}: {error}"));
            }
            _ => return Err(format!("unexpected proof line {line:?}")),
        }
        Ok(None)
    }

    /// Checks `soli literals : value` and returns objective ≤ value − 1.
    fn solution(&self, literals: &[&str], value: i128) -> Result<Linear, String> {
        let values = literals
            .iter()
            .map(|literal| match literal.strip_prefix('~') {
                Some(name) => (name.to_owned(), false),
                None => ((*literal).to_owned(), true),
            })
            .collect();
        let core_constraints = self
            .live
            .iter()
            .filter(|(id, _)| self.core.contains(id))
            .map(|(_, c)| c);
        let values = propagate(core_constraints, values).ok_or("conflict")?;
        if let Some(id) = self
            .live
            .iter()
            .find_map(|(id, c)| (c.smallest(&values) < c.degree).then_some(id))
        {
            return Err(format!("constraint {id} is not satisfied"));
        }
        let all_set = self.objective.terms.keys().all(|name| values.contains_key(name));
        if !all_set || self.objective.largest(&values) + self.constant != value {
            return Err("not a solution of that value".to_owned());
        }
        if self.best.is_some_and(|best| value >= best) {
            return Err("does not improve".to_owned());
        }
        Ok(Linear {
            degree: value - self.constant,
            ..self.objective.clone()
        }
        .negated())
    }

    /// Checks the `rup` step `terms >= degree [: hints]` and returns its
    /// constraint.
    fn rup(&self, step: &[&str]) -> Result<Linear, String> {
        let (constraint, hints) = match step.iter().position(|&token| token == ":") {
            Some(colon) => (&step[..colon], Some(&step[colon + 1..])),
            None => (step, None),
        };
        let claim = parse_constraint(constraint)?;
        let negation = claim.negated();
        let premises: Vec<&Linear> = match hints {
            None => self.live.values().collect(),
            Some(hints) => hints
                .iter()
                .map(|hint| hint.parse().ok().and_then(|id: u64| self.live.get(&id)))
                .collect::<Option<_>>()
                .ok_or("a hint is not a live constraint")?,
        };
        if propagate(premises.into_iter().chain([&negation]), HashMap::new()).is_some() {
            return Err("unit propagation finds no conflict".to_owned());
        }
        Ok(claim)
    }

    /// Checks the `red` step `terms >= degree : v -> image … [: subproof]`,
    /// reading its subproof from `lines`, and returns its constraint.
    fn redundant<'l>(&mut self, step: &[&str], lines: &mut impl Iterator<Item = &'l str>) -> Result<Linear, String> {
        let (step, has_subproof) = match step {
            [rest @ .., ":", "subproof"] => (rest, true),
            [rest @ .., ";"] => (rest, false),
            _ => return Err("bad red step".to_owned()),
        };
        let colon = step.iter().position(|&token| token == ":").ok_or("no witness")?;
        let claim = parse_constraint(&step[..colon])?;
        let mut witness = HashMap::new();
        for mapping in step[colon + 1..].chunks(3) {
            let [variable, "->", image] = mapping else {
                return Err(format!("bad witness {mapping:?}"));
            };
            let image = match *image {
                "0" => Image::Constant(false),
                "1" => Image::Constant(true),
                literal => match literal.strip_prefix('~') {
                    Some(name) => Image::Literal {
                        name: name.to_owned(),
                        is_negated: true,
                    },
                    None => Image::Literal {
                        name: literal.to_owned(),
                        is_negated: false,
                    },
                },
            };
            witness.insert((*variable).to_owned(), image);
        }
        let negation = claim.negated();
        let mut goals = vec![(Goal::Internal(1), claim.substituted(&witness)?)];
        if self.objective.terms.keys().any(|name| witness.contains_key(name)) {
            let image = self.objective.substituted(&witness)?;
            goals.push((Goal::Internal(2), self.objective.plus(&image.scaled(-1)?)?));
        }
        for (&id, constraint) in &self.live {
            let is_candidate = !self.is_strengthening_to_core || self.core.contains(&id);
            if is_candidate && constraint.terms.keys().any(|name| witness.contains_key(name)) {
                goals.push((Goal::Constraint(id), constraint.substituted(&witness)?));
            }
        }
        let mut proven = BTreeSet::new();
        if has_subproof {
            let negated = self.derive(negation.clone());
            loop {
                let line = lines.next().ok_or("an unfinished subproof")?;
                let tokens: Vec<&str> = line.split_whitespace().collect();
                let goal = match tokens.as_slice() {
                    ["qed", ";"] => break,
                    ["proofgoal", goal] => match goal.strip_prefix('#') {
                        Some(number) => Goal::Internal(number.parse().map_err(|_| format!("bad goal {goal}"))?),
                        None => Goal::Constraint(goal.parse().map_err(|_| format!("bad goal {goal}"))?),
                    },
                    _ => return Err(format!("unexpected subproof line {line:?}")),
                };
                let (_, constraint) = goals
                    .iter()
                    .find(|(key, _)| *key == goal)
                    .ok_or(format!("{goal:?} is not a goal"))?;
                let first = self.derive(constraint.negated());
                loop {
                    let line = lines.next().ok_or("an unfinished proof goal")?;
                    let tokens: Vec<&str> = line.split_whitespace().collect();
                    match tokens.as_slice() {
                        ["qed", ":", id, ";"] => {
                            let id: u64 = id.parse().map_err(|_| format!("bad id in {line}"))?;
                            let is_local = id >= first;
                            if !is_local || !self.live.get(&id).is_some_and(Linear::is_contradiction) {
                                return Err(format!("{line}: {goal:?} ends without a contradiction"));
                            }
                            break;
                        }
                        ["rup", step @ .., ";"] => {
                            let claim = self.rup(step).map_err(|error| format!("{line}: {error}"))?;
                            self.derive(claim);
                        }
                        ["pol", steps @ .., ";"] => {
                            let sum = polynomial(&self.live, steps).map_err(|error| format!("{line}: {error}"))?;
                            self.derive(sum);
                        }
                        _ => return Err(format!("unexpected proof goal line {line:?}")),
                    }
                }
                self.live.retain(|&id, _| id < first);
                proven.insert(goal);
            }
            self.live.retain(|&id, _| id < negated);
        }
        for (goal, constraint) in &goals {
            let is_implied = || negation.implies(constraint) || self.live.values().any(|live| live.implies(constraint));
            if proven.contains(goal) || constraint.is_trivial() || is_implied() {
                continue;
            }
            let negated_goal = constraint.negated();
            let premises = self.live.values().chain([&negation, &negated_goal]);
            if propagate(premises, HashMap::new()).is_some() {
                return Err(format!("{goal:?} {constraint:?} does not follow under the witness"));
            }
        }
        Ok(claim)
    }

    /// Checks `conclusion BOUNDS lower : hint upper` and returns its bounds.
    fn conclusion(&self, lower: &str, hint: &str, upper: &str) -> Result<(Bound, Bound), String> {
        let (lower, upper) = (parse_bound(lower)?, parse_bound(upper)?);
        if upper != self.best {
            return Err(format!("the last solution costs {:?}", self.best));
        }
        if let (Some(lower), Some(upper)) = (lower, upper)
            && lower > upper
        {
            return Err("the lower bound exceeds the upper bound".to_owned());
        }
        let hint = hint.parse().ok().and_then(|id| self.live.get(&id)).ok_or("no hint")?;
        if hint.is_contradiction() {
            // A contradiction: no solution beats the last one.
            return if lower == upper {
                Ok((lower, upper))
            } else {
                Err("lower is not upper".to_owned())
            };
        }
        let reparametrised = self.objective.plus(&hint.scaled(-1)?)?;
        if reparametrised.terms.values().any(|&a| a < 0) {
            return Err("the hint leaves a negative cost".to_owned());
        }
        match lower {
            Some(lower) if lower <= hint.degree + self.constant => Ok((Some(lower), upper)),
            _ => Err("the hint does not prove the lower bound".to_owned()),
        }
    }
}

/// Parses `terms >= degree`.
fn parse_constraint(tokens: &[&str]) -> Result<Linear, String> {
    let [terms @ .., ">=", degree] = tokens else {
        return Err(format!("bad constraint {tokens:?}"));
    };
    let mut constraint = Linear::parse_terms(terms)?;
    constraint.degree += degree.parse::<i128>().map_err(|_| format!("bad degree {degree}"))?;
    Ok(constraint)
}

/// Evaluates the reverse-Polish `pol` steps: ids, literal axioms `x` and
/// `~x`, `k *`, `k d` and `+`.
fn polynomial(live: &BTreeMap<u64, Linear>, steps: &[&str]) -> Result<Linear, String> {
    enum Item {
        Number(u128),
        Constraint(Linear),
    }
    let resolve = |item: Item| match item {
        Item::Number(id) => u64::try_from(id)
            .ok()
            .and_then(|id| live.get(&id))
            .cloned()
            .ok_or(format!("no constraint {id}")),
        Item::Constraint(linear) => Ok(linear),
    };
    let signed = |number: u128| i128::try_from(number).map_err(|_| format!("{number} is outside i128"));
    let mut stack = Vec::new();
    for &step in steps {
        match step {
            "*" => {
                let Some(Item::Number(factor)) = stack.pop() else {
                    return Err("bad *".to_owned());
                };
                let constraint = resolve(stack.pop().ok_or("bad *")?)?;
                stack.push(Item::Constraint(constraint.scaled(signed(factor)?)?));
            }
            "d" => {
                let Some(Item::Number(divisor)) = stack.pop() else {
                    return Err("bad d".to_owned());
                };
                let constraint = resolve(stack.pop().ok_or("bad d")?)?;
                stack.push(Item::Constraint(constraint.divided(signed(divisor)?)?));
            }
            literal if literal.starts_with(|c: char| c == '~' || c.is_ascii_alphabetic()) => {
                // x >= 0, or ~x >= 0, which reads -x >= -1.
                stack.push(Item::Constraint(Linear::parse_terms(&["1", literal])?));
            }
            "+" => {
                let second = resolve(stack.pop().ok_or("bad +")?)?;
                let first = resolve(stack.pop().ok_or("bad +")?)?;
                stack.push(Item::Constraint(first.plus(&second)?));
            }
            number => stack.push(Item::Number(number.parse().map_err(|_| format!("bad step {number}"))?)),
        }
    }
    match (stack.pop(), stack.is_empty()) {
        (Some(item), true) => resolve(item),
        _ => Err("the steps do not sum to one constraint".to_owned()),
    }
}
