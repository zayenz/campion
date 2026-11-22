//! 2-SAT against an oracle over all assignments, its checker against wrong claims, and the
//! `p cnf` reader and writer.

use campion_graph::brute_force::{self, MAX_SATISFIABILITY_VARIABLES};
use campion_graph::formats::{ReadErrorKind, cnf};
use campion_graph::generators::{GeneratorError, planted_two_sat};
use campion_graph::two_sat::{
    Formula, FormulaError, ImplicationCycle, Literal, MAX_VARIABLES, Satisfiability, Step, Violation, solve,
};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

/// Builds a literal from its DIMACS number: `v` is variable `v - 1` and `-v` its negation.
fn literal(number: i32) -> Literal {
    let variable = number.unsigned_abs() - 1;
    if number < 0 {
        Literal::negative(variable)
    } else {
        Literal::positive(variable)
    }
}

fn formula(variables: u32, clauses: &[[i32; 2]]) -> Formula {
    Formula::new(variables, clauses.iter().map(|clause| clause.map(literal)).collect()).unwrap()
}

/// Solves `formula`, confirms the result with the checker, and returns whether the
/// formula is satisfiable.
fn checked_satisfiability(formula: &Formula) -> bool {
    match solve(formula) {
        Satisfiability::Satisfiable(assignment) => {
            assert_eq!(formula.check_assignment(&assignment), Ok(()));
            true
        }
        Satisfiability::Unsatisfiable(cycle) => {
            assert_eq!(formula.check_cycle(&cycle), Ok(()));
            false
        }
    }
}

fn cycle_of(formula: &Formula) -> ImplicationCycle {
    match solve(formula) {
        Satisfiability::Unsatisfiable(cycle) => cycle,
        Satisfiability::Satisfiable(assignment) => panic!("{assignment:?} satisfies the formula"),
    }
}

/// A formula of `variables` variables and exactly `clauses` clauses, whose two literals
/// may share a variable.
fn formula_of(variables: u32, clauses: usize) -> impl Strategy<Value = Formula> {
    let literal = (0..variables, any::<bool>()).prop_map(|(variable, negative)| {
        if negative {
            Literal::negative(variable)
        } else {
            Literal::positive(variable)
        }
    });
    prop::collection::vec([literal.clone(), literal], clauses)
        .prop_map(move |clauses| Formula::new(variables, clauses).unwrap())
}

/// A formula of one to `max_variables` variables and up to `max_clauses` clauses.
fn small_formula(max_variables: u32, max_clauses: usize) -> impl Strategy<Value = Formula> {
    (1..=max_variables, 0..=max_clauses).prop_flat_map(|(variables, clauses)| formula_of(variables, clauses))
}

/// x ∨ y, ¬x ∨ y, x ∨ ¬y and ¬x ∨ ¬y, which every assignment breaks.
fn all_four() -> Formula {
    formula(2, &[[1, 2], [-1, 2], [1, -2], [-1, -2]])
}

#[test]
fn a_satisfiable_formula_gets_an_assignment_that_satisfies_it() {
    let formula = formula(3, &[[1, 2], [-1, 3], [-2, -3], [-3, -3]]);

    let Satisfiability::Satisfiable(assignment) = solve(&formula) else {
        panic!("x1 = false, x2 = true and x3 = false satisfy it");
    };
    // ¬x3 forces x3 false, ¬x1 ∨ x3 then x1 false and x1 ∨ x2 x2 true.
    assert_eq!(assignment, [false, true, false]);
}

#[test]
fn an_unsatisfiable_formula_gets_a_cycle_through_a_literal_and_its_negation() {
    let formula = all_four();

    let cycle = cycle_of(&formula);
    assert_eq!(formula.check_cycle(&cycle), Ok(()));
    let first = cycle.steps[0].literal;
    assert!(cycle.steps.iter().any(|step| step.literal == !first));
}

#[test]
fn contradicting_unit_clauses_give_a_cycle_of_two_steps() {
    let formula = formula(1, &[[1, 1], [-1, -1]]);

    let cycle = cycle_of(&formula);
    let x = Literal::positive(0);
    assert_eq!(
        cycle.steps,
        [Step { literal: x, clause: 1 }, Step { literal: !x, clause: 0 }]
    );
}

#[test]
fn a_clause_of_a_literal_and_its_negation_is_always_true() {
    assert!(checked_satisfiability(&formula(1, &[[1, -1]])));
    assert!(checked_satisfiability(&formula(1, &[[1, -1], [-1, -1]])));
}

