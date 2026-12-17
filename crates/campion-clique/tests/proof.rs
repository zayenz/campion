//! `campion_clique::proof::solve`: the OPB model it writes, the solve it runs, and the
//! solutions and conclusions its proofs log. VeriPB checks the proofs in
//! `tests/veripb.rs`.

use campion_clique::generators::gnp;
use campion_clique::max_clique::CliqueReport;
use campion_clique::proof::{self, ProofError};
use campion_clique::{Instance, Problem, max_clique};
use campion_core::{Limits, Outcome};
use campion_graph::Graph;

/// The model, the proof and the report of a proof-mode solve of a maximum clique.
struct Proved {
    opb: String,
    proof: String,
    report: CliqueReport,
}

fn solve(graph: &Graph, limits: Limits) -> Proved {
    let (mut opb, mut proof) = (Vec::new(), Vec::new());
    let report = proof::solve(&Instance::new(graph, Problem::MaxClique), limits, &mut opb, &mut proof).unwrap();
    Proved {
        opb: String::from_utf8(opb).unwrap(),
        proof: String::from_utf8(proof).unwrap(),
        report,
    }
}

fn cost(report: &CliqueReport) -> i64 {
    report.outcome.solution().unwrap().cost()
}

/// Returns the values of the proof's `soli` steps, in order.
fn solution_values(proof: &str) -> Vec<i64> {
    proof
        .lines()
        .filter(|line| line.starts_with("soli "))
        .map(|line| {
            let value = line.rsplit(" : ").next().unwrap();
            value.strip_suffix(" ;").unwrap().parse().unwrap()
        })
        .collect()
}

/// Returns the `conclusion BOUNDS` line's lower and upper bounds.
fn concluded_bounds(proof: &str) -> (i64, i64) {
    let line = proof
        .lines()
        .find_map(|line| line.strip_prefix("conclusion BOUNDS "))
        .expect("the proof concludes bounds");
    let [lower, ":", _hint, upper, ";"] = line.split(' ').collect::<Vec<_>>()[..] else {
        panic!("malformed conclusion: {line}");
    };
    (lower.parse().unwrap(), upper.parse().unwrap())
}

#[test]
fn the_model_has_a_constraint_per_non_edge_in_pair_order() {
    // A path 0, 1, 2 and a lone node 3, with a self-loop on 1 and a parallel edge.
    let graph = Graph::from_edges(4, &[0, 1, 1, 2], &[1, 2, 1, 1]).unwrap();

    let proved = solve(&graph, Limits::default());

    assert_eq!(
        proved.opb,
        "* #variable= 4 #constraint= 4\n\
         min: -1 x0 -1 x1 -1 x2 -1 x3 ;\n\
         1 ~x0 1 ~x2 >= 1 ;\n\
         1 ~x0 1 ~x3 >= 1 ;\n\
         1 ~x1 1 ~x3 >= 1 ;\n\
         1 ~x2 1 ~x3 >= 1 ;\n"
    );
}

#[test]
fn a_proof_logs_improving_cliques_and_concludes_the_optimum() {
    for nodes in 1..=16 {
        for edge_percent in [10, 30, 50, 70, 90] {
            for seed in 0..3 {
                let graph = gnp(nodes, edge_percent, u64::from(nodes * 1000 + edge_percent) + seed).unwrap();
                let case = format!("{nodes} {edge_percent} {seed}");

                let proved = solve(&graph, Limits::default());
                let plain = max_clique::solve(&graph, Limits::default());

                assert_eq!(proved.report.outcome, plain.outcome, "{case}");
                assert_eq!(proved.report.statistics.nodes, plain.statistics.nodes, "{case}");
                let size = cost(&proved.report);
                let values = solution_values(&proved.proof);
                assert!(
                    values.is_sorted_by(|earlier, later| earlier > later),
                    "{case}: {values:?}"
                );
                assert_eq!(values.last(), Some(&-size), "{case}");
                assert_eq!(concluded_bounds(&proved.proof), (-size, -size), "{case}");
            }
        }
    }
}

#[test]
fn a_stopped_proof_concludes_the_colour_count_and_the_clique() {
    let graph = gnp(80, 80, 5).unwrap();
    let limits = Limits {
        nodes: Some(50),
        ..Limits::default()
    };

    let proved = solve(&graph, limits);

    let Outcome::Feasible {
        solution: clique,
        bound: Some(bound),
    } = &proved.report.outcome
    else {
        panic!("the node limit stops the solve: {:?}", proved.report.outcome);
    };
    assert_eq!(proved.report.statistics.nodes, 50);
    assert!(clique.cost() < bound.value && bound.value < 80);
    assert_eq!(concluded_bounds(&proved.proof), (-bound.value, -clique.cost()));
}

#[test]
fn graphs_that_the_colouring_settles_conclude_the_optimum() {
    for (graph, size) in [
        (gnp(0, 0, 1).unwrap(), 0),
        (gnp(5, 0, 1).unwrap(), 1),
        (gnp(6, 100, 1).unwrap(), 6),
    ] {
        let proved = solve(&graph, Limits::default());

        assert_eq!(proved.report.statistics.nodes, 0);
        assert_eq!(solution_values(&proved.proof), [-size]);
        assert_eq!(concluded_bounds(&proved.proof), (-size, -size));
    }
}

#[test]
fn only_maximum_clique_has_proofs() {
    let graph = gnp(6, 50, 1).unwrap();
    for problem in [Problem::MaxIndependentSet, Problem::MinVertexCover] {
        let (mut opb, mut proof) = (Vec::new(), Vec::new());

        let result = proof::solve(&Instance::new(&graph, problem), Limits::default(), &mut opb, &mut proof);

        assert!(
            matches!(result, Err(ProofError::Unsupported(refused)) if refused == problem),
            "{result:?}"
        );
        assert!(opb.is_empty() && proof.is_empty());
    }
}
