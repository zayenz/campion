//! The adapters through `campion-runner`, on files with hand-computed diameters.
//!
//! `cycle-with-pendant.txt` is a six-cycle with a pendant node, of diameter 4 between
//! nodes 1 and 6. `multigraph-path.dimacs` is a path of four nodes with weights, a
//! parallel edge and a self-loop, of diameter 3 from node 3 to node 0, counting from
//! zero. Its middle edge has a parallel edge of weight 4 beside the one of weight 10, so
//! its weighted diameter, from node 3 to node 0, is 2 + 4 + 3 = 9. `chorded-cycle.dimacs`
//! is a `p sp` digraph, a directed four-cycle with a heavy chord, of diameter 3 from node 1
//! to node 0, and with weights 7 from node 0 to node 3. Each file's eccentricities are
//! the largest entry of each row of its distance matrix. `linked-pages.dimacs` is a `p sp` digraph of five pages with a self-loop, a
//! doubled link and a page without out-links. `star.txt` is a star with centre 0 and
//! three leaves. `two-triangles.txt` is two triangles joined by one edge, with a parallel
//! edge and a self-loop, whose best partition splits the triangles.

use std::path::{Path, PathBuf};

use campion_core::{Limits, Status};
use campion_graph::{Digraph, Graph, NodeId, Ratio};
use campion_network::eigenvector;
use campion_network::hits;
use campion_network::katz;
use campion_network::modularity::{Instance, Objective};
use campion_network::pagerank::{self, Dangling};
use campion_network::runner::{
    BetweennessCertificate, Brandes, BruteForce, ClosenessCertificate, ClosenessSearch, CommunityCertificate,
    DiameterCertificate, HitsIteration, Ifub, KatzIteration, Leiden, LinkFile, Louvain, PowerIteration,
    ShiftedPowerIteration, TakesKosters,
};
use campion_runner::{Adapter, CostValue, RunError, read, run};
use serde::Deserialize;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/{name}"))
}

/// Returns the recorded cost and certificate of an optimal run of `adapter` on `name`.
fn solved<A: Adapter>(adapter: &A, name: &str) -> (CostValue, A::Assignment) {
    let record = run(adapter, &fixture(name), Limits::default()).unwrap();
    assert_eq!(record.status, Status::Optimal);
    let solution = record.solution.unwrap();
    (solution.cost, solution.certificate)
}

/// Returns the recorded cost and certificate of a run of `adapter` on `name`, whose cost
/// is a summary, so that the record is feasible and has no bound.
fn summarised<A: Adapter>(adapter: &A, name: &str) -> (CostValue, A::Assignment) {
    let record = run(adapter, &fixture(name), Limits::default()).unwrap();
    assert_eq!((record.status, record.bound), (Status::Feasible, None));
    let solution = record.solution.unwrap();
    (solution.cost, solution.certificate)
}

/// Returns the error that refused a run of `adapter` on `name`.
fn refusal<A: Adapter>(adapter: &A, name: &str) -> RunError {
    match run(adapter, &fixture(name), Limits::default()) {
        Ok(record) => panic!("{name} solved with status {:?}", record.status),
        Err(error) => error,
    }
}

#[test]
fn ifub_records_the_diameter_its_witness_and_its_searches() {
    let (unweighted, weighted) = (Ifub { weighted: false }, Ifub { weighted: true });
    let diameter = |length, pair, searches| (CostValue::Integer(length), DiameterCertificate { pair, searches });

    // Four searches for 4-Sweep, one from the centre, and one per node beyond the threshold.
    for (adapter, name, expected) in [
        (unweighted, "cycle-with-pendant.txt", diameter(4, [1, 6], 7)),
        (unweighted, "multigraph-path.dimacs", diameter(3, [3, 0], 6)),
        (weighted, "multigraph-path.dimacs", diameter(9, [3, 0], 6)),
    ] {
        assert_eq!(solved(&adapter, name), expected, "{name}");
    }
}

#[test]
fn ifub_reads_a_p_sp_file_as_a_digraph_and_searches_from_every_node() {
    let diameter = |length, pair| {
        let certificate = DiameterCertificate { pair, searches: 4 };
        (CostValue::Integer(length), certificate)
    };
    assert_eq!(
        solved(&Ifub { weighted: false }, "chorded-cycle.dimacs"),
        diameter(3, [1, 0])
    );
    assert_eq!(
        solved(&Ifub { weighted: true }, "chorded-cycle.dimacs"),
        diameter(7, [0, 3])
    );
    let error = refusal(&Ifub::default(), "linked-pages.dimacs");
    assert!(error.to_string().contains("not strongly connected"), "{error}");
}

