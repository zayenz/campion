//! VeriPB proof logging for Campion.
//!
//! [`OpbWriter`] writes a pseudo-Boolean model in OPB, and [`ProofWriter`]
//! writes proof steps in [VeriPB](https://gitlab.com/MIAOresearch/software/VeriPB)'s
//! proof format 3.0. VeriPB then checks the proof against the model.
//!
//! The crate knows nothing of any problem family. A family builds its encoding
//! on these writers behind its `proof` feature, and names its variables with
//! any type that implements [`Display`]:
//!
//! ```
//! use campion_proof::{Conclusion, ConstraintId, Literal, OpbWriter, ProofWriter};
//!
//! let mut model = OpbWriter::new(Vec::new(), 2, 2, [(3, Literal::positive("xa")), (5, Literal::positive("xb"))], 0)?;
//! model.at_least([(1, Literal::positive("xa")), (1, Literal::positive("xb"))], 1)?;
//! model.at_least([(1, Literal::negative("xa")), (1, Literal::negative("xb"))], 1)?;
//! let model = String::from_utf8(model.finish()?).unwrap();
//! assert_eq!(
//!     model,
//!     "* #variable= 2 #constraint= 2\n\
//!      min: 3 xa 5 xb ;\n\
//!      1 xa 1 xb >= 1 ;\n\
//!      1 ~xa 1 ~xb >= 1 ;\n"
//! );
//!
//! let mut proof = ProofWriter::new(Vec::new(), 2)?;
//! let solution = proof.log_improving_solution([Literal::positive("xa"), Literal::negative("xb")], 3)?;
//! assert_eq!(solution, ConstraintId::new(3));
//! let proof = String::from_utf8(proof.finish(Conclusion::None)?).unwrap();
//! assert_eq!(
//!     proof,
//!     "pseudo-Boolean proof version 3.0\n\
//!      soli xa ~xb : 3 ;\n\
//!      output NONE ;\n\
//!      conclusion NONE ;\n\
//!      end pseudo-Boolean proof ;\n"
//! );
//! # Ok::<(), std::io::Error>(())
//! ```
//!
//! VeriPB numbers the model's constraints from 1 in the order they are
//! written, so a family that writes them in a fixed order can refer to each
//! one by its [`ConstraintId`] in later proof steps. Each derived constraint
//! takes the next number, which the step that writes it returns.
//!
//! The proof steps are `soli`, which logs an improving solution; `rup`, which
//! derives a constraint by unit propagation, over the whole database or only
//! over hinted constraints; `pol`, which derives one by
//! cutting planes from a [`Pol`]; `red`, which derives one by
//! redundance-based strengthening with a witness and an optional subproof;
//! `core`, which moves derived constraints to the core set; and `del`, which
//! deletes constraints. A proof concludes nothing, or bounds
//! on the objective, which also state infeasibility ([`Conclusion`]).
//!
//! # Coefficient range
//!
//! Every number the writers write is an `i128`: the objective's
//! coefficients and constant, each constraint's coefficients and degree, the
//! value of a logged solution and the bounds of a conclusion. `pol` factors
//! and divisors are `u128`. VeriPB's integers have no size limit, so these
//! types are the only limit on a proof's numbers. The writers only format
//! what they are given; a family that computes the numbers checks its own
//! arithmetic against this range.

mod files;
pub use files::write_files;

use std::fmt::{self, Display, Formatter};
use std::io::{self, Write};

/// A variable or its negation. `V` names the variable through [`Display`], so
/// a family can pass typed variables without building strings.
///
/// VeriPB accepts names of at least two characters that start with a letter
/// and use only `A-Za-z0-9_[]{}^-`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Literal<V> {
    pub variable: V,
    pub negated: bool,
}

impl<V> Literal<V> {
    /// Returns the literal that is true when `variable` is.
    pub fn positive(variable: V) -> Self {
        Self {
            variable,
            negated: false,
        }
    }

    /// Returns the literal that is true when `variable` is false.
    pub fn negative(variable: V) -> Self {
        Self {
            variable,
            negated: true,
        }
    }
}

/// Writes `x` or `~x`.
impl<V: Display> Display for Literal<V> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        if self.negated {
            write!(formatter, "~{}", self.variable)
        } else {
            write!(formatter, "{}", self.variable)
        }
    }
}

/// Writes an OPB model: a header, the objective, then `>=` constraints.
///
/// Write an equality as two `>=` constraints, so that each constraint's number
/// is plain from the order of the calls.
pub struct OpbWriter<W: Write> {
    out: W,
}

