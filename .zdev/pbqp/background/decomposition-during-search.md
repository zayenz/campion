# Decomposition during search

Why and how Campion's exact search splits into independent components, at
the root and at search nodes. This note adapts decomposition during search
(DDS; Mann, Tack and Will 2007, cpkb
`2007-mann-decomposition-during-search-for-propagation-base`) from solution
counting in a propagation solver to PBQP branch and bound. User decision,
2026-11-23: design DDS now, with the root split as its depth-0 case, instead
of a root-only split followed by a separate decision.

## 1. Why now: the second Loom report

On 2026-11-23 the outside user behind the layout-selection report
(summarised in the layout-generator task, pbqp-123) sent a second package
measured at `82cc6db`. Its instance files stay out of the repository. The
package's legal-prefix components are the residual components after
singleton conditioning and splitting, done on the caller's side. Measured on
`b49d111`, M1 Max, one run at a time, one-minute load 13–44 (measured under
load):

| GPT-OSS component-00 (12,024 nodes) | Result at 60 s | Nodes | Time |
|---|---|---:|---:|
| `pbqp.dfs_bab_wdeg_edac` (default) | incumbent 48,838, bound 26,897 | 319,541 | 60 s |
| `pbqp.dfs_bab_wdeg_edac_dee` | incumbent 48,838, bound 26,897 | 250,728 | 60 s |
| `pbqp.hbfs_wdeg_edac` | incumbent 44,842, bound 28,433 | 199,628 | 60 s |
| `pbqp.dfs_bab_wdeg_vac` | optimal 44,842 | 227 | 2.3 s |
| `pbqp.dfs_bab_wdeg_edac_rii` | optimal 44,842 | 1 | 1.9 s |

Over all 40 legal-prefix components with a 10 s limit, RII proves all 40
and the default 39; the next hardest, Llama component-00, takes the default
2,058 nodes and 0.56 s and RII one node and 0.08 s.

The instances are chains around a few hubs (pbqp-123's context: about 85%
of nodes have degree 2). Why the default fails is not established. R0 and
RI already eliminate pendant chains and tree-shaped components at each
propagation fixpoint, so independent chains left after fixing a hub do not
by themselves explain repeated search. What remains are cycles and
interconnected cores, which RII shortens and the default does not. The
hypothesis for pbqp-088 to test is that, below a hub decision, the residual
graph falls into several such cores, and plain depth-first branch and bound
multiplies their search: a poor choice in one core is retried under every
choice in the others. RII's root proof shows only that degree-2
elimination suffices here, not that fragmentation is the cause.

## 2. What DDS is

DDS adds one step to depth-first search: after propagation, if the current
problem's constraint graph has two or more connected components, solve
them separately and combine the results (an AND node), instead of
branching over their union (an OR node). The check runs at every node, so
it uses independence that propagation and search reveal. Counting
multiplies component counts, and enumeration combines partial solutions.
The search heuristic is unchanged, so dynamic orderings keep working.

The paper's evaluation is on counting, with search trees 5 to 680 times
smaller on graph colouring and runtime gains below that. Its discussion
(§8) adds that first experiments with a DDS extension of branch and bound
"show much smaller benefits than for counting", as did AND/OR branch and
bound. Optimization prunes with a bound that a combined search already
shares, so the redundancy DDS removes is smaller. The measurement in
pbqp-088 and the DDS task's benchmark decide whether the gain is real here.

## 3. The lessons, adapted to PBQP branch and bound

1. **Check after propagation.** In DDS, assigned variables and entailed
   constraints leave the graph. In PBQP a decided node is fixed, and the
   default's reductions R0, RE and RI remove nodes and edges: R0 eliminates
   a node without live edges, RI one with a single live edge, and RE
   disconnects an edge whose live reparametrised entries share one finite
   cost. Under EDAC, projection exposes a separable edge,
   C(a, b) = u(a) + v(b), as constant, and RE removes it. The optional RII
   and RM also eliminate nodes but create replacement edges. Components are
   those of the live graph at the node's propagation fixpoint.
2. **Decompose only when it pays.** DDS folds solved single-variable
   components into another component and splits only when at least two
   components have an undecided variable. The prototype's speedup fell
   short of its tree reduction because it rebuilt the constraint graph at
   every node; incremental maintenance was the stated fix. In Campion the
   observer events (working/events.rs, including `NodeEliminated` and
   `EdgeDisconnected`) and the engine's forward change feed
   (working/feed.rs, `GraphChange`, including `EdgeCreated` and
   `EdgeDisconnected` but no node elimination) report forward changes only.
   Undo emits no inverse changes, and a `HistoryToken` invalidates cached
   history, so an incremental component cache must handle created edges,
   edge generations and restoration, or rebuild after a backtrack. pbqp-088
   measures what a check costs.
