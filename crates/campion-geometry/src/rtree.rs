//! An immutable packed R-tree with box and radius queries.
//!
//! The build follows the simplified STR of Lagerkvist and Rattfeldt's
//! half-checking propagators (`spatial_index.h` in
//! <https://github.com/zayenz/half-checking-propagators>): it splits the items
//! in two, alternating the x and y axes, down to leaves of at most
//! [`LEAF_SIZE`] items, then pairs the leaves breadth first into a binary tree.

use std::cmp::Ordering;
use std::ops::Range;

use crate::bounding_box::BoundingBox;
use crate::coordinate::{Coordinate, CoordinateError};
use crate::point::Point;

/// The most items a leaf holds, as in the original.
const LEAF_SIZE: usize = 8;

/// How the build orders the items of a range before splitting it in two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Order {
    /// By box width, then by greatest x, on the x axis; by height, then by
    /// greatest y, on the y axis. This is the ordering of the original, which
    /// keeps the long boxes that overlap most others together.
    WidthFirst,
    /// By box centre, as in plain STR. It is the default because it answered
    /// queries over the edges of a Euclidean point set nearly twice as fast,
    /// and both orders build the same tree over points (see
    /// `docs/geometry.md`).
    #[default]
    Centre,
}

/// A distance from a point that a radius query reaches, held as its exact
/// square.
#[derive(Debug, Clone, Copy)]
pub struct Radius<T: Coordinate> {
    squared: T::Squared,
}

impl<T: Coordinate> Radius<T> {
    /// Returns the radius `radius`, or its problem: NaN or infinite, or
    /// negative or outside the range of [`Coordinate::validate`].
    pub fn new(radius: T) -> Result<Self, CoordinateError> {
        let radius = radius.validate()?;
        if radius < T::ZERO {
            return Err(CoordinateError::OutOfRange);
        }
        Ok(Self {
            squared: radius.square(),
        })
    }
}

/// An immutable R-tree over items, each with a bounding box.
///
/// Queries allocate nothing beyond the caller's output.
///
/// ```
/// use campion_geometry::{BoundingBox, Point, RTree, Radius};
///
/// let points = [(0, 0), (4, 0), (10, 10)].map(|(x, y)| Point::new(x, y).unwrap());
/// let tree = RTree::new(points, |&point| BoundingBox::new(point, point));
///
/// let query = BoundingBox::new(Point::new(-1, -1)?, Point::new(4, 1)?);
/// assert_eq!(tree.collect(&query).len(), 2);
///
/// let mut near = 0;
/// tree.visit_within(Point::new(2, 0)?, &Radius::new(2)?, |_| near += 1);
/// assert_eq!(near, 2);
/// # Ok::<(), campion_geometry::CoordinateError>(())
/// ```
#[derive(Debug, Clone)]
pub struct RTree<I, T> {
    /// The items in leaf order: each leaf holds a contiguous range.
    entries: Vec<Entry<I, T>>,
    /// The leaves, then the inner nodes level by level; the root is last.
    nodes: Vec<Node<T>>,
}

#[derive(Debug, Clone)]
struct Entry<I, T> {
    bounds: BoundingBox<T>,
    item: I,
}

#[derive(Debug, Clone)]
struct Node<T> {
    bounds: BoundingBox<T>,
    children: Children,
}

#[derive(Debug, Clone)]
enum Children {
    /// The range of `entries` that a leaf holds.
    Entries(Range<usize>),
    /// The indices in `nodes` of an inner node's two children.
    Nodes { left: usize, right: usize },
}

impl<I, T: Coordinate> RTree<I, T> {
    /// Returns the tree over `items` in the default [`Order`], where
    /// `bounding_box` gives each item's box.
    pub fn new(items: impl IntoIterator<Item = I>, bounding_box: impl Fn(&I) -> BoundingBox<T>) -> Self {
        Self::with_order(items, bounding_box, Order::default())
    }

    /// Returns the tree over `items` built in the order `order`, where
    /// `bounding_box` gives each item's box.
    pub fn with_order(
        items: impl IntoIterator<Item = I>,
        bounding_box: impl Fn(&I) -> BoundingBox<T>,
        order: Order,
    ) -> Self {
        let mut entries: Vec<Entry<I, T>> = items
            .into_iter()
            .map(|item| Entry {
                bounds: bounding_box(&item),
                item,
            })
            .collect();
        let mut leaves = Vec::new();
        split(&mut entries, 0, Axis::X, order, &mut leaves);
        Self {
            entries,
            nodes: add_inner_nodes(leaves),
        }
    }

    /// Calls `visit` on every item whose box intersects `query`, in no
    /// particular order.
    pub fn visit<'a>(&'a self, query: &BoundingBox<T>, mut visit: impl FnMut(&'a I)) {
        self.visit_matching(&|bounds| bounds.intersects(query), &mut visit);
    }