#[test]
fn takes_kosters_records_the_diameter_and_every_eccentricity() {
    let (unweighted, weighted) = (TakesKosters { weighted: false }, TakesKosters { weighted: true });

    assert_eq!(
        solved(&unweighted, "cycle-with-pendant.txt"),
        (CostValue::Integer(4), vec![3, 4, 3, 3, 3, 3, 4])
    );
    assert_eq!(
        solved(&unweighted, "multigraph-path.dimacs"),
        (CostValue::Integer(3), vec![3, 2, 2, 3])
    );
    assert_eq!(
        solved(&weighted, "multigraph-path.dimacs"),
        (CostValue::Integer(9), vec![9, 6, 7, 9])
    );
    // The chord from node 0 to node 2 brings nodes 0 and 3 within 2 of every node.
    assert_eq!(
        solved(&unweighted, "chorded-cycle.dimacs"),
        (CostValue::Integer(3), vec![2, 3, 3, 2])
    );
    assert_eq!(solved(&weighted, "chorded-cycle.dimacs").0, CostValue::Integer(7));
    assert_eq!(weighted.solver().id, "network.eccentricity");
    assert_eq!(weighted.solver().configuration["weighted"], "true");
}

#[test]
fn a_graph_without_eccentricities_or_a_diameter_fails_takes_kosters() {
    for (name, message) in [
        ("disconnected.txt", "not connected"),
        ("empty.dimacs", "no node"),
        ("linked-pages.dimacs", "not strongly connected"),
    ] {
        let error = refusal(&TakesKosters::default(), name);
        assert!(matches!(error, RunError::Solve { .. }), "{name}");
        assert!(error.to_string().contains(message), "{error}");
    }
    let error = refusal(&TakesKosters { weighted: true }, "zero-weight.dimacs");
    assert!(
        error.to_string().contains("edge 1 has a weight that is not positive"),
        "{error}"
    );
}

#[test]
fn closeness_search_records_the_distance_total_and_every_score() {
    let weighted = ClosenessSearch {
        weighted: true,
        harmonic: false,
    };
    // Node 0 is 3, 7 and 9 from the others, so its closeness is 3 · 3 / (19 · 3).
    let exact = ["3/19", "3/13", "3/13", "3/17"].map(str::to_owned).to_vec();
    let scores = [19.0, 13.0, 13.0, 17.0].map(|sum| 3.0 / sum).to_vec();
    assert_eq!(
        summarised(&weighted, "multigraph-path.dimacs"),
        (
            CostValue::Integer(62),
            ClosenessCertificate::Closeness { scores, exact }
        )
    );
    assert_eq!(weighted.solver().id, "network.closeness");
    assert_eq!(weighted.solver().configuration["weighted"], "true");
    assert_eq!(weighted.solver().configuration["harmonic"], "false");

    // Every node is 1 from the one node that reaches it, out of three others.
    let harmonic = ClosenessSearch {
        weighted: false,
        harmonic: true,
    };
    assert_eq!(
        summarised(&harmonic, "disconnected.txt"),
        (
            CostValue::Integer(4),
            ClosenessCertificate::Harmonic { scores: vec![1.0; 4] }
        )
    );
    assert_eq!(
        summarised(&ClosenessSearch::default(), "disconnected.txt").1,
        ClosenessCertificate::Closeness {
            scores: vec![1.0 / 3.0; 4],
            exact: vec!["1/3".to_owned(); 4],
        }
    );
    // Node 0 is reached from nodes 1, 2 and 3 at distances 3, 2 and 1.
    let (cost, certificate) = summarised(&harmonic, "chorded-cycle.dimacs");
    assert_eq!(cost, CostValue::Integer(21));
    let ClosenessCertificate::Harmonic { scores } = certificate else {
        panic!("the harmonic variant records harmonic scores");
    };
    assert_eq!(scores[0], 1.0 / 3.0 + 1.0 / 2.0 + 1.0);
}