impl<W: Write> OpbWriter<W> {
    /// Writes the header `* #variable= {variables} #constraint= {constraints}`
    /// and the objective `min: … ;`: the terms of `objective`, then
    /// `constant` unless it is zero. The objective is `min: 0 ;` when both
    /// are empty. OPB puts the objective first, so the constructor takes it.
    ///
    /// VeriPB counts the constant in the value of each logged solution and
    /// adds it to the lower bound that a conclusion's hint proves.
    ///
    /// The counts are the caller's claim; VeriPB does not check them.
    pub fn new<V: Display>(
        mut out: W,
        variables: usize,
        constraints: usize,
        objective: impl IntoIterator<Item = (i128, Literal<V>)>,
        constant: i128,
    ) -> io::Result<Self> {
        writeln!(out, "* #variable= {variables} #constraint= {constraints}")?;
        write!(out, "min: ")?;
        let terms = write_terms(&mut out, objective)?;
        if constant != 0 || terms == 0 {
            write!(out, "{constant} ")?;
        }
        writeln!(out, ";")?;
        Ok(Self { out })
    }

    /// Writes the comment line `* {text}`.
    pub fn comment(&mut self, text: &str) -> io::Result<()> {
        writeln!(self.out, "* {text}")
    }

    /// Writes the constraint `c₁ l₁ c₂ l₂ … >= degree ;`. An empty sum is
    /// allowed.
    pub fn at_least<V: Display>(
        &mut self,
        terms: impl IntoIterator<Item = (i128, Literal<V>)>,
        degree: i128,
    ) -> io::Result<()> {
        write_terms(&mut self.out, terms)?;
        writeln!(self.out, ">= {degree} ;")
    }

    /// Flushes and returns the writer.
    pub fn finish(mut self) -> io::Result<W> {
        self.out.flush()?;
        Ok(self.out)
    }
}

/// The number of a constraint in a proof. VeriPB numbers the model's
/// constraints from 1 in file order, and each derived constraint takes the
/// next number. Displayed as the number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ConstraintId(u64);

impl ConstraintId {
    /// Returns the id of the constraint numbered `number`, counting from 1.
    pub const fn new(number: u64) -> Self {
        Self(number)
    }

    /// Returns the constraint's number, counting from 1.
    pub const fn number(self) -> u64 {
        self.0
    }
}

impl Display for ConstraintId {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

/// One side of a `conclusion BOUNDS`: a value of the objective, or infinity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bound {
    Value(i128),
    /// Displayed as `INF`.
    Infinity,
}

impl Display for Bound {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Value(value) => write!(formatter, "{value}"),
            Self::Infinity => write!(formatter, "INF"),
        }
    }
}

/// What a proof concludes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conclusion {
    /// Nothing: `conclusion NONE ;`.
    None,
    /// The objective lies between `lower` and `upper`:
    /// `conclusion BOUNDS lower : hint upper ;`.
    ///
    /// VeriPB checks that objective ≥ `lower` follows from the constraint
    /// `hint` by adding literal axioms, and that `upper` is the value of the
    /// last logged solution, or `INF` if there is none. A hint that is a
    /// contradiction proves any `lower`, `INF` included.
    ///
    /// Infeasibility is `lower` and `upper` both [`Bound::Infinity`], with a
    /// contradiction as `hint`. VeriPB refuses `conclusion UNSAT` for a model
    /// with an objective, and every model that [`OpbWriter`] writes has one.
    Bounds {
        lower: Bound,
        hint: ConstraintId,
        upper: Bound,
    },
}

/// A cutting-planes derivation for a `pol` step, in reverse Polish notation.
/// It is built left to right from constraints and literal axioms, and
/// displayed as the text VeriPB reads.
///
/// The at-most-one constraint `~xa + ~xb + ~xc + ~xd >= 3` follows from the
/// six pairwise constraints `~xu + ~xv >= 1`, numbered 1 to 6 in the order
/// ab, ac, bc, ad, bd, cd:
///
/// ```
/// use campion_proof::{ConstraintId, Pol};
///
/// let [ab, ac, bc, ad, bd, cd] = [1, 2, 3, 4, 5, 6].map(ConstraintId::new);
/// let three = Pol::from(ab).plus(ac).plus(bc).divided_by(2);
/// let four = three.times(2).plus(ad).plus(bd).plus(cd).divided_by(3).saturated();
/// assert_eq!(four.to_string(), "1 2 + 3 + 2 d 2 * 4 + 5 + 6 + 3 d s");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pol {
    text: String,
}

impl Pol {
    /// Returns the literal axiom `literal >= 0`, written `x` or `~x`.
    pub fn axiom<V: Display>(literal: Literal<V>) -> Self {
        Self {
            text: literal.to_string(),
        }
    }

    /// Returns the sum of the constraints with their positive factors,
    /// `a b k * + …`, leaving out a factor of 1.
    ///
    /// # Panics
    ///
    /// Panics if `terms` is empty or a factor is zero.
    pub fn sum(terms: impl IntoIterator<Item = (ConstraintId, u128)>) -> Self {
        let mut terms = terms.into_iter();
        let (first, factor) = terms.next().expect("a pol sum adds at least one constraint");
        terms.fold(Self::from(first).times(factor), |sum, (id, factor)| {
            sum.plus(Self::from(id).times(factor))
        })
    }

