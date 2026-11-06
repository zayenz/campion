# Weighted blossom: specification for an independent implementation

This document is all you need to write the core of Campion's weighted matching
solver. It states the mathematics, the contract with the code that stays, and the
constraints. It says what must be true, and why. How the data is laid out and how the
control flow runs are yours to decide.

You know Rust and the published literature. Read these if you want more than is here:

- J. Edmonds, Paths, trees, and flowers, Canadian Journal of Mathematics 17, 1965.
- J. Edmonds, Maximum matching and a polyhedron with 0,1-vertices, Journal of Research of
  the National Bureau of Standards 69B, 1965.
- Z. Galil, Efficient algorithms for finding maximum matching in graphs, ACM Computing
  Surveys 18(1), 1986.
- H. N. Gabow, Implementation of algorithms for maximum matching on nonbipartite graphs,
  PhD thesis, Stanford, 1973, and E. L. Lawler, Combinatorial Optimization: Networks and
  Matroids, 1976, chapter 6, for the O(n³) bookkeeping.

Do not look at any other implementation of this algorithm, in any language, including
any in this repository's history.

## 1. What you are writing

The crate `campion-graph` has a module `matching`. Its file
`crates/campion-graph/src/matching/weighted_blossom.rs` stays. It checks input, applies
the range rule, collects results and finds the barrier. It declares `mod search;` and
`mod tree;` and imports `search::{Mode, Search}`.

You write the module `search` under
`crates/campion-graph/src/matching/weighted_blossom/`, and any private helper modules
you want. Section 9 gives its exact interface. If you do not want a module called
`tree`, change that one `mod` line and nothing else in `weighted_blossom.rs`.

The public tests stay and are the acceptance tests (section 13). Do not change them.

## 2. The problem

### 2.1 Terms

Let G be a multigraph with n nodes and m edges. Each edge has a weight w(e) of a type
`C: HalvableCost`, which is `i64` or `f64` in practice.

An edge is **usable** if its two ends differ and its weight is not infinite. Other edges
do not exist as far as the solver goes: a self-loop is inert, and an infinite weight
means the edge is absent. Parallel usable edges stay distinct, each with its own id.

A **matching** is a set of usable edges of which no two share a node. A node with no
matched edge is **free**. Its **mate**, if it has one, is the other end of its matched
edge.

The solver has two modes.

- **Maximum weight.** Find a matching M of greatest w(M), of any size.
- **Maximum cardinality.** Among matchings with the most edges, find one of greatest
  w(M). Size counts usable edges alone.

Weights may be negative or zero.

### 2.2 Duals, in doubled units

The linear programme behind Edmonds' theorem has a variable u(v) for each node and a
variable z(B) ≥ 0 for each odd set B of at least three nodes. Node duals of integer
weights can be half-integers, so the solver stores:

- **d(v) = 2u(v)**, the doubled node dual.
- **z(B)**, the blossom dual, *not* doubled.

For a usable edge e = ab, its **slack** in doubled units is

    π(e) = d(a) + d(b) + 2·Σ{ z(B) : B holds both a and b } − 2·w(e)

which is twice the slack u(a) + u(b) + Σz − w of the textbook. An edge is **tight** if
π(e) = 0. All steps of the duals below are in the units of d. A step of δ moves d by δ and
a top-level blossom's z by δ, which is the textbook's ε = δ/2 on u and 2ε on z.

The solver only ever needs π for edges whose ends lie in different top-level blossoms,
where the sum is empty and π(e) = d(a) + d(b) − 2w(e). It never compares an edge inside
a top-level blossom.

### 2.3 Blossoms

A **blossom** is a set of nodes with this structure. A single node is a trivial blossom
and has no z. A non-trivial blossom B is an odd cycle of k ≥ 3 **children**
B₀, B₁, …, B₍ₖ₋₁₎, each itself a blossom, whose node sets partition B. Consecutive
children, cyclically, are joined by a **cycle edge**, which is one particular usable edge with
one end in each child. Parallel edges make "particular" matter.

B₀ is the **base child**. The **base** of B is the base of B₀, and the base of a trivial
blossom is its node. The cycle edges B₁B₂, B₃B₄, …, B₍ₖ₋₂₎B₍ₖ₋₁₎ are matched, and the two ends of
each are the bases of the children they join. The cycle edges B₀B₁, B₂B₃, …, B₍ₖ₋₁₎B₀ are
unmatched.

So every node of B but its base has its mate inside B, and M holds exactly (|B| − 1)/2
edges inside B, the most an odd set allows. Call this **fullness**. The base's mate lies
outside B, or the base is free.

The live blossoms form a **laminar family**: two are disjoint, or one lies strictly inside
the other. A blossom with no parent is **top-level**. A laminar family of odd sets of at
least three nodes on n nodes has at most (n − 1)/2 members, so a pool of n non-trivial
blossoms is more than enough.

### 2.4 What optimality takes

These are the conditions that the checker `weighted_check.rs` tests, with f the dual that
a free node must carry:

1. z(B) ≥ 0 on every blossom.
2. π(e) ≥ 0 on every usable edge, with π(e) = 0 on every matched edge.
3. f ≤ 0, f ≤ u(v) on every node, and u(v) = f on every free node.
4. Every blossom with z > 0 is full.

Write D* for Σu + Σz(|B| − 1)/2. Conditions 1 and 2 bound the weight of any matching N
by the duals of the nodes it covers plus Σz(|B| − 1)/2. Each node N leaves free has
u ≥ f. So w(N) ≤ D* − f(n − 2|N|). M reaches that bound by conditions 2, 3 and 4, so
w(M) − w(N) ≥ 2f(|M| − |N|). As f ≤ 0, M is at least as heavy as every matching at least
as large as itself.

