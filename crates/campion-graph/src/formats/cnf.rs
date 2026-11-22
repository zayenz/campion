//! The DIMACS `p cnf` format of the satisfiability challenge, restricted to the clauses of
//! one or two literals that a 2-SAT [`Formula`] holds:
//!
//! ```
//! use campion_graph::formats::cnf;
//! use campion_graph::two_sat::Literal;
//!
//! let file = b"c x1 or not x2, and x2 alone.
//! p cnf 2 2
//! 1 -2 0
//! 2 0
//! ";
//! let formula = cnf::read(file)?;
//! let (x1, x2) = (Literal::positive(0), Literal::positive(1));
//! assert_eq!(formula.clauses(), [[x1, !x2], [x2, x2]]);
//!
//! let mut written = Vec::new();
//! cnf::write(&formula, &mut written)?;
//! assert_eq!(cnf::read(&written)?, formula);
//!
//! assert!(cnf::read(b"p cnf 3 1\n1 2 3 0\n").is_err());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Reading
//!
//! A file has a `p cnf VARIABLES CLAUSES` line, then that many clauses, each a list of
//! literals ended by `0`. Literal `v` is variable `v` and `-v` its negation, counting
//! variables from one in a file and from zero in a [`Formula`], so file literal `-1` is
//! [`Literal::negative(0)`](Literal::negative). A clause may span lines or share one.
//! Lines that start with `c` are comments, and a line that starts with `%` ends the file,
//! as in the SATLIB collection.
//!
//! The reader spec is `dimacs-cnf` from the Iris format library, copied unchanged, which
//! takes clauses of any length. A clause of one literal `l` becomes `[l, l]`, and a clause
//! of none or of more than two is a
//! [`ClauseLength`](super::ReadErrorKind::ClauseLength) error that names it. Other
//! mistakes are [`Layout`](super::ReadErrorKind::Layout) errors, at the line that holds
//! them.
//!
//! # Writing
//!
//! [`write()`] writes a `p cnf` line and each clause on a line of its own, in order. A
//! clause whose two literals are equal is written as a clause of one literal, so reading
//! returns an equal formula.

use std::io;

use gecode_iris::{Data, Params, iris};

use super::{ReadError, ReadErrorKind, at_problem_line, int, layout_error};
use crate::two_sat::{Formula, Literal};

/// The name Iris gives the input in its messages.
const ORIGIN: &str = "dimacs-cnf";

/// Reads a formula, as the [module documentation](self#reading) describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read(input: &[u8]) -> Result<Formula, ReadError> {
    let spec = iris!(file = "formats/dimacs-cnf.iris");
    let data = spec.read(input, ORIGIN, &Params::new()).map_err(layout_error)?;
    let variable_count = int(&data, "vars") as u32;
    let clauses = two_literal_clauses(&data)?;
    Formula::new(variable_count, clauses).map_err(|error| at_problem_line(input, ReadErrorKind::Formula(error)))
}

/// Returns each clause of the file as two literals, or the error of the first clause
/// that does not have one or two.
fn two_literal_clauses(data: &Data) -> Result<Vec<[Literal; 2]>, ReadError> {
    let clause_count = int(data, "clauses") as usize;
    (0..clause_count)
        .map(|clause| {
            let literals = data
                .ints("clause", &[clause])
                .expect("the spec reads a list per clause");
            match *literals {
                [only] => Ok([literal(only); 2]),
                [first, second] => Ok([literal(first), literal(second)]),
                _ => Err(ReadError {
                    line: None,
                    kind: ReadErrorKind::ClauseLength {
                        clause: clause + 1,
                        literals: literals.to_vec(),
                    },
                }),
            }
        })
        .collect()
}

/// Converts a file literal, which the spec has checked is a non-zero variable number
/// with an optional sign, to a [`Literal`].
fn literal(file_literal: i64) -> Literal {
    let variable = (file_literal.unsigned_abs() - 1) as u32;
    if file_literal < 0 {
        Literal::negative(variable)
    } else {
        Literal::positive(variable)
    }
}

/// Writes `formula`, as the [module documentation](self#writing) describes.
pub fn write(formula: &Formula, out: &mut impl io::Write) -> io::Result<()> {
    writeln!(out, "p cnf {} {}", formula.variable_count(), formula.clauses().len())?;
    for &[first, second] in formula.clauses() {
        if first == second {
            writeln!(out, "{} 0", file_literal(first))?;
        } else {
            writeln!(out, "{} {} 0", file_literal(first), file_literal(second))?;
        }
    }
    Ok(())
}

fn file_literal(literal: Literal) -> i64 {
    let number = i64::from(literal.variable()) + 1;
    if literal.is_negative() { -number } else { number }
}
