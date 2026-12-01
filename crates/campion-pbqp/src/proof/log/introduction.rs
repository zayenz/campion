//! The `red` introduction of the literals and marginals of a clause pair or
//! a z-set, which the model leaves out (D19), the marginals of every literal
//! set, and the clauses that RII's steps take from them.
//!
//! A clause pair is introduced when a D first needs its marginals: before
//! D₀ if its finite entries cost more than its shift, so that D₀ subtracts
//! the excess, otherwise at the first cost move on it, or when RII first
//! names it. A z-set is introduced when RII creates it. The introduced
//! constraints are never deleted and hold everywhere, so DFS's undo leaves
//! them alone.
//!
//! For each entry (a, b) with a literal y, row-major, the introduction defines
//! y ⇔ xᵢₐ ∧ xⱼᵦ:
//!
//! 1. `red 1 ~y 1 xᵢₐ >= 1 : y -> 0` and `red 1 ~y 1 xⱼᵦ >= 1 : y -> 0`,
//!    for every entry;
//! 2. then `red 1 y 1 ~xᵢₐ 1 ~xⱼᵦ >= 1 : y -> 1`, for every entry;
//! 3. then `core id …` over all the definitions.
//!
//! A logged solution lists every `y`. If VeriPB propagates a solution
//! anyway, which it does when the listed literals leave a constraint
//! unsatisfied, the core set is where it reliably does: VeriPB 3.0.2 stops
//! propagating over derived constraints in a solution check after a deletion
//! invalidates its top-level propagations, which DFS's deletions do.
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
//!
//! RII's steps name three clauses of an entry of any set: ¬y ∨ x for either
//! node, y ∨ ¬xᵢₐ ∨ ¬xⱼᵦ, and, for a forbidden entry, ¬xᵢₐ ∨ ¬xⱼᵦ. An
//! introduced set has the first two as definitions and a clause pair's model
//! has the third. A tuple pair has the first in its `at_most` marginals, and
//! the others are derived by RUP once, when a step first needs them, and kept.

use std::collections::BTreeMap;
use std::io::{self, Write};

use campion_proof::{ConstraintId, Image, Literal, Pol, ProofWriter};

use super::literals::LiteralSet;
use crate::model::NodeId;
use crate::proof::encoding::{Encoding, Equality, Layout};
use crate::proof::{LoggedCost, Variable};

/// What the proof introduced or derived for the literal sets.
pub(super) struct Introduced {
    /// The definitions and marginals of each introduced set, by set id.
    sets: Vec<Option<IntroducedSet>>,
    /// The clause y ∨ ¬xᵢₐ ∨ ¬xⱼᵦ of each tuple pair entry that a step
    /// derived, by set, row and column.
    both: BTreeMap<(usize, usize, usize), ConstraintId>,
    /// The clause ¬xᵢₐ ∨ ¬xⱼᵦ of each forbidden tuple pair entry that a
    /// step derived, by set, row and column.
    forbidden: BTreeMap<(usize, usize, usize), ConstraintId>,
}

/// The definitions and marginals of one introduced set.
struct IntroducedSet {
    /// The definitions of each entry, row-major, `None` for a forbidden one.
    definitions: Vec<Option<Definition>>,
    cols: usize,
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
    pub(super) fn new<C: LoggedCost>(encoding: &Encoding<'_, C>) -> Self {
        Self {
            sets: encoding.pairs.iter().map(|_| None).collect(),
            both: BTreeMap::new(),
            forbidden: BTreeMap::new(),
        }
    }

    /// Returns whether the model lacks the marginals of `literals`, the set
    /// `set`, and the proof has not introduced them yet.
    pub(super) fn is_missing<C: LoggedCost>(&self, set: usize, literals: &LiteralSet<'_, C>) -> bool {
        !literals.is_in_model() && self.introduced(set).is_none()
    }

    fn introduced(&self, set: usize) -> Option<&IntroducedSet> {
        self.sets.get(set).and_then(Option::as_ref)
    }

    /// Returns the marginal of `option` at `side`, 0 for rows and 1 for
    /// columns, of `set`: the model's for a tuple pair and the introduced
    /// one otherwise.
    ///
    /// # Panics
    ///
    /// Panics if `set` is a clause pair or z-set that was not introduced.
    pub(super) fn marginal(&self, layout: &Layout, set: usize, side: usize, option: usize) -> Equality {
        match (self.introduced(set), side) {
            (Some(introduced), 0) => introduced.rows[option],
            (Some(introduced), _) => introduced.columns[option],
            (None, 0) => layout.row(set, option),
            (None, _) => layout.column(set, option),
        }
    }

