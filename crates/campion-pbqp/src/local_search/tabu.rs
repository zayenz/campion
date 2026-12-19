//! Tabu search on gain vectors, by the rules of the
//! [module documentation](super).

use std::ops::ControlFlow;

use campion_random::SplitMix64;

use super::state::{GainCost, Score, State};
use super::{Budget, Ended, Ending, Incumbent};
use crate::exact::{ExactCost, Observer};
use crate::model::{Assignment, NodeId};
use crate::working::WorkingGraph;

/// The random part of a tenure is drawn below this.
const TENURE_DRAWS: u64 = 10;

/// A tenure grows by this many tenths of an iteration per paying node,
/// TabuCol's 0.6.
const TENURE_TENTHS_PER_PAYING_NODE: usize = 6;

/// The state of one tabu search.
pub(super) struct Tabu<'g, 'o, C: ExactCost, O: ?Sized> {
    graph: &'g WorkingGraph<'g, C>,
    state: State<'g, C>,
    /// The score of the best assignment.
    best_score: Score<C::Sum>,
    incumbent: Incumbent<C>,
    /// For each node, the first iteration at which it may move again. The
    /// iterations are counted by the budget's moves, so the iteration of a
    /// scan is the number of moves before it.
    released: Box<[u64]>,
    random: SplitMix64,
    budget: Budget<'g>,
    observer: &'o mut O,
}

/// A move of one node to another option, and the score it gives.
#[derive(Clone, Copy)]
struct Move<S> {
    node: NodeId,
    option: usize,
    score: Score<S>,
}

/// The move a scan chose, if there was a move to choose, and the number of
/// paying nodes it saw.
struct Scan<S> {
    chosen: Option<Move<S>>,
    paying_nodes: usize,
}

impl<'g, 'o, C: ExactCost, O: Observer<C> + ?Sized> Tabu<'g, 'o, C, O> {
    pub(super) fn new(
        graph: &'g WorkingGraph<'g, C>,
        initial: Assignment,
        random: SplitMix64,
        budget: Budget<'g>,
        observer: &'o mut O,
    ) -> Self {
        let state = State::new(graph, initial);
        let released = vec![0; graph.node_count()].into_boxed_slice();
        Self {
            graph,
            best_score: state.score(),
            state,
            incumbent: Incumbent::new(),
            released,
            random,
            budget,
            observer,
        }
    }

    /// Runs the search and returns its outcome, its moves and why it
    /// stopped.
    pub(super) fn run(mut self) -> Ended<C> {
        let ending = self.search();
        Ended::new(self.incumbent, ending, &self.budget)
    }

    /// Offers the start, then makes one move per iteration until the search
    /// ends, considering the assignment at each turn.
    fn search(&mut self) -> Ending {
        if let ControlFlow::Break(ending) = self.offer_current() {
            return ending;
        }
        loop {
            let scan = self.scan();
            let Some(chosen) = scan.chosen else {
                return self.stop();
            };
            // A move that does not lower the score makes this iteration a turn.
            let lowers_score = chosen.score < self.state.score();
            if !lowers_score {
                if let ControlFlow::Break(ending) = self.consider_current() {
                    return ending;
                }
                if !self.budget.is_bounded() {
                    return Ending::Stopped;
                }
            }
            if self.make_move(chosen, scan.paying_nodes).is_break() {
                return self.stop();
            }
        }
    }

    /// Chooses the move of this iteration: the allowed move of least
    /// resulting score or, if no move is allowed, the move of least resulting
    /// score.
    fn scan(&mut self) -> Scan<C::Sum> {
        let iteration = self.budget.moves;
        // The best score is that of the lowest assignment up to the last
        // turn, and the path has only gone down since the move after it, so
        // the lowest score reached is the lower of the two.
        let lowest = if self.state.score() < self.best_score {
            self.state.score()
        } else {
            self.best_score
        };
        let released = &self.released;
        let is_allowed =
            |candidate: &Move<C::Sum>| released[candidate.node.index()] <= iteration || candidate.score < lowest;
        let scan = least_move(&self.state, &mut self.random, is_allowed);
        if scan.chosen.is_some() {
            return scan;
        }
        least_move(&self.state, &mut self.random, |_| true)
    }