#[test]
fn a_formula_without_clauses_or_variables_is_satisfiable() {
    assert_eq!(solve(&formula(0, &[])), Satisfiability::Satisfiable(Vec::new()));
    assert!(checked_satisfiability(&formula(2, &[])));
}

#[test]
fn a_long_chain_of_implications_is_followed_to_its_end() {
    // x0 implies x1, which implies x2 and so on, and x0 holds, so every variable is true.
    let variables = 100_000;
    let mut clauses: Vec<[Literal; 2]> = (1..variables)
        .map(|variable| [Literal::negative(variable - 1), Literal::positive(variable)])
        .collect();
    clauses.push([Literal::positive(0); 2]);
    let chain = Formula::new(variables, clauses.clone()).unwrap();
    assert_eq!(
        solve(&chain),
        Satisfiability::Satisfiable(vec![true; variables as usize])
    );

    // The last variable false as well closes a cycle through every literal.
    clauses.push([Literal::negative(variables - 1); 2]);
    let contradiction = Formula::new(variables, clauses).unwrap();
    assert_eq!(contradiction.check_cycle(&cycle_of(&contradiction)), Ok(()));
}

#[test]
fn a_literal_beyond_the_variables_is_refused() {
    let clauses = vec![[Literal::positive(0), Literal::negative(2)]];

    assert_eq!(
        Formula::new(2, clauses),
        Err(FormulaError::UnknownVariable {
            clause: 0,
            variable: 2,
            variable_count: 2
        })
    );
    assert_eq!(
        Formula::new(MAX_VARIABLES + 1, Vec::new()),
        Err(FormulaError::TooManyVariables {
            variable_count: MAX_VARIABLES + 1
        })
    );
}

#[test]
fn a_wrong_assignment_is_refused() {
    let formula = formula(2, &[[1, 2], [-1, 2]]);

    assert_eq!(formula.check_assignment(&[false, true]), Ok(()));
    assert_eq!(
        formula.check_assignment(&[true, false]),
        Err(Violation::BrokenClause { clause: 1 })
    );
    assert_eq!(
        formula.check_assignment(&[true]),
        Err(Violation::ValueCount {
            variables: 2,
            values: 1
        })
    );
}

#[test]
fn a_wrong_cycle_is_refused() {
    let formula = all_four();
    let cycle = cycle_of(&formula);
    let with_steps = |steps: Vec<Step>| formula.check_cycle(&ImplicationCycle { steps });

    assert_eq!(with_steps(Vec::new()), Err(Violation::EmptyCycle));

    let mut unknown = cycle.steps.clone();
    unknown[0].clause = 4;
    assert_eq!(
        with_steps(unknown),
        Err(Violation::UnknownClause { step: 0, clause: 4 })
    );

    let mut negated = cycle.steps.clone();
    let last = negated.len() - 1;
    negated[last].literal = !negated[last].literal;
    assert_eq!(with_steps(negated), Err(Violation::NoImplication { step: last - 1 }));

    // In x ∨ y and ¬x ∨ ¬y, ¬x implies y, which implies ¬x again, but that walk never
    // meets x.
    let (x, y) = (Literal::positive(0), Literal::positive(1));
    let satisfiable = Formula::new(2, vec![[x, y], [!x, !y]]).unwrap();
    let walk = vec![Step { literal: !x, clause: 0 }, Step { literal: y, clause: 1 }];
    assert_eq!(
        satisfiable.check_cycle(&ImplicationCycle { steps: walk }),
        Err(Violation::NoNegation)
    );
}

#[test]
fn a_planted_formula_is_satisfied_by_its_assignment() {
    let planted = planted_two_sat(50, 200, 7).unwrap();

    assert_eq!(planted.formula.clauses().len(), 200);
    assert_eq!(planted.formula.check_assignment(&planted.assignment), Ok(()));
    assert_eq!(planted, planted_two_sat(50, 200, 7).unwrap());
    assert!(checked_satisfiability(&planted.formula));
}

#[test]
fn clauses_without_variables_cannot_be_planted() {
    assert_eq!(
        planted_two_sat(0, 1, 7),
        Err(GeneratorError::NoVariables { clauses: 1 })
    );
    assert_eq!(planted_two_sat(0, 0, 7).unwrap().formula, formula(0, &[]));
}

