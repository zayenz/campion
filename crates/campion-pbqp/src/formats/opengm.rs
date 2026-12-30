//! The order-2 part of [OpenGM's HDF5 format](https://github.com/opengm/opengm),
//! which holds a graphical model as energies on its variables.
//!
//! `formats/opengm.md` of this crate describes the layout, the functions and the
//! part of HDF5 that the reader supports.
//!
//! Variable `i` becomes node `i`. The energies become costs that add up and are
//! minimised, because a file does not record another meaning. Constants, unary
//! factors and parallel edges add up as in [`uai`](super::uai).
//!
//! # Costs
//!
//! An `f64` target keeps each energy. An `i64` or `i128` target multiplies it by
//! 10 to the power of `digits` and rounds to the nearest integer, by default at
//! [`DEFAULT_DIGITS`](super::DEFAULT_DIGITS), as in [`uai`](super::uai). An
//! energy of `+inf` forbids its options.
//!
//! # Refused models
//!
//! - A factor of three or more variables is
//!   [`NonPairwise`](super::ReadErrorKind::NonPairwise).
//! - A function type other than explicit tables and the five closed forms on two
//!   variables is
//!   [`UnsupportedFunctionType`](super::ReadErrorKind::UnsupportedFunctionType).
//! - An energy of NaN or `-inf` is
//!   [`InvalidCost`](super::ReadErrorKind::InvalidCost), and one that does not fit
//!   the target is [`CostOutOfRange`](super::ReadErrorKind::CostOutOfRange).
//! - A file that uses HDF5 in another way than OpenGM does is
//!   [`UnsupportedHdf5Feature`](super::ReadErrorKind::UnsupportedHdf5Feature).
//! - A damaged file, or one whose counts, indices and shapes do not fit each other, is
//!   [`Layout`](super::ReadErrorKind::Layout).

use std::collections::BTreeSet;

use super::bound::{CostSums, check_declared};
use super::cost::{CostFormat, check_target};
use super::hdf5::{Hdf5, Links};
use super::{FileCost, ReadError, ReadErrorKind, at, whole_file_error};
use crate::{Instance, InstanceBuilder, MatrixId, NodeId};

/// The version of the format that OpenGM writes, as major and minor number.
const VERSION: [u64; 2] = [2, 0];

/// The most costs that all domains and closed forms of a file may declare
/// together. A few bytes can declare another table, so the limit on each one
/// alone does not bound the memory that a small file takes.
const MAX_TOTAL_DECLARED_COSTS: usize = 1 << 28;

/// Reads an instance with [`DEFAULT_DIGITS`](super::DEFAULT_DIGITS) as the scale
/// of an integer target.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read<C: FileCost>(input: &[u8]) -> Result<Instance<C>, ReadError> {
    instance(&Arrays::read(input).map_err(at(None))?, None)
}

/// Reads an instance, with `digits` as the scale of an integer target. An `f64`
/// target ignores it.
///
/// Returns [`BuildError::Digits`](crate::BuildError::Digits) inside a
/// [`ReadError`] if `digits` is above what the target allows, 18 for `i64`.
pub fn read_with_digits<C: FileCost>(input: &[u8], digits: u32) -> Result<Instance<C>, ReadError> {
    instance(&Arrays::read(input).map_err(at(None))?, Some(digits))
}

/// The datasets of a model. OpenGM leaves out a dataset without numbers, which
/// is empty here.
#[derive(Debug, Clone, PartialEq)]
struct Arrays {
    header: Vec<u64>,
    /// The number of options of each variable, `numbers-of-states`.
    states: Vec<u64>,
    factors: Vec<u64>,
    /// The `function-id-N` groups.
    functions: Vec<FunctionArrays>,
}

/// The datasets of the group `function-id-N`, where `id` is `N`.
#[derive(Debug, Clone, PartialEq)]
struct FunctionArrays {
    id: u64,
    indices: Vec<u64>,
    /// The values, which a file holds as `f32`, `f64`, `u64` or `i64`.
    values: Vec<f64>,
}