    /// Makes `chosen` as one counted move, unless the budget is spent, and
    /// keeps the node from moving again for a tenure drawn with
    /// `paying_nodes`.
    fn make_move(&mut self, chosen: Move<C::Sum>, paying_nodes: usize) -> ControlFlow<()> {
        self.budget.spend()?;
        let tenure = self.random.below(TENURE_DRAWS) + (TENURE_TENTHS_PER_PAYING_NODE * paying_nodes / 10) as u64;
        self.released[chosen.node.index()] = self.budget.moves + tenure;
        self.state.move_to(chosen.node, chosen.option);
        ControlFlow::Continue(())
    }

    /// Makes the current assignment the best one and offers it if its score
    /// is lower. One whose score may tie the best one can still become the
    /// incumbent (see [`Incumbent::keep_smaller_tie`]).
    fn consider_current(&mut self) -> ControlFlow<Ending> {
        if self.state.score() < self.best_score {
            self.best_score = self.state.score();
            return self.offer_current();
        }
        if self.best_score.is_finite() && self.state.score().may_tie::<C>(&self.best_score) {
            self.incumbent.keep_smaller_tie(self.graph, self.state.assignment());
        }
        ControlFlow::Continue(())
    }

    /// Offers the current assignment to the incumbent if it has a finite
    /// score.
    fn offer_current(&mut self) -> ControlFlow<Ending> {
        if !self.state.score().is_finite() {
            return ControlFlow::Continue(());
        }
        self.incumbent.offer(self.graph, self.state.assignment(), self.observer)
    }

    /// Considers the current assignment a last time and ends the search.
    fn stop(&mut self) -> Ending {
        match self.consider_current() {
            ControlFlow::Break(ending) => ending,
            ControlFlow::Continue(()) => Ending::Stopped,
        }
    }
}

/// Returns the move of least resulting score that `is_allowed` lets through,
/// among the moves of paying nodes to another option, with ties drawn
/// uniformly from `random`.
fn least_move<C: GainCost>(
    state: &State<'_, C>,
    random: &mut SplitMix64,
    is_allowed: impl Fn(&Move<C::Sum>) -> bool,
) -> Scan<C::Sum> {
    let mut chosen: Option<Move<C::Sum>> = None;
    let mut ties = 0;
    let mut paying_nodes = 0;
    for node in (0..state.assignment().len()).map(NodeId::new) {
        let current = state.assignment()[node.index()];
        let gains = state.gains(node);
        if gains[current].is_zero::<C>() {
            continue;
        }
        paying_nodes += 1;
        for option in (0..gains.len()).filter(|&option| option != current) {
            let candidate = Move {
                node,
                option,
                score: state.score_after(node, option),
            };
            if !is_allowed(&candidate) {
                continue;
            }
            match chosen {
                Some(least) if least.score < candidate.score => {}
                Some(least) if least.score == candidate.score => {
                    // Reservoir sampling keeps each of the tied moves with
                    // equal probability.
                    ties += 1;
                    if random.below(ties) == 0 {
                        chosen = Some(candidate);
                    }
                }
                _ => {
                    chosen = Some(candidate);
                    ties = 1;
                }
            }
        }
    }
    Scan { chosen, paying_nodes }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use campion_core::{Limits, Status, StopReason};

    use super::*;
    use crate::Instance;
    use crate::exact::Unobserved;

    #[test]
    fn tabu_search_leaves_a_local_minimum() {
        // Both nodes choosing 0 costs 1, differing costs 5 and both choosing
        // 1 costs nothing, so no single move improves on [0, 0].
        let mut builder = Instance::<i64>::builder();
        let first = builder.add_node(vec![0, 0]).unwrap();
        let second = builder.add_node(vec![0, 0]).unwrap();
        let matrix = builder.add_matrix(2, 2, vec![1, 5, 5, 0]).unwrap();
        builder.add_edge(first, second, matrix).unwrap();
        let instance = builder.build().unwrap();
        let graph = WorkingGraph::new(&instance);
        let budget = Budget {
            limits: Limits {
                nodes: Some(10),
                ..Limits::default()
            },
            stop: None,
            stopped_by: None,
            start: Instant::now(),
            moves: 0,
            pops: 0,
        };

        let ended = Tabu::new(&graph, vec![0, 0], SplitMix64::new(0), budget, &mut Unobserved).run();
        assert_eq!(ended.outcome.status(), Status::Optimal);
        assert_eq!(ended.outcome.solution().unwrap().assignment(), &vec![1, 1]);
        assert_eq!(ended.moves, 2);
        assert_eq!(ended.stop, StopReason::Completed);
    }
}