    /// Returns the items whose boxes intersect `query`, in no particular order.
    pub fn collect(&self, query: &BoundingBox<T>) -> Vec<&I> {
        let mut items = Vec::new();
        self.visit(query, |item| items.push(item));
        items
    }

    /// Calls `visit` on every item whose box lies within Euclidean distance
    /// `radius` of `centre`, boundary included, in no particular order.
    pub fn visit_within<'a>(&'a self, centre: Point<T>, radius: &Radius<T>, mut visit: impl FnMut(&'a I)) {
        self.visit_matching(&|bounds| bounds.squared_distance(centre) <= radius.squared, &mut visit);
    }

    /// Calls `visit` on every item whose box `matches`, which also holds for
    /// every box that contains a matching one, so it prunes the nodes.
    fn visit_matching<'a>(&'a self, matches: &impl Fn(&BoundingBox<T>) -> bool, visit: &mut impl FnMut(&'a I)) {
        if let Some(root) = self.nodes.len().checked_sub(1) {
            self.visit_node(root, matches, visit);
        }
    }

    /// Calls `visit` on every matching item under the node at `index`.
    fn visit_node<'a>(
        &'a self,
        index: usize,
        matches: &impl Fn(&BoundingBox<T>) -> bool,
        visit: &mut impl FnMut(&'a I),
    ) {
        let node = &self.nodes[index];
        if !matches(&node.bounds) {
            return;
        }
        match &node.children {
            Children::Entries(range) => {
                for entry in &self.entries[range.clone()] {
                    if matches(&entry.bounds) {
                        visit(&entry.item);
                    }
                }
            }
            &Children::Nodes { left, right } => {
                self.visit_node(left, matches, visit);
                self.visit_node(right, matches, visit);
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Axis {
    X,
    Y,
}

impl Axis {
    fn other(self) -> Self {
        match self {
            Self::X => Self::Y,
            Self::Y => Self::X,
        }
    }
}

impl Order {
    /// Compares the boxes `a` and `b` along `axis`.
    fn compare<T: Coordinate>(self, a: &BoundingBox<T>, b: &BoundingBox<T>, axis: Axis) -> Ordering {
        let span = |bounds: &BoundingBox<T>| match axis {
            Axis::X => (bounds.min().x(), bounds.max().x()),
            Axis::Y => (bounds.min().y(), bounds.max().y()),
        };
        let ((a_min, a_max), (b_min, b_max)) = (span(a), span(b));
        match self {
            Self::WidthFirst => compare(a_max - a_min, b_max - b_min).then_with(|| compare(a_max, b_max)),
            // Twice the centre, which orders the same way.
            Self::Centre => compare(a_min + a_max, b_min + b_max),
        }
    }
}

/// Compares two coordinates or their sums or differences, which are never
/// NaN.
fn compare<T: Coordinate>(a: T, b: T) -> Ordering {
    a.partial_cmp(&b).expect("accepted coordinates are finite")
}

/// Splits `entries`, which start at `offset` in the tree's entries, in two
/// along `axis` and each half along the other axis, down to leaves, which it
/// appends to `leaves` in entry order.
fn split<I, T: Coordinate>(
    entries: &mut [Entry<I, T>],
    offset: usize,
    axis: Axis,
    order: Order,
    leaves: &mut Vec<Node<T>>,
) {
    if entries.len() <= LEAF_SIZE {
        if let Some(bounds) = entries
            .iter()
            .map(|entry| entry.bounds)
            .reduce(|all, bounds| all.union(&bounds))
        {
            leaves.push(Node {
                bounds,
                children: Children::Entries(offset..offset + entries.len()),
            });
        }
        return;
    }
    // Only the partition matters: each half is ordered again on the other axis.
    let middle = entries.len() / 2;
    entries.select_nth_unstable_by(middle, |a, b| order.compare(&a.bounds, &b.bounds, axis));
    let (low, high) = entries.split_at_mut(middle);
    split(low, offset, axis.other(), order, leaves);
    split(high, offset + middle, axis.other(), order, leaves);
}

/// Returns `leaves` followed by the inner nodes that pair them breadth first,
/// level by level, so the root is last. A level's odd node out moves up to the
/// next level unpaired.
fn add_inner_nodes<T: Coordinate>(leaves: Vec<Node<T>>) -> Vec<Node<T>> {
    let mut nodes = leaves;
    let mut level: Vec<usize> = (0..nodes.len()).collect();
    while level.len() > 1 {
        let next = level
            .chunks(2)
            .map(|pair| match *pair {
                [left, right] => {
                    nodes.push(Node {
                        bounds: nodes[left].bounds.union(&nodes[right].bounds),
                        children: Children::Nodes { left, right },
                    });
                    nodes.len() - 1
                }
                [unpaired] => unpaired,
                _ => unreachable!("chunks of two hold one or two nodes"),
            })
            .collect();
        level = next;
    }
    nodes
}