- **Maximum weight** takes f = 0 and every u ≥ 0, so the difference is at least zero
  whatever |N| is. M is a matching of greatest weight.
- **Maximum cardinality** takes f = min(0, lowest u), and u may be negative. The duals
  then say nothing about size. The method must reach maximum size by its own stopping
  rule, and the code that stays proves that with a barrier.

## 3. Invariants

These hold between any two atomic actions of the solve, where an atomic action is one
of: growing, closing, augmenting, expanding, or one dual step. Let M₀ = max(0, greatest
usable weight), and D the sum of all steps so far.

- **I1 Feasibility.** π(e) ≥ 0 on every usable edge.
- **I2** z(B) ≥ 0 on every live blossom.
- **I3 Tightness.** Every matched edge and every cycle edge of every live blossom is tight.
- **I4 Structure.** The live blossoms are laminar and have the structure of 2.3, in
  particular fullness, whatever their z.
- **I5 Free nodes.** Every free node has d = M₀ − D, and every node has d ≥ M₀ − D. All
  free nodes therefore share one dual, which is the lowest of all.

The solve starts with M empty, no non-trivial blossoms, every d(v) = M₀ and D = 0. Then
π(e) = 2M₀ − 2w(e) ≥ 0 on every usable edge, and all the invariants hold. M₀ is never
below zero, so u ≥ 0 at the start, as maximum weight needs. All duals start equal
deliberately: section 6 needs it, and so do I5 and the range rule.

## 4. The primal-dual method

The solve is a sequence of **stages**. A stage builds a forest of alternating trees, moves
the duals as needed, and ends either by augmenting M along one path or by finding that
nothing more can be gained. The second kind is the last stage.

### 4.1 Labels and the forest

During a stage every top-level blossom is **even**, **odd** or **unlabelled**. A node's
status is that of its top-level blossom. The forest satisfies:

- Each tree has a root: an even top-level blossom whose base is free. **Every** blossom
  with a free base is a root of the forest in every stage.
- An even blossom that is not a root has a parent, which is an odd blossom. They are
  joined by a matched edge, from the even blossom's base to the odd blossom's base.
- An odd blossom has a parent, which is an even blossom, joined by a tight unmatched edge.
  The end of that edge inside the odd blossom is its **entry**. It has exactly one
  child, the even blossom that holds the mate of its base.
- So the tree path from the root to any blossom alternates, and an even blossom lies at
  even distance. Every node of an even blossom can be reached from a free node by an
  alternating path of even length that uses tight edges.
- An unlabelled top-level blossom has a matched base, because a free base would make it
  a root, and its mate lies in another unlabelled top-level blossom. Unlabelled blossoms
  come in matched pairs.

At the start of a stage all labels and all forest structure are discarded, along with
any record of least slacks. Then each blossom with a free base becomes an even root.
If there is no free node, the forest is empty. The reason for discarding is that the
forest is defined relative to M. An augmentation breaks alternation on its path, and
nothing about the old forest is worth the trouble of repairing. The O(n² + m) budget of
a stage pays for rebuilding it.

Rooting every free node at once, with one δ for all trees, is not an optimisation. It is
what keeps I5, which the final condition on free nodes needs, and it is what section 6
and the range rule rest on. A one-tree-at-a-time search does not meet this specification.

### 4.2 Examining even nodes

Every node of an even blossom must be **examined** once in the stage: all its usable
edges are looked at. Take an edge from an even node s to a node y in a different top-level
blossom.

If the edge is not tight, it goes into the least-slack records of section 7.

If it is tight, what happens depends on y.

- **y is unlabelled:** grow (4.3).
- **y is even, in the same tree:** close a blossom (4.4).
- **y is even, in another tree:** augment (4.5).
- **y is odd:** the forest does not change, because the edge's slack cannot change while
  the labels stand. But if y lies inside a non-trivial odd blossom, this must be
  remembered for 4.7.

A dual step is legal only when every even node has been examined. Its size is a minimum
over all relevant edges, and an edge not yet seen could be driven negative. Before any
positive step, no tight edge may join an even node to an unlabelled node, or to a
different even top-level blossom.

A node becomes even at most once in a stage and stays even until the stage ends, so
examination costs O(m) a stage. Nothing outside the stage undoes this: even blossoms are
never expanded during a stage.

### 4.3 Growing

Let e = sy be tight, with s even and y in an unlabelled top-level blossom C. Then C becomes
odd, with entry y and parent the blossom of s. Its base is matched, by the forest rules,
and its mate t lies in an unlabelled blossom C′. C′ becomes even, the child of C, and
all its nodes become due for examination.

The reason is that the alternating path from the root to s extends across e, through C
from y to its base along the even side of C's cycle, and across the matched edge to t. So
every node of C′ is at even distance from a free node.

### 4.4 Closing a blossom

Let e = st be tight, with s and t even, in distinct top-level blossoms of the same tree.
Let A be the nearest common ancestor of their blossoms in the tree. A is even, because
an odd blossom has one child, so paths can only part at an even one. The tree paths from A
to s's blossom and from A to t's blossom, with e, form a cycle of top-level blossoms.
Each path has even length, so the cycle has an odd number of members, at least three.

These members become the children of a new top-level blossom B:

- A is the base child, and the base of B is the base of A.
- The cycle edges are the tree edges on the two paths, and e. All are tight. The matched
  edges of the paths are exactly the alternate cycle edges that 2.3 requires, so B is well
  formed.
