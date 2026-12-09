//! The triangle facts of RII: for the elimination of node i between its
//! neighbours j < k, the triple literals and the marginals that relate them to
//! the literal sets of the three node pairs, as the [log's
//! documentation](super) describes.
//!
//! T holds the option triples (a, b, c) whose entries have literals in all
//! three sets: y_ij(a, b), y_ik(a, c) and z_bc, the literal of {j, k}. For
//! each, the facts define t ⇔ y_ij(a, b) ∧ x_kc, with a definition over the
//! entry's literal rather than over three options, which VeriPB checks in
//! linear rather than quadratic time:
//!
//! - F1 = ¬t ∨ y_ij(a, b) and F2 = ¬t ∨ x_kc by `red` with t ↦ 0, for every
//!   triple, then F3 = t ∨ ¬y_ij(a, b) ∨ ¬x_kc by `red` with t ↦ 1, for
//!   every triple, which `core id` then moves to the core set, as an
//!   introduced set's definitions are;
//! - F4 = ¬t ∨ y_ik(a, c) by RUP from F1, y_ij → x_ia, F2 and
//!   y_ik ∨ ¬x_ia ∨ ¬x_kc;
//! - Eq2(a, b): Σ_c t ≤ y_ij(a, b), which is F1 for one triple and otherwise
//!   a `pol` step that takes n − 1 times the at-most-one over the triples,
//!   from k's `at_most` exactly-one, their F2 and the axioms of k's other
//!   options, adds their F1 and divides by n;
//! - Eq3(a, c): Σ_b t ≤ y_ik(a, c), which is F4 for one triple and otherwise
//!   a `pol` step that takes n − 1 times the at-most-one over the triples,
//!   from row a's `at_most` marginal in {i, j}, their F1, the axioms of the
//!   row's other literals and of ¬x_ia, adds their F4 and divides by n;
//! - Eq4(b, c): Σ_a t ≥ z_bc for every z_bc, by RUP from z_bc → x_jb and
//!   z_bc → x_kc, i's `at_least` exactly-one and, for each option a of i,
//!   F3 and y_ij ∨ ¬x_ia ∨ ¬x_jb for a triple, or else the clause that
//!   forbids (a, b) in {i, j}, or else the one that forbids (a, c) in {i, k}.
//!
//! The facts hold in the model, so they are never deleted, and every later
//! elimination of i between j and k reuses them.

use std::io::{self, Write};

use campion_proof::{ConstraintId, Image, Literal, Pol, ProofWriter};

use super::introduction::Introduced;
use super::literals::{LiteralSet, LiteralSets, Oriented};
use crate::model::NodeId;
use crate::proof::encoding::Encoding;
use crate::proof::{LoggedCost, Variable};

/// The nodes of one RII elimination and how their literal sets read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Roles {
    /// i, j and k, with j < k.
    pub(super) nodes: [NodeId; 3],
    /// {i, j} read from i.
    pub(super) to_first: Oriented,
    /// {i, k} read from i.
    pub(super) to_second: Oriented,
    /// The set of {j, k}, whose rows are options of j.
    pub(super) between: usize,
}

/// The facts of one triangle, which every elimination of its node between its
/// two neighbours reuses.
pub(super) struct Triangle {
    pub(super) roles: Roles,
    /// The domain sizes of i, j and k.
    pub(super) sizes: [usize; 3],
    /// The rank of each triple in T, in (a, b, c) order, by its index
    /// a·dⱼ·dₖ + b·dₖ + c, or `NONE`.
    ranks: Vec<u32>,
    /// The number of triples, |T|.
    count: u64,
    /// F1 of the first triple: F1 and F2 of triple n are this plus 2n and
    /// 2n + 1, and F3 this plus 2|T| + n.
    first_definition: ConstraintId,
    /// F4 of the first triple: F4 of triple n is this plus n.
    first_implication: ConstraintId,
    /// Eq2 by a·dⱼ + b, `None` where no triple has a and b.
    eq2: Vec<Option<ConstraintId>>,
    /// Eq3 by a·dₖ + c, `None` where no triple has a and c.
    eq3: Vec<Option<ConstraintId>>,
    /// Eq4 by b·dₖ + c, `None` where z_bc is missing.
    eq4: Vec<Option<ConstraintId>>,
}

