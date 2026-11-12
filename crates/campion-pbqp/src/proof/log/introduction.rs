//! The `red` introduction of a clause pair's `y` variables and marginals,
//! which the model leaves out (D19), and the marginals of every pair.
//!
//! A clause pair is introduced when a D first needs its marginals: before
//! D₀ if its finite entries cost more than its shift, so that D₀ subtracts
//! the excess, otherwise at the first cost move on it. The introduced
//! constraints are never deleted and hold everywhere, so DFS's undo leaves
//! them alone.
//!
//! For each finite entry (a, b), row-major, the introduction defines
//! y ⇔ xᵢₐ ∧ xⱼᵦ:
//!
//! 1. `red 1 ~y 1 xᵢₐ >= 1 : y -> 0` and `red 1 ~y 1 xⱼᵦ >= 1 : y -> 0`,
//!    for every entry;
//! 2. then `red 1 y 1 ~xᵢₐ 1 ~xⱼᵦ >= 1 : y -> 1`, for every entry;
//! 3. then `core id …` over all the definitions.
//!
//! VeriPB fixes the `y` of a logged solution by propagating it, and the core
//! set is where it reliably does: VeriPB 3.0.2 stops propagating over derived
//! constraints in a solution check after a deletion invalidates its
//! top-level propagations, which DFS's deletions do.
//!
//! Then it derives the marginals, each row's and then each column's:
//!
//! 4. the `at_most` constraint x − Σy ≥ 0 of a line with k entries: for
//!    k = 0 the trivial x ≥ 0 by RUP, for k = 1 the entry's own definition
//!    ¬y ∨ x, and otherwise one `pol` step. It sums the partner node's
//!    `at_most` exactly-one, the entries' definitions on the partner's side
//!    and the literal axioms of the partner's other options into the
//!    at-most-one −Σy ≥ −1, takes k − 1 times that plus the entries'
//!    definitions on the line's own side, and divides by k;
//! 5. the `at_least` constraint Σy − x ≥ 0 by RUP, hinted with the entries'
//!    third definitions, the clauses of the line's forbidden entries and the
//!    partner node's `at_least` exactly-one.
//!
//! VeriPB could prove an `at_most` by `red` with every `y` mapped to 0, but
//! it then propagates over the whole database, which is far slower on large
//! instances than the `pol` step.

use std::io::{self, Write};

use campion_proof::{ConstraintId, Image, Literal, Pol, ProofWriter};

use crate::model::NodeId;
use crate::proof::Variable;
use crate::proof::encoding::{Encoding, Equality, Layout, NodePair};

/// The marginals that the proof introduced, by clause pair.
pub(super) struct Introduced(Vec<Option<Marginals>>);

/// The marginals of one introduced clause pair.
struct Marginals {
    rows: Vec<Equality>,
    columns: Vec<Equality>,
}

/// The three definitions of one finite entry's `y`.
#[derive(Clone, Copy)]
struct Definition {
    /// ¬y ∨ xᵢₐ, on the first node's side.
    first_side: ConstraintId,
    /// ¬y ∨ xⱼᵦ, on the second node's side.
    second_side: ConstraintId,
    /// y ∨ ¬xᵢₐ ∨ ¬xⱼᵦ.
    both: ConstraintId,
}

impl Definition {
    /// Returns ¬y ∨ x for the `x` at `side`, 0 for the first node and 1 for
    /// the second.
    fn implication(self, side: usize) -> ConstraintId {
        if side == 0 { self.first_side } else { self.second_side }
    }
}

impl Introduced {
    /// Returns the state before any introduction.
    pub(super) fn new(encoding: &Encoding<'_>) -> Self {
        Self(encoding.pairs.iter().map(|_| None).collect())
    }

    /// Returns whether the model lacks the marginals of `pair` and the proof
    /// has not introduced them yet.
    pub(super) fn is_missing(&self, encoding: &Encoding<'_>, pair: usize) -> bool {
        encoding.pairs[pair].is_clause_pair() && self.0[pair].is_none()
    }