- z(B) = 0, so no slack of any edge changes.
- B is even and takes A's place in the tree: A's parent, if any, is now B's, and every
  blossom that hung from a member of the cycle now hangs from B. If A was a root, B is.
- The former odd members are now even, so their nodes become due for examination.

The reason B is even as a whole: any node of a former odd member can now be reached at
even distance from the root by going round the cycle the other way. Closing costs O(|B|)
and at most O(n) for the bookkeeping of section 7.

A node of a blossom being merged keeps all its inner structure. Children stay as
blossoms with their z.

### 4.5 Augmenting

Let e = st be tight, with s and t even, in different trees. Then the tree path from one
root to s, then e, then the tree path from t to the other root, expanded through the
blossoms on it, is an augmenting path. Flip it. M grows by one, two free nodes are now
matched, and the stage ends.

Every newly matched edge is e, a tree edge or a cycle edge, so I3 holds. Flipping needs an
operation on blossoms.

**Re-basing.** To make v the base of a non-trivial blossom B: let Bᵢ be the child of B
holding v. If Bᵢ is the base child, re-base it at v. Otherwise walk the side of the cycle
from Bᵢ to B₀ that has an even number of cycle edges. These cycle edges alternate, starting with a
matched one and ending with an unmatched one. Flip all of them, setting the mates of
both ends of each newly matched one. Each child on that side but Bᵢ is now matched through
a cycle edge, so re-base it at that cycle edge's end inside it. Re-base Bᵢ at v. Children off that side keep their matching and their bases. Then
Bᵢ becomes the base child, and v the base. The cycle and its cycle edges do not change.

Re-basing a trivial blossom does nothing. Re-basing touches disjoint subtrees, so the
order of the work does not matter. It must run on an explicit stack.

To flip the leg from an even node s to its root, with s about to be matched outward:
find what the tree says above s's top-level blossom, then re-base that blossom at s and
set s's mate. If the blossom is a root, stop: its free base is now s, or is matched inside.
Otherwise it has an odd parent Y, with entry y and tree edge py from an even node p.
Re-base Y at y, match y with p, and continue from p in the same way. Read tree relations
before re-basing if yours depend on bases.

After augmenting, I4 holds for every blossom on the path, with its new base. A blossom
keeps its z and its fullness whichever base it has. So I1 to I5 all survive.

### 4.6 The dual step

When all even nodes are examined and the stage has not ended, change the duals. With one
δ ≥ 0 for the whole forest:

- every node of an even top-level blossom: d ← d − δ;
- every node of an odd top-level blossom: d ← d + δ;
- every non-trivial even top-level blossom: z ← z + δ;
- every non-trivial odd top-level blossom: z ← z − δ;
- unlabelled nodes, unlabelled blossoms and all blossoms below top level: no change.

Consider any usable edge. If its ends share a top-level blossom, the z term cancels the
two node moves, so π stays. Otherwise:

| Ends of the edge | Change in π |
|---|---|
| even, even | −2δ |
| even, unlabelled | −δ |
| even, odd | 0 |
| unlabelled, unlabelled | 0 |
| odd, unlabelled | +δ |
| odd, odd | +2δ |

So every matched edge and every tree edge keeps its slack, because each joins an even and
an odd blossom, or two unlabelled ones, or lies inside a blossom. I3 holds. Only two
classes of edge lose slack, and only odd blossoms lose z. That gives the limits on δ:

- **δ₁** = the lowest d over all nodes. **Maximum weight only.** It stops the free nodes at
  a dual of zero.
- **δ₂** = the least π(e) over edges from an even node to an unlabelled node.
- **δ₃** = half the least π(e) over edges between two distinct even top-level blossoms.
- **δ₄** = the least z(B) over non-trivial odd top-level blossoms.

δ is the smallest of those that exist. I1 holds by δ₂ and δ₃, and I2 by δ₄. I5 holds
because every free node is even in every stage and so takes every step. Note the units:
the textbook form, in units of u, halves z for δ₄ and halves the slack for δ₃. Here d is
doubled, so δ₃ keeps its half of a doubled slack and δ₄ is plain z.

Then act on the term that was smallest. Steps of size zero are normal.

- **δ₁:** see 4.9.
- **δ₂:** the chosen edge is tight, so grow along it (4.3).
- **δ₃:** the chosen edge is tight, so close (4.4) or augment (4.5).
- **δ₄:** the chosen blossom has z = 0, so expand it (4.7).

Act on the chosen edge itself, at once, and do not re-examine its tail. Rechecking the
whole adjacency of the tail for each action costs degree time every time, which breaks the
bound of section 7 on multigraphs. The other edges at that tail are already in the records.

A step lowers the dual objective Σu + Σz(|B| − 1)/2 by δ/2 for each tree, since each tree
has one more even than odd blossom and each even blossom loses δ/2 and each odd gains
δ/2, whatever its size. That is why the method makes progress in the primal-dual sense.

### 4.7 Expanding an odd blossom during a stage

A top-level odd blossom B with z(B) = 0 stands in the way, because the forest cannot
reach its other nodes while it is contracted, and its z cannot fall further. It has to
open. Let y be its entry, sy its tree edge, and Bᵢ the child that holds y.

B goes. Its children become top-level, each with its own z, and with no label yet. z(B) = 0,
so no slack changes. Then labels are restored.

Take the side of the cycle from Bᵢ to the base child B₀ with an even number of cycle edges, as
in re-basing. Call its children C₀ = Bᵢ, C₁, …, C₂ᵣ = B₀. If Bᵢ is the base child, then
r = 0. The cycle edges on this side alternate, matched first, so the side continues the
alternating tree from s:

