//! Reads back the OPB model that `proof::write_opb` writes and checks, by unit
//! propagation from each assignment's `x` literals, that the model accepts
//! exactly the finite-cost assignments, at their cost, the objective's
//! constant included.
//!
//! Unit propagation is sound, so a conflict proves that an assignment has no
//! satisfying extension. Once every `x` is fixed, the marginal constraints
//! force every `y`, so a finite-cost assignment must propagate to a complete,
//! satisfying literal assignment, the unique extension. VeriPB's `soli` relies
//! on that same propagation.

use std::collections::{BTreeSet, HashMap};

use campion_core::SolutionChecker;
use campion_pbqp::proof::{EncodeError, write_opb};
use campion_pbqp::{Assignment, Instance, NodeId};
use campion_testkit::property_config;
use proptest::prelude::*;

const FORBIDDEN: i64 = i64::MAX;

/// A term of the objective or a constraint: a coefficient times a literal.
#[derive(Debug)]
struct Term {
    coefficient: i64,
    variable: String,
    negated: bool,
}

/// A constraint `Σ terms >= degree`.
#[derive(Debug)]
struct Constraint {
    terms: Vec<Term>,
    degree: i64,
}

/// The parts of an OPB file that `write_opb` writes.
#[derive(Debug, Default)]
struct Model {
    declared_variables: usize,
    declared_constraints: usize,
    objective: Vec<Term>,
    constant: i64,
    constraints: Vec<Constraint>,
}

impl Model {
    fn parse(text: &str) -> Self {
        let mut model = Self::default();
        for line in text.lines() {
            let tokens: Vec<&str> = line.split_whitespace().collect();
            match tokens.as_slice() {
                ["*", "#variable=", variables, "#constraint=", constraints] => {
                    model.declared_variables = variables.parse().unwrap();
                    model.declared_constraints = constraints.parse().unwrap();
                }
                ["*", ..] => {}
                ["min:", terms @ .., ";"] => {
                    // An odd token count ends in the constant.
                    let (terms, constant) = terms.split_at(terms.len() / 2 * 2);
                    model.objective = parse_terms(terms);
                    model.constant = constant.first().map_or(0, |constant| constant.parse().unwrap());
                }
                [terms @ .., ">=", degree, ";"] => model.constraints.push(Constraint {
                    terms: parse_terms(terms),
                    degree: degree.parse().unwrap(),
                }),
                _ => panic!("unexpected line {line:?}"),
            }
        }
        model
    }

    /// Returns every variable that the objective or a constraint mentions.
    fn variables(&self) -> BTreeSet<&str> {
        let constraint_terms = self.constraints.iter().flat_map(|constraint| &constraint.terms);
        self.objective
            .iter()
            .chain(constraint_terms)
            .map(|term| term.variable.as_str())
            .collect()
    }

    fn objective_value(&self, values: &HashMap<String, bool>) -> i64 {
        self.constant
            + self
                .objective
                .iter()
                .map(|term| term.value(values).unwrap())
                .sum::<i64>()
    }
}

fn parse_terms(tokens: &[&str]) -> Vec<Term> {
    assert!(tokens.len().is_multiple_of(2), "{tokens:?}");
    tokens
        .chunks(2)
        .map(|pair| {
            let (variable, negated) = match pair[1].strip_prefix('~') {
                Some(variable) => (variable, true),
                None => (pair[1], false),
            };
            Term {
                coefficient: pair[0].parse().unwrap(),
                variable: variable.to_owned(),
                negated,
            }
        })
        .collect()
}

impl Term {
    /// Returns the term's contribution, or `None` while its variable is free.
    fn value(&self, values: &HashMap<String, bool>) -> Option<i64> {
        let literal = values.get(&self.variable)? ^ self.negated;
        Some(if literal { self.coefficient } else { 0 })
    }

    /// Returns the largest contribution the term can still make.
    fn best(&self) -> i64 {
        self.coefficient.max(0)
    }

