//! Parsing: turns the tokens of a file into its variables and cost functions.
//! Costs stay tokens, because the whole file decides their exact scale.

use std::collections::{HashMap, HashSet};

use crate::BuildError;
use crate::formats::bound::filled;
use crate::formats::{ReadError, ReadErrorKind};

/// The most variables a function can have in the model.
const MAX_ARITY: usize = 2;

/// A token of the file and the line it is on, counted from one.
#[derive(Debug, Clone, Copy)]
pub(super) struct Token<'a> {
    pub(super) text: &'a str,
    pub(super) line: usize,
}

impl Token<'_> {
    fn is_open(self) -> bool {
        matches!(self.text, "{" | "[")
    }

    fn is_close(self) -> bool {
        matches!(self.text, "}" | "]")
    }

    fn is_bracket(self) -> bool {
        self.is_open() || self.is_close()
    }

    /// Returns whether this token is a number rather than a name, which the
    /// format tells from its first byte.
    fn is_number(self) -> bool {
        self.text
            .starts_with(|first: char| first.is_ascii_digit() || "-+.".contains(first))
    }

    fn error(self, kind: ReadErrorKind) -> ReadError {
        ReadError {
            line: Some(self.line),
            kind,
        }
    }

    fn layout_error(self, message: String) -> ReadError {
        self.error(ReadErrorKind::Layout { message })
    }
}

/// A file's bound, without its comparator, its variables and its functions.
pub(super) struct File<'a> {
    pub(super) bound: Token<'a>,
    pub(super) variables: Vec<Variable<'a>>,
    pub(super) functions: Vec<Function<'a>>,
    function_names: FunctionNames<'a>,
}

/// The names of a file's functions. Files repeat names freely, and only a name
/// that a shared table uses must be unique.
#[derive(Default)]
struct FunctionNames<'a> {
    indices: HashMap<&'a str, usize>,
    repeated: HashSet<&'a str>,
}

pub(super) struct Variable<'a> {
    pub(super) name: Option<&'a str>,
    pub(super) size: usize,
    pub(super) values: Option<Vec<&'a str>>,
    value_indices: HashMap<&'a str, usize>,
}

pub(super) struct Function<'a> {
    pub(super) scope: Vec<usize>,
    pub(super) line: usize,
    costs: Costs<'a>,
}

enum Costs<'a> {
    /// The function's row-major table.
    Table(Vec<Token<'a>>),
    /// The name of the function whose table this one shares.
    Shared(Token<'a>),
}

impl<'a> File<'a> {
    /// Returns the row-major table of `function`, which may be another function's.
    pub(super) fn table<'f>(&'f self, function: &'f Function<'a>) -> Result<&'f [Token<'a>], ReadError> {
        let name = match &function.costs {
            Costs::Table(table) => return Ok(table),
            Costs::Shared(name) => *name,
        };
        if self.function_names.repeated.contains(name.text) {
            return Err(name.error(ReadErrorKind::DuplicateMatrix { name: name.text.into() }));
        }
        let unknown = ReadErrorKind::UnknownMatrix { name: name.text.into() };
        let owner = self
            .function_names
            .indices
            .get(name.text)
            .ok_or_else(|| name.error(unknown))?;
        let owner = &self.functions[*owner];
        let Costs::Table(table) = &owner.costs else {
            return Err(name.layout_error(format!("the function '{}' has no table of its own", name.text)));
        };
        if self.sizes(&function.scope) != self.sizes(&owner.scope) {
            return Err(name.layout_error(format!("the table of '{}' does not fit this scope", name.text)));
        }
        Ok(table)
    }

    fn sizes(&self, scope: &[usize]) -> Vec<usize> {
        scope.iter().map(|&variable| self.variables[variable].size).collect()
    }
}

