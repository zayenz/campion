//! Tier 2: VeriPB checks small hand-written proofs that use every step the
//! writers emit. It must accept each proof, and reject a wrong `pol` step, a
//! wrong `red` witness and a `rup` step whose hints do not suffice with a
//! verification error.
//!
//! Every proof refers to constraints by the ids the writers return, so VeriPB
//! checks the writers' numbering as well as their syntax.
//!
//! The tests are ignored, so ordinary test runs do not need VeriPB.
//! `just veripb` installs the pinned VeriPB and runs them.

use std::fs::{self, File};
use std::io::{self, BufWriter};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use campion_proof::{Bound, Conclusion, ConstraintId, Image, Literal, OpbWriter, Pol, ProofGoal, ProofWriter};

type Variable = &'static str;
type Proof = ProofWriter<BufWriter<File>>;
type Terms = Vec<(i128, Literal<Variable>)>;

/// An OPB model: an objective to minimise and `>=` constraints, numbered from
/// 1 in order.
struct Model {
    objective: Terms,
    constraints: Vec<(Terms, i128)>,
}

fn positive(variable: Variable) -> Literal<Variable> {
    Literal::positive(variable)
}

fn negative(variable: Variable) -> Literal<Variable> {
    Literal::negative(variable)
}

/// Returns the terms of the clause `l₁ + l₂ + … >= 1`, each with coefficient 1.
fn clause<C: From<u8>, const N: usize>(literals: [Literal<Variable>; N]) -> [(C, Literal<Variable>); N] {
    literals.map(|literal| (C::from(1), literal))
}

/// Four pairwise non-adjacent vertices, maximising the clique size. The
/// non-edges are the constraints 1 to 6, in the order ab, ac, bc, ad, bd, cd.
fn independent_four() -> Model {
    let vertices = ["xa", "xb", "xc", "xd"];
    let mut constraints = Vec::new();
    for second in 1..vertices.len() {
        for first in 0..second {
            let non_edge = clause([negative(vertices[first]), negative(vertices[second])]);
            constraints.push((non_edge.to_vec(), 1));
        }
    }
    Model {
        objective: vertices.map(|vertex| (-1, positive(vertex))).to_vec(),
        constraints,
    }
}

/// Writes `model` and the proof that `write_proof` writes, and runs VeriPB on
/// them.
fn check(name: &str, model: &Model, write_proof: impl FnOnce(&mut Proof) -> io::Result<Conclusion>) -> Output {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join("campion-proof-veripb");
    fs::create_dir_all(&directory).unwrap();
    let model_path = directory.join(format!("{name}.opb"));
    let proof_path = model_path.with_extension("pbp");

    let out = BufWriter::new(File::create(&model_path).unwrap());
    let constraints = model.constraints.len();
    // VeriPB does not check the variable count, so the header claims none.
    let mut opb = OpbWriter::new(out, 0, constraints, model.objective.iter().copied(), 0).unwrap();
    for (terms, degree) in &model.constraints {
        opb.at_least(terms.iter().copied(), *degree).unwrap();
    }
    opb.finish().unwrap();

    let out = BufWriter::new(File::create(&proof_path).unwrap());
    let mut proof = ProofWriter::new(out, constraints as u64).unwrap();
    let conclusion = write_proof(&mut proof).unwrap();
    proof.finish(conclusion).unwrap();

    Command::new(veripb())
        .arg(&model_path)
        .arg(&proof_path)
        .output()
        .unwrap()
}

fn veripb() -> PathBuf {
    PathBuf::from(std::env::var_os("VERIPB").expect("VERIPB must name the VeriPB binary; run `just veripb`"))
}

