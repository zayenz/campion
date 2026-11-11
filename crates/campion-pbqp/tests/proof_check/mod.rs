//! A minimal VeriPB checker for tier-1 tests of proof logging. It replays only
//! what the PBQP log writes: `soli`, `rup`, `pol`, `del id` and a `BOUNDS`
//! conclusion, over the model that `proof::write_opb` writes.
//!
//! Constraints are kept as `Σ a·x >= d` over plain variables, with each
//! negated literal `~x` rewritten as `1 - x`. RUP is unit propagation on the
//! negated claim and the live constraints, or, as VeriPB does for a `rup`
//! with hints `: id …`, only the hinted ones, which must be live. A
//! conclusion's hint must leave no negative reparametrised cost, objective
//! minus hint, which is what VeriPB needs to read the bound off the hint.

use std::collections::{BTreeMap, HashMap};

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
                    linear.add_term(variable, -coefficient);
                    linear.degree -= coefficient;
                }
                None => linear.add_term(pair[1], coefficient),
            }
        }
        Ok(linear)
    }

    fn add_term(&mut self, variable: &str, coefficient: i128) {
        let entry = self.terms.entry(variable.to_owned()).or_default();
        *entry += coefficient;
        if *entry == 0 {
            self.terms.remove(variable);
        }
    }

    fn scaled(&self, factor: i128) -> Self {
        let terms = self.terms.iter().map(|(name, &a)| (name.clone(), a * factor)).collect();
        Self {
            terms,
            degree: self.degree * factor,
        }
    }

    fn plus(&self, other: &Self) -> Self {
        let mut sum = self.clone();
        for (name, &a) in &other.terms {
            sum.add_term(name, a);
        }
        sum.degree += other.degree;
        sum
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
    let mut model = Vec::new();
    for line in opb.lines() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        match tokens.as_slice() {
            ["*", ..] | ["min:", "0", ";"] => {}
            ["min:", terms @ .., ";"] => objective = Linear::parse_terms(terms)?,
            [terms @ .., ">=", degree, ";"] => {
                let mut constraint = Linear::parse_terms(terms)?;
                constraint.degree += degree.parse::<i128>().map_err(|_| format!("bad degree in {line}"))?;
                model.push(constraint);
            }
            _ => return Err(format!("unexpected model line {line:?}")),
        }
    }
    let mut live: BTreeMap<u64, Linear> = (1..).zip(model.iter().cloned()).collect();
    let mut next = model.len() as u64 + 1;
    let mut best: Bound = None;
    let mut lines = proof.lines();
    if lines.next() != Some("pseudo-Boolean proof version 3.0") {
        return Err("missing header".to_owned());
    }
    for line in lines {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let derived = match tokens.as_slice() {
            ["soli", literals @ .., ":", value, ";"] => {
                let value: i128 = value.parse().map_err(|_| format!("bad value in {line}"))?;
                let values = literals
                    .iter()
                    .map(|literal| match literal.strip_prefix('~') {
                        Some(name) => (name.to_owned(), false),
                        None => ((*literal).to_owned(), true),
                    })
                    .collect();
                let values = propagate(model.iter(), values).ok_or(format!("{line}: conflict"))?;
                let all_set = model
                    .iter()
                    .chain([&objective])
                    .flat_map(|c| c.terms.keys())
                    .all(|name| values.contains_key(name));
                if !all_set || objective.largest(&values) != value {
                    return Err(format!("{line}: not a solution of that value"));
                }
                if best.is_some_and(|best| value >= best) {
                    return Err(format!("{line}: does not improve"));
                }
                best = Some(value);
                // objective <= value - 1
                Linear {
                    degree: value,
                    ..objective.clone()
                }
                .negated()
            }
            ["rup", step @ .., ";"] => {
                let (constraint, hints) = match step.iter().position(|&token| token == ":") {
                    Some(colon) => (&step[..colon], Some(&step[colon + 1..])),
                    None => (step, None),
                };
                let [terms @ .., ">=", degree] = constraint else {
                    return Err(format!("unexpected proof line {line:?}"));
                };
                let mut claim = Linear::parse_terms(terms)?;
                claim.degree += degree.parse::<i128>().map_err(|_| format!("bad degree in {line}"))?;
                let negation = claim.negated();
                let premises: Vec<&Linear> = match hints {
                    None => live.values().collect(),
                    Some(hints) => hints
                        .iter()
                        .map(|hint| hint.parse().ok().and_then(|id: u64| live.get(&id)))
                        .collect::<Option<_>>()
                        .ok_or(format!("{line}: a hint is not a live constraint"))?,
                };
                if propagate(premises.into_iter().chain([&negation]), HashMap::new()).is_some() {
                    return Err(format!("{line}: unit propagation finds no conflict"));
                }
                claim
            }
            ["pol", steps @ .., ";"] => polynomial(&live, steps).map_err(|error| format!("{line}: {error}"))?,
            ["del", "id", ids @ .., ";"] => {
                for id in ids {
                    let id: u64 = id.parse().map_err(|_| format!("bad id in {line}"))?;
                    if id <= model.len() as u64 || live.remove(&id).is_none() {
                        return Err(format!("{line}: cannot delete {id}"));
                    }
                }
                continue;
            }
            ["output", "NONE", ";"] | ["end", "pseudo-Boolean", "proof", ";"] => continue,
            ["conclusion", "BOUNDS", lower, ":", hint, upper, ";"] => {
                let (lower, upper) = (parse_bound(lower)?, parse_bound(upper)?);
                if upper != best {
                    return Err(format!("{line}: the last solution costs {best:?}"));
                }
                if let (Some(lower), Some(upper)) = (lower, upper)
                    && lower > upper
                {
                    return Err(format!("{line}: the lower bound exceeds the upper bound"));
                }
                let hint = hint
                    .parse()
                    .ok()
                    .and_then(|id| live.get(&id))
                    .ok_or(format!("{line}: no hint"))?;
                if hint.largest(&HashMap::new()) < hint.degree {
                    // A contradiction: no solution beats the last one.
                    return if lower == upper {
                        Ok((lower, upper))
                    } else {
                        Err(format!("{line}: lower is not upper"))
                    };
                }
                let reparametrised = objective.plus(&hint.scaled(-1));
                if reparametrised.terms.values().any(|&a| a < 0) {
                    return Err(format!("{line}: the hint leaves a negative cost"));
                }
                return match lower {
                    Some(lower) if lower <= hint.degree => Ok((Some(lower), upper)),
                    _ => Err(format!("{line}: the hint does not prove the lower bound")),
                };
            }
            _ => return Err(format!("unexpected proof line {line:?}")),
        };
        live.insert(next, derived);
        next += 1;
    }
    Err("no conclusion".to_owned())
}

