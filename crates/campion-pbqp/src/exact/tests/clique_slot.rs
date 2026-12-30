//! Tests of the LAP clique slot ([`Config::lap`]): the optimum, the root
//! bound and the certificate on every generator and on flat
//! register-allocation instances, the soundness of forced-pair removals, a
//! pigeonhole clique that EDAC cannot bound, overlapping cliques, an ∞
//! pattern that fits no resource, tampered certificates and the refusals.

use std::collections::BTreeSet;
use std::num::{NonZeroU32, NonZeroU64};
use std::ops::RangeInclusive;

use super::*;
use crate::certificate::Rejection;
use crate::exact::Strategy as Search;
use crate::search::{Decision, Outcome as Propagation, SearchState, Settings, SlotOutcome};
use crate::working::{Event, EventKind, Explanation, Recorded, Recorder, WorkerId};

const LAP: Config = Config::DFS_BAB_WDEG_EDAC_LAP;
const UNSEEDED_LAP: Config = Config { seed: None, ..LAP };
/// The slot unseeded with root VAC on costs scaled by 1000.
const VAC_LAP: Config = Config {
    vac: Some(Vac {
        scale: NonZeroU32::new(1000).expect("the scale is not zero"),
        depth: 0,
    }),
    ..UNSEEDED_LAP
};

/// The slot seeded and unseeded, in both branching modes, under Luby
/// restarts of unit 1, which restart after almost every failure, and with
/// root VAC on costs scaled by 1000.
const LAPS: [Config; 5] = [
    LAP,
    UNSEEDED_LAP,
    Config {
        branching: Branching::DWay,
        ..UNSEEDED_LAP
    },
    Config {
        strategy: Search::LubyDfs { unit: NonZeroU64::MIN },
        ..UNSEEDED_LAP
    },
    VAC_LAP,
];

/// A flat register-allocation instance: option 0
/// spills at a cost of 1 to 4, then the node's registers in ascending order,
/// each at its register's cost of 0 or 1 unless the node perturbs it, and an
/// edge forbidding equal registers between interfering nodes.
fn flat() -> impl Strategy<Value = Instance<i64>> {
    flat_sized(2..=7, 1..=4, 60)
}

/// [`flat`] instances with `nodes` nodes and `registers` registers, where
/// each pair of nodes interferes with probability `density` percent.
pub(super) fn flat_sized(
    nodes: RangeInclusive<usize>,
    registers: RangeInclusive<usize>,
    density: u32,
) -> impl Strategy<Value = Instance<i64>> {
    (nodes, registers)
        .prop_flat_map(|(nodes, registers)| {
            (
                Just(registers),
                proptest::collection::vec((1..=4_i64, 1..(1_u32 << registers), any::<bool>()), nodes),
                proptest::collection::vec(0..=1_i64, registers),
                proptest::collection::vec(0..100_u32, nodes * nodes),
            )
        })
        .prop_map(move |(registers, nodes, register_costs, edges)| {
            let available: Vec<Vec<usize>> = nodes
                .iter()
                .map(|&(spill, mask, _)| {
                    let mask = if spill > 1 { (1 << registers) - 1 } else { mask };
                    (0..registers).filter(|register| mask & (1 << register) != 0).collect()
                })
                .collect();
            let unary: Vec<Vec<i64>> = nodes
                .iter()
                .zip(&available)
                .map(|(&(spill, _, perturb), registers)| {
                    let mut costs = vec![spill];
                    costs.extend(registers.iter().map(|&register| register_costs[register]));
                    if perturb && costs.len() > 1 {
                        costs[1] += 1;
                    }
                    costs
                })
                .collect();
            let count = unary.len();
            let edges = (0..count)
                .flat_map(|first| (first + 1..count).map(move |second| (first, second)))
                .filter(|&(first, second)| edges[first * count + second] < density);
            interference(&unary, &available, edges)
        })
}