    /// Returns the marginal of `option` at `side`, 0 for rows and 1 for
    /// columns, of `pair`: the model's for a tuple pair and the introduced
    /// one for a clause pair.
    ///
    /// # Panics
    ///
    /// Panics if `pair` is a clause pair that was not introduced.
    pub(super) fn marginal(&self, layout: &Layout, pair: usize, side: usize, option: usize) -> Equality {
        match (&self.0[pair], side) {
            (Some(marginals), 0) => marginals.rows[option],
            (Some(marginals), _) => marginals.columns[option],
            (None, 0) => layout.row(pair, option),
            (None, _) => layout.column(pair, option),
        }
    }

    /// Introduces the `y` variables and marginals of the clause pair `pair`,
    /// as the [module documentation](self) describes.
    pub(super) fn introduce(
        &mut self,
        proof: &mut ProofWriter<impl Write>,
        encoding: &Encoding<'_>,
        pair: usize,
    ) -> io::Result<()> {
        debug_assert!(self.is_missing(encoding, pair), "a clause pair is introduced once");
        let node_pair = &encoding.pairs[pair];
        let definitions = define_entries(proof, node_pair)?;
        let rows = (0..node_pair.rows()).map(|option| Line::new(node_pair, 0, option));
        let columns = (0..node_pair.cols()).map(|option| Line::new(node_pair, 1, option));
        let lines: Vec<Line<'_, '_>> = rows.chain(columns).collect();
        let mut at_most = Vec::with_capacity(lines.len());
        for line in &lines {
            at_most.push(derive_at_most(proof, &encoding.layout, line, &definitions)?);
        }
        let mut marginals = Vec::with_capacity(lines.len());
        for (line, at_most) in lines.iter().zip(at_most) {
            let at_least = derive_at_least(proof, encoding, pair, line, &definitions)?;
            marginals.push(Equality { at_least, at_most });
        }
        let columns = marginals.split_off(node_pair.rows());
        self.0[pair] = Some(Marginals {
            rows: marginals,
            columns,
        });
        Ok(())
    }
}

/// Writes the definitions of the `y` of every finite entry of `pair`, moves
/// them to the core set, and returns them row-major, `None` for a forbidden
/// entry.
fn define_entries(proof: &mut ProofWriter<impl Write>, pair: &NodePair<'_>) -> io::Result<Vec<Option<Definition>>> {
    let entries: Vec<(usize, usize, Variable)> = (0..pair.rows())
        .flat_map(|row| (0..pair.cols()).map(move |col| (row, col)))
        .filter_map(|(row, col)| Some((row, col, pair.finite_entry(row, col)?)))
        .collect();
    let mut sides = Vec::with_capacity(entries.len());
    for &(row, col, entry) in &entries {
        let first = Literal::positive(option_variable(pair.first, row));
        let second = Literal::positive(option_variable(pair.second, col));
        let implies = |proof: &mut ProofWriter<_>, literal| {
            proof.red(
                [(1, Literal::negative(entry)), (1, literal)],
                1,
                [(entry, Image::False)],
            )
        };
        sides.push((implies(proof, first)?, implies(proof, second)?));
    }
    let mut definitions = vec![None; pair.rows() * pair.cols()];
    for (&(row, col, entry), (first_side, second_side)) in entries.iter().zip(sides) {
        let terms = [
            (1, Literal::positive(entry)),
            (1, Literal::negative(option_variable(pair.first, row))),
            (1, Literal::negative(option_variable(pair.second, col))),
        ];
        let both = proof.red(terms, 1, [(entry, Image::True)])?;
        definitions[row * pair.cols() + col] = Some(Definition {
            first_side,
            second_side,
            both,
        });
    }
    let ids = definitions.iter().flatten();
    proof.move_to_core(ids.flat_map(|definition| [definition.first_side, definition.second_side, definition.both]))?;
    Ok(definitions)
}