/// Parses `tokens`, the whole of a file.
pub(super) fn parse<'a>(tokens: &[Token<'a>]) -> Result<File<'a>, ReadError> {
    let mut parser = Parser { tokens, position: 0 };
    parser.open()?;
    parser.skip_tag("problem");
    let bound = parser.problem()?;
    parser.skip_tag("variables");
    let (variables, variable_indices) = parser.variables()?;
    parser.skip_tag("functions");
    let (functions, function_names) = parser.functions(&variables, &variable_indices)?;
    // toulbar2 stops after the functions, and some of its files end there.
    if parser.peek().is_some() {
        parser.close()?;
    }
    if let Some(&token) = parser.peek() {
        return Err(token.layout_error(format!("expected the end of the file but found '{}'", token.text)));
    }
    Ok(File {
        bound,
        variables,
        functions,
        function_names,
    })
}

struct Parser<'t, 'a> {
    tokens: &'t [Token<'a>],
    position: usize,
}

impl<'a> Parser<'_, 'a> {
    fn peek(&self) -> Option<&Token<'a>> {
        self.tokens.get(self.position)
    }

    fn next(&mut self) -> Result<Token<'a>, ReadError> {
        let Some(&token) = self.peek() else {
            return Err(ReadError {
                line: self.tokens.last().map(|token| token.line),
                kind: ReadErrorKind::Layout {
                    message: "the file ends too early".into(),
                },
            });
        };
        self.position += 1;
        Ok(token)
    }

    fn open(&mut self) -> Result<Token<'a>, ReadError> {
        let token = self.next()?;
        if !token.is_open() {
            return Err(token.layout_error(format!("expected an opening bracket but found '{}'", token.text)));
        }
        Ok(token)
    }

    fn close(&mut self) -> Result<(), ReadError> {
        let token = self.next()?;
        if !token.is_close() {
            return Err(token.layout_error(format!("expected a closing bracket but found '{}'", token.text)));
        }
        Ok(())
    }

    /// Moves past the next token if it is `tag`, and returns whether it was.
    fn skip_tag(&mut self, tag: &str) -> bool {
        let is_tag = self.peek().is_some_and(|token| token.text == tag);
        self.position += usize::from(is_tag);
        is_tag
    }

    /// Returns whether the list that is being read has ended, and if so moves
    /// past its closing bracket.
    fn at_close(&mut self) -> Result<bool, ReadError> {
        let is_close = self.peek().is_some_and(|token| token.is_close());
        if is_close {
            self.close()?;
        } else if self.peek().is_none() {
            self.next()?;
        }
        Ok(is_close)
    }

    /// Reads the tokens up to the closing bracket of a list without nested lists.
    fn flat_list(&mut self) -> Result<Vec<Token<'a>>, ReadError> {
        let mut items = Vec::new();
        while !self.at_close()? {
            let token = self.next()?;
            if token.is_bracket() {
                return Err(token.layout_error("a list here cannot hold another list".into()));
            }
            items.push(token);
        }
        Ok(items)
    }

    /// Reads a problem object and returns its bound, which is its last token.
    /// The other tokens are a name that nothing uses, and optional tags.
    fn problem(&mut self) -> Result<Token<'a>, ReadError> {
        let open = self.open()?;
        let fields = self.flat_list()?;
        let Some(bound) = fields.last() else {
            return Err(open.layout_error("the problem has no bound".into()));
        };
        match bound.text.split_at_checked(1) {
            Some(("<", text)) => Ok(Token { text, ..*bound }),
            Some((">", _)) => Err(bound.error(ReadErrorKind::Maximisation)),
            _ => Err(bound.layout_error(format!("the bound '{}' has no comparator", bound.text))),
        }
    }

    /// Reads the variables and returns them with the indices of their names.
    fn variables(&mut self) -> Result<(Vec<Variable<'a>>, HashMap<&'a str, usize>), ReadError> {
        self.open()?;
        let mut variables = Vec::new();
        let mut indices = HashMap::new();
        while !self.at_close()? {
            let first = self.next()?;
            let variable = self.variable(first)?;
            if let Some(name) = variable.name
                && indices.insert(name, variables.len()).is_some()
            {
                return Err(first.layout_error(format!("the variable '{name}' is defined twice")));
            }
            variables.push(variable);
        }
        Ok((variables, indices))
    }

    /// Reads a variable from its `first` token, which is a name if the variable
    /// has one. Its domain is a list of value names or a size.
    fn variable(&mut self, first: Token<'a>) -> Result<Variable<'a>, ReadError> {
        let has_name = !first.is_bracket() && !first.is_number();
        let domain = if has_name { self.next()? } else { first };
        let name = has_name.then_some(first.text);
        if domain.is_open() {
            return self.named_values(name, domain);
        }
        Ok(Variable {
            name,
            size: domain_size(domain)?,
            values: None,
            value_indices: HashMap::new(),
        })
    }

    /// Reads the rest of a domain that gives its values by name.
    fn named_values(&mut self, name: Option<&'a str>, open: Token<'a>) -> Result<Variable<'a>, ReadError> {
        let tokens = self.flat_list()?;
        if tokens.is_empty() {
            return Err(open.error(ReadErrorKind::Build(BuildError::EmptyDomain)));
        }
        let mut value_indices = HashMap::new();
        for (index, token) in tokens.iter().enumerate() {
            if token.is_number() {
                return Err(token.error(ReadErrorKind::InvalidLabel {
                    token: token.text.into(),
                }));
            }
            if value_indices.insert(token.text, index).is_some() {
                return Err(token.layout_error(format!("the value '{}' is defined twice", token.text)));
            }
        }
        Ok(Variable {
            name,
            size: tokens.len(),
            values: Some(tokens.iter().map(|token| token.text).collect()),
            value_indices,
        })
    }

    /// Reads the functions and returns them with their names.
    fn functions(
        &mut self,
        variables: &[Variable<'a>],
        variable_indices: &HashMap<&'a str, usize>,
    ) -> Result<(Vec<Function<'a>>, FunctionNames<'a>), ReadError> {
        self.open()?;
        let mut functions = Vec::new();
        let mut names = FunctionNames::default();
        while !self.at_close()? {
            let first = self.next()?;
            if !first.is_open() {
                self.open()?;
                if names.indices.insert(first.text, functions.len()).is_some() {
                    names.repeated.insert(first.text);
                }
            }
            functions.push(self.function(variables, variable_indices)?);
        }
        Ok((functions, names))
    }

    /// Reads a function, after its opening bracket.
    fn function(
        &mut self,
        variables: &[Variable<'a>],
        variable_indices: &HashMap<&'a str, usize>,
    ) -> Result<Function<'a>, ReadError> {
        self.skip_tag("scope");
        let open = self.open()?;
        let scope_tokens = self.flat_list()?;
        if scope_tokens.len() > MAX_ARITY {
            return Err(open.error(ReadErrorKind::NonPairwise {
                arity: scope_tokens.len(),
            }));
        }
        let scope = scope_tokens
            .iter()
            .map(|&token| variable_index(token, variables, variable_indices))
            .collect::<Result<Vec<_>, _>>()?;

        let has_default_tag = self.skip_tag("defaultcost");
        let has_default = has_default_tag || self.peek().is_some_and(|token| token.is_number());
        let default_cost = has_default.then(|| self.next()).transpose()?;
        if self.skip_tag("type") {
            let keyword = self.next()?;
            return Err(keyword.error(ReadErrorKind::IntensionalFunction {
                keyword: keyword.text.into(),
            }));
        }
        self.skip_tag("costs");
        let costs = self.costs(&scope, variables, default_cost)?;
        self.close()?;
        Ok(Function {
            scope,
            line: open.line,
            costs,
        })
    }

    /// Reads the costs of a function: a table, or the name of another function.
    /// A file without tags gives a global function as its type and a list.
    fn costs(
        &mut self,
        scope: &[usize],
        variables: &[Variable<'a>],
        default_cost: Option<Token<'a>>,
    ) -> Result<Costs<'a>, ReadError> {
        let first = self.next()?;
        if first.is_open() {
            let tokens = self.flat_list()?;
            let table = match default_cost {
                Some(default_cost) => sparse_table(scope, variables, default_cost, &tokens),
                None => dense_table(scope, variables, first, tokens),
            };
            return table.map(Costs::Table);
        }
        if self.peek().is_some_and(|token| token.is_open()) {
            return Err(first.error(ReadErrorKind::IntensionalFunction {
                keyword: first.text.into(),
            }));
        }
        if default_cost.is_some() {
            return Err(first.layout_error("a function that shares a table has no default cost".into()));
        }
        Ok(Costs::Shared(first))
    }
}