    /// Returns the variable's value that makes the term's best contribution.
    fn best_variable_value(&self) -> bool {
        (self.coefficient > 0) ^ self.negated
    }
}

/// Unit propagation found a constraint that cannot hold.
#[derive(Debug)]
struct Conflict;

/// Extends `values` by unit propagation to a fixpoint.
fn propagate(model: &Model, mut values: HashMap<String, bool>) -> Result<HashMap<String, bool>, Conflict> {
    let mut changed = true;
    while changed {
        changed = false;
        for constraint in &model.constraints {
            let largest_sum: i64 = constraint
                .terms
                .iter()
                .map(|term| term.value(&values).unwrap_or(term.best()))
                .sum();
            if largest_sum < constraint.degree {
                return Err(Conflict);
            }
            for term in &constraint.terms {
                let free = !values.contains_key(&term.variable);
                if free && largest_sum - term.best() + term.coefficient.min(0) < constraint.degree {
                    values.insert(term.variable.clone(), term.best_variable_value());
                    changed = true;
                }
            }
        }
    }
    Ok(values)
}

fn is_satisfied(constraint: &Constraint, values: &HashMap<String, bool>) -> bool {
    let sum: i64 = constraint.terms.iter().map(|term| term.value(values).unwrap()).sum();
    sum >= constraint.degree
}

/// Returns the `x` literals of an assignment: each node's chosen option true
/// and its other options false.
fn node_literals(instance: &Instance<i64>, assignment: &Assignment) -> HashMap<String, bool> {
    let mut values = HashMap::new();
    for (index, &chosen) in assignment.iter().enumerate() {
        for option in 0..instance.domain_size(NodeId::new(index)) {
            values.insert(format!("x{index}_{option}"), option == chosen);
        }
    }
    values
}

fn all_assignments(instance: &Instance<i64>) -> Vec<Assignment> {
    let mut assignments = vec![vec![]];
    for index in 0..instance.node_count() {
        let options = 0..instance.domain_size(NodeId::new(index));
        assignments = assignments
            .iter()
            .flat_map(|prefix: &Assignment| options.clone().map(|option| [prefix.as_slice(), &[option]].concat()))
            .collect();
    }
    assignments
}

fn encode(instance: &Instance<i64>) -> Model {
    let mut opb = Vec::new();
    write_opb(instance, &mut opb).unwrap();
    Model::parse(&String::from_utf8(opb).unwrap())
}

fn cost() -> impl Strategy<Value = i64> {
    prop_oneof![1 => Just(FORBIDDEN), 4 => -3..=3_i64]
}

/// An edge to build, with its matrix in row-major order for `first` × `second`.
#[derive(Debug, Clone)]
struct EdgeDraw {
    first: usize,
    second: usize,
    costs: Vec<i64>,
}

/// Draws the costs of a matrix of `entries` entries: general, all zeros, or
/// pure, with one common cost and each entry forbidden with probability ¼.
fn matrix_costs(entries: usize) -> impl Strategy<Value = Vec<i64>> {
    let pure =
        (-3..=3_i64, prop::collection::vec(prop::bool::weighted(0.25), entries)).prop_map(|(common, forbidden)| {
            let cost = |is_forbidden| if is_forbidden { FORBIDDEN } else { common };
            forbidden.into_iter().map(cost).collect()
        });
    prop_oneof![prop::collection::vec(cost(), entries), Just(vec![0; entries]), pure]
}

/// Draws an edge between two different nodes, in either orientation, so that
/// parallel edges occur, which the model sums.
fn edge(domains: Vec<usize>) -> impl Strategy<Value = EdgeDraw> {
    let nodes = domains.len();
    (0..nodes, 0..nodes - 1).prop_flat_map(move |(first, other)| {
        let second = if other >= first { other + 1 } else { other };
        matrix_costs(domains[first] * domains[second]).prop_map(move |costs| EdgeDraw { first, second, costs })
    })
}