- C₀ is odd, with parent s's blossom, tree edge sy and entry y.
- Each C₂ⱼ₊₁ is even, with parent C₂ⱼ, through the matched cycle edge between them. Its nodes
  become due for examination.
- Each C₂ⱼ for j ≥ 1 is odd, with parent C₂ⱼ₋₁, through the unmatched cycle edge between them,
  whose end in C₂ⱼ is its entry.
- C₂ᵣ = B₀ is odd. The base of B was its base, so the even child of B stays in the tree
  and is now the child of C₂ᵣ.

Each cycle edge is tight by I3. It stays tight now that z(B) = 0 has left its sum.

A non-trivial odd child may have z = 0 itself. It then opens through a step of size zero,
so nested blossoms unwind one level at a time, each by its own step. Nothing special is
needed, but each level must leave a correct entry.

The children off that side are an even number, matched in pairs by cycle edges. No alternating
path from a root reaches them through the cycle, so they become **unlabelled**.

**Relabelling.** While B was odd, an edge from an even node to a node y′ inside B kept
constant slack, and it may be tight (4.2). Once the child holding y′ is unlabelled, that is
a tight edge from an even node to an unlabelled node, and the next positive step would
drive its slack negative. So before any positive step, every such edge must be followed,
as in 4.3: the child holding y′ goes odd with entry y′, and its matched partner goes even.
If the pair already has its labels, there is nothing to do, and a tight edge into a child
that went even is found when that child's nodes are examined.

The same goes for positive slack. A node that falls out of an odd blossom needs its
least-slack edge from the even nodes to be known at once for δ₂, and scanning the even
nodes again would break the bound. So the records of section 7 must cover nodes inside
odd blossoms too. A per-node record that keeps the least-slack edge from any examined
even node, with zero allowed, serves both purposes: the relabelling then needs no code of
its own, because a child with a zero-slack record gives δ₂ = 0, and the next step grows
along that edge. Either that or an explicit relabelling pass is acceptable.

The tree relation must stay right across this. Anything that refers to B, such as the
parent of B's even child, must now refer to C₂ᵣ, and s's blossom loses B as a child and
gains C₀.

Only odd blossoms expand during a stage, and only at z = 0. A blossom closed in this stage
is even, so it cannot expand in this stage.

### 4.8 The end of a stage that augmented

After an augmentation, the stage's labels still say which top-level blossoms were even.
Expand every top-level blossom that was even in this stage and has z = 0. Its children
become top-level. Then do the same for any non-trivial child that has z = 0, and so on
down, on an explicit stack. No relabelling is needed, because all labels are about to go.

The reason: a blossom with z = 0 adds nothing to any slack or to the dual objective, so
removing it keeps every invariant. Contraction is justified only by a positive dual, or
by the tree that made it, in the stage now over. Removing it gives back the use of the
edges inside it. Validity does not depend on this, but it is the method as published and
it is required here. Blossoms with z > 0 stay, at any depth, and keep their fullness
through the re-basing of 4.5.

Odd and unlabelled blossoms are not touched here, even with z = 0. A later stage will
open such a blossom by a step of size zero, if it goes odd.

### 4.9 How the solve ends

A stage that does not augment is the last. Its end differs by mode.

**Maximum weight.** δ₁ is always a candidate if n ≥ 1. When δ₁ is the smallest term,
apply it and stop. All free nodes now have d = 0 by I5, so u = 0 on them and u ≥ 0
everywhere, and conditions 1 to 4 of 2.4 hold with f = 0. If no node is free the forest
is empty, δ₁ moves nothing, and the stage stops at once. I5 had every d ≥ 0 already.

**Maximum cardinality.** δ₁ does not exist, because u may go negative: that is the point
of the mode. It is the same problem as adding a huge constant to every weight, which
drops u ≥ 0 and leaves only one common dual on free nodes. The stage ends when **no
candidate is left**: no edge from an even node to an unlabelled node, no edge between
even top-level blossoms, and no non-trivial odd top-level blossom. Then M has maximum
size. Let A be the odd nodes, each trivial. Each even top-level blossom is an odd
component of G − A, with no usable edge leaving it except into A, and each tree has one
more even blossom than odd, so the even blossoms outnumber A by the number of free nodes.
By the Tutte-Berge formula no matching is larger.

Finish that stage with a **closing step** of δ = max(0, lowest d over all nodes). This
makes condition 3 hold with f = min(0, lowest u). With no candidates, the only slacks in
play are constant or rising, so any δ ≥ 0 is feasible. If the free nodes' common dual is
positive, the step takes it to zero. If it is zero or negative, the step is zero and free
nodes already hold the lowest dual, by I5. With no free nodes, the step moves nothing.

The closing step takes the free duals only down to zero, and never further. A step any
larger would break the range rule (section 10).

The stage that ends the solve is not followed by the stage-end expansion of 4.8. It makes
no observable difference, because only blossoms with z > 0 are reported.

A stage with no free nodes still counts as a stage. The solve therefore always ends with
a stage that does not augment, and runs one stage more than it has augmentations. With
n = 0 it runs none.

### 4.10 Ties

Correctness allows any choice among equal terms and among equal edges. Results must be
deterministic, so fix a rule that depends only on the input.

Use this rule:

1. Among equal terms, the end of the solve (δ₁) comes first, then δ₄, then δ₃, then δ₂.
2. Among equal δ₂ edges, take the one whose unlabelled end has the lowest node id.
3. Among equal δ₃ edges or equal δ₄ blossoms, take the first in any fixed order.
4. A record replaces its edge only on strictly less slack.

Stopping first saves work that cannot gain anything. Taking an even-to-even edge before
growing is sensible because it closes a blossom or augments now, where growing only
lengthens a tree. The order of examination, and the order of arcs in it, are free. Rule 2
has no mathematical reason. It is one fixed choice, and section 13 says why this one.