impl Arrays {
    /// Reads the datasets of the one model that a file holds.
    fn read(input: &[u8]) -> Result<Self, ReadErrorKind> {
        let (mut file, root) = Hdf5::open(input)?;
        if root.len() != 1 {
            let count = root.len();
            return Err(layout(format!(
                "an OpenGM file has one group at its root, not {count} objects"
            )));
        }
        let model = file.group(root.into_values().next().expect("the root has one object"))?;
        let mut functions = Vec::new();
        for (name, &address) in &model {
            let id = name.strip_prefix("function-id-").and_then(|id| id.parse().ok());
            let Some(id) = id else { continue };
            let group = file.group(address)?;
            functions.push(FunctionArrays {
                id,
                indices: integers(&mut file, &group, "indices")?,
                values: match group.get("values") {
                    Some(&address) => file.floats(address)?,
                    None => Vec::new(),
                },
            });
        }
        Ok(Self {
            header: integers(&mut file, &model, "header")?,
            states: integers(&mut file, &model, "numbers-of-states")?,
            factors: integers(&mut file, &model, "factors")?,
            functions,
        })
    }
}

/// Reads the dataset `name` of a group, which is empty if the group lacks it.
fn integers(file: &mut Hdf5, group: &Links, name: &str) -> Result<Vec<u64>, ReadErrorKind> {
    match group.get(name) {
        Some(&address) => file.integers(address),
        None => Ok(Vec::new()),
    }
}

/// Converts a model, with `requested_digits` as the scale of an integer target.
fn instance<C: FileCost>(arrays: &Arrays, requested_digits: Option<u32>) -> Result<Instance<C>, ReadError> {
    check_target::<C>(CostFormat::Float)?;
    let digits = C::target_digits(CostFormat::Float, requested_digits);
    let builder = C::builder(digits).map_err(whole_file_error)?;
    let model = Model::parse(arrays).map_err(at(None))?;
    ModelCosts::new(&model, builder, digits)
        .and_then(ModelCosts::into_instance)
        .map_err(at(None))
}

/// The model of a file, with every index checked against what it refers to.
struct Model {
    domains: Vec<usize>,
    functions: Vec<Function>,
    factors: Vec<Factor>,
}

/// A function of the model. Several factors can share one.
struct Function {
    form: FunctionForm,
    /// The domain size of each variable.
    shape: Vec<usize>,
    /// The table of an explicit function, or the parameters of a closed form.
    values: Vec<f64>,
}

/// A function on the variables of `scope`, at most two.
struct Factor {
    function: usize,
    scope: Vec<usize>,
}

/// How a function's values give its energies. All but `Explicit` have two
/// variables, whose options are the `a` and `b` below.
#[derive(Clone, Copy, PartialEq, Eq)]
enum FunctionForm {
    /// One value per entry, the first variable changing fastest.
    Explicit,
    /// `w·|a − b|`, from the value `w`.
    AbsoluteDifference,
    /// `w·min(|a − b|, t)`, from the values `t` and `w`.
    TruncatedAbsoluteDifference,
    /// `w·(a − b)²`, from the value `w`.
    SquaredDifference,
    /// `w·min((a − b)², t)`, from the values `t` and `w`.
    TruncatedSquaredDifference,
    /// One value for equal options, then one for different ones.
    Potts,
}

impl FunctionForm {
    /// Returns the form that a file calls `id`, OpenGM's registration number
    /// plus 16000.
    fn from_id(id: u64) -> Result<Self, ReadErrorKind> {
        match id {
            16000 => Ok(Self::Explicit),
            16002 => Ok(Self::AbsoluteDifference),
            16003 => Ok(Self::TruncatedAbsoluteDifference),
            16004 => Ok(Self::SquaredDifference),
            16005 => Ok(Self::TruncatedSquaredDifference),
            16006 => Ok(Self::Potts),
            _ => Err(ReadErrorKind::UnsupportedFunctionType { id }),
        }
    }

    /// Returns the number of values that a function of this form and `shape`
    /// stores, or `None` if it does not fit `usize`.
    fn value_count(self, shape: &[usize]) -> Option<usize> {
        match self {
            Self::Explicit => shape.iter().try_fold(1, |cells: usize, &size| cells.checked_mul(size)),
            Self::AbsoluteDifference | Self::SquaredDifference => Some(1),
            Self::TruncatedAbsoluteDifference | Self::TruncatedSquaredDifference | Self::Potts => Some(2),
        }
    }
}