#[test]
fn closeness_search_accepts_an_empty_graph_and_refuses_a_zero_weight() {
    assert_eq!(
        summarised(&ClosenessSearch::default(), "empty.dimacs"),
        (
            CostValue::Integer(0),
            ClosenessCertificate::Closeness {
                scores: Vec::new(),
                exact: Vec::new(),
            }
        )
    );
    let weighted = ClosenessSearch {
        weighted: true,
        harmonic: true,
    };
    let error = refusal(&weighted, "zero-weight.dimacs");
    assert!(matches!(error, RunError::Solve { .. }), "{error}");
    assert!(
        error.to_string().contains("edge 1 has a weight that is not positive"),
        "{error}"
    );
}

#[test]
fn brandes_records_the_largest_betweenness_with_three_digits() {
    // Node 4 of the six-cycle carries the pendant node's paths to the other five as well.
    let unweighted = Brandes::default();
    assert_eq!(
        summarised(&unweighted, "cycle-with-pendant.txt"),
        (
            CostValue::Integer(7000),
            BetweennessCertificate {
                nodes: vec![2.5, 2.0, 2.5, 3.5, 7.0, 3.5, 0.0],
                edges: None,
            }
        )
    );
    assert_eq!(unweighted.digits(&read(&unweighted, &fixture("star.txt")).unwrap()), 3);

    // With weights the heavy parallel edge 1-2 and the self-loop carry nothing.
    let weighted = Brandes {
        weighted: true,
        edges: true,
    };
    assert_eq!(
        summarised(&weighted, "multigraph-path.dimacs"),
        (
            CostValue::Integer(2000),
            BetweennessCertificate {
                nodes: vec![0.0, 2.0, 2.0, 0.0],
                edges: Some(vec![3.0, 0.0, 4.0, 0.0, 3.0]),
            }
        )
    );
    assert_eq!(weighted.solver().id, "network.betweenness");
    assert_eq!(weighted.solver().configuration["weighted"], "true");
    assert_eq!(weighted.solver().configuration["edges"], "true");
}

#[test]
fn brandes_accepts_an_empty_graph_and_refuses_a_zero_weight() {
    assert_eq!(
        summarised(&Brandes::default(), "empty.dimacs"),
        (
            CostValue::Integer(0),
            BetweennessCertificate {
                nodes: Vec::new(),
                edges: None,
            }
        )
    );
    let error = refusal(
        &Brandes {
            weighted: true,
            edges: false,
        },
        "zero-weight.dimacs",
    );
    assert!(matches!(error, RunError::Solve { .. }), "{error}");
    assert!(
        error.to_string().contains("edge 1 has a weight that is not positive"),
        "{error}"
    );
}

#[test]
fn the_oracle_agrees_and_records_every_distance() {
    let cases = [
        ("cycle-with-pendant.txt", false),
        ("multigraph-path.dimacs", false),
        ("multigraph-path.dimacs", true),
        ("chorded-cycle.dimacs", false),
        ("chorded-cycle.dimacs", true),
    ];
    for (name, weighted) in cases {
        let (cost, _) = solved(&Ifub { weighted }, name);
        assert_eq!(solved(&BruteForce { weighted }, name).0, cost, "{name}");
    }
    let (_, matrix) = solved(&BruteForce { weighted: false }, "multigraph-path.dimacs");
    assert_eq!(matrix, [0, 1, 2, 3, 1, 0, 1, 2, 2, 1, 0, 1, 3, 2, 1, 0]);
    let (_, matrix) = solved(&BruteForce { weighted: true }, "multigraph-path.dimacs");
    assert_eq!(matrix, [0, 3, 7, 9, 3, 0, 4, 6, 7, 4, 0, 2, 9, 6, 2, 0]);
}

#[test]
fn the_weighted_setting_is_in_the_solver_configuration() {
    for weighted in [false, true] {
        for solver in [Ifub { weighted }.solver(), BruteForce { weighted }.solver()] {
            assert_eq!(solver.configuration["weighted"], weighted.to_string());
        }
    }
    assert_eq!(Ifub::default().solver().id, "network.diameter");
    assert_eq!(BruteForce::default().solver().id, "network.brute_force");
}

#[test]
fn a_weight_that_is_not_positive_and_finite_fails_a_weighted_solve() {
    for (name, message) in [
        ("zero-weight.dimacs", "edge 1 has a weight that is not positive"),
        ("negative-weight.dimacs", "edge 0 has a weight that is not positive"),
        ("infinite-weight.dimacs", "edge 1 has an infinite weight"),
    ] {
        for error in [
            refusal(&Ifub { weighted: true }, name),
            refusal(&BruteForce { weighted: true }, name),
        ] {
            assert!(matches!(error, RunError::Solve { .. }), "{name}");
            assert!(error.to_string().contains(message), "{error}");
        }
        // Without weights the file's weights are ignored.
        assert_eq!(
            solved(&Ifub { weighted: false }, name).0,
            CostValue::Integer(2),
            "{name}"
        );
    }
}