const NONE: u32 = u32::MAX;

impl Triangle {
    /// Returns whether T holds (a, b, c).
    pub(super) fn contains(&self, [a, b, c]: [usize; 3]) -> bool {
        self.rank([a, b, c]).is_some()
    }

    /// Returns the triples of T in (a, b, c) order.
    pub(super) fn triples(&self) -> impl Iterator<Item = [usize; 3]> + '_ {
        let [_, dj, dk] = self.sizes;
        let indices = self.ranks.iter().enumerate().filter(|&(_, &rank)| rank != NONE);
        indices.map(move |(index, _)| [index / (dj * dk), index / dk % dj, index % dk])
    }

    fn rank(&self, [a, b, c]: [usize; 3]) -> Option<u64> {
        let [_, dj, dk] = self.sizes;
        let rank = self.ranks[(a * dj + b) * dk + c];
        (rank != NONE).then_some(u64::from(rank))
    }

    /// Returns F1, ¬t ∨ y_ij(a, b), of the triple.
    pub(super) fn to_first(&self, triple: [usize; 3]) -> ConstraintId {
        let rank = self.rank(triple).expect("the triple is in T");
        ConstraintId::new(self.first_definition.number() + 2 * rank)
    }

    /// Returns F2, ¬t ∨ x_kc, of the triple.
    fn to_option(&self, triple: [usize; 3]) -> ConstraintId {
        ConstraintId::new(self.to_first(triple).number() + 1)
    }

    /// Returns F3, t ∨ ¬y_ij(a, b) ∨ ¬x_kc, of the triple.
    fn covering(&self, triple: [usize; 3]) -> ConstraintId {
        let rank = self.rank(triple).expect("the triple is in T");
        ConstraintId::new(self.first_definition.number() + 2 * self.count + rank)
    }

    /// Returns F4, ¬t ∨ y_ik(a, c), of the triple.
    pub(super) fn to_second(&self, triple: [usize; 3]) -> ConstraintId {
        let rank = self.rank(triple).expect("the triple is in T");
        ConstraintId::new(self.first_implication.number() + rank)
    }

    /// Returns Eq2(a, b), Σ_c t ≤ y_ij(a, b), if some triple has a and b.
    pub(super) fn eq2(&self, a: usize, b: usize) -> Option<ConstraintId> {
        self.eq2[a * self.sizes[1] + b]
    }

    /// Returns Eq3(a, c), Σ_b t ≤ y_ik(a, c), if some triple has a and c.
    pub(super) fn eq3(&self, a: usize, c: usize) -> Option<ConstraintId> {
        self.eq3[a * self.sizes[2] + c]
    }

    /// Returns Eq4(b, c), Σ_a t ≥ z_bc, if z_bc exists.
    pub(super) fn eq4(&self, b: usize, c: usize) -> Option<ConstraintId> {
        self.eq4[b * self.sizes[2] + c]
    }

    /// Returns the triple literal of (a, b, c).
    pub(super) fn literal(&self, options: [usize; 3]) -> Variable {
        let [eliminated, first, second] = self.roles.nodes;
        Variable::Triple {
            eliminated,
            first,
            second,
            options,
        }
    }
}

/// What deriving a triangle's facts reads and writes.
pub(super) struct Context<'s, 'e, W: Write, C: LoggedCost> {
    pub(super) proof: &'s mut ProofWriter<W>,
    pub(super) encoding: &'e Encoding<'e, C>,
    pub(super) sets: &'s LiteralSets,
    pub(super) introduced: &'s mut Introduced,
}

