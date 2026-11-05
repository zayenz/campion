//! Reading: Iris checks the layout, and this module maps its data to the model.
//!
//! Iris data has no positions, and a function may spread over lines in any way,
//! so errors found here take their line numbers from [`token_lines`].

use std::iter::Skip;
use std::vec;

use campion_core::Cost;
use gecode_iris::{Data, Params, iris};

use crate::formats::cost::CostFormat;
use crate::formats::{FileCost, ReadError, ReadErrorKind, SEPARATORS, layout_error, whole_file_error, word};
use crate::{BuildError, Instance, InstanceBuilder, MatrixId, NodeId};

/// The name Iris gives the input in its messages.
const ORIGIN: &str = "wcsp";

/// The position of the upper bound among the tokens of the file.
const UPPER_BOUND_TOKEN: usize = 4;

/// The digits of a file's integer costs, which are never scaled.
const DIGITS: u32 = 0;

/// The value of a cost in the file, or `None` if the cost is forbidden. A cost
/// of type `C` cannot stand in for it, because `f64` rounds large integers.
type ExactCost = Option<i128>;

/// Reads an instance, as the [module documentation](super#reading) describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read<C: FileCost>(input: &[u8]) -> Result<Instance<C>, ReadError> {
    let spec = iris!(file = "formats/wcsp.iris");
    let data = spec.read(input, ORIGIN, &Params::new()).map_err(layout_error)?;

    let mut lines = token_lines(input).into_iter();
    let bound_line = lines.nth(UPPER_BOUND_TOKEN);
    let upper_bound = parse_upper_bound(word(&data, "upper_bound", &[])).map_err(at(bound_line))?;
    let domains = domain_sizes(&data);
    let node_costs = domains
        .iter()
        .map(|&size| filled(size, C::ZERO))
        .collect::<Result<_, _>>()
        .map_err(at(None))?;
    let node_exact = domains
        .iter()
        .map(|&size| filled(size, Some(0)))
        .collect::<Result<_, _>>()
        .map_err(at(None))?;
    let mut functions = Functions {
        data: &data,
        lines: lines.skip(domains.len()),
        upper_bound,
        domains,
        builder: Instance::builder(),
        constant: C::ZERO,
        node_costs,
        node_exact,
        constants_and_edges: 0,
        edges: Vec::new(),
        shared: Vec::new(),
    };
    functions.read_all()?;
    functions.build()
}

/// Returns the line number, counted from one, of each token of the input. Iris
/// has checked that the input is UTF-8.
fn token_lines(input: &[u8]) -> Vec<usize> {
    let text = str::from_utf8(input).expect("Iris accepted the input, so it is UTF-8");
    let tokens_on_line = |line: &str| line.split(SEPARATORS).filter(|token| !token.is_empty()).count();
    text.split('\n')
        .enumerate()
        .flat_map(|(index, line)| std::iter::repeat_n(index + 1, tokens_on_line(line)))
        .collect()
}

fn at(line: Option<usize>) -> impl Fn(ReadErrorKind) -> ReadError {
    move |kind| ReadError { line, kind }
}

fn parse_upper_bound(token: &str) -> Result<i128, ReadErrorKind> {
    match token.parse() {
        Ok(bound) if bound >= 0 => Ok(bound),
        _ => Err(ReadErrorKind::InvalidCost { token: token.into() }),
    }
}

fn domain_sizes(data: &Data) -> Vec<usize> {
    let count = data.int("var_count").expect("the spec defines this integer") as usize;
    (0..count)
        .map(|index| int_at(data, "domains", &[index]) as usize)
        .collect()
}

fn int_at(data: &Data, name: &str, path: &[usize]) -> i64 {
    data.value(name, path)
        .and_then(|value| value.as_int())
        .expect("the spec defines this integer")
}