## 5. Worked examples

Use these as first tests of your own understanding. All duals are doubled node duals.

**Path 0-1-2-3, weights 1, 10, 1.** M₀ = 10, so d = (10, 10, 10, 10), and the slacks are
18, 0, 18. All nodes are even roots. Edge 1 is tight and joins two trees: augment.

- *Maximum weight.* Stage 2 has roots 0 and 3, and 1 and 2 are unlabelled. δ₁ = 10 and
  δ₂ = 18, so δ = 10 and the solve ends with d = (0, 10, 10, 0), matching edge 1.
- *Maximum cardinality.* There is no δ₁, so δ = 18 and d = (−8, 10, 10, −8). Edges 0 and 2
  are tight. Grow along edge 0: node 1 goes odd and node 2 even. Edge 2 now joins node 2
  to the root 3 in another tree, tightly: augment. M = {0, 2}, of weight 2. Stage 3 has no
  free nodes and ends at once. Three stages, no blossoms.

**Triangle with all weights 2.** M₀ = 2, so d = (2, 2, 2) and every edge is tight. The
first stage augments on one edge, say 0-1. In stage 2 node 2 is the root. It grows along a
tight edge to 0, so 0 goes odd and 1 even. The edge 1-2 is tight and in one tree: close
a blossom with base 2. In maximum weight mode, the only candidate is δ₁ = 2. The result
is d = (0, 0, 0) and z = 2: every edge has π = 0 + 0 + 2·2 − 4 = 0, node 2 is free with
u = 0, and the blossom is full.

## 6. Why doubled duals keep integers exact

**Claim.** On integer weights, every d, z and δ is an integer, and δ₃ halves an even
number. So `half` is exact, and scale 2 is enough.

**Proof.** By induction over the dual steps. At the start every value is an integer.
Suppose all values are integers when a step is chosen. δ₁, δ₂ and δ₄ are then integers.
For δ₃, note that on a tight edge xy, d(x) + d(y) = 2w − 2Σz is even, so x and y have
equal parity. Every even node is joined to its tree's free base by a path of tight edges:
tree edges and cycle edges, by I3. So every even node has the parity of a free node. All free
nodes hold M₀ − D, by I5, so all even nodes in all trees share one parity. For an edge ab
between two even top-level blossoms, π = d(a) + d(b) − 2w is then even, and δ₃ is an
integer. Each step adds integers. ∎

This needs both that all duals start equal, and that one δ serves all trees. Separate
starting values, or separate δ per tree, break the common parity. Unlabelled nodes can
have the other parity, which is why δ₂ is not halved and must not be.

`i64::half` panics on an odd value. So a δ₃ candidate must really be an edge between two
even nodes in different top-level blossoms when it is read. A stale record is a crash here,
and on `f64` a silent loop or a broken dual.

## 7. Complexity

**Required:** O(n(n² + m)) time and O(n + m) memory, on multigraphs, for every solve.

**Why the time is reachable.** There are at most n/2 + 1 stages, as each stage but the last
adds an edge to M. A stage must cost O(n² + m). Within a stage:

- Each node is examined once, for O(m) in all.
- A blossom or node goes odd at most once in a stage, because it stops being odd only by
  being absorbed into an even blossom, or by expanding. Only blossoms present at the start
  of the stage can expand, because blossoms closed in the stage stay even. So growing and
  expanding happen O(n) times.
- Each close turns at least one odd blossom even, so there are O(n) closes.
- So there are O(n) dual steps, including those of size zero, since each ends in one of
  these actions or ends the stage.

So each dual step, and each action, may cost O(n), and the total over a stage of work
that depends on degree must stay O(m). Computing a step means finding δ₂ and δ₃ in O(n),
without looking at edges. Applying a step directly to all d and z costs O(n), which fits.
Keep it simple: no lazy offsets are needed.

**δ₂.** Keep, for each node y outside the even blossoms, a least-slack edge from an
examined even node to y. Updating it costs O(1) per edge looked at, and reading the minimum
over nodes in unlabelled blossoms costs O(n).

It stays right as the duals move. All edges from even nodes into one node y change slack
at the same rate, whatever y's status: unchanged while y is odd, falling by δ while
unlabelled. So the order among them never changes, and only newly examined even nodes can
beat the record. That holds across y falling out of an odd blossom too, as 4.7 needs.

**δ₃.** Keep, for each even top-level blossom, its least-slack edge to any other even
top-level blossom. The minimum over blossoms costs O(n). The difficulty is closing. When
blossoms merge, edges between them become internal and vanish, so the new blossom's
least-slack edge cannot be found from its children's single least-slack edges. And it
may not be found by looking at all edges of its nodes each time, which would cost O(m)
per close.

The published answer is that each even blossom X keeps a summary: for each other even
top-level blossom Y that X has an edge to, one least-slack edge between them. All edges
between two even blossoms lose slack at the same rate, so the summary stays right as the
duals move. To close, combine the children's summaries, keeping one edge per other even
blossom, and take its minimum. That costs the total length of the children's summaries,
plus O(n) to collect by neighbour. Each summary has at most n entries, and each blossom
is merged away at most once in a stage, so closes cost O(n²) a stage.

A blossom that has not been in a close this stage may have no summary yet. Build one from
the edges of its nodes the first time it is merged. That reads each node's edges once a
stage, for O(m) in all. This includes former odd children, which have no summary at all.

It is enough that each pair of even blossoms joined by an edge is covered from at least
one side, and that all the edges between that pair are represented by one of least slack.
A blossom that turns even after X's summary was built covers its edges to X from its own
side, when its nodes are examined or when it is itself first merged.