    /// Returns the sum of the constraints with their positive factors, added
    /// in a balanced tree, `a b + c d + +` for four, leaving out a factor of 1.
    ///
    /// VeriPB 3.0.2 adds by merging the second operand into a copy of the
    /// first. Over constraints that share few literals, [`sum`](Self::sum)
    /// copies each term once for every term after it, and this sum copies
    /// each about log₂ n times.
    ///
    /// # Panics
    ///
    /// Panics if `terms` is empty or a factor is zero.
    pub fn balanced_sum(terms: &[(ConstraintId, u128)]) -> Self {
        fn push(pol: Option<Pol>, terms: &[(ConstraintId, u128)]) -> Pol {
            match terms {
                [] => panic!("a pol sum adds at least one constraint"),
                [(id, factor)] => pol.map_or_else(|| Pol::from(*id), |pol| pol.then(id)).times(*factor),
                _ => {
                    let (left, right) = terms.split_at(terms.len() / 2);
                    push(Some(push(pol, left)), right).then('+')
                }
            }
        }
        push(None, terms)
    }

    /// Returns `self` plus `other`: `… other +`.
    pub fn plus(self, other: impl Into<Pol>) -> Self {
        self.then(other.into()).then('+')
    }

    /// Returns `self` multiplied by `factor`: `… factor *`. A factor of 1
    /// writes nothing.
    ///
    /// # Panics
    ///
    /// Panics if `factor` is zero.
    pub fn times(self, factor: u128) -> Self {
        assert!(factor > 0, "a pol factor is positive");
        if factor == 1 {
            return self;
        }
        self.then(factor).then('*')
    }

    /// Returns `self` divided by `divisor`, rounding up: `… divisor d`. A
    /// divisor of 1 writes nothing.
    ///
    /// # Panics
    ///
    /// Panics if `divisor` is zero.
    pub fn divided_by(self, divisor: u128) -> Self {
        assert!(divisor > 0, "a pol divisor is positive");
        if divisor == 1 {
            return self;
        }
        self.then(divisor).then('d')
    }

    /// Returns `self` saturated, each coefficient cut to the degree: `… s`.
    pub fn saturated(self) -> Self {
        self.then('s')
    }

    /// Appends ` {token}`.
    fn then(mut self, token: impl Display) -> Self {
        use std::fmt::Write as _;
        write!(self.text, " {token}").expect("writing to a String does not fail");
        self
    }
}

/// The constraint with this id.
impl From<ConstraintId> for Pol {
    fn from(id: ConstraintId) -> Self {
        Self { text: id.to_string() }
    }
}

impl Display for Pol {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.text)
    }
}

/// What a red step's witness maps a variable to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Image<V> {
    /// Displayed as `0`.
    False,
    /// Displayed as `1`.
    True,
    /// Displayed as `x` or `~x`.
    Literal(Literal<V>),
}

impl<V: Display> Display for Image<V> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::False => write!(formatter, "0"),
            Self::True => write!(formatter, "1"),
            Self::Literal(literal) => write!(formatter, "{literal}"),
        }
    }
}

/// A goal of a red subproof.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProofGoal {
    /// A goal that VeriPB numbers within the step, displayed as `#n`. For a
    /// red step, `#1` is the constraint under the witness and `#2` the
    /// objective under the witness, which exists only if the model has an
    /// objective.
    Internal(u32),
    /// A constraint of the database that the witness changes, displayed as
    /// its id.
    Constraint(ConstraintId),
}

impl Display for ProofGoal {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Internal(number) => write!(formatter, "#{number}"),
            Self::Constraint(id) => write!(formatter, "{id}"),
        }
    }
}

/// Writes a VeriPB proof in format 3.0 and numbers the constraints it
/// derives.
///
/// Each step that derives a constraint returns its [`ConstraintId`]. The
/// numbers continue after the model's constraints, so the writer needs their
/// count.
///
/// Inside a red subproof the numbering goes on: opening the subproof derives
/// the negated constraint, opening a proof goal derives the negated goal, and
/// closing the subproof derives the red constraint, while closing a goal
/// derives nothing. VeriPB deletes the constraints derived in a goal when the
/// goal closes, and those derived in the subproof when it closes, so their
/// ids must not be used afterwards.
pub struct ProofWriter<W: Write> {
    out: W,
    /// The id of the last constraint, of the model or derived.
    last: u64,
    scope: Scope,
}

impl<W: Write> ProofWriter<W> {
    /// Writes the header line `pseudo-Boolean proof version 3.0` for a model
    /// of `model_constraints` constraints.
    pub fn new(mut out: W, model_constraints: u64) -> io::Result<Self> {
        // VeriPB refuses a semicolon after the header, unlike every later line.
        writeln!(out, "pseudo-Boolean proof version 3.0")?;
        Ok(Self {
            out,
            last: model_constraints,
            scope: Scope::Proof,
        })
    }