/// An instance with the unary costs `unary`, whose option 0 spills and
/// whose options from 1 take the registers that `registers` lists per node,
/// and an edge forbidding equal registers between each pair in `edges`.
pub(super) fn interference(
    unary: &[Vec<i64>],
    registers: &[Vec<usize>],
    edges: impl IntoIterator<Item = (usize, usize)>,
) -> Instance<i64> {
    let mut builder = Instance::builder();
    let nodes: Vec<NodeId> = unary
        .iter()
        .map(|costs| builder.add_node(costs.clone()).unwrap())
        .collect();
    for (first, second) in edges {
        let (rows, cols) = (&registers[first], &registers[second]);
        let costs: Vec<i64> = (0..=rows.len())
            .flat_map(|row| {
                (0..=cols.len()).map(move |col| {
                    let is_shared = row > 0 && col > 0 && rows[row - 1] == cols[col - 1];
                    if is_shared { INF } else { 0 }
                })
            })
            .collect();
        let matrix = builder.add_matrix(rows.len() + 1, cols.len() + 1, costs).unwrap();
        builder.add_edge(nodes[first], nodes[second], matrix).unwrap();
    }
    builder.build().unwrap()
}

/// K_{k+1} with k registers of cost 0 and a spill of cost 3 at every node:
/// one node must spill, which no soft consistency sees.
pub(super) fn pigeonhole(registers: usize) -> Instance<i64> {
    let nodes = registers + 1;
    let mut unary = vec![0; registers + 1];
    unary[0] = 3;
    let edges = (0..nodes).flat_map(|first| (first + 1..nodes).map(move |second| (first, second)));
    interference(&vec![unary; nodes], &vec![(0..registers).collect(); nodes], edges)
}

fn root_only() -> Inputs {
    Inputs {
        limits: Limits {
            nodes: Some(1),
            ..Limits::default()
        },
        ..Inputs::default()
    }
}

/// Returns the lower bound after the root alone, or the optimum if the root
/// proves it.
fn root_bound(instance: &Instance<i64>, config: Config) -> Option<i64> {
    match solve(instance, config, &root_only()).unwrap().report.outcome {
        Outcome::Optimal { solution, .. } => Some(solution.cost()),
        other => other.bound(),
    }
}

/// Checks that every slot configuration proves the brute-force optimum with
/// repeatable node counts, that its root claims nothing brute force
/// contradicts, and that its root certificate checks and bounds every
/// finite assignment within the options it covers.
fn check(instance: &Instance<i64>) -> Result<(), TestCaseError> {
    let expected = optimum(instance);
    let finite = finite_assignments(instance);
    for config in LAPS {
        let solved = solve_default(instance, config);
        prop_assert_eq!(
            proven_optimum(instance, &solved.report.outcome),
            expected,
            "{:?}",
            config
        );
        let again = solve_default(instance, config);
        prop_assert_eq!(again.report.statistics.nodes, solved.report.statistics.nodes);
        let root = solve(instance, config, &root_only()).unwrap().report.outcome;
        check_partial_claims(instance, &root, expected)?;

        let Some(certificate) = root_certificate(instance, &solved, config)? else {
            continue;
        };
        prop_assert_eq!(certificate.check(instance), Ok(()));
        // A seeded root prunes options under the seed's bound, so the
        // certificate covers only the options that stay live.
        let is_live = |assignment: &Assignment| {
            let mut options = assignment.iter().enumerate();
            options.all(|(node, &option)| certificate.domains[node].contains(option))
        };
        let covered = finite
            .iter()
            .filter(|priced| config.seed.is_none() || is_live(&priced.assignment));
        for priced in covered {
            prop_assert!(certificate.bound() + instance.offset() <= priced.cost);
        }
    }
    Ok(())
}