/// Derives the `at_most` marginal x − Σy ≥ 0 of `line`, and returns its id.
fn derive_at_most(
    proof: &mut ProofWriter<impl Write>,
    layout: &Layout,
    line: &Line<'_, '_>,
    definitions: &[Option<Definition>],
) -> io::Result<ConstraintId> {
    let definition = |partner| definitions[line.entry_index(partner)];
    let entries: Vec<Definition> = line.partner_options().filter_map(definition).collect();
    let own = |entry: Definition| entry.implication(line.side);
    let other = |entry: Definition| entry.implication(1 - line.side);
    match entries.as_slice() {
        [] => proof.rup([(1, Literal::positive(line.option_variable()))], 0),
        &[entry] => Ok(own(entry)),
        _ => {
            let mut at_most_one = Pol::from(layout.exactly_one(line.partner).at_most);
            for &entry in &entries {
                at_most_one = at_most_one.plus(other(entry));
            }
            for partner in line.partner_options().filter(|&partner| definition(partner).is_none()) {
                at_most_one = at_most_one.plus(Pol::axiom(Literal::positive(option_variable(line.partner, partner))));
            }
            let k = entries.len() as u128;
            let sum = entries
                .iter()
                .fold(at_most_one.times(k - 1), |sum, &entry| sum.plus(own(entry)));
            proof.pol(&sum.divided_by(k))
        }
    }
}

/// Derives the `at_least` marginal Σy − x ≥ 0 of `line` of the clause pair
/// `pair` by hinted RUP, and returns its id.
fn derive_at_least(
    proof: &mut ProofWriter<impl Write>,
    encoding: &Encoding<'_>,
    pair: usize,
    line: &Line<'_, '_>,
    definitions: &[Option<Definition>],
) -> io::Result<ConstraintId> {
    let mut terms = Vec::new();
    let mut hints = Vec::new();
    for partner in line.partner_options() {
        let (row, col) = line.entry(partner);
        match definitions[line.entry_index(partner)] {
            Some(definition) => {
                terms.push((
                    1,
                    Literal::positive(line.pair.finite_entry(row, col).expect("a defined entry is finite")),
                ));
                hints.push(definition.both);
            }
            None => hints.push(encoding.clause(pair, row, col)),
        }
    }
    terms.push((-1, Literal::positive(line.option_variable())));
    hints.push(encoding.layout.exactly_one(line.partner).at_least);
    proof.rup_hinted(terms, 0, hints)
}

/// A row (side 0) or column (side 1) of a node pair.
struct Line<'p, 'a> {
    pair: &'p NodePair<'a>,
    side: usize,
    option: usize,
    /// The node at the other side, whose options index the line's entries.
    partner: NodeId,
}

impl<'p, 'a> Line<'p, 'a> {
    fn new(pair: &'p NodePair<'a>, side: usize, option: usize) -> Self {
        let partner = if side == 0 { pair.second } else { pair.first };
        Self {
            pair,
            side,
            option,
            partner,
        }
    }

    /// Returns the `x` of the line's own option.
    fn option_variable(&self) -> Variable {
        let node = if self.side == 0 {
            self.pair.first
        } else {
            self.pair.second
        };
        option_variable(node, self.option)
    }

    fn partner_options(&self) -> std::ops::Range<usize> {
        0..if self.side == 0 {
            self.pair.cols()
        } else {
            self.pair.rows()
        }
    }

    /// Returns the (row, column) of the entry with the partner's option.
    fn entry(&self, partner: usize) -> (usize, usize) {
        if self.side == 0 {
            (self.option, partner)
        } else {
            (partner, self.option)
        }
    }

    /// Returns the row-major index of the entry with the partner's option.
    fn entry_index(&self, partner: usize) -> usize {
        let (row, col) = self.entry(partner);
        row * self.pair.cols() + col
    }
}

fn option_variable(node: NodeId, option: usize) -> Variable {
    Variable::Node { node, option }
}