impl Function {
    /// Returns the energy of the options `first` and `second` of a function on
    /// two variables.
    fn pair_energy(&self, first: usize, second: usize) -> f64 {
        let distance = first.abs_diff(second) as f64;
        match self.form {
            FunctionForm::Explicit => self.values[first + self.shape[0] * second],
            FunctionForm::AbsoluteDifference => self.values[0] * distance,
            FunctionForm::TruncatedAbsoluteDifference => self.values[1] * distance.min(self.values[0]),
            FunctionForm::SquaredDifference => self.values[0] * (distance * distance),
            FunctionForm::TruncatedSquaredDifference => self.values[1] * (distance * distance).min(self.values[0]),
            FunctionForm::Potts => self.values[usize::from(first != second)],
        }
    }

    /// Converts an energy of this function to a cost at the scale `digits`.
    fn cost<C: FileCost>(&self, energy: f64, digits: u32) -> Result<C, ReadErrorKind> {
        if energy.is_finite() {
            return C::from_float(energy, &energy.to_string(), digits);
        }
        let token = energy.to_string();
        // A product of finite parameters can leave the range of `f64`, which is
        // not the file forbidding the options.
        if self.form != FunctionForm::Explicit && self.values.iter().all(|value| value.is_finite()) {
            return Err(ReadErrorKind::CostOutOfRange { token });
        }
        if energy == f64::INFINITY {
            return Ok(C::INFINITY);
        }
        Err(ReadErrorKind::InvalidCost { token })
    }
}

/// The costs of a model as they add up into an instance.
struct ModelCosts<'a, C> {
    model: &'a Model,
    digits: u32,
    builder: InstanceBuilder<C>,
    sums: CostSums<C>,
    /// The matrix of each function that an earlier edge has used.
    matrices: Vec<Option<MatrixId>>,
    /// The edges to add once the nodes exist, which needs every unary factor.
    edges: Vec<(NodeId, NodeId, MatrixId)>,
}

impl<'a, C: FileCost> ModelCosts<'a, C> {
    fn new(model: &'a Model, builder: InstanceBuilder<C>, digits: u32) -> Result<Self, ReadErrorKind> {
        Ok(Self {
            model,
            digits,
            builder,
            sums: CostSums::new(&model.domains)?,
            matrices: vec![None; model.functions.len()],
            edges: Vec::new(),
        })
    }

    fn into_instance(mut self) -> Result<Instance<C>, ReadErrorKind> {
        for factor in &self.model.factors {
            match *factor.scope {
                [] => {
                    let costs = self.table_costs(factor.function)?;
                    self.sums.add_constant(costs[0].clone())?;
                }
                [node] => {
                    let costs = self.table_costs(factor.function)?;
                    self.sums.add_unary(node, &costs)?;
                }
                [first, second] => {
                    let matrix = self.matrix(factor.function)?;
                    self.edges.push((NodeId::new(first), NodeId::new(second), matrix));
                }
                _ => unreachable!("parse_factors refuses every larger scope"),
            }
        }
        for costs in self.sums.into_vectors()? {
            self.builder.add_node(costs).map_err(ReadErrorKind::Build)?;
        }
        for (first, second, matrix) in self.edges {
            self.builder
                .add_edge(first, second, matrix)
                .map_err(ReadErrorKind::Build)?;
        }
        self.builder.build().map_err(ReadErrorKind::Build)
    }

    /// Returns the costs of a function on at most one variable, which only
    /// explicit functions can be.
    fn table_costs(&self, index: usize) -> Result<Vec<C>, ReadErrorKind> {
        let function = &self.model.functions[index];
        (function.values.iter())
            .map(|&energy| function.cost(energy, self.digits))
            .collect()
    }