/// Searches down one path of `picks` with the slot under the normalised
/// optimum and one above it as the upper bound, and checks that every
/// option a forced-pair cost removes has no completion of the path below
/// the removal's top.
fn check_forced_prunes(instance: &Instance<i64>, picks: &[(Index, Index)]) -> Result<(), TestCaseError> {
    let Some(optimum) = optimum(instance) else {
        return Ok(());
    };
    let finite = finite_assignments(instance);
    let normalised = optimum - instance.offset();
    for upper_bound in [normalised, normalised + 1] {
        let settings = Settings::new(search_classes(UNSEEDED_LAP));
        let mut state = SearchState::with_observer(instance, settings, WorkerId(0), Recorder::default(), &[]);
        if state.propagate(upper_bound, Stop::AtFixpoint).unwrap() != Propagation::Stable {
            continue;
        }
        state.select_clique_slot().unwrap();
        let mut path: Vec<(NodeId, usize)> = Vec::new();
        let mut checked = state.graph().observer().0.len();
        for &(node_pick, option_pick) in picks {
            let outcome = state.evaluate_clique_slot(upper_bound, Stop::AtFixpoint).unwrap();
            for event in &state.graph().observer().0[checked..] {
                let Recorded::Kernel(Event {
                    kind:
                        EventKind::OptionRemoved {
                            node,
                            option,
                            explanation: Explanation::CliqueBound { top },
                            ..
                        },
                    ..
                }) = event
                else {
                    continue;
                };
                let completions = finite.iter().filter(|priced| {
                    priced.assignment[node.index()] == *option
                        && path
                            .iter()
                            .all(|&(fixed, chosen)| priced.assignment[fixed.index()] == chosen)
                });
                for priced in completions {
                    prop_assert!(
                        priced.cost - instance.offset() >= *top,
                        "option {} of node {} has a completion below {}: {:?}",
                        option,
                        node.index(),
                        top,
                        priced
                    );
                }
            }
            checked = state.graph().observer().0.len();
            if !matches!(outcome, SlotOutcome::Stable { .. }) {
                break;
            }
            let graph = state.graph();
            let open: Vec<NodeId> = (0..instance.node_count())
                .map(NodeId::new)
                .filter(|&node| !graph.is_eliminated(node) && graph.domain(node).count() > 1)
                .collect();
            if open.is_empty() {
                break;
            }
            let node = open[node_pick.index(open.len())];
            let options: Vec<usize> = graph.domain(node).iter().collect();
            let option = options[option_pick.index(options.len())];
            state.apply(Decision::Assign { node, option }).unwrap();
            path.push((node, option));
            if state.propagate(upper_bound, Stop::AtFixpoint).unwrap() != Propagation::Stable {
                break;
            }
        }
    }
    Ok(())
}

/// Returns the root state of a search with the propagators of `config` on
/// `instance` with no upper bound, after the slot's selection and first
/// evaluation.
fn slot_root(instance: &Instance<i64>, config: Config) -> SearchState<'_, i64> {
    let mut state = SearchState::new(instance, Settings::new(search_classes(config)), &[]);
    assert_eq!(state.propagate(INF, Stop::AtFixpoint), Ok(Propagation::Stable));
    state.select_clique_slot().unwrap();
    let outcome = state.evaluate_clique_slot(INF, Stop::AtFixpoint).unwrap();
    assert!(matches!(outcome, SlotOutcome::Stable { .. }), "{outcome:?}");
    state
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_slot_keeps_the_optimum_and_its_certificate_on_every_generator(instance in instances(|draw| draw)) {
        check(&instance)?;
    }

    #[test]
    fn the_slot_keeps_the_optimum_and_its_certificate_on_flat_instances(instance in flat()) {
        check(&instance)?;
    }

    #[test]
    fn the_slot_keeps_the_optimum_with_f64_costs(instance in instances(|draw| draw as f64)) {
        let expected = optimum(&instance);
        for config in &LAPS[..4] {
            let solved = solve_default(&instance, *config);
            prop_assert_eq!(proven_optimum(&instance, &solved.report.outcome), expected);
            prop_assert!(solved.root_bound().is_none());
        }
    }

    #[test]
    fn the_slot_keeps_the_optimum_with_f64_costs_that_round(
        instance in instances(|draw| if draw > 5 { draw as f64 * 1e6 + 0.1 } else { draw as f64 * 0.1 }),
    ) {
        let expected = optimum(&instance);
        for config in &LAPS[..4] {
            let solved = solve_default(&instance, *config);
            match (proven_optimum(&instance, &solved.report.outcome), expected) {
                (Some(cost), Some(optimum)) => {
                    // Two assignments differ by at least 0.1 or by rounding alone.
                    prop_assert!((cost - optimum).abs() < 0.05, "{} against {}", cost, optimum);
                }
                (cost, optimum) => prop_assert_eq!(cost, optimum),
            }
        }
    }

    #[test]
    fn forced_pair_removals_have_no_completion_below_the_top(
        instance in prop_oneof![flat(), instances(|draw| draw)],
        picks in proptest::collection::vec(any::<(Index, Index)>(), 1..=4),
    ) {
        check_forced_prunes(&instance, &picks)?;
    }
}

