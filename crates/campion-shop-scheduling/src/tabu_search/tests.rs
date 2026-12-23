//! Hand-worked traces of the private search: its N5 moves, its tabu list and
//! aspiration, and a move that closes a cycle.

use super::*;
use crate::model::{Shop, Visit};

fn visit(machine: usize, processing_time: i64) -> Visit {
    Visit {
        machine: MachineId::new(machine),
        processing_time,
    }
}

fn ids(operations: &[usize]) -> Vec<OperationId> {
    operations.iter().copied().map(OperationId::new).collect()
}

fn swap(first: usize, second: usize) -> Swap {
    Swap {
        first: OperationId::new(first),
        second: OperationId::new(second),
    }
}

fn job_shop(machines: usize, jobs: &[&[Visit]]) -> Instance {
    let mut builder = Instance::builder(Shop::Job, machines);
    for job in jobs {
        builder.add_job(job).unwrap();
    }
    builder.build().unwrap()
}

fn evaluated(instance: &Instance, machine_orders: &[&[usize]]) -> DisjunctiveGraph {
    let orders: Vec<Vec<OperationId>> = machine_orders.iter().map(|order| ids(order)).collect();
    let mut graph = DisjunctiveGraph::new();
    graph.evaluate(instance, &orders).unwrap();
    graph
}

fn n5_moves(graph: &DisjunctiveGraph) -> Vec<Swap> {
    let mut moves = Vec::new();
    collect_n5_moves(graph, &mut moves);
    moves
}

/// Every operation takes 2, and the critical path runs through all twelve
/// operations in id order, in blocks [0 1 2] [3 4] [5 6 7] [8] [9 10 11].
#[test]
fn n5_takes_only_the_swaps_at_block_ends() {
    let instance = job_shop(
        4,
        &[
            &[visit(0, 2)],
            &[visit(0, 2)],
            &[visit(0, 2), visit(1, 2)],
            &[visit(1, 2), visit(2, 2)],
            &[visit(2, 2)],
            &[visit(2, 2), visit(3, 2), visit(1, 2)],
            &[visit(1, 2)],
            &[visit(1, 2)],
        ],
    );
    let graph = evaluated(&instance, &[&[0, 1, 2], &[3, 4, 9, 10, 11], &[5, 6, 7], &[8]]);
    assert_eq!(graph.makespan(), 24);
    assert_eq!(graph.critical_path(), ids(&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]));

    // The first block gives its last pair, the last block its first, the
    // interior block of two one move, the one of three two moves, and the
    // single operation none.
    let moves = n5_moves(&graph);
    assert_eq!(moves, [swap(1, 2), swap(3, 4), swap(5, 6), swap(6, 7), swap(9, 10)]);

    let makespan_after = |swap: Swap| {
        let mut graph = graph.clone();
        graph.swap(swap.first, swap.second).unwrap();
        graph.makespan()
    };
    let makespans: Vec<i64> = moves.iter().map(|&swap| makespan_after(swap)).collect();
    assert_eq!(makespans, [22, 16, 22, 22, 22]);
    // The swaps that N5 leaves out at the path's two ends cannot shorten it.
    assert_eq!(makespan_after(swap(0, 1)), 24);
    assert_eq!(makespan_after(swap(10, 11)), 24);
}

#[test]
fn a_path_of_one_block_or_of_single_operations_has_no_moves() {
    // Makespan 4 meets the lower bound 4.
    let crossing = job_shop(2, &[&[visit(0, 2), visit(1, 2)], &[visit(1, 2), visit(0, 2)]]);
    let graph = evaluated(&crossing, &[&[0, 3], &[2, 1]]);
    assert_eq!(graph.critical_blocks().collect::<Vec<_>>(), [&ids(&[2, 1])[..]]);
    assert_eq!(n5_moves(&graph), []);

    // One job: the path is its route.
    let route = job_shop(2, &[&[visit(0, 3), visit(1, 2)]]);
    let graph = evaluated(&route, &[&[0], &[1]]);
    assert_eq!(graph.critical_blocks().len(), 2);
    assert_eq!(n5_moves(&graph), []);
}

/// One iteration of [`tabu_refusal_aspiration_and_the_oldest_entry`]: the
/// candidates with their makespans and tabu status, the move, the best
/// makespan and the tabu list after the move.
struct Step {
    candidates: &'static [(usize, usize, i64, bool)],
    chosen: (usize, usize),
    best: i64,
    tabu: &'static [(usize, usize)],
}

