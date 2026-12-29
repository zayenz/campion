//! Writing: the file is laid out by hand, as ADR 0005 decides.

use std::collections::HashMap;
use std::io;

use super::{MAX_LEX_WIDTH, needs_escape};
use crate::formats::FileCost;
use crate::formats::cost::write_cost;
use crate::{Edge, Instance, Matrix, MatrixId, Node};

/// Writes `instance` with its original costs.
///
/// A matrix that two or more edges use becomes a shared matrix, and every other
/// matrix is written inline. Edges keep their ids and their stored orientation.
///
/// # Errors
///
/// Returns an [`InvalidInput`](io::ErrorKind::InvalidInput) error, and writes
/// nothing, if lexicographic costs need more than the format's 64 components.
/// Any other error comes from `out`.
pub fn write<C: FileCost>(instance: &Instance<C>, out: &mut impl io::Write) -> io::Result<()> {
    let shared = SharedMatrices::of(instance);
    let scale = C::written_scale(instance);
    if C::ZERO.components().is_some() && scale > MAX_LEX_WIDTH {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("a .pbqp file holds at most {MAX_LEX_WIDTH} lexicographic components, not {scale}"),
        ));
    }

    writeln!(out, "pbqp 1")?;
    writeln!(out, "{}", C::cost_line(scale))?;
    writeln!(out, "nodes {}", instance.node_count())?;
    writeln!(out, "matrices {}", shared.ids.len())?;
    writeln!(out, "edges {}", instance.edge_count())?;

    for (index, node) in instance.nodes().iter().enumerate() {
        write_node(index, node, instance.vector(node.original_costs()), scale, out)?;
    }
    for (number, &id) in shared.ids.iter().enumerate() {
        write_shared_matrix(number, instance.matrix(id), scale, out)?;
    }
    for edge in instance.edges() {
        let matrix = edge.original_matrix();
        match shared.numbers.get(&matrix) {
            Some(number) => writeln!(out, "{} m{number}", edge_start(edge))?,
            None => {
                write!(out, "{} inline ", edge_start(edge))?;
                write_costs(instance.matrix(matrix).costs(), scale, out)?;
                writeln!(out)?;
            }
        }
    }
    Ok(())
}

/// The original matrices that several edges use. Matrix `m<k>` is the matrix at
/// index `k` of `ids`, in order of first use.
struct SharedMatrices {
    ids: Vec<MatrixId>,
    numbers: HashMap<MatrixId, usize>,
}

impl SharedMatrices {
    fn of<C: FileCost>(instance: &Instance<C>) -> Self {
        let mut uses: HashMap<MatrixId, usize> = HashMap::new();
        for edge in instance.edges() {
            *uses.entry(edge.original_matrix()).or_default() += 1;
        }
        let mut shared = Self {
            ids: Vec::new(),
            numbers: HashMap::new(),
        };
        for edge in instance.edges() {
            let id = edge.original_matrix();
            if uses[&id] > 1 && !shared.numbers.contains_key(&id) {
                shared.numbers.insert(id, shared.ids.len());
                shared.ids.push(id);
            }
        }
        shared
    }
}

fn write_node<C: FileCost>(
    index: usize,
    node: &Node,
    costs: &[C],
    scale: u32,
    out: &mut impl io::Write,
) -> io::Result<()> {
    write!(out, "node {index} ")?;
    if let Some(label) = node.label() {
        write_label(label, out)?;
        write!(out, " ")?;
    }
    write_costs(costs, scale, out)?;
    for label in node.option_labels().into_iter().flatten() {
        write!(out, " ")?;
        write_label(label, out)?;
    }
    writeln!(out)
}

fn write_shared_matrix<C: FileCost>(
    number: usize,
    matrix: &Matrix<C>,
    scale: u32,
    out: &mut impl io::Write,
) -> io::Result<()> {
    writeln!(out, "matrix m{number} {} {}", matrix.rows(), matrix.cols())?;
    for row in matrix.costs().chunks(matrix.cols()) {
        write_costs(row, scale, out)?;
        writeln!(out)?;
    }
    Ok(())
}

fn edge_start(edge: &Edge) -> String {
    format!("edge {} {}", edge.first().index(), edge.second().index())
}

/// Writes costs separated by spaces.
fn write_costs<C: FileCost>(costs: &[C], scale: u32, out: &mut impl io::Write) -> io::Result<()> {
    for (index, cost) in costs.iter().enumerate() {
        if index > 0 {
            write!(out, " ")?;
        }
        write_cost(cost, scale, out)?;
    }
    Ok(())
}

fn write_label(label: &str, out: &mut impl io::Write) -> io::Result<()> {
    write!(out, "\"")?;
    for character in label.chars() {
        if needs_escape(character) {
            write!(out, "\\{:02X}", u32::from(character))?;
        } else {
            write!(out, "{character}")?;
        }
    }
    write!(out, "\"")
}