#[test]
fn the_slot_bounds_a_pigeonhole_clique_that_edac_cannot() {
    for registers in [2, 4, 8] {
        let instance = pigeonhole(registers);
        let edac = Config {
            seed: None,
            ..Config::DFS_BAB_WDEG_EDAC
        };
        assert_eq!(root_bound(&instance, edac), Some(0), "{registers} registers");
        assert_eq!(root_bound(&instance, UNSEEDED_LAP), Some(3), "{registers} registers");
        let solved = solve_default(&instance, UNSEEDED_LAP);
        let root = solved.root_bound().unwrap();
        assert_eq!(root.value, 3);
        let certificate = &root.witness;
        assert_eq!(certificate.check(&instance), Ok(()));
        assert_eq!(certificate.bound(), 3);
        assert_eq!(certificate.cliques.len(), 1);
    }
}

#[test]
fn a_tampered_clique_certificate_is_rejected() {
    let instance = pigeonhole(4);
    let solved = solve_default(&instance, UNSEEDED_LAP);
    let certificate = &solved.root_bound().unwrap().witness;
    assert_eq!(certificate.check(&instance), Ok(()));
    let tampered = |change: &dyn Fn(&mut Certificate)| {
        let mut tampered = certificate.clone();
        change(&mut tampered);
        tampered.check(&instance)
    };

    let raised = tampered(&|certificate| {
        certificate.cliques[0].node_potentials[0] += 1;
        certificate.bound += 1;
    });
    assert!(matches!(raised, Err(Rejection::CliqueDual { .. })), "{raised:?}");
    let doubled = tampered(&|certificate| {
        let clique = certificate.cliques[0].clone();
        let value: i64 = clique.node_potentials.iter().chain(&clique.resource_potentials).sum();
        certificate.bound += value;
        certificate.cliques.push(clique);
    });
    assert!(matches!(doubled, Err(Rejection::CliqueOverlap { .. })), "{doubled:?}");
    // Option 0 spills, so it is no ∞ pair with any register.
    let spilled = tampered(&|certificate| certificate.cliques[0].resources[0][1].1 = 0);
    assert_eq!(spilled, Err(Rejection::CliqueResource { clique: 0, resource: 0 }));
    let positive = tampered(&|certificate| {
        let potential = &mut certificate.cliques[0].resource_potentials[0];
        certificate.bound += 1 - *potential;
        *potential = 1;
    });
    assert_eq!(positive, Err(Rejection::CliqueResource { clique: 0, resource: 0 }));
    let overstated = tampered(&|certificate| certificate.bound += 1);
    assert_eq!(overstated, Err(Rejection::Bound));
    // A later entry out of range is refused before any pair reads it.
    let out_of_range = tampered(&|certificate| {
        let resource = &mut certificate.cliques[0].resources[0];
        let last = resource.len() - 1;
        resource[last].1 = usize::MAX;
    });
    assert_eq!(out_of_range, Err(Rejection::CliqueShape));
}

/// A clique of 100 nodes with costs near the workspace's range, whose
/// assignment potentials drift far from the costs: the root bound must stay
/// at most the cost of a known assignment.
#[test]
fn large_costs_keep_the_root_bound_below_a_known_assignment() {
    let nodes = 100;
    let large = 1_i64 << 51;
    let mut builder = Instance::<i64>::builder();
    let ids: Vec<NodeId> = (0..nodes)
        .map(|_| builder.add_node(vec![0, large, INF]).unwrap())
        .collect();
    // Option a of node i holds register a for nodes 0 and 1, and i − 1 + a
    // from node 2 on; equal registers conflict, and option 2 is dead.
    let register = |node: usize, option: usize| if node < 2 { option } else { node - 1 + option };
    for first in 0..nodes {
        for second in first + 1..nodes {
            let mut costs = vec![0; 9];
            for a in 0..2 {
                for b in 0..2 {
                    costs[a * 3 + b] = if register(first, a) == register(second, b) {
                        INF
                    } else {
                        i64::from(a == 1 && b == 1)
                    };
                }
            }
            costs[8] = INF;
            let matrix = builder.add_matrix(3, 3, costs).unwrap();
            builder.add_edge(ids[first], ids[second], matrix).unwrap();
        }
    }
    let instance = builder.build().unwrap();
    let assignment: Vec<usize> = (0..nodes).map(|node| usize::from(node != 0)).collect();
    let known = instance.total_cost(&assignment);
    assert!(!known.is_infinite());
    let config = Config {
        consistency: Consistency::AcStar,
        ..UNSEEDED_LAP
    };
    let bound = root_bound(&instance, config).unwrap();
    assert!(bound <= known, "root bound {bound} above the assignment's cost {known}");
}