/// Returns the size of a domain given as the number `token`.
fn domain_size(token: Token) -> Result<usize, ReadError> {
    match token.text.parse::<i64>() {
        Ok(0) => Err(token.error(ReadErrorKind::Build(BuildError::EmptyDomain))),
        Ok(size) if size < 0 => Err(token.layout_error("interval variables are not supported".into())),
        Ok(size) => Ok(size as usize),
        Err(_) => Err(token.layout_error(format!("'{}' is not a domain", token.text))),
    }
}

/// Returns the variable that `token` names, by name or by index.
fn variable_index(token: Token, variables: &[Variable], indices: &HashMap<&str, usize>) -> Result<usize, ReadError> {
    if !token.is_number() {
        let index = indices.get(token.text).copied();
        return index.ok_or_else(|| token.layout_error(format!("there is no variable '{}'", token.text)));
    }
    let id: u64 = token
        .text
        .parse()
        .map_err(|_| token.layout_error(format!("'{}' is not a variable index", token.text)))?;
    match usize::try_from(id) {
        Ok(index) if index < variables.len() => Ok(index),
        _ => Err(token.error(ReadErrorKind::UnknownNode { id })),
    }
}

/// Returns the number of cells of a table on `scope`.
fn cell_count(scope: &[usize], variables: &[Variable], token: Token) -> Result<usize, ReadError> {
    let mut sizes = scope.iter().map(|&variable| variables[variable].size);
    sizes
        .try_fold(1_usize, usize::checked_mul)
        .ok_or_else(|| token.layout_error("this table has too many costs".into()))
}

