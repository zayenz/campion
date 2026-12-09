//! Hand-built event streams for paths of the log that real solves rarely
//! reach: HBFS's, whose proofs the tier-1 checker replays in the default
//! tests and VeriPB does under `just veripb`, and a lexicographic move whose
//! fold breaks an order fact.

#[path = "../../../tests/proof_check/mod.rs"]
mod proof_check;

use std::fs;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::process::Command;

use campion_core::{Bound, Lex, Outcome, Solution};

use super::ProofLog;
use crate::exact::Strategy;
use crate::model::{Instance, NodeId};
use crate::proof::encoding::Encoding;
use crate::proof::{LoggedCost, ProofError};
use crate::search::Decision;
use crate::search::events::{RootOutcome, SearchEvent, SearchEventKind, SearchObserver};
use crate::working::{CostMove, DecisionId, Event, EventKind, Explanation, InferenceId, Observer, WorkerId};

/// The incumbent's cost, which prunes the restored dive.
const TOP: i64 = 15;

/// Returns the decisions on node 2 that branch from the parked node B to
/// the restored base: an assignment and a removal.
fn bases() -> [Decision; 2] {
    let node = NodeId::new(2);
    [
        Decision::Assign { node, option: 1 },
        Decision::Remove { node, option: 0 },
    ]
}

fn kernel<C: LoggedCost>(log: &ProofLog<'_, Vec<u8>, C>, kind: EventKind<'_, C>) {
    let mut observer = log;
    Observer::observe(
        &mut observer,
        Event {
            worker: WorkerId(0),
            is_recomputation: false,
            kind,
        },
    );
}

fn search<C: LoggedCost>(log: &ProofLog<'_, Vec<u8>, C>, kind: SearchEventKind<'_, C>) {
    let mut observer = log;
    SearchObserver::observe(
        &mut observer,
        SearchEvent {
            worker: WorkerId(0),
            kind,
        },
    );
}

/// Sends the removal of `option` of `node` by a decision, at c₀ `constant`
/// and with reparametrised unary cost `unary`.
fn decide(log: &ProofLog<'_, Vec<u8>, i64>, node: usize, option: usize, constant: i64, unary: i64) {
    kernel(
        log,
        EventKind::OptionRemoved {
            node: NodeId::new(node),
            option,
            inference: InferenceId::ANY,
            explanation: Explanation::Decision { id: DecisionId::new(0) },
            constant,
            unary,
        },
    );
}

/// Sends the move of `amount` from every unary cost of `node` into c₀.
fn project(log: &ProofLog<'_, Vec<u8>, i64>, node: usize, amount: i64) {
    let node = NodeId::new(node);
    kernel(log, EventKind::CostMoved(CostMove::UnaryProjected { node, amount }));
}

