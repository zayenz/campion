//! The tests of the network family's manifests.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;

use campion_core::Status;
use campion_graph::NodeId;
use campion_network::betweenness;
use campion_network::brute_force::{self as network_oracles, DistanceMatrix};
use campion_network::closeness;
use campion_network::diameter;
use campion_network::eccentricity;
use campion_network::eigenvector::Eigenvector;
use campion_network::hits::Hits;
use campion_network::katz::{self, Katz};
use campion_network::modularity::{DEFAULT_RESOLUTION, Instance, Objective};
use campion_network::pagerank::{self, PageRank};
use campion_network::runner::{
    ClosenessCertificate, HitsIteration, KatzIteration, Leiden, LinkFile, Louvain, PowerIteration,
    ShiftedPowerIteration,
};
use campion_runner::{Adapter, CostValue, read, run};

use crate::cache::Cache;
use crate::manifest::{Manifest, Source};

#[test]
fn the_diameter_manifest_holds_checked_results() {
    assert_eq!(assert_diameter_manifest_holds("network-diameter"), 1);
}

#[test]
fn the_weighted_diameter_manifest_holds_checked_results() {
    assert_eq!(assert_diameter_manifest_holds("network-diameter-weighted"), 3);
}

/// Runs every entry of the diameter manifest `name` with the adapter its options give,
/// requires its known optimum, confirms the solve with
/// `distance::Instance::check_diameter`, and compares a graph of at most 16 nodes with the
/// oracle. Returns how many it compared.
fn assert_diameter_manifest_holds(name: &str) -> usize {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
    let manifest = Manifest::load(&path).unwrap();
    let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
    let cache = Cache::new(directory.clone());
    let mut oracle_checks = 0;

    for entry in &manifest.instances {
        let adapter = crate::diameter_adapter(&entry.options).unwrap();
        assert_eq!(manifest.solver, adapter.solver().id);
        let file = cache.instance(entry).unwrap();
        let record = run(&adapter, &file, manifest.limits()).unwrap();
        let known = entry.known.as_ref().unwrap();
        assert_eq!(known.contradiction(&record), None, "{}", entry.name);

        let solution = record.solution.unwrap();
        let graph = read(&adapter, &file).unwrap();
        let instance = graph.instance().unwrap();
        let found = diameter::solve(&instance).unwrap();
        assert_eq!(instance.check_diameter(&found), Ok(()), "{}", entry.name);
        let witness: Vec<usize> = found.witness.iter().map(|node| node.index()).collect();
        assert_eq!(solution.certificate, witness, "{}", entry.name);
        let length = i64::try_from(found.length).unwrap();
        assert_eq!(solution.cost, CostValue::Integer(length.into()), "{}", entry.name);

        if instance.node_count() <= 16 {
            let oracle = DistanceMatrix::of(&instance).diameter();
            assert_eq!(oracle, Ok(found.length), "{}", entry.name);
            oracle_checks += 1;
        }
    }
    fs::remove_dir_all(directory).unwrap();
    oracle_checks
}