/// A literal set read from one of its nodes.
#[derive(Clone, Copy)]
struct View<'e, C> {
    literals: LiteralSet<'e, C>,
    oriented: Oriented,
}

impl<C: LoggedCost> View<'_, C> {
    fn literal(&self, own: usize, other: usize) -> Option<Variable> {
        let (row, col) = self.oriented.entry(own, other);
        self.literals.entry(row, col)
    }
}

/// Derives the facts of the triangle of `roles`, whose literal sets are
/// introduced, as the [module documentation](self) describes.
pub(super) fn derive<W: Write, C: LoggedCost>(
    context: &mut Context<'_, '_, W, C>,
    roles: Roles,
) -> io::Result<Triangle> {
    let [i, j, k] = roles.nodes;
    let instance = context.encoding.instance;
    let sizes = [i, j, k].map(|node| instance.domain_size(node));
    let [di, dj, dk] = sizes;
    let view = |oriented: Oriented| View {
        literals: context.sets.get(context.encoding, oriented.set),
        oriented,
    };
    let first = view(roles.to_first);
    let second = view(roles.to_second);
    let between = view(Oriented {
        set: roles.between,
        is_swapped: false,
    });
    let mut triples = Vec::new();
    let mut ranks = vec![NONE; di * dj * dk];
    for a in 0..di {
        for b in (0..dj).filter(|&b| first.literal(a, b).is_some()) {
            for c in (0..dk).filter(|&c| second.literal(a, c).is_some() && between.literal(b, c).is_some()) {
                ranks[(a * dj + b) * dk + c] =
                    u32::try_from(triples.len()).expect("a triangle has fewer than 2³² triples");
                triples.push([a, b, c]);
            }
        }
    }
    let mut triangle = Triangle {
        roles,
        sizes,
        ranks,
        count: triples.len() as u64,
        first_definition: ConstraintId::new(0),
        first_implication: ConstraintId::new(0),
        eq2: vec![None; di * dj],
        eq3: vec![None; di * dk],
        eq4: vec![None; dj * dk],
    };
    triangle.first_definition = define_triples(context, &triangle, first, &triples)?;
    triangle.first_implication = derive_implications(context, &triangle, first, second, &triples)?;
    for a in 0..di {
        for b in 0..dj {
            let thirds: Vec<usize> = (0..dk).filter(|&c| triangle.contains([a, b, c])).collect();
            if !thirds.is_empty() {
                triangle.eq2[a * dj + b] = Some(derive_eq2(context, &triangle, [a, b], &thirds)?);
            }
        }
        for c in 0..dk {
            let seconds: Vec<usize> = (0..dj).filter(|&b| triangle.contains([a, b, c])).collect();
            if !seconds.is_empty() {
                triangle.eq3[a * dk + c] = Some(derive_eq3(context, &triangle, first, [a, c], &seconds)?);
            }
        }
    }
    for b in 0..dj {
        for c in (0..dk).filter(|&c| between.literal(b, c).is_some()) {
            triangle.eq4[b * dk + c] = Some(derive_eq4(context, &triangle, [first, second, between], [b, c])?);
        }
    }
    Ok(triangle)
}

/// Writes F1 and F2 of every triple, then F3 of every triple, moves them to
/// the core set, and returns the first F1.
fn define_triples<W: Write, C: LoggedCost>(
    context: &mut Context<'_, '_, W, C>,
    triangle: &Triangle,
    first: View<'_, C>,
    triples: &[[usize; 3]],
) -> io::Result<ConstraintId> {
    let [_, _, k] = triangle.roles.nodes;
    let proof = &mut *context.proof;
    let entry = |[a, b, _]: [usize; 3]| first.literal(a, b).expect("a triple's entries have literals");
    let mut ids = Vec::with_capacity(3 * triples.len());
    for &triple in triples {
        let t = triangle.literal(triple);
        for implied in [
            Literal::positive(entry(triple)),
            Literal::positive(option_variable(k, triple[2])),
        ] {
            ids.push(proof.red([(1, Literal::negative(t)), (1, implied)], 1, [(t, Image::False)])?);
        }
    }
    for &triple in triples {
        let t = triangle.literal(triple);
        let terms = [
            (1, Literal::positive(t)),
            (1, Literal::negative(entry(triple))),
            (1, Literal::negative(option_variable(k, triple[2]))),
        ];
        ids.push(proof.red(terms, 1, [(t, Image::True)])?);
    }
    proof.move_to_core(ids.iter().copied())?;
    let first_definition = ids.first().copied().unwrap_or(ConstraintId::new(0));
    debug_assert!(
        ids.iter()
            .enumerate()
            .all(|(offset, id)| id.number() == first_definition.number() + offset as u64),
        "the definitions are consecutive"
    );
    Ok(first_definition)
}