#[test]
fn a_graph_without_a_diameter_fails_the_solve() {
    for name in ["disconnected.txt", "empty.dimacs", "linked-pages.dimacs"] {
        assert!(
            matches!(refusal(&Ifub::default(), name), RunError::Solve { .. }),
            "{name}"
        );
        assert!(
            matches!(refusal(&BruteForce::default(), name), RunError::Solve { .. }),
            "{name}"
        );
    }
}

#[test]
fn an_edge_list_has_no_weights_to_read() {
    let error = refusal(&Ifub { weighted: true }, "cycle-with-pendant.txt");

    assert!(matches!(error, RunError::Read { .. }));
    assert!(error.to_string().contains("carry no weights"), "{error}");
}

#[test]
fn power_iteration_records_the_iterations_and_the_scores() {
    let adapter = PowerIteration {
        alpha: 0.5,
        dangling: Dangling::Uniform,
        personalised: Vec::new(),
    };
    let (cost, certificate) = summarised(&adapter, "linked-pages.dimacs");

    let digraph = Digraph::from_edges(5, &[0, 1, 2, 2, 0, 0, 3, 1], &[1, 2, 0, 2, 3, 3, 1, 4]).unwrap();
    let options = pagerank::Options {
        alpha: 0.5,
        dangling: Dangling::Uniform,
        ..pagerank::Options::default()
    };
    let found = pagerank::solve((&digraph).into(), &options).unwrap();
    assert_eq!(cost, CostValue::Integer(found.iterations.into()));
    assert_eq!(certificate.scores, found.scores);
    assert_eq!((certificate.residual, certificate.converged), (found.residual, true));
    assert_eq!(adapter.solver().id, "network.pagerank");
}

#[test]
fn power_iteration_reads_a_p_sp_file_as_a_digraph_and_other_layouts_as_graphs() {
    let adapter = PowerIteration::default();

    assert!(matches!(
        read(&adapter, &fixture("linked-pages.dimacs")),
        Ok(LinkFile::Digraph(_))
    ));
    assert!(matches!(
        read(&adapter, &fixture("cycle-with-pendant.txt")),
        Ok(LinkFile::Graph(_))
    ));
}

#[test]
fn power_iteration_jumps_to_the_personalised_nodes() {
    let adapter = PowerIteration {
        personalised: vec![NodeId::new(4)],
        ..PowerIteration::default()
    };
    let (_, certificate) = summarised(&adapter, "linked-pages.dimacs");
    // Page 4, counted from zero, links nowhere, so every jump and its own score return to it.
    let largest = (0..5).max_by(|&first, &second| certificate.scores[first].total_cmp(&certificate.scores[second]));
    assert_eq!(largest, Some(4));

    let outside = PowerIteration {
        personalised: vec![NodeId::new(5)],
        ..PowerIteration::default()
    };
    assert!(matches!(
        refusal(&outside, "linked-pages.dimacs"),
        RunError::Solve { .. }
    ));
}

#[test]
fn shifted_power_iteration_records_the_iterations_and_the_centrality() {
    let (cost, certificate) = summarised(&ShiftedPowerIteration, "star.txt");

    let star = Graph::from_edges(4, &[0, 0, 0], &[1, 2, 3]).unwrap();
    let found = eigenvector::solve((&star).into(), &eigenvector::Options::default()).unwrap();
    assert_eq!(cost, CostValue::Integer(found.iterations.into()));
    assert_eq!(certificate.scores, found.scores);
    assert_eq!(
        (certificate.eigenvalue, certificate.residual, certificate.converged),
        (found.eigenvalue, found.residual, true)
    );
    assert_eq!(ShiftedPowerIteration.solver().id, "network.eigenvector");
}

#[test]
fn a_graph_without_an_eigenvector_centrality_fails_the_solve() {
    for name in ["disconnected.txt", "empty.dimacs", "linked-pages.dimacs"] {
        assert!(
            matches!(refusal(&ShiftedPowerIteration, name), RunError::Solve { .. }),
            "{name}"
        );
    }
}

