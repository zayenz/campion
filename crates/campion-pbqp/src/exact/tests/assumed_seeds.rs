//! The seeds of the upper bound under assumptions: RN and the local search
//! that starts from it run on the options that the assumptions leave, claim
//! nothing about them that brute force denies, and leave the results of every
//! configuration that seeds with RN exact.

use super::portfolios::threads;
use super::*;
use crate::generators::{Uniform, uniform};
use crate::local_search::{self, Method};
use crate::search::restricted_graph;

/// Instances of every generator, and uniform ones dense enough that the
/// reductions often leave nodes for RN steps, so that local search runs too.
fn seedable() -> impl Strategy<Value = Instance<i64>> {
    let dense = (4..=6_usize, 2..=3_usize, 0..=15_u32, any::<u64>()).prop_map(
        |(nodes, max_options, forbidden_percent, seed)| {
            let parameters = Uniform {
                nodes,
                max_options,
                edge_percent: 100,
                forbidden_percent,
                max_magnitude: 5,
            };
            uniform(&parameters, seed, |cost| cost).unwrap()
        },
    );
    prop_oneof![instances(|draw| draw), dense]
}

/// What a solve assumes beside its random assumptions.
#[derive(Debug, Clone)]
enum Conflict {
    None,
    /// One option of a node both assigned and removed.
    AssignedAndRemoved(Index, Index),
    /// Every option of a node removed.
    EveryOptionRemoved(Index),
}

#[derive(Debug, Clone)]
struct DrawnAssumptions {
    random: Vec<(Index, Index, bool)>,
    conflict: Conflict,
}

impl DrawnAssumptions {
    fn on(&self, instance: &Instance<i64>) -> Vec<Decision> {
        let mut assumptions: Vec<Decision> = self.random.iter().map(|&draw| assumption(instance, draw)).collect();
        match self.conflict {
            Conflict::None => {}
            Conflict::AssignedAndRemoved(node, option) => {
                assumptions.extend([true, false].map(|assign| assumption(instance, (node, option, assign))));
            }
            Conflict::EveryOptionRemoved(node) => {
                let node = NodeId::new(node.index(instance.node_count()));
                assumptions.extend((0..instance.domain_size(node)).map(|option| Decision::Remove { node, option }));
            }
        }
        assumptions
    }
}

/// Up to four random assumptions, one draw in six with a conflict as well.
fn assumptions() -> impl Strategy<Value = DrawnAssumptions> {
    let conflict = prop_oneof![
        10 => Just(Conflict::None),
        1 => any::<(Index, Index)>().prop_map(|(node, option)| Conflict::AssignedAndRemoved(node, option)),
        1 => any::<Index>().prop_map(Conflict::EveryOptionRemoved),
    ];
    (prop::collection::vec(any::<(Index, Index, bool)>(), 0..=4), conflict)
        .prop_map(|(random, conflict)| DrawnAssumptions { random, conflict })
}

/// Returns the least cost, in the caller's scale, of an assignment of
/// `instance` that satisfies `assumptions`, if a finite one does.
fn assumed_optimum(instance: &Instance<i64>, assumptions: &[Decision]) -> Option<i64> {
    let allowed: Vec<Assignment> = finite_assignments(instance)
        .into_iter()
        .map(|priced| priced.assignment)
        .filter(|assignment| satisfies(assignment, assumptions))
        .collect();
    best_accepted_cost(instance, &allowed)
}

/// Every named configuration that seeds with RN, and
/// `pbqp.dfs_bab_wdeg_edac` under the other RN configurations and with tabu
/// search as its local search.
fn seeded_configs() -> Vec<Config> {
    let variants = [
        "pbqp.dfs_bab_wdeg_edac(seed=pbqp.rn_early_llvm)",
        "pbqp.dfs_bab_wdeg_edac(seed=pbqp.rn_early_ratio)",
        "pbqp.dfs_bab_wdeg_edac(seed=late:max_degree)",
        "pbqp.dfs_bab_wdeg_edac(seed=none,ls=descent:100)",
        "pbqp.dfs_bab_wdeg_edac(ls=tabu:100)",
    ];
    let named = Config::NAMED.iter().map(|&(config, _)| config);
    named
        .filter(|config| config.seed.is_some())
        .chain(variants.map(|text| text.parse().unwrap()))
        .collect()
}

/// The solutions that a seed offered.
#[derive(Default)]
struct Offered(Vec<(i64, Assignment)>);

