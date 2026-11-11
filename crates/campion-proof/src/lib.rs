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
//! use campion_proof::{Literal, OpbWriter, ProofWriter};
//!
//! let mut model = OpbWriter::new(Vec::new(), 2, 2, [(3, Literal::positive("xa")), (5, Literal::positive("xb"))])?;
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
//! let mut proof = ProofWriter::new(Vec::new())?;
//! proof.log_improving_solution([Literal::positive("xa"), Literal::negative("xb")], 3)?;
//! let proof = String::from_utf8(proof.finish()?).unwrap();
//! assert_eq!(
//!     proof,
//!     "pseudo-Boolean proof version 3.0\n\
//!      soli xa ~xb : 3;\n\
//!      output NONE;\n\
//!      conclusion NONE;\n\
//!      end pseudo-Boolean proof;\n"
//! );
//! # Ok::<(), std::io::Error>(())
//! ```
//!
//! VeriPB numbers the model's constraints from 1 in the order they are
//! written, so a family that writes them in a fixed order can refer to each
//! one by its number in later proof steps.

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
    /// and the objective `min: … ;`, which is `min: 0 ;` when `objective` is
    /// empty. OPB puts the objective first, so the constructor takes it.
    ///
    /// The counts are the caller's claim; VeriPB does not check them.
    pub fn new<V: Display>(
        mut out: W,
        variables: usize,
        constraints: usize,
        objective: impl IntoIterator<Item = (i64, Literal<V>)>,
    ) -> io::Result<Self> {
        writeln!(out, "* #variable= {variables} #constraint= {constraints}")?;
        write!(out, "min: ")?;
        if write_terms(&mut out, objective)? == 0 {
            write!(out, "0 ")?;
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
        terms: impl IntoIterator<Item = (i64, Literal<V>)>,
        degree: i64,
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

/// Writes a VeriPB proof in format 3.0. The proof concludes nothing yet: it
/// ends with `conclusion NONE`.
pub struct ProofWriter<W: Write> {
    out: W,
}

impl<W: Write> ProofWriter<W> {
    /// Writes the header line `pseudo-Boolean proof version 3.0`.
    pub fn new(mut out: W) -> io::Result<Self> {
        // VeriPB refuses a semicolon after the header, unlike every later line.
        writeln!(out, "pseudo-Boolean proof version 3.0")?;
        Ok(Self { out })
    }

    /// Writes `soli l₁ l₂ … : value;`. VeriPB checks that the literals, after
    /// unit propagation, give a solution whose objective value is exactly
    /// `value`, and then adds the constraint objective ≤ `value` − 1.
    pub fn log_improving_solution<V: Display>(
        &mut self,
        solution: impl IntoIterator<Item = Literal<V>>,
        value: i64,
    ) -> io::Result<()> {
        write!(self.out, "soli")?;
        for literal in solution {
            write!(self.out, " {literal}")?;
        }
        writeln!(self.out, " : {value};")
    }

    /// Writes the closing lines `output NONE;`, `conclusion NONE;` and
    /// `end pseudo-Boolean proof;`, flushes and returns the writer.
    pub fn finish(mut self) -> io::Result<W> {
        writeln!(self.out, "output NONE;")?;
        writeln!(self.out, "conclusion NONE;")?;
        writeln!(self.out, "end pseudo-Boolean proof;")?;
        self.out.flush()?;
        Ok(self.out)
    }
}

/// Writes `c₁ l₁ c₂ l₂ … `, each term followed by a space, and returns the
/// number of terms.
fn write_terms<V: Display>(
    out: &mut impl Write,
    terms: impl IntoIterator<Item = (i64, Literal<V>)>,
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
        let mut writer = OpbWriter::new(Vec::new(), 3, 1, [(2, Literal::positive("xa"))]).unwrap();
        write(&mut writer).unwrap();
        String::from_utf8(writer.finish().unwrap()).unwrap()
    }

    #[test]
    fn a_model_starts_with_the_counts_and_the_objective() {
        assert_eq!(model(|_| Ok(())), "* #variable= 3 #constraint= 1\nmin: 2 xa ;\n");
    }

    #[test]
    fn an_empty_objective_is_zero() {
        let writer = OpbWriter::new(Vec::new(), 0, 0, Vec::<(i64, Literal<&str>)>::new()).unwrap();
        let text = String::from_utf8(writer.finish().unwrap()).unwrap();
        assert_eq!(text, "* #variable= 0 #constraint= 0\nmin: 0 ;\n");
    }

    #[test]
    fn a_constraint_keeps_negative_coefficients_and_negated_literals() {
        let text = model(|writer| writer.at_least([(-1, Literal::positive("xa")), (3, Literal::negative("xb"))], -1));
        assert!(text.ends_with("min: 2 xa ;\n-1 xa 3 ~xb >= -1 ;\n"), "{text}");
    }

    #[test]
    fn a_constraint_may_have_no_terms() {
        let text = model(|writer| writer.at_least(Vec::<(i64, Literal<&str>)>::new(), 0));
        assert!(text.ends_with("min: 2 xa ;\n>= 0 ;\n"), "{text}");
    }

    #[test]
    fn a_comment_starts_with_a_star() {
        let text = model(|writer| writer.comment("scaled"));
        assert!(text.ends_with("min: 2 xa ;\n* scaled\n"), "{text}");
    }

    #[test]
    fn a_proof_logs_a_solution_with_its_value_and_concludes_nothing() {
        let mut writer = ProofWriter::new(Vec::new()).unwrap();
        writer
            .log_improving_solution([Literal::negative("xa"), Literal::positive("xb")], -4)
            .unwrap();
        let text = String::from_utf8(writer.finish().unwrap()).unwrap();
        assert_eq!(
            text,
            "pseudo-Boolean proof version 3.0\n\
             soli ~xa xb : -4;\n\
             output NONE;\n\
             conclusion NONE;\n\
             end pseudo-Boolean proof;\n"
        );
    }
}