#[test]
fn katz_iteration_records_the_iterations_and_the_centrality() {
    let adapter = KatzIteration { alpha: 0.2, beta: 2.0 };
    let (cost, certificate) = summarised(&adapter, "linked-pages.dimacs");

    let digraph = Digraph::from_edges(5, &[0, 1, 2, 2, 0, 0, 3, 1], &[1, 2, 0, 2, 3, 3, 1, 4]).unwrap();
    let options = katz::Options {
        alpha: 0.2,
        beta: 2.0,
        ..katz::Options::default()
    };
    let found = katz::solve((&digraph).into(), &options).unwrap();
    assert_eq!(cost, CostValue::Integer(found.iterations.into()));
    assert_eq!(certificate.scores, found.scores);
    assert_eq!(
        (certificate.residual, certificate.error_bound),
        (found.residual, found.error_bound)
    );
    let solver = adapter.solver();
    assert_eq!(solver.id, "network.katz");
    assert_eq!(
        (
            solver.configuration["alpha"].as_str(),
            solver.configuration["beta"].as_str()
        ),
        ("0.2", "2")
    );
}

#[test]
fn a_katz_iteration_that_does_not_converge_fails_the_solve() {
    // The star's largest eigenvalue is √3, so α = 0.6 is above its reciprocal.
    let adapter = KatzIteration {
        alpha: 0.6,
        ..KatzIteration::default()
    };
    assert!(matches!(refusal(&adapter, "star.txt"), RunError::Solve { .. }));
}

#[test]
fn hits_iteration_records_the_iterations_and_the_scores() {
    let (cost, certificate) = summarised(&HitsIteration, "linked-pages.dimacs");

    let digraph = Digraph::from_edges(5, &[0, 1, 2, 2, 0, 0, 3, 1], &[1, 2, 0, 2, 3, 3, 1, 4]).unwrap();
    let found = hits::solve((&digraph).into(), &hits::Options::default()).unwrap();
    assert_eq!(cost, CostValue::Integer(found.iterations.into()));
    assert_eq!(
        (certificate.hubs, certificate.authorities),
        (found.hubs, found.authorities)
    );
    assert_eq!(
        (
            certificate.eigenvalue,
            certificate.hub_residual,
            certificate.authority_residual
        ),
        (found.eigenvalue, found.hub_residual, found.authority_residual)
    );
    assert_eq!(HitsIteration.solver().id, "network.hits");
}

#[test]
fn a_graph_without_unique_hubs_and_authorities_fails_the_solve() {
    // The star is bipartite, so its centre and its leaves tie.
    assert!(matches!(refusal(&HitsIteration, "star.txt"), RunError::Solve { .. }));
}

/// The communities of `two-triangles.txt`, one per triangle, with the cost's `scale`.
fn communities(scale: i128) -> CommunityCertificate {
    CommunityCertificate {
        labels: vec![0, 0, 0, 1, 1, 1],
        scale,
    }
}

#[test]
fn louvain_records_feasible_communities_and_their_scaled_modularity() {
    let adapter = Louvain {
        resolution: Ratio::new(1, 2).unwrap(),
        seed: 7,
    };
    let record = run(&adapter, &fixture("two-triangles.txt"), Limits::default()).unwrap();

    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.bound, None);
    let solution = record.solution.unwrap();
    let scale = 2 * 4 * 7 * 7;
    assert_eq!(solution.certificate, communities(scale));
    // m = 7 and each triangle's degrees sum to 7: q·4m·ΣLc − p·Σdc² with p/q = 1/2.
    assert_eq!(solution.cost, CostValue::Integer(2 * 4 * 7 * 6 - 2 * 49));
    assert_eq!(record.costs.cost_type, "i128");
    assert_eq!(record.solver.seed, Some(7));
    assert_eq!(record.solver.configuration["resolution"], "1/2");
}

#[test]
fn louvain_costs_nothing_on_an_empty_graph_and_refuses_a_digraph() {
    let record = run(&Louvain::default(), &fixture("empty.dimacs"), Limits::default()).unwrap();
    assert_eq!(record.status, Status::Feasible);
    let solution = record.solution.unwrap();
    let nothing = CommunityCertificate {
        labels: vec![],
        scale: 0,
    };
    assert_eq!((solution.cost, solution.certificate), (CostValue::Integer(0), nothing));

    assert!(matches!(
        refusal(&Louvain::default(), "chorded-cycle.dimacs"),
        RunError::Solve { .. }
    ));
}