impl Observer<i64> for Offered {
    fn on_solution(&mut self, cost: i64, assignment: &[usize]) -> ControlFlow<()> {
        self.0.push((cost, assignment.to_vec()));
        ControlFlow::Continue(())
    }
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn seeded_solves_under_assumptions_match_brute_force(instance in seedable(), drawn in assumptions()) {
        let assumptions = drawn.on(&instance);
        let expected = assumed_optimum(&instance, &assumptions);
        for thread_count in [1, 3] {
            let inputs = Inputs {
                assumptions: assumptions.clone(),
                threads: threads(thread_count),
                ..Inputs::default()
            };
            let solves = seeded_configs()
                .into_iter()
                .map(|config| (config.to_string(), solve(&instance, config, &inputs)))
                .chain([("portfolio".to_owned(), solve_portfolio(&instance, &Portfolio::default(), &inputs))]);
            for (id, solved) in solves {
                let outcome = solved.unwrap().report.outcome;
                prop_assert_eq!(proven_optimum(&instance, &outcome), expected, "{} on {}", id, thread_count);
                if let Some(solution) = outcome.solution() {
                    prop_assert!(satisfies(solution.assignment(), &assumptions), "{}", id);
                }
            }
        }
    }

    /// Checks what RN and local search report themselves, which the search
    /// would hide: it drops a solution that breaks an assumption, and reads
    /// neither RN's bound nor its proof.
    #[test]
    fn seeds_keep_to_the_assumptions_and_claim_only_what_holds_under_them(
        instance in seedable(),
        drawn in assumptions(),
    ) {
        let assumptions = drawn.on(&instance);
        let optimum = assumed_optimum(&instance, &assumptions);
        let inputs = Inputs::default();
        let control = Control::new(Limits::default(), inputs.cancel_signal());
        for rn in seeded_configs().into_iter().filter_map(|config| config.seed) {
            let run = heuristic::run(&instance, &assumptions, rn);
            if let Ok(assignment) = &run.assignment {
                prop_assert!(satisfies(assignment, &assumptions), "{:?}", rn);
            }
            match run.outcome(&instance) {
                Outcome::Optimal { solution, .. } => {
                    prop_assert_eq!(Some(solution.cost()), optimum, "{:?}", rn);
                    continue;
                }
                Outcome::Infeasible => {
                    prop_assert_eq!(None, optimum, "{:?}", rn);
                    continue;
                }
                partial @ (Outcome::Feasible { .. } | Outcome::Unknown { .. }) => {
                    check_partial_claims(&instance, &partial, optimum)?;
                }
            }
            let graph = restricted_graph(&instance, &assumptions).unwrap();
            for method in [Method::Descent, Method::Tabu] {
                let mut offered = Offered::default();
                let start = run.assignment.clone().ok();
                let moves = NonZeroU64::new(100).unwrap();
                local_search::improve(&graph, start, method, moves, &control, &mut offered);
                for (cost, assignment) in offered.0 {
                    prop_assert!(satisfies(&assignment, &assumptions), "{:?}", method);
                    prop_assert!(optimum.is_some_and(|optimum| optimum <= cost), "{:?}", method);
                }
            }
        }
    }
}

/// Forbids an option of RN's solution. The seed under that assumption used to
/// be the same solution, which the solve dropped. Now RN finds another one,
/// descent improves on it, and the search starts with descent's cost as its
/// cutoff.
#[test]
fn forbidding_an_option_of_rns_solution_leaves_the_search_a_seed() {
    let parameters = Uniform {
        nodes: 30,
        max_options: 4,
        edge_percent: 30,
        forbidden_percent: 2,
        max_magnitude: 100,
    };
    let config = Config::DFS_BAB_WDEG_EDAC_LS;
    let rn = config.seed.unwrap();
    // The first instance on which descent improves on RN under the assumption.
    let (instance, assumption, seeded, first_cutoff) = (0..)
        .find_map(|draw| {
            let instance = uniform(&parameters, draw, |cost| cost).unwrap();
            let unrestricted = heuristic::solve(&instance, rn).outcome;
            let node = (0..instance.node_count())
                .map(NodeId::new)
                .find(|&node| instance.domain_size(node) > 1)?;
            let option = unrestricted.solution()?.assignment()[node.index()];
            let assumption = Decision::Remove { node, option };
            let inputs = Inputs {
                assumptions: vec![assumption],
                limits: Limits {
                    nodes: Some(1),
                    ..Limits::default()
                },
                ..Inputs::default()
            };
            let (_, events) = solve_recorded(&instance, config, Stop::AtFixpoint, &inputs);
            let first_path = events.iter().position(|event| cutoff(event).is_some())?;
            let seeded = solutions(&events[..first_path]);
            (seeded.len() > 1).then_some((instance, assumption, seeded, cutoff(&events[first_path])))
        })
        .unwrap();

    let restricted_rn = heuristic::run(&instance, &[assumption], rn).outcome(&instance);
    assert_eq!(
        seeded.first().map(|seed| seed.0),
        Some(restricted_rn.solution().unwrap().cost())
    );
    assert!(
        seeded
            .iter()
            .all(|(_, assignment)| satisfies(assignment, &[assumption]))
    );
    let last_cost = seeded.last().unwrap().0;
    assert_eq!(first_cutoff, Some(last_cost - instance.offset()));
}