#[test]
fn the_eccentricity_manifest_holds_checked_results() {
    let name = "network-eccentricity";
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
    let manifest = Manifest::load(&path).unwrap();
    let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
    let cache = Cache::new(directory.clone());
    let mut oracle_checks = 0;

    for entry in &manifest.instances {
        let adapter = crate::eccentricity_adapter(&entry.options).unwrap();
        assert_eq!(manifest.solver, adapter.solver().id);
        let file = cache.instance(entry).unwrap();
        let record = run(&adapter, &file, manifest.limits()).unwrap();
        let known = entry.known.as_ref().unwrap();
        assert_eq!(known.contradiction(&record), None, "{}", entry.name);

        let solution = record.solution.unwrap();
        let graph = read(&adapter, &file).unwrap();
        let instance = graph.instance().unwrap();
        let found = eccentricity::solve(&instance).unwrap();
        assert_eq!(solution.certificate, found.as_slice(), "{}", entry.name);
        assert_eq!(instance.check_eccentricities(&found), Ok(()), "{}", entry.name);
        let length = diameter::solve(&instance).unwrap().length;
        assert_eq!(found.diameter(), Ok(length), "{}", entry.name);
        assert_eq!(solution.cost, CostValue::Integer(i128::from(length)), "{}", entry.name);

        if instance.node_count() <= 16 {
            let oracle = DistanceMatrix::of(&instance).eccentricities();
            assert_eq!(oracle.as_deref(), Ok(found.as_slice()), "{}", entry.name);
            oracle_checks += 1;
        }
    }
    assert_eq!(oracle_checks, 4);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn the_closeness_manifest_holds_checked_results() {
    let name = "network-closeness";
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
    let manifest = Manifest::load(&path).unwrap();
    let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
    let cache = Cache::new(directory.clone());
    let (mut oracle_checks, mut harmonic_oracle_checks) = (0, 0);

    for entry in &manifest.instances {
        let adapter = crate::closeness_adapter(&entry.options).unwrap();
        assert_eq!(manifest.solver, adapter.solver().id);
        let file = cache.instance(entry).unwrap();
        let record = run(&adapter, &file, manifest.limits()).unwrap();
        let known = entry.known.as_ref().unwrap();
        assert_eq!(known.contradiction(&record), None, "{}", entry.name);

        let solution = record.solution.unwrap();
        let graph = read(&adapter, &file).unwrap();
        let instance = graph.instance().unwrap();
        let found = closeness::solve(&instance);
        let total = i64::try_from(found.distance_total()).unwrap();
        assert_eq!(solution.cost, CostValue::Integer(total.into()), "{}", entry.name);
        match &solution.certificate {
            ClosenessCertificate::Closeness { exact, .. } => {
                let expected: Vec<String> = found.as_slice().iter().map(ToString::to_string).collect();
                assert_eq!(exact, &expected, "{}", entry.name);
            }
            ClosenessCertificate::Harmonic { scores } => assert_eq!(scores, found.harmonic(), "{}", entry.name),
        }

        if instance.node_count() <= 40 {
            let matrix = DistanceMatrix::of(&instance);
            assert_eq!(found.as_slice(), matrix.closeness(), "{}", entry.name);
            oracle_checks += 1;
            // Large weights can give the exact sums denominators beyond i128.
            if let Some(harmonic) = matrix.harmonic_closeness() {
                // The module's rounding bound, n · 2⁻⁵², and the oracle's conversion.
                let tolerance = f64::from(instance.node_count() + 2) * f64::EPSILON;
                for (&score, exact) in found.harmonic().iter().zip(harmonic) {
                    let expected = exact.to_f64();
                    assert!((score - expected).abs() <= tolerance * expected, "{}", entry.name);
                }
                harmonic_oracle_checks += 1;
            }
        }
    }
    assert_eq!((oracle_checks, harmonic_oracle_checks), (8, 6));
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn the_betweenness_manifest_holds_checked_results() {
    let name = "network-betweenness";
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
    let manifest = Manifest::load(&path).unwrap();
    let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
    let cache = Cache::new(directory.clone());
    let mut oracle_checks = 0;

    for entry in &manifest.instances {
        let adapter = crate::betweenness_adapter(&entry.options).unwrap();
        assert_eq!(manifest.solver, adapter.solver().id);
        let file = cache.instance(entry).unwrap();
        let record = run(&adapter, &file, manifest.limits()).unwrap();
        let known = entry.known.as_ref().unwrap();
        assert_eq!(known.contradiction(&record), None, "{}", entry.name);

        // The cost is the largest betweenness of the certificate with three digits.
        let solution = record.solution.unwrap();
        let maximum = solution.certificate.nodes.iter().copied().fold(0.0, f64::max);
        let cost = (maximum * 1000.0).round() as i64;
        assert_eq!(solution.cost, CostValue::Integer(cost.into()), "{}", entry.name);

        // The oracle enumerates simple paths, which only the sparse 4 × 4 grid keeps few.
        if entry.name.starts_with("grid-digraph-4x4") {
            let graph = read(&adapter, &file).unwrap();
            let instance = graph.instance().unwrap();
            let found = betweenness::solve(&instance, &betweenness::Options::default()).unwrap();
            assert_eq!(solution.certificate.nodes, found.as_slice(), "{}", entry.name);
            let exact = network_oracles::betweenness(&instance).unwrap();
            // The module's rounding bound, (n + 3)² · 2⁻⁵³, and the oracle's conversion.
            let tolerance = f64::from((instance.node_count() + 3).pow(2)) * f64::EPSILON;
            let values = found.as_slice().iter().chain(found.edges());
            for (&value, expected) in values.zip(exact.nodes.iter().chain(&exact.edges)) {
                let expected = expected.to_f64();
                assert!((value - expected).abs() <= tolerance * expected, "{}", entry.name);
            }
            oracle_checks += 1;
        }
    }
    assert_eq!(oracle_checks, 1);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn the_pagerank_manifest_holds_checked_results() {
    let name = "network-pagerank";
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
    let manifest = Manifest::load(&path).unwrap();
    let adapter = PowerIteration::default();
    assert_eq!(manifest.solver, adapter.solver().id);
    let options = pagerank::Options::default();
    let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
    let cache = Cache::new(directory.clone());
    let mut oracle_checks = 0;

    for entry in &manifest.instances {
        let file = cache.instance(entry).unwrap();
        let record = run(&adapter, &file, manifest.limits()).unwrap();
        let known = entry.known.as_ref().unwrap();
        assert_eq!(known.contradiction(&record), None, "{}", entry.name);

        let solution = record.solution.unwrap();
        let CostValue::Integer(iterations) = solution.cost else {
            panic!("{} has a non-integer cost", entry.name);
        };
        let iterations = i64::try_from(iterations).expect("an i64 run records i64 costs");
        // The checksum ties this graph to the file, and it saves reading a large
        // file a second time, which takes seconds in a debug build.
        let graph = match &entry.source {
            Source::Gnm(generator) => LinkFile::Graph(generator.weighted_graph().unwrap().graph),
            Source::RingOfCliques(generator) => LinkFile::Graph(generator.weighted_graph().unwrap().graph),
            Source::DirectedGnm(generator) => {
                let digraph = generator.digraph().unwrap();
                let dangling = (0..digraph.node_count()).filter(|&node| digraph.out_arcs(NodeId::new(node)).is_empty());
                assert!(dangling.count() > 0, "{} has no dangling node", entry.name);
                LinkFile::Digraph(digraph)
            }
            _ => panic!("{} is not generated", entry.name),
        };
        let certificate = solution.certificate;
        assert!(certificate.converged, "{}", entry.name);
        let found = PageRank {
            scores: certificate.scores,
            iterations: u64::try_from(iterations).unwrap(),
            residual: certificate.residual,
            error_bound: certificate.error_bound,
            converged: certificate.converged,
        };
        assert_eq!(graph.links().check_pagerank(&options, &found), Ok(()), "{}", entry.name);

        if graph.links().node_count() <= 40 {
            let oracle = network_oracles::pagerank(graph.links(), &options).unwrap();
            let error: f64 = found
                .scores
                .iter()
                .zip(&oracle)
                .map(|(score, exact)| (score - exact).abs())
                .sum();
            assert!(error <= found.error_bound + 1e-12, "{}: {error}", entry.name);
            oracle_checks += 1;
        }
    }
    assert_eq!(oracle_checks, 2);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn the_eigenvector_manifest_holds_checked_results() {
    let name = "network-eigenvector";
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
    let manifest = Manifest::load(&path).unwrap();
    let adapter = ShiftedPowerIteration;
    assert_eq!(manifest.solver, adapter.solver().id);
    let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
    let cache = Cache::new(directory.clone());
    let mut oracle_checks = 0;

    for entry in &manifest.instances {
        let file = cache.instance(entry).unwrap();
        let record = run(&adapter, &file, manifest.limits()).unwrap();
        let known = entry.known.as_ref().unwrap();
        assert_eq!(known.contradiction(&record), None, "{}", entry.name);

        let certificate = record.solution.unwrap().certificate;
        assert!(certificate.converged, "{}", entry.name);
        let graph = read(&adapter, &file).unwrap();
        let links = graph.links();
        let found = Eigenvector {
            scores: certificate.scores,
            eigenvalue: certificate.eigenvalue,
            residual: certificate.residual,
            converged: certificate.converged,
            ..Eigenvector::default()
        };
        let checked = links.check_eigenvector(&found);
        assert!(checked.is_ok(), "{}: {checked:?}", entry.name);

        if links.node_count() <= 16 {
            let oracle = network_oracles::eigenvector(links).unwrap();
            let difference = (found.scores.iter().zip(&oracle.vector))
                .map(|(score, exact)| (score - exact).abs())
                .fold(0.0, f64::max);
            assert!(difference <= 1e-9, "{}: {difference}", entry.name);
            oracle_checks += 1;
        }
    }
    assert_eq!(oracle_checks, 2);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn the_katz_manifest_holds_checked_results() {
    let name = "network-katz";
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
    let manifest = Manifest::load(&path).unwrap();
    let adapter = KatzIteration::default();
    assert_eq!(manifest.solver, adapter.solver().id);
    let options = katz::Options::default();
    let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
    let cache = Cache::new(directory.clone());
    let mut oracle_checks = 0;

    for entry in &manifest.instances {
        let file = cache.instance(entry).unwrap();
        let record = run(&adapter, &file, manifest.limits()).unwrap();
        let known = entry.known.as_ref().unwrap();
        assert_eq!(known.contradiction(&record), None, "{}", entry.name);

        let solution = record.solution.unwrap();
        let CostValue::Integer(iterations) = solution.cost else {
            panic!("{} has a non-integer cost", entry.name);
        };
        let iterations = i64::try_from(iterations).expect("an i64 run records i64 costs");
        // The checksum ties this graph to the file, and it saves reading a large
        // file a second time, which takes seconds in a debug build.
        let graph = match &entry.source {
            Source::Gnm(generator) => LinkFile::Graph(generator.weighted_graph().unwrap().graph),
            Source::RingOfCliques(generator) => LinkFile::Graph(generator.weighted_graph().unwrap().graph),
            Source::DirectedGnm(generator) => LinkFile::Digraph(generator.digraph().unwrap()),
            _ => panic!("{} is not generated", entry.name),
        };
        let certificate = solution.certificate;
        let found = Katz {
            scores: certificate.scores,
            iterations: u64::try_from(iterations).unwrap(),
            residual: certificate.residual,
            error_bound: certificate.error_bound,
        };
        assert_eq!(graph.links().check_katz(&options, &found), Ok(()), "{}", entry.name);

        if graph.links().node_count() <= 40 {
            let exact = network_oracles::katz(graph.links(), &options).unwrap();
            let difference = (found.scores.iter().zip(&exact))
                .map(|(score, exact)| (score - exact).abs())
                .fold(0.0, f64::max);
            assert!(difference <= 1e-9, "{}: {difference}", entry.name);
            oracle_checks += 1;
        }
    }
    assert_eq!(oracle_checks, 2);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn the_hits_manifest_holds_checked_results() {
    let name = "network-hits";
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
    let manifest = Manifest::load(&path).unwrap();
    let adapter = HitsIteration;
    assert_eq!(manifest.solver, adapter.solver().id);
    let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
    let cache = Cache::new(directory.clone());
    let mut oracle_checks = 0;

    for entry in &manifest.instances {
        let file = cache.instance(entry).unwrap();
        let record = run(&adapter, &file, manifest.limits()).unwrap();
        let known = entry.known.as_ref().unwrap();
        assert_eq!(known.contradiction(&record), None, "{}", entry.name);

        let solution = record.solution.unwrap();
        let CostValue::Integer(iterations) = solution.cost else {
            panic!("{} has a non-integer cost", entry.name);
        };
        let iterations = i64::try_from(iterations).expect("an i64 run records i64 costs");
        // The checksum ties this graph to the file, and it saves reading a large
        // file a second time, which takes seconds in a debug build.
        let graph = match &entry.source {
            Source::Gnm(generator) => LinkFile::Graph(generator.weighted_graph().unwrap().graph),
            Source::DirectedGnm(generator) => LinkFile::Digraph(generator.digraph().unwrap()),
            _ => panic!("{} is not generated", entry.name),
        };
        let certificate = solution.certificate;
        let found = Hits {
            hubs: certificate.hubs,
            authorities: certificate.authorities,
            eigenvalue: certificate.eigenvalue,
            hub_residual: certificate.hub_residual,
            authority_residual: certificate.authority_residual,
            iterations: u64::try_from(iterations).unwrap(),
        };
        assert_eq!(graph.links().check_hits(&found), Ok(()), "{}", entry.name);

        if graph.links().node_count() <= 40 {
            let oracle = network_oracles::hits(graph.links()).unwrap();
            let difference = [(&found.hubs, &oracle.hubs), (&found.authorities, &oracle.authorities)]
                .into_iter()
                .flat_map(|(ours, theirs)| ours.iter().zip(theirs).map(|(ours, theirs)| (ours - theirs).abs()))
                .fold(0.0, f64::max);
            assert!(difference <= 1e-9, "{}: {difference}", entry.name);
            oracle_checks += 1;
        }
    }
    assert_eq!(oracle_checks, 2);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn the_louvain_manifest_holds_checked_results() {
    let name = "network-louvain";
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
    let manifest = Manifest::load(&path).unwrap();
    let adapter = Louvain::default();
    assert_eq!(manifest.solver, adapter.solver().id);
    let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
    let cache = Cache::new(directory.clone());
    let mut oracle_checks = 0;

    for entry in &manifest.instances {
        assert!(entry.known.is_none(), "{} claims a known value", entry.name);
        let file = cache.instance(entry).unwrap();
        let record = run(&adapter, &file, manifest.limits()).unwrap();
        assert_eq!(record.status, Status::Feasible, "{}", entry.name);

        let solution = record.solution.unwrap();
        // The checksum ties this graph to the file.
        let Source::PlantedPartition(generator) = &entry.source else {
            panic!("{} is not a planted partition", entry.name);
        };
        let graph = generator.graph().unwrap();
        let instance = Instance::unweighted((&graph).into()).unwrap();
        let modularity = instance.modularity(&solution.certificate, DEFAULT_RESOLUTION).unwrap();
        let scaled = i64::try_from(modularity.scaled).unwrap();
        assert_eq!(solution.cost, CostValue::Integer(scaled.into()), "{}", entry.name);

        if graph.node_count() <= 32 {
            let modularity = Objective::Modularity;
            let found =
                network_oracles::improving_move(&graph, None, &solution.certificate, modularity, DEFAULT_RESOLUTION);
            assert_eq!(found, None, "{}", entry.name);
            oracle_checks += 1;
        }
    }
    assert_eq!(oracle_checks, 1);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn the_leiden_manifest_holds_checked_results() {
    let name = "network-leiden";
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../benchmarks/{name}.toml"));
    let manifest = Manifest::load(&path).unwrap();
    let adapter = Leiden::default();
    assert_eq!(manifest.solver, adapter.solver().id);
    let directory: PathBuf = env::temp_dir().join(format!("campion-bench-{name}-{}", process::id()));
    let cache = Cache::new(directory.clone());
    let mut oracle_checks = 0;

    for entry in &manifest.instances {
        assert!(entry.known.is_none(), "{} claims a known value", entry.name);
        let file = cache.instance(entry).unwrap();
        let record = run(&adapter, &file, manifest.limits()).unwrap();
        assert_eq!(record.status, Status::Feasible, "{}", entry.name);

        let solution = record.solution.unwrap();
        // The checksum ties this graph to the file.
        let Source::PlantedPartition(generator) = &entry.source else {
            panic!("{} is not a planted partition", entry.name);
        };
        let graph = generator.graph().unwrap();
        let instance = Instance::unweighted((&graph).into()).unwrap();
        let modularity = instance.modularity(&solution.certificate, DEFAULT_RESOLUTION).unwrap();
        let scaled = i64::try_from(modularity.scaled).unwrap();
        assert_eq!(solution.cost, CostValue::Integer(scaled.into()), "{}", entry.name);
        let disconnected = network_oracles::disconnected_block(&graph, None, &solution.certificate);
        assert_eq!(disconnected, None, "{}", entry.name);

        if graph.node_count() <= 32 {
            let modularity = Objective::Modularity;
            let found =
                network_oracles::improving_move(&graph, None, &solution.certificate, modularity, DEFAULT_RESOLUTION);
            assert_eq!(found, None, "{}", entry.name);
            oracle_checks += 1;
        }
    }
    assert_eq!(oracle_checks, 1);
    fs::remove_dir_all(directory).unwrap();
}