    /// Returns ¬y ∨ x for the entry's literal y and the `x` at `side`: its
    /// definition, or the `at_most` marginal of its line through that side.
    pub(super) fn implication(&self, layout: &Layout, set: usize, row: usize, col: usize, side: usize) -> ConstraintId {
        if let Some(introduced) = self.introduced(set) {
            let definition = introduced.definitions[row * introduced.cols + col].expect("the entry has a literal");
            return definition.implication(side);
        }
        let option = if side == 0 { row } else { col };
        self.marginal(layout, set, side, option).at_most
    }

    /// Returns y ∨ ¬xᵢₐ ∨ ¬xⱼᵦ for the entry's literal y: its definition, or
    /// for a tuple pair the clause that RUP derives from the row's
    /// `at_least` marginal, the second node's `at_most` exactly-one and the
    /// `at_most` marginals of the columns of the row's other entries.
    pub(super) fn both<C: LoggedCost>(
        &mut self,
        proof: &mut ProofWriter<impl Write>,
        layout: &Layout,
        set: usize,
        literals: &LiteralSet<'_, C>,
        (row, col): (usize, usize),
    ) -> io::Result<ConstraintId> {
        if let Some(introduced) = self.introduced(set) {
            let definition = introduced.definitions[row * introduced.cols + col].expect("the entry has a literal");
            return Ok(definition.both);
        }
        if let Some(&id) = self.both.get(&(set, row, col)) {
            return Ok(id);
        }
        let entry = literals.entry(row, col).expect("the entry has a literal");
        let others = (0..literals.cols).filter(|&other| other != col && literals.entry(row, other).is_some());
        let id = proof.rup_hinted(
            [
                (1, Literal::positive(entry)),
                (1, Literal::negative(option_variable(literals.first, row))),
                (1, Literal::negative(option_variable(literals.second, col))),
            ],
            1,
            self.row_hints(layout, set, literals, row, others),
        )?;
        self.both.insert((set, row, col), id);
        Ok(id)
    }

    /// Returns ¬xᵢₐ ∨ ¬xⱼᵦ for the forbidden entry: a clause pair's model
    /// clause, or for a tuple pair the clause that RUP derives from the
    /// row's `at_least` marginal, the second node's `at_most` exactly-one and
    /// the `at_most` marginals of the columns of the row's entries.
    pub(super) fn forbidden<C: LoggedCost>(
        &mut self,
        proof: &mut ProofWriter<impl Write>,
        encoding: &Encoding<'_, C>,
        set: usize,
        literals: &LiteralSet<'_, C>,
        (row, col): (usize, usize),
    ) -> io::Result<ConstraintId> {
        debug_assert!(
            literals.entry(row, col).is_none(),
            "only a forbidden entry has the clause"
        );
        if !literals.is_in_model() {
            return Ok(encoding.clause(set, row, col));
        }
        if let Some(&id) = self.forbidden.get(&(set, row, col)) {
            return Ok(id);
        }
        let entries = (0..literals.cols).filter(|&other| literals.entry(row, other).is_some());
        let id = proof.rup_hinted(
            [
                (1, Literal::negative(option_variable(literals.first, row))),
                (1, Literal::negative(option_variable(literals.second, col))),
            ],
            1,
            self.row_hints(&encoding.layout, set, literals, row, entries),
        )?;
        self.forbidden.insert((set, row, col), id);
        Ok(id)
    }

    /// Returns the hints that refute row `row` of a tuple pair with its
    /// option true and every entry at the columns `entries` false: the
    /// row's `at_least` marginal, the second node's `at_most` exactly-one,
    /// which sets the other columns' options false, and their `at_most`
    /// marginals, which set their entries false.
    fn row_hints<C: LoggedCost>(
        &self,
        layout: &Layout,
        set: usize,
        literals: &LiteralSet<'_, C>,
        row: usize,
        entries: impl Iterator<Item = usize>,
    ) -> Vec<ConstraintId> {
        let mut hints = vec![
            self.marginal(layout, set, 0, row).at_least,
            layout.exactly_one(literals.second).at_most,
        ];
        hints.extend(entries.map(|col| self.marginal(layout, set, 1, col).at_most));
        hints
    }