/// Converts a cost token to `C` and to its exact value. The comparison with the
/// bound comes first, because the bound can be above every finite cost of `C`.
/// A finite `f64` token can be too long for `i128`, and then its exact value is
/// the highest there is, which no bound exceeds.
fn parse_cost<C: FileCost>(token: &str, upper_bound: i128) -> Result<(C, ExactCost), ReadErrorKind> {
    match token.parse::<i128>() {
        Ok(cost) if cost < 0 => Err(ReadErrorKind::InvalidCost { token: token.into() }),
        Ok(cost) if cost >= upper_bound => Ok((C::INFINITY, None)),
        parsed => {
            let cost = C::parse_finite(token, CostFormat::Int, DIGITS)?;
            Ok((cost, Some(parsed.unwrap_or(i128::MAX))))
        }
    }
}

/// Returns a table of `cells` costs. A file can declare a table far larger
/// than itself, so running out of memory is an error here.
fn filled<T: Clone>(cells: usize, cost: T) -> Result<Vec<T>, ReadErrorKind> {
    let mut costs = Vec::new();
    costs.try_reserve_exact(cells).map_err(|_| ReadErrorKind::Layout {
        message: format!("a table of {cells} costs is too large"),
    })?;
    costs.resize(cells, cost);
    Ok(costs)
}

/// Adds two costs of a file, which are not negative. Only an infinite cost may
/// give an infinite sum.
fn sum<C: Cost>(left: C, right: C) -> Result<C, ReadErrorKind> {
    let total = left.plus(right);
    if total.is_infinite() && !left.is_infinite() && !right.is_infinite() {
        return Err(ReadErrorKind::Build(BuildError::CostRange));
    }
    Ok(total)
}

/// Adds two exact costs. A sum that `i128` cannot hold stays at its highest
/// value, which no bound exceeds.
fn exact_sum(left: ExactCost, right: ExactCost) -> ExactCost {
    Some(left?.saturating_add(right?))
}

/// Returns the highest finite cost of `table`, or zero if it has none.
fn highest_finite(table: &[ExactCost]) -> i128 {
    table.iter().flatten().copied().max().unwrap_or(0)
}

/// The costs of a function, in `C` and exactly, in row-major order.
#[derive(Clone)]
struct Table<C> {
    costs: Vec<C>,
    exact: Vec<ExactCost>,
}

/// A table that later functions can reuse. A binary table keeps its highest
/// finite cost, because each use counts towards the total.
enum SharedTable<C> {
    Unary(Table<C>),
    Binary { matrix: MatrixId, highest: i128 },
}

/// An edge to add once the nodes exist, which needs every unary function.
struct FileEdge {
    first: usize,
    second: usize,
    matrix: MatrixId,
    line: Option<usize>,
}

/// Walks the cost functions of a file that Iris has accepted, in file order.
struct Functions<'a, C> {
    data: &'a Data,
    /// The line numbers of the tokens still to read. Iris has checked that each
    /// function has its tokens, so this runs out only in step with the data.
    lines: Skip<vec::IntoIter<usize>>,
    upper_bound: i128,
    domains: Vec<usize>,
    builder: InstanceBuilder<C>,
    constant: C,
    node_costs: Vec<Vec<C>>,
    node_exact: Vec<Vec<ExactCost>>,
    /// The constants and the highest finite cost of each edge, added up.
    constants_and_edges: i128,
    edges: Vec<FileEdge>,
    shared: Vec<SharedTable<C>>,
}