fn dense_table<'a>(
    scope: &[usize],
    variables: &[Variable],
    open: Token<'a>,
    tokens: Vec<Token<'a>>,
) -> Result<Vec<Token<'a>>, ReadError> {
    let cells = cell_count(scope, variables, open)?;
    if tokens.len() != cells {
        return Err(open.layout_error(format!("this table needs {cells} costs but has {}", tokens.len())));
    }
    Ok(tokens)
}

/// Returns the table of a function whose `tuples` hold values followed by a cost.
fn sparse_table<'a>(
    scope: &[usize],
    variables: &[Variable],
    default_cost: Token<'a>,
    tuples: &[Token<'a>],
) -> Result<Vec<Token<'a>>, ReadError> {
    let cells = cell_count(scope, variables, default_cost)?;
    let mut table = filled(cells, default_cost).map_err(|kind| default_cost.error(kind))?;
    for tuple in tuples.chunks(scope.len() + 1) {
        let Some((&cost, values)) = tuple.split_last().filter(|_| tuple.len() == scope.len() + 1) else {
            return Err(tuple[0].layout_error("the last tuple of this table has no cost".into()));
        };
        let mut cell = 0;
        for (&variable, &value) in scope.iter().zip(values) {
            cell = cell * variables[variable].size + variables[variable].value_index(value)?;
        }
        table[cell] = cost;
    }
    Ok(table)
}

impl Variable<'_> {
    /// Returns the position in this domain of the value that `token` names, by
    /// name or by index.
    fn value_index(&self, token: Token) -> Result<usize, ReadError> {
        if !token.is_number() {
            let index = self.value_indices.get(token.text).copied();
            return index.ok_or_else(|| token.layout_error(format!("there is no value '{}'", token.text)));
        }
        match token.text.parse() {
            Ok(index) if index < self.size => Ok(index),
            _ => Err(token.layout_error(format!(
                "the value {} is outside a domain of size {}",
                token.text, self.size
            ))),
        }
    }
}
