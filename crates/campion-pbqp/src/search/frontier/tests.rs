use super::*;

fn node(path: PathRef, bound: i64, depth: usize) -> OpenNode<i64> {
    OpenNode { path, bound, depth }
}

#[test]
fn the_open_list_pops_the_least_bound_then_the_deepest_then_the_latest() {
    let mut paths = PathStore::new();
    let refs: Vec<PathRef> = (0..5).map(|decision| paths.push(None, decision)).collect();
    let mut open = OpenList::new();
    open.push(node(refs[0], 5, 1));
    open.push(node(refs[1], 3, 1));
    open.push(node(refs[2], 3, 2));
    open.push(node(refs[3], 3, 2));
    open.push(node(refs[4], 3, 1));

    assert_eq!(open.least_bound(), Some(3));
    let order: Vec<PathRef> = std::iter::from_fn(|| open.pop()).map(|node| node.path).collect();
    assert_eq!(order, [refs[3], refs[2], refs[4], refs[1], refs[0]]);
    assert_eq!(open.least_bound(), None);
}

#[test]
fn the_open_list_orders_f64_bounds() {
    let mut paths = PathStore::new();
    let first = paths.push(None, 0);
    let second = paths.push(None, 1);
    let mut open = OpenList::new();
    open.push(OpenNode {
        path: first,
        bound: 0.5,
        depth: 3,
    });
    open.push(OpenNode {
        path: second,
        bound: 0.25,
        depth: 1,
    });

    assert_eq!(open.pop().map(|node| node.path), Some(second));
}

#[test]
fn paths_that_share_a_prefix_are_written_from_the_first_decision() {
    let mut paths = PathStore::new();
    let root = paths.push(None, 'a');
    let left = paths.push(Some(root), 'b');
    let right = paths.push(Some(root), 'c');
    let deeper = paths.push(Some(left), 'd');

    let mut out = vec!['z'];
    paths.write_path(deeper, &mut out);
    assert_eq!(out, ['a', 'b', 'd']);
    paths.write_path(right, &mut out);
    assert_eq!(out, ['a', 'c']);
    paths.write_path(root, &mut out);
    assert_eq!(out, ['a']);
}