/// Evaluates the reverse-Polish `pol` steps: ids, `k *` and `+`.
fn polynomial(live: &BTreeMap<u64, Linear>, steps: &[&str]) -> Result<Linear, String> {
    enum Item {
        Number(u64),
        Constraint(Linear),
    }
    let resolve = |item: Item| match item {
        Item::Number(id) => live.get(&id).cloned().ok_or(format!("no constraint {id}")),
        Item::Constraint(linear) => Ok(linear),
    };
    let mut stack = Vec::new();
    for &step in steps {
        match step {
            "*" => {
                let Some(Item::Number(factor)) = stack.pop() else {
                    return Err("bad *".to_owned());
                };
                let constraint = resolve(stack.pop().ok_or("bad *")?)?;
                stack.push(Item::Constraint(constraint.scaled(i128::from(factor))));
            }
            "+" => {
                let second = resolve(stack.pop().ok_or("bad +")?)?;
                let first = resolve(stack.pop().ok_or("bad +")?)?;
                stack.push(Item::Constraint(first.plus(&second)));
            }
            number => stack.push(Item::Number(number.parse().map_err(|_| format!("bad step {number}"))?)),
        }
    }
    match (stack.pop(), stack.is_empty()) {
        (Some(item), true) => resolve(item),
        _ => Err("the steps do not sum to one constraint".to_owned()),
    }
}