/// Instances of up to 4 nodes with up to 3 options and up to 6 edges, with
/// forbidden options and pairs, parallel edges, all-zero edges and pure
/// edges, whose sum may be a clause pair with a nonzero common cost.
fn instances() -> impl Strategy<Value = Instance<i64>> {
    prop::collection::vec(1..=3_usize, 0..=4)
        .prop_flat_map(|domains| {
            let node_costs: Vec<_> = domains
                .iter()
                .map(|&options| prop::collection::vec(cost(), options))
                .collect();
            let edges = if domains.len() < 2 {
                Just(vec![]).boxed()
            } else {
                prop::collection::vec(edge(domains.clone()), 0..=6).boxed()
            };
            (Just(domains), node_costs, edges)
        })
        .prop_map(|(domains, node_costs, edges)| {
            let mut builder = Instance::builder();
            let nodes: Vec<NodeId> = node_costs
                .into_iter()
                .map(|costs| builder.add_node(costs).unwrap())
                .collect();
            for edge in edges {
                let matrix = builder
                    .add_matrix(domains[edge.first], domains[edge.second], edge.costs)
                    .unwrap();
                builder.add_edge(nodes[edge.first], nodes[edge.second], matrix).unwrap();
            }
            builder.build().unwrap()
        })
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_model_accepts_exactly_the_finite_cost_assignments_at_their_cost(instance in instances()) {
        let model = encode(&instance);
        let variables = model.variables();
        prop_assert_eq!(model.declared_variables, variables.len());
        prop_assert_eq!(model.declared_constraints, model.constraints.len());

        for assignment in all_assignments(&instance) {
            let propagated = propagate(&model, node_literals(&instance, &assignment));
            match (instance.recompute_cost(&assignment), propagated) {
                (Ok(cost), Ok(values)) => {
                    prop_assert!(variables.iter().all(|&variable| values.contains_key(variable)), "{:?}", assignment);
                    prop_assert!(model.constraints.iter().all(|constraint| is_satisfied(constraint, &values)));
                    prop_assert_eq!(model.objective_value(&values), cost, "{:?}", assignment);
                }
                (Ok(_), Err(Conflict)) => prop_assert!(false, "{:?} has a finite cost but conflicts", assignment),
                (Err(violation), Ok(_)) => prop_assert!(false, "{:?} is not a solution ({}) but propagates", assignment, violation),
                (Err(_), Err(Conflict)) => {}
            }
        }
    }
}

#[test]
fn refuses_f64() {
    let mut builder = Instance::<f64>::builder();
    builder.add_node(vec![0.5, 1.0]).unwrap();
    let instance = builder.build().unwrap();
    let mut opb = Vec::new();

    let result = write_opb(&instance, &mut opb);

    assert!(matches!(result, Err(EncodeError::InexactCosts)), "{result:?}");
    assert!(opb.is_empty());
}

#[test]
fn writes_i128_costs_beyond_i64_exactly() {
    const BEYOND: i128 = 10_000_000_000_000_000_000;
    let mut builder = Instance::<i128>::builder();
    let first = builder.add_node(vec![0, BEYOND]).unwrap();
    let second = builder.add_node(vec![-BEYOND, 0]).unwrap();
    let matrix = builder.add_matrix(2, 2, vec![BEYOND; 4]).unwrap();
    builder.add_edge(first, second, matrix).unwrap();
    let mut opb = Vec::new();

    write_opb(&builder.build().unwrap(), &mut opb).unwrap();

    assert_eq!(
        String::from_utf8(opb).unwrap(),
        "* #variable= 4 #constraint= 4\n\
         min: 10000000000000000000 x0_1 -10000000000000000000 x1_0 10000000000000000000 ;\n\
         1 x0_0 1 x0_1 >= 1 ;\n\
         -1 x0_0 -1 x0_1 >= -1 ;\n\
         1 x1_0 1 x1_1 >= 1 ;\n\
         -1 x1_0 -1 x1_1 >= -1 ;\n"
    );
}