/// Derives every clause y_ik(a, c) ∨ ¬x_ia ∨ ¬x_kc that F4 needs, then F4 of
/// every triple, and returns the first F4.
fn derive_implications<W: Write, C: LoggedCost>(
    context: &mut Context<'_, '_, W, C>,
    triangle: &Triangle,
    first: View<'_, C>,
    second: View<'_, C>,
    triples: &[[usize; 3]],
) -> io::Result<ConstraintId> {
    let mut boths = Vec::with_capacity(triples.len());
    for &[a, _, c] in triples {
        boths.push(both(context, second, [a, c])?);
    }
    let mut first_implication = None;
    for (n, (&triple, both)) in triples.iter().zip(boths).enumerate() {
        let [a, b, c] = triple;
        let (row, col) = first.oriented.entry(a, b);
        let side = context.introduced.implication(
            &context.encoding.layout,
            first.oriented.set,
            row,
            col,
            first.oriented.own_side(),
        );
        let entry = second.literal(a, c).expect("a triple's entries have literals");
        let id = context.proof.rup_hinted(
            [
                (1, Literal::negative(triangle.literal(triple))),
                (1, Literal::positive(entry)),
            ],
            1,
            [triangle.to_first(triple), side, triangle.to_option(triple), both],
        )?;
        debug_assert!(
            first_implication.is_none_or(|first: ConstraintId| id.number() == first.number() + n as u64),
            "the implications are consecutive"
        );
        first_implication.get_or_insert(id);
    }
    Ok(first_implication.unwrap_or(ConstraintId::new(0)))
}

/// Derives Eq2(a, b) over the triples with the options of k in `thirds`.
fn derive_eq2<W: Write, C: LoggedCost>(
    context: &mut Context<'_, '_, W, C>,
    triangle: &Triangle,
    [a, b]: [usize; 2],
    thirds: &[usize],
) -> io::Result<ConstraintId> {
    let [_, _, k] = triangle.roles.nodes;
    let definitions: Vec<ConstraintId> = thirds.iter().map(|&c| triangle.to_first([a, b, c])).collect();
    if let &[definition] = definitions.as_slice() {
        return Ok(definition);
    }
    let mut at_most_one = Pol::from(context.encoding.layout.exactly_one(k).at_most);
    for &c in thirds {
        at_most_one = at_most_one.plus(triangle.to_option([a, b, c]));
    }
    for c in (0..triangle.sizes[2]).filter(|c| !thirds.contains(c)) {
        at_most_one = at_most_one.plus(Pol::axiom(Literal::positive(option_variable(k, c))));
    }
    sum_at_most_one(context.proof, at_most_one, &definitions)
}