    /// Returns the matrix of a function on two variables, whose rows are the
    /// options of the first.
    fn matrix(&mut self, index: usize) -> Result<MatrixId, ReadErrorKind> {
        if let Some(matrix) = self.matrices[index] {
            return Ok(matrix);
        }
        let function = &self.model.functions[index];
        // The shape is that of two domains, which `CostSums` has bounded.
        let (rows, cols) = (function.shape[0], function.shape[1]);
        if function.form != FunctionForm::Explicit {
            check_declared(rows * cols)?;
        }
        let mut costs = Vec::with_capacity(rows * cols);
        for row in 0..rows {
            for col in 0..cols {
                costs.push(function.cost(function.pair_energy(row, col), self.digits)?);
            }
        }
        let matrix = (self.builder)
            .add_matrix(rows, cols, costs)
            .map_err(ReadErrorKind::Build)?;
        self.matrices[index] = Some(matrix);
        Ok(matrix)
    }
}

impl Model {
    fn parse(arrays: &Arrays) -> Result<Self, ReadErrorKind> {
        let header = Header::parse(&arrays.header)?;
        let domains = parse_domains(&arrays.states, header.variables)?;
        let (functions, types) = parse_functions(&arrays.functions, &header.function_types)?;
        let factors = parse_factors(&arrays.factors, header.factors, &domains, &functions, &types)?;
        check_declared_total(&domains, &functions)?;
        Ok(Self {
            domains,
            functions,
            factors,
        })
    }
}

/// Refuses a model whose domains and closed forms declare more than
/// [`MAX_TOTAL_DECLARED_COSTS`], before any of them takes memory.
fn check_declared_total(domains: &[usize], functions: &[Function]) -> Result<(), ReadErrorKind> {
    let tables = (functions.iter())
        .filter(|function| function.form != FunctionForm::Explicit)
        .map(|function| function.shape[0].saturating_mul(function.shape[1]));
    let total = (domains.iter().copied()).chain(tables).fold(0, usize::saturating_add);
    if total > MAX_TOTAL_DECLARED_COSTS {
        return Err(layout(format!(
            "the domains and closed forms declare more than {MAX_TOTAL_DECLARED_COSTS} costs together"
        )));
    }
    Ok(())
}

struct Header {
    variables: usize,
    factors: usize,
    function_types: Vec<FunctionType>,
}

/// A function type that a file declares, and how many functions it has.
struct FunctionType {
    id: u64,
    count: usize,
}

impl Header {
    /// Parses the header dataset. Its last number names the type of the values,
    /// which their dataset repeats, and the oldest files leave it out.
    fn parse(header: &[u64]) -> Result<Self, ReadErrorKind> {
        let mut numbers = Numbers::new("header", header);
        let version = [numbers.next()?, numbers.next()?];
        if version != VERSION {
            let [major, minor] = version;
            return Err(layout(format!("OpenGM format version {major}.{minor} is not 2.0")));
        }
        let (variables, factors, type_count) = (numbers.next_index()?, numbers.next_index()?, numbers.next()?);
        let mut function_types = Vec::new();
        let mut ids = BTreeSet::new();
        for _ in 0..type_count {
            let (id, count) = (numbers.next()?, numbers.next_index()?);
            if !ids.insert(id) {
                return Err(layout(format!("the header lists the function type {id} twice")));
            }
            function_types.push(FunctionType { id, count });
        }
        if numbers.rest.len() > 1 {
            return Err(layout("the header has numbers after its function types"));
        }
        Ok(Self {
            variables,
            factors,
            function_types,
        })
    }
}

fn parse_domains(states: &[u64], variables: usize) -> Result<Vec<usize>, ReadErrorKind> {
    let domains = Numbers::new("numbers-of-states", states).take_indices(states.len())?;
    if domains.len() != variables {
        return Err(layout(format!(
            "the header counts {variables} variables but 'numbers-of-states' has {}",
            domains.len()
        )));
    }
    Ok(domains)
}

/// The functions of one type, as a range of all functions.
struct TypeRange {
    first: usize,
    count: usize,
}

