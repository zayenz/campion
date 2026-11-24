//! Tests of improving-substitution pruning ([`Config::subst`]): the optimum
//! and the root certificate of the search, every optimum and the
//! substitution certificate of the pass on every generator, f64 costs, an
//! instance where it removes what dead-end elimination cannot, tampered
//! certificates and the refusals.

use std::num::{NonZeroU32, NonZeroU64};

use super::*;
use crate::certificate::{Rejection, SubstitutionCertificate, SubstitutionRejection};
use crate::exact::Strategy as Search;
use crate::search::{Outcome as Propagation, SearchState, Settings};

const SUBST: Config = Config::DFS_BAB_WDEG_EDAC_SUBST;
const UNSEEDED_SUBST: Config = Config { seed: None, ..SUBST };

/// The pass seeded and unseeded, in both branching modes, under Luby
/// restarts of unit 1, with root VAC on costs scaled by 1000, with RII,
/// which leaves no certificate, and under AC*.
const SUBSTS: [Config; 7] = [
    SUBST,
    UNSEEDED_SUBST,
    Config {
        branching: Branching::DWay,
        ..UNSEEDED_SUBST
    },
    Config {
        strategy: Search::LubyDfs { unit: NonZeroU64::MIN },
        ..UNSEEDED_SUBST
    },
    Config {
        vac: Some(Vac {
            scale: NonZeroU32::new(1000).expect("the scale is not zero"),
            depth: 0,
        }),
        ..UNSEEDED_SUBST
    },
    Config {
        rii: true,
        ..UNSEEDED_SUBST
    },
    Config {
        consistency: Consistency::AcStar,
        ..UNSEEDED_SUBST
    },
];

/// Checks that every configuration with the pass proves the brute-force
/// optimum with repeatable node counts (D18), that its root claims nothing
/// brute force contradicts, and that its root certificate, if it has one,
/// checks and bounds every finite assignment.
fn check(instance: &Instance<i64>) -> Result<(), TestCaseError> {
    let expected = optimum(instance);
    let finite = finite_assignments(instance);
    for config in SUBSTS {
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
        let Some(certificate) = solved.certificate else {
            prop_assert!(config.rii);
            continue;
        };
        prop_assert_eq!(certificate.check(instance), Ok(()));
        // A seeded root prunes options under the seed's bound, so the
        // certificate covers only the options that stay live. The removals
        // keep an optimum, so an unseeded bound is at most every cost.
        let is_live = |assignment: &Assignment| {
            let mut options = assignment.iter().enumerate();
            options.all(|(node, &option)| certificate.domains[node].contains(option))
        };
        let covered = finite
            .iter()
            .filter(|priced| config.seed.is_none() || is_live(&priced.assignment));
        for priced in covered {
            prop_assert!(certificate.bound() + instance.offset() <= priced.cost, "{:?}", config);
        }
    }
    Ok(())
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

/// Returns the incumbents that the pass is tried with: none, the least
/// optimal assignment and the picked finite assignment.
fn incumbents<C: Cost>(finite: &[crate::testing::Priced<C>], pick: Index) -> Vec<Option<Assignment>> {
    let least = finite
        .iter()
        .map(|priced| priced.cost)
        .reduce(|a, b| if b < a { b } else { a });
    let optimal = finite.iter().find(|priced| Some(priced.cost) == least);
    let picked = (!finite.is_empty()).then(|| finite[pick.index(finite.len())].assignment.clone());
    let mut incumbents = vec![None, optimal.map(|priced| priced.assignment.clone())];
    incumbents.push(picked);
    incumbents
}

/// Checks that the pass, on the stable root of each search class set of
/// SUBSTS under no upper bound and under one above the optimum, and with
/// each incumbent, keeps every assignment of least cost within the root's
/// domains, that it has a certificate exactly when it removes an option on
/// i64 and that the certificate checks, and that the root stays stable.
fn check_pass(instance: &Instance<i64>, pick: Index) -> Result<(), TestCaseError> {
    let finite = finite_assignments(instance);
    let least = finite.iter().map(|priced| priced.cost).min();
    let tops: Vec<i64> = [INF].into_iter().chain(least.map(|cost| cost + 1)).collect();
    for config in [SUBST, SUBSTS[6]] {
        for &top in &tops {
            for incumbent in incumbents(&finite, pick) {
                let mut state = SearchState::new(instance, Settings::new(search_classes(config)), &[]);
                if state.propagate(top, Stop::AtFixpoint) != Ok(Propagation::Stable) {
                    continue;
                }
                let live = |state: &SearchState<'_, i64>, assignment: &[usize]| {
                    crate::testing::is_within_domains(state.graph(), assignment)
                };
                let within: Vec<_> = finite
                    .iter()
                    .filter(|priced| live(&state, &priced.assignment))
                    .collect();
                let lowest = within.iter().map(|priced| priced.cost).min();
                let before: usize = (0..instance.node_count())
                    .map(|node| state.graph().domain(NodeId::new(node)).count())
                    .sum();

                let substitution = state.substitute(incumbent.as_deref(), || false).unwrap();

                let after: usize = (0..instance.node_count())
                    .map(|node| state.graph().domain(NodeId::new(node)).count())
                    .sum();
                prop_assert_eq!(before - after, substitution.removed);
                for priced in within.iter().filter(|priced| Some(priced.cost) == lowest) {
                    prop_assert!(live(&state, &priced.assignment), "{:?}", priced.assignment);
                }
                prop_assert_eq!(substitution.certificate.is_some(), substitution.removed > 0);
                if let Some(certificate) = &substitution.certificate {
                    prop_assert_eq!(certificate.check(instance), Ok(()));
                }
                prop_assert_eq!(state.propagate(top, Stop::AtFixpoint), Ok(Propagation::Stable));
            }
        }
    }
    Ok(())
}