/// Returns the model and the proof of a stopped HBFS solve whose restored
/// dive prunes both branches of its base by the floor alone, and the bounds
/// that the proof concludes.
///
/// The instance has no edges and unary costs [0, 10], [0, 10], [0, 5] and
/// [0, 0], and a seed solution of cost 15. The root dive removes option 0
/// of node 0, so A, the node below the root, takes in a move, and assigns
/// option 0 of node 1, so B, below A, shares A's D. The dive then parks B, A
/// and the root, and the search restores `base` below B with the stored
/// bound 15, which reaches the incumbent. Its replay leaves node 2's cost
/// unprojected, so the base opens with c₀ 10, and its own C refutes
/// nothing: the base's clause must come from B's bound, through B's D
/// derived again from the root's and A's.
fn ancestor_floor_proof(base: Decision) -> (String, String, (Option<i128>, Option<i128>)) {
    let mut builder = Instance::builder();
    for costs in [vec![0, 10], vec![0, 10], vec![0, 5], vec![0, 0]] {
        builder.add_node(costs).unwrap();
    }
    let instance = builder.build().unwrap();
    let encoding = Encoding::new(&instance, &[]).unwrap();
    let mut opb = Vec::new();
    encoding.write(&mut opb).unwrap();
    let log = ProofLog::start(&encoding, Vec::new(), Strategy::Hbfs, false, NonZeroU32::MIN).unwrap();

    let solution = [1, 0, 1, 0];
    search(
        &log,
        SearchEventKind::Solution {
            cost: TOP,
            assignment: &solution,
        },
    );
    SearchObserver::observe_root(&mut &log, RootOutcome::Stable);

    let [n0, n1, n2, n3] = [0, 1, 2, 3].map(NodeId::new);
    let to_a = Decision::Remove { node: n0, option: 0 };
    let to_b = Decision::Assign { node: n1, option: 0 };
    let a_path = [to_a];
    let b_path = [to_a, to_b];
    let base_path = [to_a, to_b, base];
    let sibling = match base {
        Decision::Assign { node, option } => Decision::Remove { node, option },
        Decision::Remove { node, option } => Decision::Assign { node, option },
    };
    let open = |path, node, constant| SearchEventKind::Open {
        path,
        node,
        constant,
        upper_bound: TOP,
    };
    let branch = |path, decision, bound, constant| SearchEventKind::Branch {
        path,
        decision,
        bound,
        constant,
        upper_bound: TOP,
    };
    let suspend = |path, decision, bound, constant| SearchEventKind::Suspend {
        path,
        decision,
        bound,
        constant,
        upper_bound: TOP,
    };
    let park = |path, constant| SearchEventKind::Park {
        path,
        constant,
        upper_bound: TOP,
    };
    let prune = |decision| SearchEventKind::Prune {
        path: &base_path,
        decision,
        bound: TOP,
        constant: 10,
        upper_bound: TOP,
    };

    // The root dive, down to B.
    search(&log, open(&[], n0, 0));
    search(&log, branch(&[], to_a, 10, 0));
    decide(&log, 0, 0, 0, 0);
    project(&log, 0, 10);
    search(&log, open(&a_path, n1, 10));
    search(&log, branch(&a_path, to_b, 10, 10));
    decide(&log, 1, 1, 10, 10);
    search(&log, open(&b_path, n2, 10));

    // The dive reaches its backtrack limit and suspends every branch left.
    search(&log, suspend(&b_path, base, TOP, 10));
    search(&log, suspend(&b_path, sibling, 10, 10));
    search(&log, park(&b_path, 10));
    search(&log, suspend(&a_path, Decision::Remove { node: n1, option: 0 }, 20, 10));
    search(&log, park(&a_path, 10));
    search(&log, suspend(&[], Decision::Assign { node: n0, option: 0 }, 0, 0));
    search(&log, park(&[], 0));

    // The restore replays from the root, but leaves node 2's cost 5 in its
    // unary cost.
    search(
        &log,
        SearchEventKind::Restore {
            path: &b_path,
            decision: base,
            bound: TOP,
            upper_bound: TOP,
        },
    );
    decide(&log, 0, 0, 0, 0);
    project(&log, 0, 10);
    decide(&log, 1, 1, 10, 10);
    decide(&log, 2, 0, 10, 0);
    search(&log, open(&base_path, n3, 10));
    search(&log, prune(Decision::Assign { node: n3, option: 0 }));
    search(&log, prune(Decision::Remove { node: n3, option: 0 }));
    search(
        &log,
        SearchEventKind::Close {
            path: &base_path,
            constant: 10,
            upper_bound: TOP,
        },
    );

    let outcome = Outcome::Feasible {
        solution: Solution::new(solution.to_vec(), TOP).unwrap(),
        bound: Some(Bound::from(0)),
    };
    let proof = log.finish(&outcome).unwrap();
    let (opb, proof) = (String::from_utf8(opb).unwrap(), String::from_utf8(proof).unwrap());
    let bounds = proof_check::check(&opb, &proof).unwrap_or_else(|error| panic!("{base:?}: {error}\n{proof}"));
    (opb, proof, bounds)
}

#[test]
fn a_floor_prune_is_refuted_through_a_parked_ancestor() {
    for base in bases() {
        let (_, _, bounds) = ancestor_floor_proof(base);
        assert_eq!(bounds, (Some(0), Some(i128::from(TOP))), "{base:?}");
    }
}

/// One node with costs [1, 0] and [1, 2]: the proof's weights are 3 and 1.
/// A projection of [0, 10] leaves the live residual [1, −10], which the
/// kernel's order keeps non-negative and the fold takes to −7, so the
/// cleanliness that the root's bound rests on fails and the log stops.
#[test]
fn a_move_that_the_fold_leaves_negative_stops_the_log() {
    let mut builder = Instance::builder();
    builder.add_node(vec![Lex::new([1, 0]), Lex::new([1, 2])]).unwrap();
    let instance = builder.build().unwrap();
    let encoding = Encoding::new(&instance, &[]).unwrap();
    let log = ProofLog::start(&encoding, Vec::new(), Strategy::Dfs, false, NonZeroU32::MIN).unwrap();
    let node = NodeId::new(0);
    let amount = Lex::new([0, 10]);
    kernel(&log, EventKind::CostMoved(CostMove::UnaryProjected { node, amount }));
    SearchObserver::observe_root(&mut &log, RootOutcome::Stable);
    let outcome = Outcome::<_, _, ()>::Unknown { bound: None };
    assert!(matches!(log.finish(&outcome), Err(ProofError::FoldReach)));
}

#[test]
#[ignore = "needs VeriPB; run `just veripb`"]
fn veripb_accepts_a_floor_prune_refuted_through_a_parked_ancestor() {
    let veripb =
        PathBuf::from(std::env::var_os("VERIPB").expect("VERIPB must name the VeriPB binary; run `just veripb`"));
    let directory = std::env::temp_dir().join(format!("campion-pbqp-ancestor-floor-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    for (index, base) in bases().into_iter().enumerate() {
        let (opb, proof, _) = ancestor_floor_proof(base);
        let model = directory.join(format!("{index}.opb"));
        let proof_file = directory.join(format!("{index}.pbp"));
        fs::write(&model, opb).unwrap();
        fs::write(&proof_file, proof).unwrap();
        let output = Command::new(&veripb).arg(&model).arg(&proof_file).output().unwrap();
        assert!(
            output.status.success(),
            "{base:?}: {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    fs::remove_dir_all(&directory).unwrap();
}