/// The search starts from Giffler-Thompson's schedule of makespan 30, with
/// lower bound 20, and runs with the default tenure of 8.
#[test]
fn tabu_refusal_aspiration_and_the_oldest_entry() {
    let instance = job_shop(
        3,
        &[
            &[visit(2, 6), visit(0, 6), visit(1, 4)],
            &[visit(2, 5), visit(0, 9), visit(1, 2)],
            &[visit(0, 5), visit(2, 1), visit(1, 1)],
        ],
    );
    let start = giffler_thompson::solve(&instance, Rule::default()).unwrap();
    assert_eq!(
        start.selection.machine_orders,
        [ids(&[6, 4, 1]), ids(&[8, 5, 2]), ids(&[0, 3, 7])]
    );
    assert_eq!((start.makespan, start.lower_bound), (30, 20));
    let mut search = Search::new(
        &instance,
        start.selection.machine_orders,
        start.lower_bound,
        Options::default(),
    );

    let steps = [
        // Both moves are free, and (0 3) is shorter.
        Step {
            candidates: &[(0, 3, 24, false), (4, 1, 27, false)],
            chosen: (0, 3),
            best: 24,
            tabu: &[(3, 0)],
        },
        // The only move, though longer.
        Step {
            candidates: &[(4, 1, 32, false)],
            chosen: (4, 1),
            best: 24,
            tabu: &[(3, 0), (1, 4)],
        },
        // (3 0) and (1 4) are shorter but tabu, and (1 4) only equals the
        // best, so the free (5 2) is made.
        Step {
            candidates: &[(3, 0, 27, true), (1, 4, 24, true), (5, 2, 28, false)],
            chosen: (5, 2),
            best: 24,
            tabu: &[(3, 0), (1, 4), (2, 5)],
        },
        // (3 0) is tabu but beats the best: aspiration.
        Step {
            candidates: &[(3, 0, 23, true), (1, 4, 26, true)],
            chosen: (3, 0),
            best: 23,
            tabu: &[(3, 0), (1, 4), (2, 5), (0, 3)],
        },
        // The only move is tabu and does not aspire: its entry is the oldest.
        Step {
            candidates: &[(1, 4, 32, true)],
            chosen: (1, 4),
            best: 23,
            tabu: &[(3, 0), (1, 4), (2, 5), (0, 3), (4, 1)],
        },
        // Every move is tabu, and (4 1) only equals the best. The entry of
        // (2 5) is older than those of (0 3) and (4 1).
        Step {
            candidates: &[(0, 3, 26, true), (4, 1, 23, true), (2, 5, 30, true)],
            chosen: (2, 5),
            best: 23,
            tabu: &[(3, 0), (1, 4), (2, 5), (0, 3), (4, 1), (5, 2)],
        },
    ];
    for (iteration, step) in steps.iter().enumerate() {
        let chosen = search.iterate();

        let candidates: Vec<Candidate> = step
            .candidates
            .iter()
            .map(|&(first, second, makespan, is_tabu)| Candidate {
                swap: swap(first, second),
                makespan,
                is_tabu,
            })
            .collect();
        assert_eq!(search.candidates, candidates, "iteration {}", iteration + 1);
        assert_eq!(
            chosen,
            Some(swap(step.chosen.0, step.chosen.1)),
            "iteration {}",
            iteration + 1
        );
        assert_eq!(search.best.makespan, step.best, "iteration {}", iteration + 1);
        let tabu: Vec<Swap> = step.tabu.iter().map(|&(first, second)| swap(first, second)).collect();
        assert_eq!(search.tabu.entries, tabu, "iteration {}", iteration + 1);
    }
    // The best schedule is the one of iteration 4.
    assert_eq!(
        search.best.selection.machine_orders,
        [ids(&[6, 1, 4]), ids(&[8, 2, 5]), ids(&[0, 3, 7])]
    );
}

#[test]
fn a_full_tabu_list_drops_its_oldest_entry_and_a_zero_tenure_forbids_nothing() {
    let mut list = TabuList::new(2);
    for entry in [swap(0, 1), swap(1, 2), swap(2, 3)] {
        list.forbid(entry);
    }
    assert_eq!(list.entries, [swap(1, 2), swap(2, 3)]);

    let mut list = TabuList::new(0);
    list.forbid(swap(0, 1));
    assert!(!list.contains(swap(0, 1)));
}

/// Operations 4 and 0 take no time. Swapping 3 and 1 on machine 1 would close
/// the cycle 1, 3, 4, 0, 1, so the only N5 move is no candidate, and the
/// search ends at once without reaching the optimum 3.
#[test]
fn a_neighbourhood_emptied_by_a_cycle_ends_the_search() {
    let instance = job_shop(
        3,
        &[&[visit(0, 0), visit(1, 2)], &[visit(2, 1), visit(1, 1), visit(0, 0)]],
    );
    let machine_orders = vec![ids(&[4, 0]), ids(&[3, 1]), ids(&[2])];
    let mut search = Search::new(&instance, machine_orders, 3, Options::default());
    assert_eq!(search.graph.makespan(), 4);
    assert_eq!(n5_moves(&search.graph), [swap(3, 1)]);

    let limits = Limits {
        time: None,
        nodes: Some(10),
    };
    assert_eq!(search.run(limits, Instant::now()), StopReason::Completed);
    assert_eq!(search.iterations, 0);
    assert_eq!(search.candidates, []);
    assert_eq!(search.best.makespan, 4);
}