**Memory.** n × n arrays are out. Each summary entry is an edge seen from one end, whose
node lies in that blossom, and a node has one top-level blossom. So the summaries of all
blossoms together hold at most 2m entries, and O(n + m) memory is enough. With that bound
they can live in a preallocated pool (section 8).

**Other costs.** Mapping a node to its top-level blossom must be O(1), since examination
and each candidate do it. Updating that map costs O(|B|) per close and per expansion,
which is O(n) per action. Finding a nearest common ancestor or tracing a leg of the tree
costs O(length) ≤ O(n). Telling "same tree" from "different trees" is O(n) or better.

Flipping and re-basing happen once a stage, so up to O(n²) for them is within budget.

## 8. Campion's constraints

- **No allocation once warm.** After a solve has warmed a `Search`, `run` allocates nothing
  on a graph with no more nodes and no more edges than it has seen, including smaller
  graphs. So all capacity is reserved at the start of `run`, from n alone or from m alone,
  to the worst case for that size: never grown on demand during a solve, never sized by
  what an earlier solve happened to use, never sized from a product or a sum of n and m,
  and never from the largest degree. A workspace may have seen its most nodes and its most
  edges in two different solves. A graph that uses a stack or list more deeply than the
  last one must not grow it, so reserve the limit. `for_each_blossom` is outside this rule
  and may allocate.
- **No recursion.** Blossoms nest up to about n/2 deep, and tests solve a graph nested about
  a thousand deep. Everything that walks the nesting needs an explicit stack or a loop:
  listing a blossom's nodes, re-basing, stage-end expansion, updating the node-to-blossom
  map, reporting blossoms. The stacks are reserved as above.
- **No hash order.** No hash maps or sets. Nothing depends on addresses or time.
- **Deterministic.** The result is a function of the graph, the weights and the mode alone.
  A warm workspace must return what a fresh one returns, down to the order of the
  blossoms and of their nodes, because tests compare whole `Duals` values. So `run`
  resets everything, including the order in which blossom slots are handed out.
- **Generic over `HalvableCost`.** Use only `plus`, `minus`, `half`, `ZERO`, `is_infinite`
  and comparisons. Double a weight as `w.plus(w)`. There is no multiplication and no
  conversion from integers. `plus` and `minus` saturate, so a value that reached the end
  of the range would silently become "forbidden": see section 10. `minus` panics on an
  infinite right-hand side, so never use `INFINITY` as a stand-in in arithmetic. `Option`
  is the honest way to say "no candidate".
- **Ids.** `run` needs n < 2³¹, which `confirm_input` enforces so that 2n fits a `u32`.
  Numbering nodes 0 to n − 1 and non-trivial blossoms n to 2n − 1 fits that and gives
  one index space, but no id crosses the interface.
- **Graph access.** `Graph::node_count`, `edge_count`, `ends(edge)`, `edges()`,
  `head(arc)`, `arcs(node)`. Arcs of edge e are its two directions, `arc.rev()` is the
  other one and `arc.edge()` the edge. The tail of an arc is `graph.head(arc.rev())`.
  `graph.arcs(node)` gives the arcs leaving `node`, sorted by head then arc id, and a
  self-loop gives both of its arcs, so filter on usability.
- **Style.** Follow the repository's guidance: keep it simple, no abstraction that does not
  earn its place, and doc comments in plain prose. The module header should cite Edmonds
  and Galil as its sources and name no implementation.

## 9. The interface with the code that stays

`weighted_blossom.rs` uses exactly this, from `search`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    MaximumWeight,
    MaximumCardinality,
}

#[derive(Debug, Clone)]
pub(super) struct Search<C> { /* yours */ }

impl<C> Default for Search<C> { /* an empty state; written by hand, as C need not be Default */ }

