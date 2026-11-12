use super::{NotATree, RootedTree};
use crate::{Graph, NodeId};

/// A description of a tree that is the same for two trees exactly when they are
/// isomorphic, from [`rooted_canonical_form`] or [`canonical_form`].
///
/// Forms can be compared, sorted and hashed, so they also group many trees into
/// isomorphism classes. Only forms of the same function are comparable: the rooted
/// form of a tree hung from one of its centres need not equal its unrooted form.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CanonicalForm(Vec<u32>);

/// Returns whether some bijection from the nodes of `a` to those of `b` maps edges to
/// edges and `a_root` to `b_root`, or [`NotATree`] if either graph is not a tree.
///
/// Panics if a graph has no node of its root.
pub fn rooted_isomorphic(a: &Graph, a_root: NodeId, b: &Graph, b_root: NodeId) -> Result<bool, NotATree> {
    Ok(rooted_canonical_form(a, a_root)? == rooted_canonical_form(b, b_root)?)
}

/// Returns whether some bijection from the nodes of `a` to those of `b` maps edges to
/// edges, or [`NotATree`] if either graph is not a tree.
pub fn isomorphic(a: &Graph, b: &Graph) -> Result<bool, NotATree> {
    Ok(canonical_form(a)? == canonical_form(b)?)
}

/// Returns the canonical form of `tree` hung from `root`, by the algorithm of Aho,
/// Hopcroft and Ullman, or [`NotATree`] if `tree` is not a tree.
///
/// Level by level from the deepest, each node gets the sorted labels of its children
/// as its key, and then the rank of its key among the distinct keys of its level as
/// its label. Nodes on one level share a label exactly when their subtrees are
/// isomorphic. The form lists, per level, its node count and its keys in sorted
/// order. This takes O(n log n) time for n nodes.
///
/// - A. V. Aho, J. E. Hopcroft and J. D. Ullman, The Design and Analysis of Computer
///   Algorithms, Addison-Wesley, 1974, section 3.2.
///
/// Panics if the graph has no node `root`.
pub fn rooted_canonical_form(tree: &Graph, root: NodeId) -> Result<CanonicalForm, NotATree> {
    let tree = RootedTree::new(tree, root)?;
    let levels = Levels::new(&tree);
    let mut labels = vec![0; tree.order.len()];
    let mut form = Vec::with_capacity(3 * tree.order.len());
    for depth in (0..levels.nodes.len()).rev() {
        let level = &levels.nodes[depth];
        let keys = level_keys(&tree, &levels, &labels, depth);
        let mut ranked: Vec<usize> = (0..level.len()).collect();
        ranked.sort_by(|&first, &second| keys[first].cmp(&keys[second]));

        form.push(level.len() as u32);
        let mut label = 0;
        for (rank, &index) in ranked.iter().enumerate() {
            if rank > 0 && keys[index] != keys[ranked[rank - 1]] {
                label += 1;
            }
            labels[level[index].index()] = label;
            form.push(keys[index].len() as u32);
            form.extend_from_slice(&keys[index]);
        }
    }
    Ok(CanonicalForm(form))
}

/// Returns, per node of the level at `depth`, the sorted labels of its children.
fn level_keys(tree: &RootedTree, levels: &Levels, labels: &[u32], depth: usize) -> Vec<Vec<u32>> {
    let mut keys = vec![Vec::new(); levels.nodes[depth].len()];
    for &child in levels.nodes.get(depth + 1).into_iter().flatten() {
        let parent = tree.parents[child.index()];
        keys[levels.positions[parent.index()]].push(labels[child.index()]);
    }
    keys.iter_mut().for_each(|key| key.sort_unstable());
    keys
}

/// Returns the canonical form of `tree` without a root, or [`NotATree`] if `tree` is
/// not a tree.
///
/// Every isomorphism maps the centre of a tree, the middle node or the middle two
/// nodes of each longest path, to the centre of the other. The form is the least of
/// the rooted forms from each centre, so it takes O(n log n) time for n nodes.
pub fn canonical_form(tree: &Graph) -> Result<CanonicalForm, NotATree> {
    let forms: Vec<CanonicalForm> = centres(tree)?
        .into_iter()
        .map(|centre| rooted_canonical_form(tree, centre))
        .collect::<Result<_, _>>()?;
    Ok(forms.into_iter().min().expect("a tree has a centre"))
}

/// Returns the one or two middle nodes of a longest path in `tree`, found by walking
/// back from the far end of a longest path to its middle.
fn centres(tree: &Graph) -> Result<Vec<NodeId>, NotATree> {
    if tree.node_count() == 0 {
        return Err(NotATree);
    }
    let one_end = farthest(&RootedTree::new(tree, NodeId::new(0))?);
    let from_end = RootedTree::new(tree, one_end)?;
    let other_end = farthest(&from_end);

    let length = from_end.depths[other_end.index()];
    let mut middle = other_end;
    for _ in 0..length / 2 {
        middle = from_end.parents[middle.index()];
    }
    if length % 2 == 0 {
        Ok(vec![middle])
    } else {
        Ok(vec![middle, from_end.parents[middle.index()]])
    }
}

/// Returns a deepest node of `tree`.
fn farthest(tree: &RootedTree) -> NodeId {
    let deepest = tree.order.iter().max_by_key(|node| tree.depths[node.index()]);
    *deepest.expect("a tree has a node")
}

/// The nodes of a rooted tree grouped by depth.
struct Levels {
    /// Per depth from the root, its nodes.
    nodes: Vec<Vec<NodeId>>,
    /// Each node's position in its level, indexed by [`NodeId`].
    positions: Vec<usize>,
}

impl Levels {
    fn new(tree: &RootedTree) -> Self {
        let mut nodes: Vec<Vec<NodeId>> = Vec::new();
        let mut positions = vec![0; tree.order.len()];
        for &node in &tree.order {
            let depth = tree.depths[node.index()] as usize;
            if depth == nodes.len() {
                nodes.push(Vec::new());
            }
            positions[node.index()] = nodes[depth].len();
            nodes[depth].push(node);
        }
        Self { nodes, positions }
    }
}