#[test]
fn leiden_records_feasible_communities_and_their_scaled_quality() {
    let record = run(&Leiden::default(), &fixture("two-triangles.txt"), Limits::default()).unwrap();
    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.bound, None);
    let solution = record.solution.unwrap();
    assert_eq!(solution.certificate, communities(4 * 7 * 7));
    // m = 7 and each triangle's degrees sum to 7: 4m·ΣLc − Σdc².
    assert_eq!(solution.cost, CostValue::Integer(4 * 7 * 6 - 2 * 49));
    assert_eq!(record.costs.cost_type, "i128");
    assert_eq!(record.solver.configuration["quality"], "modularity");

    let cpm = Leiden {
        objective: Objective::Cpm,
        resolution: Ratio::new(1, 2).unwrap(),
        seed: 7,
    };
    let record = run(&cpm, &fixture("two-triangles.txt"), Limits::default()).unwrap();
    let solution = record.solution.unwrap();
    assert_eq!(solution.certificate, communities(2));
    // q·ΣLc − p·Σ nc(nc − 1)/2 with p/q = 1/2: each triangle holds 3 edges and 3 pairs.
    assert_eq!(solution.cost, CostValue::Integer(2 * 6 - 6));
    assert_eq!(record.solver.seed, Some(7));
    assert_eq!(record.solver.configuration["quality"], "cpm");
    assert_eq!(record.solver.configuration["resolution"], "1/2");
}

#[test]
fn leiden_costs_nothing_on_an_empty_graph_and_refuses_a_digraph() {
    let record = run(&Leiden::default(), &fixture("empty.dimacs"), Limits::default()).unwrap();
    assert_eq!(record.status, Status::Feasible);
    let solution = record.solution.unwrap();
    let nothing = CommunityCertificate {
        labels: vec![],
        scale: 0,
    };
    assert_eq!((solution.cost, solution.certificate), (CostValue::Integer(0), nothing));

    assert!(matches!(
        refusal(&Leiden::default(), "chorded-cycle.dimacs"),
        RunError::Solve { .. }
    ));
}

/// The parts of a community run record that a reader needs to recover the exact quality.
#[derive(Deserialize)]
struct CommunityRecord {
    costs: RecordedCosts,
    solution: RecordedCommunities,
}

#[derive(Deserialize)]
struct RecordedCosts {
    #[serde(rename = "type")]
    cost_type: String,
}

#[derive(Deserialize)]
struct RecordedCommunities {
    cost: i128,
    certificate: RecordedCertificate,
}

#[derive(Deserialize)]
struct RecordedCertificate {
    labels: Vec<usize>,
    scale: i128,
}

#[test]
fn a_community_record_round_trips_a_quality_beyond_i64() {
    // At a resolution just above 1 the scale q·4m² and the cost pass i64::MAX.
    let resolution = Ratio::new(1_000_000_000_000_000_001, 1_000_000_000_000_000_000).unwrap();
    let louvain = Louvain {
        resolution,
        ..Louvain::default()
    };
    let leiden = Leiden {
        resolution,
        ..Leiden::default()
    };
    let graph = read(&louvain, &fixture("two-triangles.txt")).unwrap();
    let exact = Instance::unweighted(graph.links())
        .unwrap()
        .modularity(&[0, 0, 0, 1, 1, 1], resolution)
        .unwrap();
    assert_eq!(exact.scale, 196 * 10_i128.pow(18));
    assert_eq!(exact.scaled, 70 * 10_i128.pow(18) - 98);
    assert!(exact.scaled > i128::from(i64::MAX));

    for json in [record_json(&louvain), record_json(&leiden)] {
        let record: CommunityRecord = serde_json::from_str(&json).unwrap();
        assert_eq!(record.costs.cost_type, "i128");
        let RecordedCommunities { cost, certificate } = record.solution;
        assert_eq!((cost, certificate.scale), (exact.scaled, exact.scale));
        assert_eq!(certificate.labels, [0, 0, 0, 1, 1, 1]);
    }
}

/// Runs `adapter` on `two-triangles.txt` and returns its record as JSON.
fn record_json<A: Adapter>(adapter: &A) -> String {
    let record = run(adapter, &fixture("two-triangles.txt"), Limits::default()).unwrap();
    serde_json::to_string(&record).unwrap()
}