/// Two copies of K4 on two registers that share nodes 2 and 3: the slot
/// sums only disjoint cliques, and stays at most the optimum.
#[test]
fn overlapping_cliques_are_summed_disjointly() {
    let unary = vec![vec![2, 0, 0]; 6];
    let registers = vec![vec![0, 1]; 6];
    let first = [0, 1, 2, 3];
    let second = [2, 3, 4, 5];
    let pairs =
        |nodes: [usize; 4]| (0..4).flat_map(move |index| (index + 1..4).map(move |other| (nodes[index], nodes[other])));
    let edges: BTreeSet<(usize, usize)> = pairs(first).chain(pairs(second)).collect();
    let instance = interference(&unary, &registers, edges);

    let state = slot_root(&instance, UNSEEDED_LAP);
    let slot = state.clique_slot().expect("the root selected a slot");
    let mut nodes: Vec<NodeId> = slot.duals().flat_map(|duals| duals.nodes.iter().copied()).collect();
    assert!(!nodes.is_empty(), "the slot selected a clique");
    let count = nodes.len();
    nodes.sort_unstable();
    nodes.dedup();
    assert_eq!(nodes.len(), count, "the cliques are node-disjoint");
    assert!(root_bound(&instance, UNSEEDED_LAP) <= optimum(&instance));
    check(&instance).unwrap();
}

/// K4 on two registers whose node 0 conflicts with both registers of every
/// neighbour with either of its own: its register options' ∞ entries are
/// never the only ∞ in their row or column, so they fit no resource and
/// count as spill. The slot is selected over AC*, which moves no cost here:
/// EDAC would move the neighbours' spill costs to node 0's registers and
/// leave the cliques no gain.
#[test]
fn an_infinity_pattern_that_fits_no_resource_counts_as_spill() {
    let mut builder = Instance::builder();
    let nodes: Vec<NodeId> = (0..4).map(|_| builder.add_node(vec![3, 0, 0]).unwrap()).collect();
    let differ = builder.add_matrix(3, 3, vec![0, 0, 0, 0, INF, 0, 0, 0, INF]).unwrap();
    let blocking = builder
        .add_matrix(3, 3, vec![0, 0, 0, 0, INF, INF, 0, INF, INF])
        .unwrap();
    for first in 0..4 {
        for second in first + 1..4 {
            let matrix = if first == 0 { blocking } else { differ };
            builder.add_edge(nodes[first], nodes[second], matrix).unwrap();
        }
    }
    let instance = builder.build().unwrap();

    let ac = Config {
        consistency: Consistency::AcStar,
        ..UNSEEDED_LAP
    };
    let state = slot_root(&instance, ac);
    let slot = state.clique_slot().expect("the root selected a slot");
    let duals: Vec<_> = slot.duals().collect();
    assert!(!duals.is_empty(), "the slot selected a clique");
    for clique in &duals {
        assert!(!clique.resources.is_empty(), "nodes 1 to 3 share their registers");
        for resource in clique.resources {
            assert!(resource.iter().all(|&(node, _)| node != nodes[0]), "{resource:?}");
        }
    }
    check(&instance).unwrap();
}

#[test]
fn frontier_strategies_refuse_the_slot_and_proofs_take_it_only_under_dfs() {
    use crate::proof::{ProofError, solve_exact};
    let instance = pigeonhole(2);
    for strategy in [
        Search::Hbfs,
        Search::ParallelHbfs,
        Search::DeterministicHbfs {
            tasks: NonZeroUsize::MIN,
        },
    ] {
        let config = Config { strategy, ..LAP };
        assert_eq!(
            solve(&instance, config, &Inputs::default()).map(|_| ()),
            Err(SolveError::UnsupportedCliqueBound(strategy))
        );
    }
    let proved = solve_exact(&instance, LAP, &Inputs::default(), Vec::new(), Vec::new());
    assert!(proved.is_ok(), "{proved:?}");
    let refused = [
        Config {
            dee: Dee::Restricted,
            ..LAP
        },
        VAC_LAP,
        Config {
            rii: Rii::Search,
            ..LAP
        },
        Config { rii: Rii::Root, ..LAP },
        Config { rm: true, ..LAP },
        Config {
            strategy: Search::Hbfs,
            ..LAP
        },
    ];
    for config in refused {
        let proved = solve_exact(&instance, config, &Inputs::default(), Vec::new(), Vec::new());
        assert!(matches!(proved, Err(ProofError::CliqueBound)), "{config:?}: {proved:?}");
    }
}
