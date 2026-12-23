//! Register-interference instances on which the LAP clique slot
//! ([`Config::lap`](campion_pbqp::exact::Config::lap)) bounds what soft
//! consistency does not, for the proofs of its steps.

use campion_pbqp::{Assignment, Instance, NodeId};

const FORBIDDEN: i64 = i64::MAX;

/// Nodes with `unary` costs, option 0 a spill and then one option per
/// register of `registers`, and an edge per pair of `edges` that forbids
/// equal registers and costs `spills` when both nodes spill.
fn interference(unary: &[Vec<i64>], registers: &[Vec<usize>], edges: &[(usize, usize)], spills: i64) -> Instance<i64> {
    let mut builder = Instance::builder();
    let nodes: Vec<NodeId> = unary
        .iter()
        .map(|costs| builder.add_node(costs.clone()).unwrap())
        .collect();
    for &(first, second) in edges {
        let (rows, cols) = (&registers[first], &registers[second]);
        let mut costs = Vec::new();
        for row in 0..=rows.len() {
            for col in 0..=cols.len() {
                let cost = match (row, col) {
                    (0, 0) => spills,
                    (0, _) | (_, 0) => 0,
                    _ if rows[row - 1] == cols[col - 1] => FORBIDDEN,
                    _ => 0,
                };
                costs.push(cost);
            }
        }
        let matrix = builder.add_matrix(rows.len() + 1, cols.len() + 1, costs).unwrap();
        builder.add_edge(nodes[first], nodes[second], matrix).unwrap();
    }
    builder.build().unwrap()
}

/// Every pair of `nodes`.
fn clique(nodes: &[usize]) -> Vec<(usize, usize)> {
    let pairs = nodes.iter().enumerate();
    pairs
        .flat_map(|(index, &first)| nodes[index + 1..].iter().map(move |&second| (first, second)))
        .collect()
}

/// K_{k+1} with k registers of cost 0 and a spill of cost 3 at every node:
/// one node must spill, which no soft consistency sees.
pub fn pigeonhole(registers: usize) -> Instance<i64> {
    let nodes = registers + 1;
    let mut unary = vec![0; registers + 1];
    unary[0] = 3;
    let all: Vec<usize> = (0..nodes).collect();
    interference(
        &vec![unary; nodes],
        &vec![(0..registers).collect(); nodes],
        &clique(&all),
        0,
    )
}

/// Two K4s on three registers that share nodes 2 and 3, so that candidate
/// cliques overlap on that pair, and each K4 must spill a node.
pub fn overlapping_k4() -> Instance<i64> {
    let mut edges = clique(&[0, 1, 2, 3]);
    edges.extend(clique(&[2, 3, 4, 5]).into_iter().filter(|&pair| pair != (2, 3)));
    interference(&vec![vec![3, 0, 0, 0]; 6], &vec![vec![0, 1, 2]; 6], &edges, 0)
}

/// [`pigeonhole`]`(2)` where node 0 also has a register that no other node
/// has, at cost 1: two options outside every resource, so the clique's spill
/// entry for node 0 is 1 and its spill costs 2 more.
pub fn private_spill() -> Instance<i64> {
    let unary = [vec![3, 0, 0, 1], vec![3, 0, 0], vec![3, 0, 0]];
    let registers = [vec![0, 1, 9], vec![0, 1], vec![0, 1]];
    interference(&unary, &registers, &clique(&[0, 1, 2]), 0)
}

/// [`pigeonhole`]`(2)` with a cost of 1 when two nodes spill, so that the
/// encoding writes each pair with `y` literals rather than clauses.
pub fn tuple_pair() -> Instance<i64> {
    let unary = vec![vec![3, 0, 0]; 3];
    interference(&unary, &vec![vec![0, 1]; 3], &clique(&[0, 1, 2]), 1)
}

/// K4 on two registers, where every register costs 0, node 0's spill 1
/// and the other spills 2, with the warm start that spills nodes 1 and 2,
/// at cost 4. The clique's LAP spills two nodes, so its value is 3, above
/// the least residuals' 0. Under the top of 4, holding node 0 in a register
/// leaves one register for three nodes, two spills that cost 4, so the
/// slot's forced-pair costs remove node 0's registers at the root, which
/// node consistency does not. The optimum spills node 0 and one other, at
/// cost 3.
pub fn forced_pair() -> (Instance<i64>, Assignment) {
    let unary = [vec![1, 0, 0], vec![2, 0, 0], vec![2, 0, 0], vec![2, 0, 0]];
    let instance = interference(&unary, &vec![vec![0, 1]; 4], &clique(&[0, 1, 2, 3]), 0);
    (instance, vec![1, 0, 0, 2])
}