#[test]
fn cnf_files_round_trip_through_the_reader_and_writer() {
    let file = b"c A unit clause, a clause across two lines and a SATLIB tail.
p cnf 3 3
1 -3 0
-2
2 0 3 0
%
0
";
    let read = cnf::read(file).unwrap();
    assert_eq!(read, formula(3, &[[1, -3], [-2, 2], [3, 3]]));

    let mut written = Vec::new();
    cnf::write(&read, &mut written).unwrap();
    assert_eq!(
        String::from_utf8(written.clone()).unwrap(),
        "p cnf 3 3\n1 -3 0\n-2 2 0\n3 0\n"
    );
    assert_eq!(cnf::read(&written).unwrap(), read);
}

#[test]
fn a_clause_of_three_literals_is_an_error_naming_it() {
    let error = cnf::read(b"p cnf 3 2\n1 2 0\n1 -2 3 0\n").unwrap_err();

    assert_eq!(
        error.kind,
        ReadErrorKind::ClauseLength {
            clause: 2,
            literals: vec![1, -2, 3]
        }
    );
    assert_eq!(
        error.to_string(),
        "clause 2, `1 -2 3 0`, has 3 literals, but 2-SAT takes one or two"
    );
}

#[test]
fn an_empty_clause_and_a_literal_beyond_the_variables_are_errors() {
    let empty = cnf::read(b"p cnf 1 2\n1 0\n0\n").unwrap_err();
    assert_eq!(
        empty.kind,
        ReadErrorKind::ClauseLength {
            clause: 2,
            literals: Vec::new()
        }
    );

    let beyond = cnf::read(b"p cnf 1 1\n1 2 0\n").unwrap_err();
    assert!(matches!(beyond.kind, ReadErrorKind::Layout { .. }), "{beyond}");
    assert!(cnf::read(b"p sp 2 1\na 1 2 0\n").is_err());
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn satisfiability_agrees_with_the_oracle(formula in small_formula(8, 24)) {
        prop_assert_eq!(checked_satisfiability(&formula), brute_force::is_satisfiable(&formula).unwrap());
    }

    /// Two clauses per variable, the ratio at which random 2-SAT turns unsatisfiable, give
    /// both answers often.
    #[test]
    fn satisfiability_of_random_formulas_agrees_with_the_oracle(
        formula in (1..=MAX_SATISFIABILITY_VARIABLES).prop_flat_map(|variables| formula_of(variables, 2 * variables as usize)),
    ) {
        prop_assert_eq!(checked_satisfiability(&formula), brute_force::is_satisfiable(&formula).unwrap());
    }

    #[test]
    fn permuting_the_clauses_leaves_satisfiability_unchanged(formula in small_formula(10, 30), salt: u64) {
        let clauses = formula.clauses();
        let permuted: Vec<[Literal; 2]> = shuffled(clauses.len(), salt).into_iter().map(|index| clauses[index]).collect();
        let permuted = Formula::new(formula.variable_count(), permuted).unwrap();

        prop_assert_eq!(checked_satisfiability(&permuted), checked_satisfiability(&formula));
    }

    #[test]
    fn planted_formulas_are_satisfiable(variables in 1..200_u32, clauses in 0..800_u32, seed: u64) {
        let planted = planted_two_sat(variables, clauses, seed).unwrap();

        prop_assert_eq!(planted.formula.check_assignment(&planted.assignment), Ok(()));
        prop_assert!(checked_satisfiability(&planted.formula));
    }

    /// A step moved to another clause, or a value flipped, must be refused unless the
    /// result still proves the claim.
    #[test]
    fn a_changed_certificate_is_refused_unless_it_still_holds(formula in small_formula(6, 18), position: prop::sample::Index) {
        match solve(&formula) {
            Satisfiability::Satisfiable(mut assignment) => {
                prop_assume!(!assignment.is_empty());
                let variable = position.index(assignment.len());
                assignment[variable] = !assignment[variable];
                let still_satisfied = formula.clauses().iter().all(|clause| clause.iter().any(|l| l.is_true(&assignment)));
                prop_assert_eq!(formula.check_assignment(&assignment).is_ok(), still_satisfied);
            }
            Satisfiability::Unsatisfiable(mut cycle) => {
                let step = position.index(cycle.steps.len());
                let clause = cycle.steps[step].clause;
                cycle.steps[step].clause = (clause + 1) % formula.clauses().len();
                let next = cycle.steps[(step + 1) % cycle.steps.len()].literal;
                let [a, b] = formula.clauses()[cycle.steps[step].clause];
                let implication = (!cycle.steps[step].literal, next);
                let still_implies = (a, b) == implication || (b, a) == implication;
                prop_assert_eq!(formula.check_cycle(&cycle).is_ok(), still_implies);
            }
        }
    }
}