    /// Writes `strengthening_to_core on ;`, after which only core constraints
    /// become proof goals of a `red` step, and the constraints that `red`
    /// derives go to the core set. Write it before any step that it should
    /// govern, once.
    pub fn strengthening_to_core(&mut self) -> io::Result<()> {
        writeln!(self.out, "strengthening_to_core on ;")
    }

    /// Writes `soli l₁ l₂ … : value ;`. VeriPB checks that the literals, after
    /// unit propagation, give a solution whose objective value is exactly
    /// `value`, and then derives objective ≤ `value` − 1, whose id it
    /// returns. Each logged solution must improve on the last one.
    pub fn log_improving_solution<V: Display>(
        &mut self,
        solution: impl IntoIterator<Item = Literal<V>>,
        value: i128,
    ) -> io::Result<ConstraintId> {
        write!(self.out, "soli")?;
        for literal in solution {
            write!(self.out, " {literal}")?;
        }
        writeln!(self.out, " : {value} ;")?;
        Ok(self.next_id())
    }

    /// Writes `rup c₁ l₁ c₂ l₂ … >= degree ;`, which VeriPB checks by unit
    /// propagation on the constraint's negation, and returns the
    /// constraint's id. An empty sum with a positive degree is a
    /// contradiction.
    pub fn rup<V: Display>(
        &mut self,
        terms: impl IntoIterator<Item = (i128, Literal<V>)>,
        degree: i128,
    ) -> io::Result<ConstraintId> {
        self.rup_hinted(terms, degree, [])
    }

    /// Writes `rup c₁ l₁ c₂ l₂ … >= degree : h₁ h₂ … ;`, the [`rup`](Self::rup)
    /// step with hints, and returns the constraint's id. VeriPB then
    /// propagates only over the hinted constraints and the negation, which is
    /// far cheaper on a large database, so the step fails unless the hints
    /// suffice. With no hints it writes the plain `rup` step.
    pub fn rup_hinted<V: Display>(
        &mut self,
        terms: impl IntoIterator<Item = (i128, Literal<V>)>,
        degree: i128,
        hints: impl IntoIterator<Item = ConstraintId>,
    ) -> io::Result<ConstraintId> {
        write!(self.out, "rup ")?;
        write_terms(&mut self.out, terms)?;
        write!(self.out, ">= {degree}")?;
        let mut hints = hints.into_iter().peekable();
        if hints.peek().is_some() {
            write!(self.out, " :")?;
            for hint in hints {
                write!(self.out, " {hint}")?;
            }
        }
        writeln!(self.out, " ;")?;
        Ok(self.next_id())
    }

    /// Writes `pol {derivation} ;`, which VeriPB checks by carrying out the
    /// cutting-planes derivation, and returns the derived constraint's id.
    pub fn pol(&mut self, derivation: &Pol) -> io::Result<ConstraintId> {
        writeln!(self.out, "pol {derivation} ;")?;
        Ok(self.next_id())
    }

    /// Writes `red c₁ l₁ c₂ l₂ … >= degree : v₁ -> i₁ v₂ -> i₂ … ;`, which
    /// derives the constraint by redundance-based strengthening, and returns
    /// its id. VeriPB checks that every constraint the witness changes
    /// follows from the database and the negated constraint, and fails the
    /// step if it cannot prove one of them automatically; write the step with
    /// [`begin_red`](Self::begin_red) to prove them in a subproof.
    ///
    /// # Panics
    ///
    /// Panics if `witness` is empty.
    pub fn red<V: Display>(
        &mut self,
        terms: impl IntoIterator<Item = (i128, Literal<V>)>,
        degree: i128,
        witness: impl IntoIterator<Item = (V, Image<V>)>,
    ) -> io::Result<ConstraintId> {
        self.write_red_head(terms, degree, witness)?;
        writeln!(self.out, " ;")?;
        Ok(self.next_id())
    }

    /// Writes `red … : subproof`, the [`red`](Self::red) step with a
    /// subproof, and returns the id of the negated constraint, ¬C, which the
    /// subproof may use. Prove the goals with
    /// [`begin_proofgoal`](Self::begin_proofgoal) and
    /// [`end_proofgoal`](Self::end_proofgoal), then close the step with
    /// [`end_red`](Self::end_red). VeriPB tries to prove every goal the
    /// subproof leaves out automatically.
    ///
    /// # Panics
    ///
    /// Panics if `witness` is empty or a subproof is already open.
    pub fn begin_red<V: Display>(
        &mut self,
        terms: impl IntoIterator<Item = (i128, Literal<V>)>,
        degree: i128,
        witness: impl IntoIterator<Item = (V, Image<V>)>,
    ) -> io::Result<ConstraintId> {
        assert_eq!(
            self.scope,
            Scope::Proof,
            "a red subproof cannot open inside another subproof"
        );
        self.write_red_head(terms, degree, witness)?;
        writeln!(self.out, " : subproof")?;
        self.scope = Scope::Subproof;
        Ok(self.next_id())
    }