    /// Introduces the literals and marginals of `literals`, the clause pair
    /// or z-set `set`, as the [module documentation](self) describes.
    pub(super) fn introduce<C: LoggedCost>(
        &mut self,
        proof: &mut ProofWriter<impl Write>,
        encoding: &Encoding<'_, C>,
        set: usize,
        literals: &LiteralSet<'_, C>,
    ) -> io::Result<()> {
        debug_assert!(self.is_missing(set, literals), "a set is introduced once");
        let definitions = define_entries(proof, literals)?;
        let rows = (0..literals.rows).map(|option| Line::new(literals, 0, option));
        let columns = (0..literals.cols).map(|option| Line::new(literals, 1, option));
        let lines: Vec<Line<'_, '_, C>> = rows.chain(columns).collect();
        let mut at_most = Vec::with_capacity(lines.len());
        for line in &lines {
            at_most.push(derive_at_most(proof, &encoding.layout, line, &definitions)?);
        }
        let mut marginals = Vec::with_capacity(lines.len());
        for (line, at_most) in lines.iter().zip(at_most) {
            let at_least = derive_at_least(proof, encoding, set, line, &definitions)?;
            marginals.push(Equality { at_least, at_most });
        }
        let columns = marginals.split_off(literals.rows);
        if self.sets.len() <= set {
            self.sets.resize_with(set + 1, || None);
        }
        self.sets[set] = Some(IntroducedSet {
            definitions,
            cols: literals.cols,
            rows: marginals,
            columns,
        });
        Ok(())
    }
}

/// Writes the definitions of the literal of every entry of `literals`, moves
/// them to the core set, and returns them row-major, `None` for a forbidden
/// entry.
fn define_entries<C: LoggedCost>(
    proof: &mut ProofWriter<impl Write>,
    literals: &LiteralSet<'_, C>,
) -> io::Result<Vec<Option<Definition>>> {
    let entries: Vec<(usize, usize, Variable)> = (0..literals.rows)
        .flat_map(|row| (0..literals.cols).map(move |col| (row, col)))
        .filter_map(|(row, col)| Some((row, col, literals.entry(row, col)?)))
        .collect();
    let mut sides = Vec::with_capacity(entries.len());
    for &(row, col, entry) in &entries {
        let first = Literal::positive(option_variable(literals.first, row));
        let second = Literal::positive(option_variable(literals.second, col));
        let implies = |proof: &mut ProofWriter<_>, literal| {
            proof.red(
                [(1, Literal::negative(entry)), (1, literal)],
                1,
                [(entry, Image::False)],
            )
        };
        sides.push((implies(proof, first)?, implies(proof, second)?));
    }
    let mut definitions = vec![None; literals.rows * literals.cols];
    for (&(row, col, entry), (first_side, second_side)) in entries.iter().zip(sides) {
        let terms = [
            (1, Literal::positive(entry)),
            (1, Literal::negative(option_variable(literals.first, row))),
            (1, Literal::negative(option_variable(literals.second, col))),
        ];
        let both = proof.red(terms, 1, [(entry, Image::True)])?;
        definitions[row * literals.cols + col] = Some(Definition {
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
fn derive_at_most<C: LoggedCost>(
    proof: &mut ProofWriter<impl Write>,
    layout: &Layout,
    line: &Line<'_, '_, C>,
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

/// Derives the `at_least` marginal Σy − x ≥ 0 of `line` of the set `set` by
/// hinted RUP, and returns its id.
fn derive_at_least<C: LoggedCost>(
    proof: &mut ProofWriter<impl Write>,
    encoding: &Encoding<'_, C>,
    set: usize,
    line: &Line<'_, '_, C>,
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
                    Literal::positive(line.literals.entry(row, col).expect("a defined entry has a literal")),
                ));
                hints.push(definition.both);
            }
            None => hints.push(encoding.clause(set, row, col)),
        }
    }
    terms.push((-1, Literal::positive(line.option_variable())));
    hints.push(encoding.layout.exactly_one(line.partner).at_least);
    proof.rup_hinted(terms, 0, hints)
}

/// A row (side 0) or column (side 1) of a literal set.
struct Line<'p, 'a, C> {
    literals: &'p LiteralSet<'a, C>,
    side: usize,
    option: usize,
    /// The node at the other side, whose options index the line's entries.
    partner: NodeId,
}

impl<'p, 'a, C: LoggedCost> Line<'p, 'a, C> {
    fn new(literals: &'p LiteralSet<'a, C>, side: usize, option: usize) -> Self {
        Self {
            literals,
            side,
            option,
            partner: literals.node(1 - side),
        }
    }

    /// Returns the `x` of the line's own option.
    fn option_variable(&self) -> Variable {
        option_variable(self.literals.node(self.side), self.option)
    }

    fn partner_options(&self) -> std::ops::Range<usize> {
        0..if self.side == 0 {
            self.literals.cols
        } else {
            self.literals.rows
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
        row * self.literals.cols + col
    }
}

fn option_variable(node: NodeId, option: usize) -> Variable {
    Variable::Node { node, option }
}