fn describe(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn assert_accepted(output: &Output) {
    assert!(output.status.success(), "{}", describe(output));
}

fn assert_rejected(output: &Output) {
    let explanation = describe(output);
    assert!(!output.status.success(), "VeriPB accepted the proof: {explanation}");
    // A malformed proof fails too, so only a verification error counts.
    assert!(explanation.contains("Verification error"), "{explanation}");
}

/// Proves that the clique has at most one vertex, by Gocht et al.'s
/// at-most-one derivation, and concludes that its size is 1. Without the
/// final division the derived constraint is too weak for the bound.
fn clique_bound(proof: &mut Proof, divides_last: bool) -> io::Result<Conclusion> {
    let solution = [positive("xa"), negative("xb"), negative("xc"), negative("xd")];
    proof.log_improving_solution(solution, -1)?;
    let [ab, ac, bc, ad, bd, cd] = [1, 2, 3, 4, 5, 6].map(ConstraintId::new);
    let three = Pol::from(ab).plus(ac).plus(bc).divided_by(2);
    let four = three.times(2).plus(ad).plus(bd).plus(cd);
    let four = if divides_last { four.divided_by(3) } else { four };
    let at_most_one = proof.pol(&four.saturated())?;
    Ok(Conclusion::Bounds {
        lower: Bound::Value(-1),
        hint: at_most_one,
        upper: Bound::Value(-1),
    })
}

#[test]
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_accepts_a_clique_bound_by_cutting_planes() {
    let model = independent_four();
    assert_accepted(&check("clique-bound", &model, |proof| clique_bound(proof, true)));
    assert_rejected(&check("clique-bound-undivided", &model, |proof| {
        clique_bound(proof, false)
    }));
}

#[test]
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_accepts_a_weighted_bound_with_a_literal_axiom() {
    let model = Model {
        objective: vec![(2, positive("xa")), (3, positive("xb"))],
        constraints: vec![(clause([positive("xa"), positive("xb")]).to_vec(), 1)],
    };
    let output = check("weighted-bound", &model, |proof| {
        proof.log_improving_solution([positive("xa"), negative("xb")], 2)?;
        let objective = Pol::sum([(ConstraintId::new(1), 2)]).plus(Pol::axiom(positive("xb")));
        let bound = proof.pol(&objective)?;
        Ok(Conclusion::Bounds {
            lower: Bound::Value(2),
            hint: bound,
            upper: Bound::Value(2),
        })
    });
    assert_accepted(&output);
}

/// Introduces `zbc ⇔ xb ∧ xc` by three red steps, the last with a subproof of
/// its two database goals, derives `~zbc`, breaks the symmetry of `xb` and
/// `xc` with a subproof of goal `#1`, and introduces `ya ⇔ ~xa`.
fn red_steps(proof: &mut Proof) -> io::Result<()> {
    let implies_b = proof.red(clause([negative("zbc"), positive("xb")]), 1, [("zbc", Image::False)])?;
    let implies_c = proof.red(clause([negative("zbc"), positive("xc")]), 1, [("zbc", Image::False)])?;
    let negated = proof.begin_red(
        clause([positive("zbc"), negative("xb"), negative("xc")]),
        1,
        [("zbc", Image::True)],
    )?;
    for premise in [implies_b, implies_c] {
        let goal = proof.begin_proofgoal(ProofGoal::Constraint(premise))?;
        let contradiction = proof.pol(&Pol::from(negated).plus(goal))?;
        proof.end_proofgoal(contradiction)?;
    }
    proof.end_red()?;
    proof.rup(clause([negative("zbc")]), 1)?;

    let swap = [
        ("xb", Image::Literal(positive("xc"))),
        ("xc", Image::Literal(positive("xb"))),
    ];
    let negated = proof.begin_red(clause([negative("xb"), positive("xc")]), 1, swap)?;
    let goal = proof.begin_proofgoal(ProofGoal::Internal(1))?;
    let contradiction = proof.pol(&Pol::from(negated).plus(goal))?;
    proof.end_proofgoal(contradiction)?;
    proof.end_red()?;

    proof.red(
        clause([negative("ya"), negative("xa")]),
        1,
        [("ya", Image::Literal(negative("xa")))],
    )?;
    Ok(())
}

#[test]
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_accepts_red_steps_with_witnesses_and_subproofs() {
    let model = independent_four();
    let accepted = check("red", &model, |proof| {
        red_steps(proof)?;
        Ok(Conclusion::None)
    });
    assert_accepted(&accepted);

    let rejected = check("red-wrong-witness", &model, |proof| {
        red_steps(proof)?;
        // Goal #1, the constraint under the witness, is `zbc + ~xa >= 1`, which
        // fails since `~zbc` holds and the negated constraint sets `xa`.
        let witness = [("zcb", Image::Literal(negative("zbc")))];
        proof.red(clause([negative("zcb"), negative("xa")]), 1, witness)?;
        Ok(Conclusion::None)
    });
    assert_rejected(&rejected);
}

#[test]
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_accepts_infeasibility_as_infinite_bounds() {
    let model = Model {
        objective: vec![(1, positive("xa")), (2, positive("xb"))],
        constraints: vec![
            (clause([positive("xa"), positive("xb")]).to_vec(), 1),
            (clause([negative("xa")]).to_vec(), 1),
            (clause([negative("xb")]).to_vec(), 1),
        ],
    };
    let output = check("infeasible", &model, |proof| {
        let contradiction = proof.rup(Vec::<(i128, Literal<Variable>)>::new(), 1)?;
        Ok(Conclusion::Bounds {
            lower: Bound::Infinity,
            hint: contradiction,
            upper: Bound::Infinity,
        })
    });
    assert_accepted(&output);
}

/// A chain `~xc ⇒ ~xb ⇒ xa`, which contradicts the unit `~xa`: constraints 1
/// to 3 are `xa + xb >= 1`, `~xa >= 1` and `~xb + xc >= 1`.
fn implication_chain() -> Model {
    Model {
        objective: vec![(1, positive("xc"))],
        constraints: vec![
            (clause([positive("xa"), positive("xb")]).to_vec(), 1),
            (clause([negative("xa")]).to_vec(), 1),
            (clause([negative("xb"), positive("xc")]).to_vec(), 1),
        ],
    }
}

#[test]
#[ignore = "tier 2: needs VeriPB; run `just veripb`"]
fn veripb_propagates_a_hinted_rup_only_over_its_hints() {
    let model = implication_chain();
    let [either, not_a, b_implies_c] = [1, 2, 3].map(ConstraintId::new);
    let derive_c = |name, hints: Vec<ConstraintId>| {
        check(name, &model, |proof| {
            proof.rup_hinted(clause([positive("xc")]), 1, hints)?;
            Ok(Conclusion::None)
        })
    };
    assert_accepted(&derive_c("rup-hinted", vec![either, not_a, b_implies_c]));
    // Without `~xa`, `xa` stays open and nothing conflicts, although the
    // database as a whole implies `xc`.
    assert_rejected(&derive_c("rup-under-hinted", vec![either, b_implies_c]));
}