/// Returns the stable root of `instance` under the propagators of
/// pbqp.dfs_bab_wdeg_edac with no upper bound.
fn stable_root(instance: &Instance<i64>) -> SearchState<'_, i64> {
    let mut state = SearchState::new(instance, Settings::new(search_classes(SUBST)), &[]);
    assert_eq!(state.propagate(INF, Stop::AtFixpoint), Ok(Propagation::Stable));
    state
}

/// Returns the live options of every node of `state`.
fn domains(state: &SearchState<'_, i64>) -> Vec<Vec<usize>> {
    (0..state.graph().node_count())
        .map(|node| state.graph().domain(NodeId::new(node)).iter().collect())
        .collect()
}

/// Disjoint triangles of three-option nodes with no unary costs, one per
/// pair of matrices: the first matrix is on the edge between the triangle's
/// first two nodes, the second on its other two edges.
fn triangles(matrices: &[(&[i64], &[i64])]) -> Instance<i64> {
    let mut builder = Instance::builder();
    for &(first, other) in matrices {
        let nodes: Vec<NodeId> = (0..3).map(|_| builder.add_node(vec![0; 3]).unwrap()).collect();
        let first = builder.add_matrix(3, 3, first.to_vec()).unwrap();
        let other = builder.add_matrix(3, 3, other.to_vec()).unwrap();
        builder.add_edge(nodes[0], nodes[1], first).unwrap();
        builder.add_edge(nodes[0], nodes[2], other).unwrap();
        builder.add_edge(nodes[1], nodes[2], other).unwrap();
    }
    builder.build().unwrap()
}

/// Options 0 and 2 both cost 0 when every node takes them, option 1 costs 1
/// against itself, and mixed options cost 5, or 6 for 1 against 2. Mapping
/// 1 to 0 at every node lowers every cost it changes, but no single option
/// is dominated, since 1 is the cheaper partner of 1 and 0 of 0.
const MATRIX: [i64; 9] = [0, 5, 5, 5, 1, 6, 5, 6, 0];

/// [`MATRIX`] with an ∞ pair of option 0 at the first node and option 2 at
/// the second.
const BLOCKED: [i64; 9] = [0, 5, INF, 5, 1, 6, 5, 6, 0];

/// Returns the certificate of the pass at the stable root of `instance`.
fn certificate(instance: &Instance<i64>) -> SubstitutionCertificate {
    let mut state = stable_root(instance);
    let substitution = state.substitute(None, || false).unwrap();
    substitution.certificate.expect("the pass removes an option")
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_search_keeps_the_optimum_and_its_certificate(instance in instances(|draw| draw)) {
        check(&instance)?;
    }

    #[test]
    fn the_pass_keeps_every_optimum_and_a_certificate(instance in instances(|draw| draw), pick in any::<Index>()) {
        check_pass(&instance, pick)?;
    }

    #[test]
    fn the_pass_keeps_every_optimum_and_repeats_with_dyadic_f64_costs(
        instance in instances(|draw| draw as f64 / 4.0),
        pick in any::<Index>(),
    ) {
        // Quarters of small integers add and subtract exactly.
        let finite = finite_assignments(&instance);
        for incumbent in incumbents(&finite, pick) {
            let runs = [(); 2].map(|()| {
                let mut state = SearchState::new(&instance, Settings::new(search_classes(SUBST)), &[]);
                let outcome = state.propagate(f64::INFINITY, Stop::AtFixpoint).unwrap();
                let substitution = (outcome == Propagation::Stable)
                    .then(|| state.substitute(incumbent.as_deref(), || false).unwrap());
                (state, substitution)
            });
            let [(state, substitution), (other, _)] = &runs;
            prop_assert_eq!(state.graph(), other.graph());
            let Some(substitution) = substitution else {
                continue;
            };
            prop_assert!(substitution.certificate.is_none());
            let Some(least) = finite.iter().map(|priced| priced.cost).reduce(f64::min) else {
                continue;
            };
            for priced in finite.iter().filter(|priced| priced.cost == least) {
                prop_assert!(crate::testing::is_within_domains(state.graph(), &priced.assignment));
            }
            let solved = solve_default(&instance, UNSEEDED_SUBST);
            prop_assert_eq!(proven_optimum(&instance, &solved.report.outcome), optimum(&instance));
        }
    }
}