impl<C: FileCost> Functions<'_, C> {
    fn read_all(&mut self) -> Result<(), ReadError> {
        let found = self
            .data
            .value("signed_arity", &[])
            .and_then(|value| value.size())
            .expect("the spec defines an arity for every function");
        // A sum too large for `C` waits, because the bound check comes first.
        let mut too_large = None;
        for index in 0..found {
            match self.read_function(index) {
                Err(error) if error.kind == ReadErrorKind::Build(BuildError::CostRange) => {
                    too_large.get_or_insert(error);
                }
                result => result?,
            }
        }
        let declared = self.data.int("function_count").expect("the spec defines this integer") as usize;
        if found != declared {
            return Err(at(None)(ReadErrorKind::Layout {
                message: format!("the header declares {declared} cost functions but the file has {found}"),
            }));
        }
        self.check_upper_bound().map_err(at(None))?;
        too_large.map_or(Ok(()), Err)
    }

    /// Refuses a file whose total could reach the bound, which the model cannot
    /// hold. The highest costs may not meet in one feasible assignment, so this
    /// can refuse a file that never reaches the bound.
    fn check_upper_bound(&self) -> Result<(), ReadErrorKind> {
        let highest_of_nodes = self.node_exact.iter().map(|table| highest_finite(table));
        let total = highest_of_nodes.fold(self.constants_and_edges, i128::saturating_add);
        if total >= self.upper_bound {
            return Err(ReadErrorKind::TotalReachesBound {
                bound: self.upper_bound,
                total,
            });
        }
        Ok(())
    }

    fn read_function(&mut self, index: usize) -> Result<(), ReadError> {
        let signed_arity = int_at(self.data, "signed_arity", &[index]);
        let arity = signed_arity.unsigned_abs() as usize;
        // Moves past the arity and the scope.
        let line = self.lines.nth(arity);
        if arity > 2 {
            return Err(at(line)(ReadErrorKind::NonPairwise { arity }));
        }
        let keyword = word(self.data, "keyword", &[index]);
        if !keyword.is_empty() {
            let keyword = keyword.into();
            return Err(at(line)(ReadErrorKind::IntensionalFunction { keyword }));
        }
        let scope: Vec<usize> = (0..arity)
            .map(|position| int_at(self.data, "scope", &[index, position]) as usize)
            .collect();

        let default_line = self.lines.next();
        let default_cost = word(self.data, "default_cost", &[index]);
        let default_cost = parse_cost::<C>(default_cost, self.upper_bound).map_err(at(default_line))?;
        let count_line = self.lines.next();
        let tuple_count = int_at(self.data, "tuple_count", &[index]);
        if tuple_count < 0 {
            return self
                .reuse_table(tuple_count.unsigned_abs() as usize, &scope, line)
                .map_err(at(count_line));
        }
        let table = self.read_table(index, &scope, default_cost, tuple_count as usize, line)?;
        self.add_table(&scope, table, signed_arity < 0, line).map_err(at(line))
    }

    /// Reads the tuples of a function into a dense row-major table. A constant
    /// is a table with one cell, the empty tuple.
    fn read_table(
        &mut self,
        index: usize,
        scope: &[usize],
        default_cost: (C, ExactCost),
        tuple_count: usize,
        line: Option<usize>,
    ) -> Result<Table<C>, ReadError> {
        let sizes: Vec<usize> = scope.iter().map(|&node| self.domains[node]).collect();
        let cells = sizes.iter().product();
        let mut costs = filled(cells, default_cost.0).map_err(at(line))?;
        let mut exact = filled(cells, default_cost.1).map_err(at(line))?;
        for tuple in 0..tuple_count {
            // Moves past the values of the tuple and its cost.
            let line = self.lines.nth(scope.len());
            let cell = self.tuple_cell(index, tuple, &sizes).map_err(at(line))?;
            let cost = word(self.data, "tuple_cost", &[index, tuple]);
            (costs[cell], exact[cell]) = parse_cost(cost, self.upper_bound).map_err(at(line))?;
        }
        Ok(Table { costs, exact })
    }

    /// Returns the table position of a tuple of the function at `index`.
    fn tuple_cell(&self, index: usize, tuple: usize, sizes: &[usize]) -> Result<usize, ReadErrorKind> {
        let mut cell = 0;
        for (position, &size) in sizes.iter().enumerate() {
            let option = int_at(self.data, "values", &[index, tuple, position]) as usize;
            if option >= size {
                return Err(ReadErrorKind::Layout {
                    message: format!("the value {option} is outside a domain of size {size}"),
                });
            }
            cell = cell * size + option;
        }
        Ok(cell)
    }

    fn add_table(
        &mut self,
        scope: &[usize],
        table: Table<C>,
        is_shared: bool,
        line: Option<usize>,
    ) -> Result<(), ReadErrorKind> {
        match *scope {
            [] => {
                self.count_towards_total(highest_finite(&table.exact));
                self.constant = sum(self.constant, table.costs[0])?;
                Ok(())
            }
            [node] => {
                let added = self.add_unary(node, &table);
                if is_shared {
                    self.shared.push(SharedTable::Unary(table));
                }
                added
            }
            [first, second] => {
                let (rows, cols) = (self.domains[first], self.domains[second]);
                let highest = highest_finite(&table.exact);
                let matrix = self
                    .builder
                    .add_matrix(rows, cols, table.costs)
                    .map_err(ReadErrorKind::Build)?;
                if is_shared {
                    self.shared.push(SharedTable::Binary { matrix, highest });
                }
                self.add_file_edge(first, second, matrix, highest, line);
                Ok(())
            }
            _ => unreachable!("read_function refuses every larger scope"),
        }
    }

    fn add_unary(&mut self, node: usize, table: &Table<C>) -> Result<(), ReadErrorKind> {
        for (total, &cost) in self.node_exact[node].iter_mut().zip(&table.exact) {
            *total = exact_sum(*total, cost);
        }
        for (total, &cost) in self.node_costs[node].iter_mut().zip(&table.costs) {
            *total = sum(*total, cost)?;
        }
        Ok(())
    }

    fn add_file_edge(&mut self, first: usize, second: usize, matrix: MatrixId, highest: i128, line: Option<usize>) {
        self.count_towards_total(highest);
        self.edges.push(FileEdge {
            first,
            second,
            matrix,
            line,
        });
    }

    fn count_towards_total(&mut self, cost: i128) {
        self.constants_and_edges = self.constants_and_edges.saturating_add(cost);
    }

    /// Adds the shared table `number`, counted from one, on `scope`.
    fn reuse_table(&mut self, number: usize, scope: &[usize], line: Option<usize>) -> Result<(), ReadErrorKind> {
        let table = number.checked_sub(1).and_then(|index| self.shared.get(index));
        let misfit = || ReadErrorKind::Layout {
            message: format!("the shared table {number} does not fit this scope"),
        };
        match (table, scope) {
            (None, _) => Err(ReadErrorKind::UnknownMatrix {
                name: number.to_string(),
            }),
            (Some(SharedTable::Unary(table)), &[node]) if table.costs.len() == self.domains[node] => {
                let table = table.clone();
                self.add_unary(node, &table)
            }
            (Some(&SharedTable::Binary { matrix, highest }), &[first, second]) => {
                self.add_file_edge(first, second, matrix, highest, line);
                Ok(())
            }
            _ => Err(misfit()),
        }
    }

    fn build(mut self) -> Result<Instance<C>, ReadError> {
        self.fold_constant().map_err(at(None))?;
        for costs in self.node_costs {
            self.builder.add_node(costs).map_err(whole_file_error)?;
        }
        for edge in &self.edges {
            let (first, second) = (NodeId::new(edge.first), NodeId::new(edge.second));
            self.builder
                .add_edge(first, second, edge.matrix)
                .map_err(|error| at(edge.line)(ReadErrorKind::Build(error)))?;
        }
        self.builder.build().map_err(whole_file_error)
    }

    /// Moves the constant into the node costs, as the model has no constant.
    fn fold_constant(&mut self) -> Result<(), ReadErrorKind> {
        match self.node_costs.first_mut() {
            Some(costs) => {
                for cost in costs {
                    *cost = sum(*cost, self.constant)?;
                }
            }
            None if self.constant != C::ZERO => self.node_costs.push(vec![self.constant]),
            None => {}
        }
        Ok(())
    }
}