fn edge_variables(model: &Model) -> Vec<&str> {
    model
        .variables()
        .into_iter()
        .filter(|name| name.starts_with('y'))
        .collect()
}

#[test]
fn sums_parallel_edges_into_one_pair() {
    let mut builder = Instance::builder();
    let first = builder.add_node(vec![0, 1]).unwrap();
    let second = builder.add_node(vec![2, 0]).unwrap();
    let costs = builder.add_matrix(2, 2, vec![1, 0, FORBIDDEN, 2]).unwrap();
    let zeros = builder.add_matrix(2, 2, vec![0; 4]).unwrap();
    builder.add_edge(first, second, costs).unwrap();
    builder.add_edge(second, first, costs).unwrap();
    builder.add_edge(first, second, zeros).unwrap();
    let instance = builder.build().unwrap();

    let model = encode(&instance);

    // Edge 1 stores the transpose of edge 0's matrix, so the sum forbids both
    // (1, 0) and (0, 1), and the pair is named after edge 0.
    assert_eq!(edge_variables(&model), ["y0_0_0", "y0_1_1"]);
    assert_eq!(model.constraints.len(), 2 * 2 + 2 * (2 + 2));
}

#[test]
fn sums_parallel_edges_into_a_clause_pair() {
    let mut builder = Instance::builder();
    let first = builder.add_node(vec![0, 1]).unwrap();
    let second = builder.add_node(vec![2, 0]).unwrap();
    let costs = builder.add_matrix(2, 2, vec![1, -1, -1, 1]).unwrap();
    let opposite = builder.add_matrix(2, 2, vec![-1, 1, 1, -1]).unwrap();
    builder.add_edge(first, second, costs).unwrap();
    builder.add_edge(first, second, opposite).unwrap();
    let instance = builder.build().unwrap();

    let model = encode(&instance);

    // The sum is all zeros, so the pair forbids nothing and costs nothing.
    assert!(edge_variables(&model).is_empty());
    assert_eq!(model.constraints.len(), 2 * 2);
    assert_eq!(model.constant, 0);
}

/// Returns the OPB model of two nodes with costs `[0, 1]` and `[2, 0]`,
/// joined by one edge with `costs`.
fn two_node_opb(costs: Vec<i64>) -> String {
    let mut builder = Instance::builder();
    let first = builder.add_node(vec![0, 1]).unwrap();
    let second = builder.add_node(vec![2, 0]).unwrap();
    let matrix = builder.add_matrix(2, 2, costs).unwrap();
    builder.add_edge(first, second, matrix).unwrap();
    let mut opb = Vec::new();
    write_opb(&builder.build().unwrap(), &mut opb).unwrap();
    String::from_utf8(opb).unwrap()
}

#[test]
fn encodes_a_pure_pair_as_clauses_with_its_cost_in_the_constant() {
    assert_eq!(
        two_node_opb(vec![3, FORBIDDEN, FORBIDDEN, 3]),
        "* #variable= 4 #constraint= 6\n\
         min: 1 x0_1 2 x1_0 3 ;\n\
         1 x0_0 1 x0_1 >= 1 ;\n\
         -1 x0_0 -1 x0_1 >= -1 ;\n\
         1 x1_0 1 x1_1 >= 1 ;\n\
         -1 x1_0 -1 x1_1 >= -1 ;\n\
         1 ~x0_0 1 ~x1_1 >= 1 ;\n\
         1 ~x0_1 1 ~x1_0 >= 1 ;\n"
    );
}

#[test]
fn encodes_an_all_zero_pair_as_nothing() {
    assert_eq!(
        two_node_opb(vec![0; 4]),
        "* #variable= 4 #constraint= 4\n\
         min: 1 x0_1 2 x1_0 ;\n\
         1 x0_0 1 x0_1 >= 1 ;\n\
         -1 x0_0 -1 x0_1 >= -1 ;\n\
         1 x1_0 1 x1_1 >= 1 ;\n\
         -1 x1_0 -1 x1_1 >= -1 ;\n"
    );
}