#[test]
fn a_pass_told_to_stop_removes_nothing() {
    let instance = triangles(&[(&MATRIX, &MATRIX)]);
    let mut state = stable_root(&instance);
    assert_eq!(state.substitute(None, || true).unwrap().removed, 0);
    assert_eq!(domains(&state), vec![vec![0, 1, 2]; 3]);
}

#[test]
fn the_pass_removes_options_that_dead_end_elimination_keeps() {
    let instance = triangles(&[(&MATRIX, &MATRIX)]);
    let mut dee = SearchState::new(
        &instance,
        Settings::new(search_classes(Config::DFS_BAB_WDEG_EDAC_DEE_SNS)),
        &[],
    );
    dee.check_every_pair();
    assert_eq!(dee.propagate(INF, Stop::AtFixpoint), Ok(Propagation::Stable));
    assert_eq!(domains(&dee), vec![vec![0, 1, 2]; 3]);

    let mut state = stable_root(&instance);
    assert_eq!(domains(&state), vec![vec![0, 1, 2]; 3]);
    let substitution = state.substitute(None, || false).unwrap();

    // Option 1 maps to 0 at every node; 2 ties with 0 and stays.
    assert_eq!(substitution.removed, 3);
    assert_eq!(domains(&state), vec![vec![0, 2]; 3]);
    let certificate = substitution.certificate.expect("the pass removed options");
    assert_eq!(certificate.check(&instance), Ok(()));
}

#[test]
fn an_infinite_image_keeps_its_option() {
    let instance = triangles(&[(&BLOCKED, &MATRIX), (&MATRIX, &MATRIX)]);
    let mut state = stable_root(&instance);
    let substitution = state.substitute(None, || false).unwrap();

    // Once 2 stays at node 1, mapping 1 to 0 at node 0 would send their pair
    // to the ∞ pair, and without node 0 the rest of the map does not improve.
    let mut expected = vec![vec![0, 1, 2]; 3];
    expected.extend(vec![vec![0, 2]; 3]);
    assert_eq!(domains(&state), expected);
    assert_eq!(substitution.removed, 3);
}

#[test]
fn a_tampered_dual_is_rejected() {
    let instance = triangles(&[(&MATRIX, &MATRIX)]);
    let mut certificate = certificate(&instance);
    assert_eq!(certificate.check(&instance), Ok(()));
    certificate.dual.bound += 1;
    assert_eq!(
        certificate.check(&instance),
        Err(SubstitutionRejection::Dual(Rejection::Bound))
    );
}

#[test]
fn a_substitution_onto_an_infinite_pair_is_rejected() {
    let instance = triangles(&[(&BLOCKED, &MATRIX), (&MATRIX, &MATRIX)]);
    let mut certificate = certificate(&instance);
    assert_eq!(certificate.check(&instance), Ok(()));
    certificate.substituted[0].insert(1);
    assert_eq!(certificate.check(&instance), Err(SubstitutionRejection::Closure));
}

#[test]
fn a_substituted_option_that_the_dual_does_not_make_positive_is_rejected() {
    let instance = triangles(&[(&MATRIX, &MATRIX)]);
    let certificate = certificate(&instance);
    // Moving an amount d out of node 0's projection and out of the bound
    // keeps the dual valid, and lowers the bound plus c̃ of every option of
    // the other nodes by d. The check accepts d one below the least d it
    // rejects, so the rejection is at the edge of what the dual proves.
    let check = |amount: i64| {
        let mut certificate = certificate.clone();
        certificate.dual.bound -= amount;
        certificate.dual.projected[0] -= amount;
        certificate.check(&instance)
    };
    let (mut accepted, mut rejected) = (0, 1_i64 << 40);
    assert_eq!(check(accepted), Ok(()));
    while rejected - accepted > 1 {
        let amount = accepted + (rejected - accepted) / 2;
        if check(amount).is_ok() {
            accepted = amount;
        } else {
            rejected = amount;
        }
    }
    assert!(
        matches!(
            check(rejected),
            Err(SubstitutionRejection::NotImproving { node, option: 1 }) if node.index() > 0
        ),
        "{:?}",
        check(rejected)
    );
}

#[test]
fn frontier_strategies_and_proofs_refuse_the_pass() {
    let instance = triangles(&[(&MATRIX, &MATRIX)]);
    for strategy in [
        Search::Hbfs,
        Search::ParallelHbfs,
        Search::DeterministicHbfs {
            tasks: NonZeroUsize::MIN,
        },
    ] {
        let config = Config { strategy, ..SUBST };
        assert_eq!(
            solve(&instance, config, &Inputs::default()).map(|_| ()),
            Err(SolveError::UnsupportedSubstitution(strategy))
        );
    }
    let mut opb = Vec::new();
    let mut proof = Vec::new();
    let proved = crate::proof::solve_exact(&instance, SUBST, &Inputs::default(), &mut opb, &mut proof);
    assert!(
        matches!(proved, Err(crate::proof::ProofError::Substitution)),
        "{proved:?}"
    );
    assert!(opb.is_empty() && proof.is_empty());
}