3. **Order components fail-first.** DDS applies the variable heuristic to
   the whole problem and explores first the component holding the chosen
   variable, so a failure is found in the first component. In branch and
   bound a component fails when it is infeasible or cannot beat its budget.
4. **Give every component a budget, and keep outcomes apart.** This step
   is not in DDS, which only counts, but comes from AND/OR branch and bound
   (Marinescu and Dechter 2005, cpkb
   `2005-marinescu-and-or-branch-and-bound-for-graphical-models`). With
   incumbent U, the node's constant c₀ (counted once, outside every
   component) and lower bounds lbⱼ of the other components, component i,
   the first included, can improve the incumbent only below
   U − c₀ − Σⱼ≠ᵢ lbⱼ. A proved sibling replaces its lbⱼ by its optimum and
   tightens the others' budgets. A component search has four outcomes that
   must stay distinct:
   - **infeasible:** no assignment at all, which closes the AND node and
     may make the original instance infeasible;
   - **optimal:** an optimum with a witness;
   - **cutoff:** a proof that nothing beats the budget, a lower bound that
     closes the AND node under the current incumbent but says nothing about
     feasibility;
   - **interrupted:** a limit stopped it, leaving its best bound and
     witness, if any.

   Today `Dfs::finish` reports an exhausted search without an incumbent as
   infeasible, which is wrong for a component searched below a budget: it
   may have assignments above the budget.
5. **Make the split a branching choice, but not only that.** Gecode's DDS
   is a branching that restricts the variable heuristic to one component
   per branch, and for a CSP propagate(P)|X̂ = propagate(P|X̂). Campion's
   propagation is not component-local in that sense: unary projection's
   `prune_reaching` revisits nodes across the graph when c₀ rises or the
   cutoff falls, and `SearchState::propagate` takes one whole-state
   cutoff. Restricting node selection to a component is the starting
   mechanism. The AND step must also define how a component's budget maps
   to the state's c₀ and cutoff, how bounds and pruning in one component
   affect its siblings, when a component is complete, and how state is
   restored between siblings. Working on one graph without copies remains
   the aim, but its correctness rests on that contract.
6. **Choose orderings that create splits.** The paper's hybrid selects the
   variable of highest degree and breaks ties with the problem's own
   heuristic; it found many decompositions without hurting fail-first. Cut
   vertices and small separators are stronger choices. Degree-first can
   conflict with dom/wdeg and with last conflict, so it needs measuring.
   Breaking dom/wdeg ties by degree is a weaker, Campion-specific variant.
7. **Combine witnesses carefully.** dfs.rs offers only complete
   assignments today. A global incumbent exists only when every component
   has a checked witness extending the current path. The composed cost is
   c₀ plus the components' best costs, and an interrupted or cut-off
   component adds its lower bound to the AND node's bound.

## 4. Interactions to settle in the design

- **wdeg and last conflict.** Edge weights stay global, so conflicts
  learned in one component still guide the rest; the last-conflict node
  counts only if it lies in the current component.
- **HBFS and the parallel portfolio.** An open list of OR nodes cannot hold
  AND nodes directly; BTD-HBFS keeps an open list per cluster. Components
  are natural parallel work. A first version keeps HBFS and the portfolio
  on the unsplit search.
- **Warm starts, assumptions and value ordering.** These are maps from
  original node IDs and restrict to each component unchanged. Assumptions
  that conflict across a split are found before it, at the root.
- **Discrepancy limits.** A limit on the whole search's discrepancies has
  no obvious meaning per component, so such solves keep the unsplit search,
  as pbqp-131 does at the root, unless the docs show the meaning is kept.
- **Cancellation.** A component finishing must not trigger the global stop
  signal (pbqp-131's context).
- **Proofs.** VeriPB needs the composed bound derived from the components'
  bounds. Proof mode keeps the unsplit search until a proof task designs
  the composition, as pbqp-131 does at the root.
- **Caching.** DDS does not cache. Caching a component's result under its
  boundary assignment, as BTD and AND/OR search with context caching do,
  is a separate step, worth it only if the same components recur under
  equal boundaries. The brief's dropped "AND/OR branch and bound" entry
  concerns static pseudo-tree search with caching, as in daoopt, not
  dynamic decomposition.

## 5. Plan

- pbqp-131 builds the split and composition at the root as a reusable
  AND-node step: shared budget, fail-first component order, the four
  component outcomes, composed status, bounds and witnesses.
- pbqp-088 measures fragmentation during search, the cost of the component
  check and the effect of a degree-first ordering, on the pairwise,
  compiler and generated layout tracks.
- The DDS task (pbqp-132) applies the AND node at search nodes, registered at
  experimental, and measures it; s5b-study (pbqp-089) decides promotion.
- A separate task (pbqp-133) evaluates RII at the root and during search, and VAC, as
  default candidates on the same tracks; s5b-study consumes its result.