impl<C: HalvableCost> Search<C> {
    pub(super) fn run(&mut self, graph: &Graph, weights: &[C], mode: Mode);
    pub(super) fn mates(&self) -> &[Option<ArcId>];
    pub(super) fn into_mates(self) -> Vec<Option<ArcId>>;
    pub(super) fn usable_edges(&self) -> &Mask;
    pub(super) fn doubled_nodes(&self) -> &[C];
    pub(super) fn for_each_blossom(&self, visit: impl FnMut(Vec<NodeId>, C));
    pub(super) fn stages(&self) -> u64;
    pub(super) fn blossoms(&self) -> u64;
}
```

`WeightedMatchingWorkspace<C>` derives `Debug` and `Clone` over a `Search<C>`, so `Search`
must have them. `weighted_blossom.rs` holds no other assumption about `Search`.

**`run`** solves from nothing, whatever an earlier call left. Its preconditions come from
`confirm_input`, which has already passed: `weights` has one entry per edge, each valid,
and each usable weight is in range. `run` cannot fail. The weight of an edge that is not
usable may be anything valid, including `i64::MIN`, `i64::MAX - 1` or `+∞` on a self-loop,
so test usability first and do no arithmetic on such a weight. Do not double it, do not
let it into M₀.

**`mates`** has one entry per node after a solve. `Some(arc)` is the arc leaving that node
along its matched edge, so `graph.head(arc.rev())` is that node and the mate's entry is
`Some(arc.rev())`. `None` means free. Which of two parallel edges is matched shows in the
arc. **`into_mates`** gives up the same data.

`collect_result` turns this into edges through `arc.is_forward()`, so each matched edge
must appear from both ends, consistently.

**`usable_edges`** returns a mask of one flag per edge, showing exactly the usable edges.
`find_barrier` runs Edmonds' algorithm on it, seeded with the result, so every matched edge
must be shown. `Mask` is `crate::Mask`. `Mask::showing_all(0)` makes an empty one,
`reset(len)` reuses its storage and shows all, and `hide(index)` hides one.

**`doubled_nodes`** has the final d(v), one per node, in the state after the last step.

**`for_each_blossom`** calls `visit` once for each live non-trivial blossom with z > 0, at
any depth, including those inside a blossom whose z is zero, with all of its nodes
through every level, each once, and its z. Blossoms with z = 0 are left out. They
constrain nothing, and condition 4 does not cover them. Order is free, but deterministic.
The family reported is the one the final duals belong to.

**`stages`** is how many stages the last solve ran, including the last, which did not
augment. So it is the size of the matching plus one, or zero for n = 0. **`blossoms`** is
how many blossoms the last solve closed, each counted when closed, including those
expanded later and those closed afresh on the same nodes. Each stage adds at most one
augmentation, so do not run several augmentations in a stage.

Before any solve, `mates` and `doubled_nodes` are empty, `for_each_blossom` calls nothing,
and `stages` and `blossoms` are zero. A refused input never reaches `run`, so a refusal
leaves the previous result alone with no effort from you.

The result of `run` must meet section 2.4 on `i64`, with these exact outcomes:

- `MaximumWeight`: every d ≥ 0 and d = 0 on every free node, every z ≥ 0, every matched edge
  tight, every blossom reported full, and no usable edge with negative slack.
- `MaximumCardinality`: the same, except that d may be negative, and every free node has
  d = min(0, lowest d). M has maximum size among matchings of usable edges.

## 10. What the range rule relies on

`confirm_input` refuses weights unless kW is finite, where W is the largest magnitude of a
usable weight and k is 16n rounded up to a power of two. Its doc comment gives the
derivation, and that derivation stays. It holds for your code only if all of the
following do. Each is a property of the method above. Treat each as a hard requirement.

1. **Start.** Every d starts at M₀ = max(0, largest usable weight), so M₀ ≤ W, and z = 0 at
   birth. The doubled weight is 2w.
2. **One step, all trees.** One δ ≥ 0 at a time, moving each d by at most δ, in the signs of
   4.6, and each top-level z by exactly δ. So M₀ − D ≤ d ≤ M₀ + D and z ≤ D.
3. **Free nodes take every step.** Each free node is even from the start of every stage,
   so d = M₀ − D on it. This is step 1 of the derivation, and with feasibility it gives
   step 3: while a larger matching exists, D ≤ nW.
4. **Alternating paths.** Steps 2, 3 and 5 of the derivation sum duals along alternating
   paths. They need I1, I2, I3, and the fullness of I4 with only the base's mate outside.
5. **Birth and death at zero.** A blossom is closed with z = 0 and removed only with z = 0.
   This makes d(x) + Σ{z(B) : x in B} rise only while x is a trivial odd top-level node.
6. **Labels last.** A trivial top-level odd node keeps a label until its stage ends: it
   stays odd, or becomes even by a close. A node loses its label only by lying in an
   off-path child of an expanding odd blossom, and such a node was not top-level before.
7. **Tree paths are tight.** Every even node of the last stage has a tight alternating path
   of even length from a free root, ending with its own matched edge.
8. **No step without an action.** Every δ is the true minimum of 4.6, so it ends with an edge
   going tight or a z reaching zero, or it ends the solve. Do not step further than the
   minimum, and do not add steps of your own.
9. **The closing step.** Maximum cardinality's closing step is exactly max(0, lowest d), and
   there is no stop at d = 0 before that. Maximum weight stops at δ₁, so D ≤ M₀ there.

From these, D ≤ (4n + 2)W, |d| ≤ (4n + 3)W, z ≤ (4n + 2)W, and any doubled slack lies
within (8n + 8)W, all below kW. The total weight of a matching, which `collect_result`
sums, is at most nW/2. Saturation would be silent, so keep every intermediate within that
envelope: the core should only ever form 2w, d(a) + d(b), that minus 2w, half of a slack,
d ± δ and z ± δ. In particular do not sum z down a chain of blossoms in the core, and do
not form weights plus large offsets. A running total of D would fit, but nothing needs it.

The checks of `WeightedInstance` read your duals with the same envelope, so these bounds
protect them too.

## 11. The subtle cases, gathered

Most are covered above. This is the list to go through when reviewing your own code.

- **Odd expansion inside a stage:** only at z = 0, only top-level, and with the forest
  repaired as in 4.7. Its base child stays odd and keeps the tree below.
- **Zero-dual expansion at stage end:** only after an augmentation, even blossoms only,
  going down through children with z = 0 (4.8).
- **Relabelling after expansion:** tight edges into off-path children are followed before
  any positive step, and positive slacks into them are already known (4.7).
- **Nesting:** an expansion opens one level. Its children keep their z and can go odd,
  even or unlabelled in their own right. Re-basing goes down through every level on the
  path. An odd child with z = 0 expands next by a step of size zero. An even or odd child
  can hold nodes with stale per-node facts from an outer expansion, so check that a fact
  you read still applies.
- **Tree relations and blossom identity:** a relation that names a blossom goes stale when
  that blossom is absorbed by a close or removed by an expansion. A relation that names
  edges or nodes, resolved through the current top-level blossom, does not. Choose
  either, but make it right. A blossom slot reused in the same stage must have no state
  left from its last use.
- **Parallel edges:** a cycle edge, a tree edge and a mate each name one specific edge. Summaries
  keep one edge per neighbouring blossom, whatever the multiplicity.
- **Self-loops and infinite weights:** skipped in every scan, and they never count towards
  M₀. See section 9 for out-of-range weights on them.
- **An edge inside one top-level blossom:** skip it. Its slack needs z terms that the core
  does not sum, and it cannot be used. Test this for each edge, since a close during an
  examination can change the answer for the next edge at the same node.
- **A matched base:** an unlabelled blossom always has a matched base, because any blossom
  with a free base is a root. An even blossom's base is matched upward, unless it is a root.
  The base of a closed blossom is the base of the nearest common ancestor, and a root's base
  stays free. Re-basing a root at s frees nothing, because the old base gets matched inside.
- **Zero weights:** a zero weight at M₀ = 0 is tight at the start, and is followed like
  any other edge. Slack comparisons make no exception for weight zero.
- **All negative weights:** M₀ = 0, so d starts at 0. In maximum weight, δ₁ = 0 stops the
  solve once examination is done, and a negative edge has positive slack, so it is never
  matched. In maximum cardinality, d goes negative and negative edges are taken as size
  requires.
- **No usable edges or no nodes:** `run` must handle n = 0 and m = 0. With n = 0 no stage
  runs. With n ≥ 1 and no usable edge, one stage runs and ends with no candidates beyond δ₁
  or a closing step of zero, and d stays at M₀ = 0.
- **Isolated nodes:** a free node with no edges is a tree of its own, and it takes every
  step. It forces nothing, but I5 holds on it, and the checker reads its dual.

## 12. `f64`

On `f64` every comparison sees rounded values, and the invariants hold only approximately.
What must still hold exactly is that a solve ends, and returns a valid matching. Validity
and termination have to be structural, and must never rest on a slack having a particular
value.

- **Tightness test.** An edge counts as tight if π is not positive. On `i64` π is never
  negative, and on `f64` it can be.
- **Candidates are structural.** Whether a candidate exists depends on labels and edges,
  never on the value of a slack. So maximum cardinality ends only when no candidate is
  left, which is a fact about the graph and the forest.
- **A chosen edge is acted on.** The edge a step chose is tight by decision. Grow, close or
  augment along it without testing its slack, however much rounding left. Likewise a tree
  edge or cycle edge stays one whatever its computed slack. If a test could refuse the chosen
  edge, the same δ of zero would be chosen for ever. Nothing more is needed: a tightness
  flag per edge is not required, because an edge that rounding leaves slightly positive
  simply becomes a candidate with a tiny δ.
- **Clamp the step.** A rounded slack can make the minimum negative. Apply max(δ, 0) to the
  duals, and still act on the chosen term. Otherwise z could go negative and even nodes
  rise.
- **Every action consumes something.** A growth labels a blossom that had no label, a close
  removes top-level blossoms, an expansion removes a blossom, an augmentation ends the
  stage. So a stage has O(n) actions whatever the arithmetic does, and there are at most
  n/2 + 1 stages. A candidate must be current when it is read, as section 6 says. A stale
  record that is chosen and then ignored is a hang.
- **No exactness checks.** No debug assertion on slack, parity or sign may fire on `f64`.
  `half` on `f64` does not check parity. Do not write code that asserts it for all `C`.
- **δ₁ over all nodes.** In exact arithmetic the lowest d is on the free nodes. Taking it
  over all nodes means maximum weight keeps d ≥ 0 even when rounding leaves another node
  lower than the free ones.
- **Free nodes stay identical.** Updating every d directly gives each free node the same
  sequence of operations, so they stay bitwise equal. The checker compares them exactly.
- **z = 0 is exact.** The stage-end test is z == 0, and a z with a rounding residue simply
  stays. An expansion chosen by δ₄ goes ahead without testing z again.
- **No NaN.** kW finite means no infinities enter, so inf − inf cannot occur.

Integer-valued weights with kW below 2⁵³ take the same path as `i64`, because every value is
an integer that `f64` holds. Tests require those results to match `i64` results in weight
and to pass the checker. On other floats the matching must be valid, and tests require
the weight within 1e-9 of the optimum for small weights, and maximum cardinality's size
to be exact.

## 13. Acceptance

The acceptance tests are `crates/campion-graph/tests/weighted_blossom.rs`, the weighted
cases in `crates/campion-graph/tests/matching_allocation.rs`,
`crates/campion-graph/tests/perfect_matching.rs`, and the checker in
`crates/campion-graph/src/matching/weighted_check.rs`, which you must not relax. A test in
`campion-bench` also requires a solve of its generated ring-of-cliques instances to close a
blossom. Run `just rust`, and `just check` before you call it done. Debug builds matter:
tests at the limit of the range run there.

What they demand, beyond what is above:

- Named hard shapes in both modes, with exact matchings, unique in each case, and under
  permutation of nodes and edges.
- Agreement with brute force on small multigraphs with negative, constant and absent
  weights, and at the very limit of the range.
- The checker passing on random graphs of 1000 nodes and 10000 edges, and on bipartite
  graphs against the assignment solver.
- A ladder nested about a thousand deep, solved in both modes, with at least 500 levels of
  positive blossoms still in the certificate, and an augmentation through the whole nest.
- Equal results for a warm and a fresh workspace, and for repeated solves.

One test depends on ties. `named_cases_close_blossoms` asserts that three named cases close
at least one blossom and run more than one stage. One of them,
`test_nested_s_blossom_expand`, has correct runs that close no blossom at all, because
several edges tie at a step, and growing from one of them first reaches the optimum with
no close. The rule of 4.10 closes one there, whichever order examination takes. If this
test alone fails while everything else passes, look at your tie rule before anything
else. It does not mean the solve is wrong, and the test must not be edited.