    /// Writes `proofgoal #n` or `proofgoal id`, which opens the proof of
    /// `goal`, and returns the id of the negated goal. Close it with
    /// [`end_proofgoal`](Self::end_proofgoal).
    ///
    /// # Panics
    ///
    /// Panics unless a red subproof is open with no goal open in it, or if
    /// `goal` is [`ProofGoal::Internal(0)`](ProofGoal::Internal).
    pub fn begin_proofgoal(&mut self, goal: ProofGoal) -> io::Result<ConstraintId> {
        assert_eq!(
            self.scope,
            Scope::Subproof,
            "a proof goal opens directly inside a red subproof"
        );
        assert_ne!(goal, ProofGoal::Internal(0), "internal proof goals are numbered from 1");
        writeln!(self.out, "proofgoal {goal}")?;
        self.scope = Scope::ProofGoal;
        Ok(self.next_id())
    }

    /// Writes `qed : contradiction ;`, which closes the open proof goal with
    /// the contradiction derived in it.
    ///
    /// # Panics
    ///
    /// Panics if no proof goal is open.
    pub fn end_proofgoal(&mut self, contradiction: ConstraintId) -> io::Result<()> {
        assert_eq!(self.scope, Scope::ProofGoal, "no proof goal is open");
        writeln!(self.out, "qed : {contradiction} ;")?;
        self.scope = Scope::Subproof;
        Ok(())
    }

    /// Writes `qed ;`, which closes the red subproof, and returns the id of
    /// the constraint that the [`begin_red`](Self::begin_red) step derives.
    ///
    /// # Panics
    ///
    /// Panics unless a red subproof is open with no goal open in it.
    pub fn end_red(&mut self) -> io::Result<ConstraintId> {
        assert_eq!(
            self.scope,
            Scope::Subproof,
            "a red subproof closes after its proof goals"
        );
        writeln!(self.out, "qed ;")?;
        self.scope = Scope::Proof;
        Ok(self.next_id())
    }

    /// Writes `core id i j … ;`, which moves derived constraints to the core
    /// set. VeriPB propagates a logged solution over the core constraints,
    /// so this suits constraints that fix the values of new variables.
    /// Writes nothing for no ids.
    pub fn move_to_core(&mut self, ids: impl IntoIterator<Item = ConstraintId>) -> io::Result<()> {
        self.write_ids("core", ids)
    }

    /// Writes `del id i j … ;`, which drops derived constraints. Writes
    /// nothing for no ids.
    pub fn delete(&mut self, ids: impl IntoIterator<Item = ConstraintId>) -> io::Result<()> {
        self.write_ids("del", ids)
    }

    /// Writes `rule id i j … ;`, or nothing for no ids.
    fn write_ids(&mut self, rule: &str, ids: impl IntoIterator<Item = ConstraintId>) -> io::Result<()> {
        let mut ids = ids.into_iter().peekable();
        if ids.peek().is_none() {
            return Ok(());
        }
        write!(self.out, "{rule} id")?;
        for id in ids {
            write!(self.out, " {id}")?;
        }
        writeln!(self.out, " ;")
    }

    /// Writes the closing lines `output NONE ;`, the `conclusion` and
    /// `end pseudo-Boolean proof ;`, flushes and returns the writer.
    ///
    /// # Panics
    ///
    /// Panics if a red subproof is open.
    pub fn finish(mut self, conclusion: Conclusion) -> io::Result<W> {
        assert_eq!(self.scope, Scope::Proof, "a proof cannot finish inside a red subproof");
        writeln!(self.out, "output NONE ;")?;
        match conclusion {
            Conclusion::None => writeln!(self.out, "conclusion NONE ;")?,
            Conclusion::Bounds { lower, hint, upper } => {
                writeln!(self.out, "conclusion BOUNDS {lower} : {hint} {upper} ;")?;
            }
        }
        writeln!(self.out, "end pseudo-Boolean proof ;")?;
        self.out.flush()?;
        Ok(self.out)
    }

    /// Writes `red c₁ l₁ c₂ l₂ … >= degree : v₁ -> i₁ v₂ -> i₂ …`, the part
    /// of a red step before its ending.
    fn write_red_head<V: Display>(
        &mut self,
        terms: impl IntoIterator<Item = (i128, Literal<V>)>,
        degree: i128,
        witness: impl IntoIterator<Item = (V, Image<V>)>,
    ) -> io::Result<()> {
        let mut witness = witness.into_iter().peekable();
        assert!(
            witness.peek().is_some(),
            "a red step needs a witness; an implied constraint is a rup step"
        );
        write!(self.out, "red ")?;
        write_terms(&mut self.out, terms)?;
        write!(self.out, ">= {degree} :")?;
        for (variable, image) in witness {
            write!(self.out, " {variable} -> {image}")?;
        }
        Ok(())
    }