/// Returns the functions of all types, and where each type's functions are.
fn parse_functions(
    stored: &[FunctionArrays],
    function_types: &[FunctionType],
) -> Result<(Vec<Function>, Vec<TypeRange>), ReadErrorKind> {
    let mut functions = Vec::new();
    let mut types = Vec::new();
    for &FunctionType { id, count } in function_types {
        types.push(TypeRange {
            first: functions.len(),
            count,
        });
        // OpenGM lists the types its writer was compiled for, used or not.
        if count == 0 {
            continue;
        }
        let form = FunctionForm::from_id(id)?;
        let arrays = (stored.iter())
            .find(|arrays| arrays.id == id)
            .ok_or_else(|| layout(format!("the file has no group 'function-id-{id}'")))?;
        let mut indices = Numbers::new("indices", &arrays.indices);
        let mut values = Numbers::new("values", &arrays.values);
        for _ in 0..count {
            let arity = match form {
                FunctionForm::Explicit => indices.next_index()?,
                _ => 2,
            };
            let shape = indices.take_indices(arity)?;
            let value_count = form.value_count(&shape).ok_or_else(|| values.too_short())?;
            functions.push(Function {
                form,
                shape,
                values: values.take(value_count)?.to_vec(),
            });
        }
        if !indices.rest.is_empty() || !values.rest.is_empty() {
            return Err(layout(format!(
                "the group 'function-id-{id}' has more than its {count} functions"
            )));
        }
    }
    Ok((functions, types))
}

fn parse_factors(
    stored: &[u64],
    count: usize,
    domains: &[usize],
    functions: &[Function],
    types: &[TypeRange],
) -> Result<Vec<Factor>, ReadErrorKind> {
    let mut numbers = Numbers::new("factors", stored);
    let mut factors = Vec::new();
    for index in 0..count {
        let (function_index, type_index, arity) = (numbers.next_index()?, numbers.next_index()?, numbers.next_index()?);
        if arity > 2 {
            return Err(ReadErrorKind::NonPairwise { arity });
        }
        let scope = numbers.take_indices(arity)?;
        let function = (types.get(type_index))
            .filter(|of_type| function_index < of_type.count)
            .map(|of_type| of_type.first + function_index)
            .ok_or_else(|| {
                layout(format!(
                    "factor {index} uses function {function_index} of type {type_index}, which the file does not have"
                ))
            })?;
        let shape = (scope.iter())
            .map(|&variable| domains.get(variable).copied())
            .collect::<Option<Vec<usize>>>()
            .ok_or_else(|| layout(format!("factor {index} has a variable that the file does not have")))?;
        if functions[function].shape != shape {
            return Err(layout(format!(
                "factor {index} has variables of the sizes {shape:?} but its function has {:?}",
                functions[function].shape
            )));
        }
        factors.push(Factor { function, scope });
    }
    if !numbers.rest.is_empty() {
        return Err(layout(format!(
            "'factors' has more than the {count} factors of the header"
        )));
    }
    Ok(factors)
}

/// Takes numbers from the front of a dataset, which may end too early.
struct Numbers<'a, T> {
    dataset: &'static str,
    rest: &'a [T],
}

impl<'a, T: Copy> Numbers<'a, T> {
    fn new(dataset: &'static str, numbers: &'a [T]) -> Self {
        Self { dataset, rest: numbers }
    }

    fn next(&mut self) -> Result<T, ReadErrorKind> {
        self.take(1).map(|taken| taken[0])
    }

    fn take(&mut self, count: usize) -> Result<&'a [T], ReadErrorKind> {
        let (taken, rest) = self.rest.split_at_checked(count).ok_or_else(|| self.too_short())?;
        self.rest = rest;
        Ok(taken)
    }

    fn too_short(&self) -> ReadErrorKind {
        layout(format!("the dataset '{}' ends too early", self.dataset))
    }
}

impl Numbers<'_, u64> {
    fn next_index(&mut self) -> Result<usize, ReadErrorKind> {
        self.next().and_then(|number| self.index(number))
    }

    fn take_indices(&mut self, count: usize) -> Result<Vec<usize>, ReadErrorKind> {
        let numbers = self.take(count)?;
        numbers.iter().map(|&number| self.index(number)).collect()
    }

    fn index(&self, number: u64) -> Result<usize, ReadErrorKind> {
        usize::try_from(number).map_err(|_| layout(format!("the dataset '{}' holds {number}", self.dataset)))
    }
}

fn layout(message: impl Into<String>) -> ReadErrorKind {
    ReadErrorKind::Layout {
        message: message.into(),
    }
}

#[cfg(test)]
mod tests;
