//! A mutation of proofs of exact solves, which both checkers must reject.

/// Returns `proof` with the removed literal of its first removal by the bound
/// below the root flipped from `~x` to `x`, or `None` if it has none.
///
/// The step is found by its shape, `rup ¬P ∨ ~x : C ;`: a clause of more
/// than one literal, hinted by its node's C alone. A fail by the bound below
/// depth 1 has that shape too, so callers pick an instance whose first such
/// step is a removal.
pub fn flip_first_search_removal(proof: &str) -> Option<String> {
    let mut lines: Vec<String> = proof.lines().map(str::to_owned).collect();
    let removal = lines.iter_mut().find(|line| is_search_removal(line))?;
    let at = removal.rfind(" ~")?;
    removal.replace_range(at..at + 2, " ");
    Some(lines.join("\n") + "\n")
}

fn is_search_removal(line: &str) -> bool {
    let Some(step) = line.strip_prefix("rup ").and_then(|step| step.strip_suffix(" ;")) else {
        return false;
    };
    let Some((clause, hints)) = step.split_once(" : ") else {
        return false;
    };
    let Some(terms) = clause.strip_suffix(" >= 1") else {
        return false;
    };
    let literals: Vec<&str> = terms.split_whitespace().skip(1).step_by(2).collect();
    literals.len() > 1 && literals.last().is_some_and(|literal| literal.starts_with('~')) && !hints.contains(' ')
}