    fn next_id(&mut self) -> ConstraintId {
        self.last += 1;
        ConstraintId(self.last)
    }
}

/// Where the next step of a proof goes, which decides the steps that may
/// follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scope {
    /// The proof itself, outside any subproof.
    Proof,
    /// A red subproof, outside its proof goals.
    Subproof,
    /// A proof goal of a red subproof.
    ProofGoal,
}

/// Writes `c₁ l₁ c₂ l₂ … `, each term followed by a space, and returns the
/// number of terms.
fn write_terms<V: Display>(
    out: &mut impl Write,
    terms: impl IntoIterator<Item = (impl Display, Literal<V>)>,
) -> io::Result<usize> {
    let mut count = 0;
    for (coefficient, literal) in terms {
        write!(out, "{coefficient} {literal} ")?;
        count += 1;
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(write: impl FnOnce(&mut OpbWriter<Vec<u8>>) -> io::Result<()>) -> String {
        let mut writer = OpbWriter::new(Vec::new(), 3, 1, [(2, Literal::positive("xa"))], 0).unwrap();
        write(&mut writer).unwrap();
        String::from_utf8(writer.finish().unwrap()).unwrap()
    }

    #[test]
    fn a_model_starts_with_the_counts_and_the_objective() {
        assert_eq!(model(|_| Ok(())), "* #variable= 3 #constraint= 1\nmin: 2 xa ;\n");
    }

    /// Returns the objective line of a model with these terms and constant.
    fn objective(terms: &[(i128, Literal<&str>)], constant: i128) -> String {
        let writer = OpbWriter::new(Vec::new(), 0, 0, terms.iter().copied(), constant).unwrap();
        let text = String::from_utf8(writer.finish().unwrap()).unwrap();
        text.lines().nth(1).unwrap().to_owned()
    }

    #[test]
    fn an_empty_objective_is_zero() {
        assert_eq!(objective(&[], 0), "min: 0 ;");
    }

    #[test]
    fn a_constant_follows_the_objective_terms() {
        assert_eq!(objective(&[(2, Literal::positive("xa"))], -3), "min: 2 xa -3 ;");
        assert_eq!(objective(&[], 4), "min: 4 ;");
    }

    #[test]
    fn coefficients_beyond_i64_are_written_exactly() {
        let beyond = i128::from(i64::MAX) + 1;
        assert_eq!(
            objective(&[(beyond, Literal::positive("xa"))], -beyond),
            "min: 9223372036854775808 xa -9223372036854775808 ;"
        );
    }

    #[test]
    fn a_constraint_keeps_negative_coefficients_and_negated_literals() {
        let text = model(|writer| writer.at_least([(-1, Literal::positive("xa")), (3, Literal::negative("xb"))], -1));
        assert!(text.ends_with("min: 2 xa ;\n-1 xa 3 ~xb >= -1 ;\n"), "{text}");
    }

    #[test]
    fn a_constraint_may_have_no_terms() {
        let text = model(|writer| writer.at_least(Vec::<(i128, Literal<&str>)>::new(), 0));
        assert!(text.ends_with("min: 2 xa ;\n>= 0 ;\n"), "{text}");
    }

    #[test]
    fn a_comment_starts_with_a_star() {
        let text = model(|writer| writer.comment("scaled"));
        assert!(text.ends_with("min: 2 xa ;\n* scaled\n"), "{text}");
    }

    fn proof(write: impl FnOnce(&mut ProofWriter<Vec<u8>>) -> io::Result<()>, conclusion: Conclusion) -> String {
        let mut writer = ProofWriter::new(Vec::new(), 4).unwrap();
        write(&mut writer).unwrap();
        String::from_utf8(writer.finish(conclusion).unwrap()).unwrap()
    }

    /// Returns the lines between the header and the closing lines.
    fn steps(text: &str) -> Vec<&str> {
        let lines: Vec<&str> = text.lines().collect();
        lines[1..lines.len() - 3].to_vec()
    }

    #[test]
    fn a_proof_logs_a_solution_with_its_value_and_concludes_nothing() {
        let text = proof(
            |writer| {
                let id = writer.log_improving_solution([Literal::negative("xa"), Literal::positive("xb")], -4)?;
                assert_eq!(id, ConstraintId::new(5));
                Ok(())
            },
            Conclusion::None,
        );
        assert_eq!(
            text,
            "pseudo-Boolean proof version 3.0\n\
             soli ~xa xb : -4 ;\n\
             output NONE ;\n\
             conclusion NONE ;\n\
             end pseudo-Boolean proof ;\n"
        );
    }

    #[test]
    fn derived_constraints_are_numbered_after_the_model() {
        let text = proof(
            |writer| {
                let solution = writer.log_improving_solution([Literal::positive("xa")], 2)?;
                let unit = writer.rup([(1, Literal::negative("xb"))], 1)?;
                let sum = writer.pol(&Pol::sum([(solution, 1), (unit, 3)]))?;
                writer.delete([unit, solution])?;
                let contradiction = writer.rup(Vec::<(i128, Literal<&str>)>::new(), 1)?;
                assert_eq!(
                    [solution, unit, sum, contradiction].map(|id| id.to_string()),
                    ["5", "6", "7", "8"]
                );
                Ok(())
            },
            Conclusion::None,
        );
        assert_eq!(
            steps(&text),
            [
                "soli xa : 2 ;",
                "rup 1 ~xb >= 1 ;",
                "pol 5 6 3 * + ;",
                "del id 6 5 ;",
                "rup >= 1 ;"
            ]
        );
    }

    #[test]
    fn a_hinted_rup_lists_its_hints_after_a_colon() {
        let text = proof(
            |writer| {
                writer.rup_hinted(
                    [(1, Literal::negative("xa")), (2, Literal::positive("xb"))],
                    2,
                    [id(1), id(3)],
                )?;
                writer.rup_hinted(Vec::<(i128, Literal<&str>)>::new(), 1, [id(5)])?;
                writer.rup_hinted([(1, Literal::positive("xb"))], 1, [])?;
                Ok(())
            },
            Conclusion::None,
        );
        assert_eq!(
            steps(&text),
            ["rup 1 ~xa 2 xb >= 2 : 1 3 ;", "rup >= 1 : 5 ;", "rup 1 xb >= 1 ;"]
        );
    }

    #[test]
    fn pol_writes_multipliers_in_reverse_polish_and_omits_one() {
        let ids = [1, 2, 3].map(ConstraintId::new);
        let text = proof(
            |writer| {
                writer.pol(&Pol::sum([(ids[0], 2)]))?;
                writer.pol(&Pol::sum([(ids[0], 1), (ids[1], 1), (ids[2], u128::MAX)]))?;
                Ok(())
            },
            Conclusion::None,
        );
        assert_eq!(
            steps(&text),
            [
                "pol 1 2 * ;",
                "pol 1 2 + 3 340282366920938463463374607431768211455 * + ;"
            ]
        );
    }

    #[test]
    #[should_panic(expected = "at least one constraint")]
    fn pol_refuses_an_empty_sum() {
        Pol::sum([]);
    }

    #[test]
    fn a_balanced_sum_adds_halves() {
        let terms = [(id(1), 1), (id(2), 2), (id(3), 1), (id(4), 1), (id(5), 3)];
        assert_eq!(Pol::balanced_sum(&terms[..1]).to_string(), "1");
        assert_eq!(Pol::balanced_sum(&terms[..4]).to_string(), "1 2 2 * + 3 4 + +");
        assert_eq!(Pol::balanced_sum(&terms).to_string(), "1 2 2 * + 3 4 5 3 * + + +");
    }

    #[test]
    #[should_panic(expected = "at least one constraint")]
    fn pol_refuses_an_empty_balanced_sum() {
        Pol::balanced_sum(&[]);
    }

    fn id(number: u64) -> ConstraintId {
        ConstraintId::new(number)
    }

    #[test]
    fn pol_combines_constraints_axioms_and_operations() {
        let at_most_one = Pol::from(id(1))
            .plus(id(2))
            .plus(id(3))
            .divided_by(2)
            .times(2)
            .plus(id(4))
            .plus(id(5))
            .plus(id(6))
            .divided_by(3)
            .saturated();
        assert_eq!(at_most_one.to_string(), "1 2 + 3 + 2 d 2 * 4 + 5 + 6 + 3 d s");
        let weakened = Pol::from(id(1)).plus(Pol::axiom(Literal::negative("xb")));
        assert_eq!(weakened.to_string(), "1 ~xb +");
        let nested = Pol::from(id(1)).plus(Pol::from(id(2)).times(3));
        assert_eq!(nested.to_string(), "1 2 3 * +");
        assert_eq!(Pol::from(id(1)).times(1).divided_by(1).to_string(), "1");
    }

    #[test]
    #[should_panic(expected = "divisor is positive")]
    fn pol_refuses_a_zero_divisor() {
        Pol::from(id(1)).divided_by(0);
    }

    #[test]
    fn red_writes_the_constraint_and_its_witness() {
        let text = proof(
            |writer| {
                let ids = [
                    writer.red(
                        [(1, Literal::negative("zbc")), (1, Literal::positive("xb"))],
                        1,
                        [("zbc", Image::False)],
                    )?,
                    writer.red(
                        [
                            (1, Literal::positive("zbc")),
                            (1, Literal::negative("xb")),
                            (1, Literal::negative("xc")),
                        ],
                        1,
                        [("zbc", Image::True)],
                    )?,
                    writer.red(
                        [(1, Literal::negative("xb")), (1, Literal::positive("xc"))],
                        1,
                        [
                            ("xb", Image::Literal(Literal::positive("xc"))),
                            ("xc", Image::Literal(Literal::positive("xb"))),
                        ],
                    )?,
                    writer.red(
                        [(1, Literal::negative("ya")), (1, Literal::negative("xa"))],
                        1,
                        [("ya", Image::Literal(Literal::negative("xa")))],
                    )?,
                ];
                assert_eq!(ids, [5, 6, 7, 8].map(id));
                Ok(())
            },
            Conclusion::None,
        );
        assert_eq!(
            steps(&text),
            [
                "red 1 ~zbc 1 xb >= 1 : zbc -> 0 ;",
                "red 1 zbc 1 ~xb 1 ~xc >= 1 : zbc -> 1 ;",
                "red 1 ~xb 1 xc >= 1 : xb -> xc xc -> xb ;",
                "red 1 ~ya 1 ~xa >= 1 : ya -> ~xa ;"
            ]
        );
    }

    #[test]
    fn a_red_subproof_numbers_every_derived_line() {
        let text = proof(
            |writer| {
                let negated = writer.begin_red(
                    [(1, Literal::positive("zbc")), (1, Literal::negative("xb"))],
                    1,
                    [("zbc", Image::True)],
                )?;
                let unit = writer.rup([(1, Literal::positive("xb"))], 1)?;
                let database_goal = writer.begin_proofgoal(ProofGoal::Constraint(id(3)))?;
                let sum = writer.pol(&Pol::from(unit).plus(database_goal))?;
                writer.end_proofgoal(sum)?;
                let internal_goal = writer.begin_proofgoal(ProofGoal::Internal(1))?;
                let contradiction = writer.rup(Vec::<(i128, Literal<&str>)>::new(), 1)?;
                writer.end_proofgoal(contradiction)?;
                let red = writer.end_red()?;
                let next = writer.rup([(1, Literal::negative("zbc"))], 1)?;
                assert_eq!(
                    [
                        negated,
                        unit,
                        database_goal,
                        sum,
                        internal_goal,
                        contradiction,
                        red,
                        next
                    ],
                    [5, 6, 7, 8, 9, 10, 11, 12].map(id)
                );
                Ok(())
            },
            Conclusion::None,
        );
        assert_eq!(
            steps(&text),
            [
                "red 1 zbc 1 ~xb >= 1 : zbc -> 1 : subproof",
                "rup 1 xb >= 1 ;",
                "proofgoal 3",
                "pol 6 7 + ;",
                "qed : 8 ;",
                "proofgoal #1",
                "rup >= 1 ;",
                "qed : 10 ;",
                "qed ;",
                "rup 1 ~zbc >= 1 ;"
            ]
        );
    }

    #[test]
    #[should_panic(expected = "inside a red subproof")]
    fn finishing_inside_a_subproof_panics() {
        proof(
            |writer| {
                writer.begin_red([(1, Literal::positive("zbc"))], 1, [("zbc", Image::True)])?;
                Ok(())
            },
            Conclusion::None,
        );
    }

    #[test]
    fn deleting_no_constraints_writes_nothing() {
        let text = proof(|writer| writer.delete([]), Conclusion::None);
        assert!(steps(&text).is_empty(), "{text}");
    }

    #[test]
    fn derived_constraints_move_to_the_core() {
        let text = proof(
            |writer| {
                writer.move_to_core([])?;
                writer.move_to_core([ConstraintId::new(5), ConstraintId::new(7)])
            },
            Conclusion::None,
        );
        assert_eq!(steps(&text), ["core id 5 7 ;"]);
    }

    #[test]
    fn strengthening_to_core_is_one_line_and_derives_nothing() {
        let text = proof(
            |writer| {
                writer.strengthening_to_core()?;
                let id = writer.rup([(1, Literal::positive("xa"))], 1)?;
                assert_eq!(id, ConstraintId::new(5));
                Ok(())
            },
            Conclusion::None,
        );
        assert_eq!(steps(&text), ["strengthening_to_core on ;", "rup 1 xa >= 1 ;"]);
    }

    #[test]
    fn a_proof_concludes_bounds_with_a_hint() {
        let hint = ConstraintId::new(9);
        let finite = Conclusion::Bounds {
            lower: Bound::Value(-3),
            hint,
            upper: Bound::Value(i128::from(i64::MAX) + 1),
        };
        let infinite = Conclusion::Bounds {
            lower: Bound::Infinity,
            hint,
            upper: Bound::Infinity,
        };
        assert!(
            proof(|_| Ok(()), finite).ends_with(
                "output NONE ;\nconclusion BOUNDS -3 : 9 9223372036854775808 ;\nend pseudo-Boolean proof ;\n"
            )
        );
        assert!(proof(|_| Ok(()), infinite).ends_with("conclusion BOUNDS INF : 9 INF ;\nend pseudo-Boolean proof ;\n"));
    }
}
