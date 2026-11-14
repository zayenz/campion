+++
schema_version = 1
id = "pbqp-063"
key = "portfolio"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
slice = "parallel"
blocked_by = ["pbqp-059", "pbqp-061"]
+++
# Run a portfolio of workers sharing the incumbent

## Outcome

An exact solve can run an ordered list of worker configurations on threads that share the incumbent, with a text form in the registry, as benchmark configuration `pbqp.portfolio`, and stops with a proved result when one worker exhausts its search.

## Context

D12 in `brief.md` settles the portfolio: an ordered list of worker values truncated by the thread count, each naming its strategy and options, phase eligibility and smallest thread count, held in the D6 registry with a text form so experiments need no rebuild and no enum per experiment; long-lived workers; diversity from restart policy and value choice. The shared, versioned incumbent with offer-before-prune already exists (`crates/campion-pbqp/src/search/incumbent.rs`, pbqp-034), as do `Send` search state and per-worker observer events carrying a worker id (D19). [portfolio-lessons.md](../background/portfolio-lessons.md) §1 explains the false-optimality defects to avoid: a worker may claim exhaustion only for a search pruned with bounds read from the incumbent, and work limits add up across workers. The thread count is a PBQP solve input, like the discrepancy limit of D7, not a change to `campion_core::Limits`. Read the [parallel slice](../slices/parallel.md).

## Boundaries

- Proof mode refuses any configuration with more than one worker (D12, S7 for merged proofs).
- Only the incumbent is shared here; shared root removals wait for open question 16.
- No global mutable state; one-thread runs use the same mechanism.

## Done when

- [x] Exact inputs take a thread count, and a worker list with a parsed and printed text form selects the workers; `pbqp.portfolio` names a default list of existing configurations, including an HBFS worker and a restart worker, with distinct seeds.
- [x] The solve stops when a worker exhausts its search, reports the incumbent as optimal or the instance as infeasible only on that basis, and otherwise reports the best bound the workers prove.
- [x] The exact-search oracle checks run the portfolio with 1, 2 and 4 threads, and a stress test with many short runs finds no wrong optimum or infeasibility.
- [x] Manifests run `pbqp.portfolio` at 1, 2, 4 and 8 threads on the gap and compiler manifests, with proven optima agreeing with toulbar2.

## Validation

- Run `just check`.
- Run `just bench` and `just crosscheck-toulbar2` on the new manifests from a clean checkout, on the M1 Max with one run at a time.

## Result

Exact inputs take a thread count (Inputs::threads), and exact::portfolio runs an ordered worker list on scoped threads that share the incumbent. search::Control replaces Budget and holds the shared start, the node count summed over workers and the stop flag. Only a worker that exhausted its search can make the solve report Optimal or Infeasible; otherwise the result carries the best lower bound any worker proved. Worker 0 runs inline and owns the observer, and the other workers send their events over a channel. Portfolio has a text form, ID(key=value,...), parsed with FromStr and printed with Display; Config::from_id and a NAMED table resolve ids. FromStr/Display was chosen over serde because it needs no dependency and works without the formats feature. The default list has 8 workers: DFS with each of the three RN seeds, HBFS, a Luby worker printed as pbqp.dfs_bab_wdeg_edac(seed=none,strategy=luby:1000), and other existing configurations. No two workers share an RN seed. Only three seeds exist, so workers 4-8 run with seed=none and start from the shared incumbent. There is no RNG yet, so 'distinct seeds' means distinct RN heuristic seeds. Phase eligibility is left out because only one phase exists; the parser refuses unknown keys, so pbqp-076 can add a phase key later. Shared root removals still wait on open question 16. Proof logging refuses more than one thread with ProofError::Parallel, and the C++ bridge arm is unreachable. Bench gains pbqp.portfolio with options threads and workers, and there are 8 manifests, pbqp-{gap,compiler}-portfolio-{1,2,4,8}. One-thread runs keep the sequential node counts (CELAR6-SUB1 171171), and 146 proof files from 73 runs are byte-identical. At 60 s (PAR2 counts an unproved instance as 120 s), every thread count solves gap 8/8 and compiler 25/30. Gap PAR2 is 45.1/40.4/45.7/53.8 and compiler PAR2 606.5/604.9/616.6/621.4 at 1/2/4/8 threads, against DFS at 41.2 and 613.1. The runs went on a 10-core machine at load 100-650, so the thread-scaling numbers are not informative.

Validation:

- cargo fmt check, just check (Rust, 523 Python tests, 6 C++ tests), clippy on campion-pbqp across feature sets, and git diff --check passed. just bench ran on all 8 portfolio manifests one at a time with 0 contradictions. just crosscheck-toulbar2 found 0 MISMATCH on all 8; the only UNPROVEN lines are time-limited instances (gap CELAR6-SUB1; compiler 5, plus sqlite3VdbeExec at 1 thread under load ~500). The proof byte-identity check covered 78 runs against 4505488. The independent Codex verifier passed on the first round: it reran the campion-pbqp release tests, the campion-bench tests, clippy (workspace and no-default-features), fmt and diff check, and confirmed the manifests, the cross-check logs and the byte-identical proofs.