/// Derives Eq3(a, c) over the triples with the options of j in `seconds`.
fn derive_eq3<W: Write, C: LoggedCost>(
    context: &mut Context<'_, '_, W, C>,
    triangle: &Triangle,
    first: View<'_, C>,
    [a, c]: [usize; 2],
    seconds: &[usize],
) -> io::Result<ConstraintId> {
    let [i, _, _] = triangle.roles.nodes;
    let implications: Vec<ConstraintId> = seconds.iter().map(|&b| triangle.to_second([a, b, c])).collect();
    if let &[implication] = implications.as_slice() {
        return Ok(implication);
    }
    let row = context.introduced.marginal(
        &context.encoding.layout,
        first.oriented.set,
        first.oriented.own_side(),
        a,
    );
    let mut at_most_one = Pol::from(row.at_most);
    for &b in seconds {
        at_most_one = at_most_one.plus(triangle.to_first([a, b, c]));
    }
    for b in (0..triangle.sizes[1]).filter(|b| !seconds.contains(b)) {
        if let Some(entry) = first.literal(a, b) {
            at_most_one = at_most_one.plus(Pol::axiom(Literal::positive(entry)));
        }
    }
    at_most_one = at_most_one.plus(Pol::axiom(Literal::negative(option_variable(i, a))));
    sum_at_most_one(context.proof, at_most_one, &implications)
}

/// Writes n − 1 times `at_most_one`, the at-most-one over n triple literals,
/// plus `bounds`, each ¬t ∨ y for the same y, divided by n: Σ t ≤ y.
fn sum_at_most_one(
    proof: &mut ProofWriter<impl Write>,
    at_most_one: Pol,
    bounds: &[ConstraintId],
) -> io::Result<ConstraintId> {
    let n = bounds.len() as u128;
    let sum = bounds
        .iter()
        .fold(at_most_one.times(n - 1), |sum, &bound| sum.plus(bound));
    proof.pol(&sum.divided_by(n))
}

/// Derives Eq4(b, c) for the existing z_bc of `between`.
fn derive_eq4<W: Write, C: LoggedCost>(
    context: &mut Context<'_, '_, W, C>,
    triangle: &Triangle,
    [first, second, between]: [View<'_, C>; 3],
    [b, c]: [usize; 2],
) -> io::Result<ConstraintId> {
    let [i, _, _] = triangle.roles.nodes;
    let layout = &context.encoding.layout;
    let entry = between.literal(b, c).expect("Eq4 is derived for an existing literal");
    let mut hints = vec![
        context.introduced.implication(layout, between.oriented.set, b, c, 0),
        context.introduced.implication(layout, between.oriented.set, b, c, 1),
        layout.exactly_one(i).at_least,
    ];
    let mut terms = Vec::new();
    for a in 0..triangle.sizes[0] {
        if triangle.contains([a, b, c]) {
            terms.push((1, Literal::positive(triangle.literal([a, b, c]))));
            hints.push(triangle.covering([a, b, c]));
            hints.push(both(context, first, [a, b])?);
        } else if first.literal(a, b).is_none() {
            hints.push(forbidden(context, first, [a, b])?);
        } else {
            hints.push(forbidden(context, second, [a, c])?);
        }
    }
    terms.push((-1, Literal::positive(entry)));
    context.proof.rup_hinted(terms, 0, hints)
}

/// Returns y ∨ ¬x ∨ ¬x for the entry of `view` with options `own` and `other`.
fn both<W: Write, C: LoggedCost>(
    context: &mut Context<'_, '_, W, C>,
    view: View<'_, C>,
    [own, other]: [usize; 2],
) -> io::Result<ConstraintId> {
    let entry = view.oriented.entry(own, other);
    context.introduced.both(
        context.proof,
        &context.encoding.layout,
        view.oriented.set,
        &view.literals,
        entry,
    )
}

/// Returns ¬x ∨ ¬x for the forbidden entry of `view` with options `own` and
/// `other`.
fn forbidden<W: Write, C: LoggedCost>(
    context: &mut Context<'_, '_, W, C>,
    view: View<'_, C>,
    [own, other]: [usize; 2],
) -> io::Result<ConstraintId> {
    let entry = view.oriented.entry(own, other);
    context.introduced.forbidden(
        context.proof,
        context.encoding,
        view.oriented.set,
        &view.literals,
        entry,
    )
}

fn option_variable(node: NodeId, option: usize) -> Variable {
    Variable::Node { node, option }
}
