/// The number of children of each heap node. Four children make the heap half as
/// deep as a binary one, and they sit next to each other in memory.
const ARITY: usize = 4;

/// A minimum heap with four children per node, stored in one array.
///
/// It has no decrease-key. To lower an item's priority, push it again and skip
/// the stale copy when it comes out, which is how [`spanning::prim`] uses it.
///
/// Items need only [`PartialOrd`], so that tuples of a
/// [`Cost`](campion_core::Cost) and an id can be items. They must be comparable
/// with each other: an item that is not, such as a NaN, leaves the order of
/// [`pop`](Self::pop) unspecified. Items that compare as equal come out in an
/// unspecified order, so a deterministic caller includes an id in the item.
///
/// [`spanning::prim`]: crate::spanning::prim
///
/// ```
/// use campion_graph::FourAryHeap;
///
/// let mut heap = FourAryHeap::new();
/// heap.push((3, 'c'));
/// heap.push((1, 'b'));
/// heap.push((1, 'a'));
///
/// assert_eq!(heap.pop(), Some((1, 'a')));
/// assert_eq!(heap.pop(), Some((1, 'b')));
/// assert_eq!(heap.pop(), Some((3, 'c')));
/// assert_eq!(heap.pop(), None);
/// ```
#[derive(Debug, Clone)]
pub struct FourAryHeap<T> {
    items: Vec<T>,
}

impl<T> FourAryHeap<T> {
    /// Creates an empty heap.
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    /// Reserves room for at least `additional` more items, so that pushing them
    /// allocates nothing.
    pub fn reserve(&mut self, additional: usize) {
        self.items.reserve(additional);
    }

    /// Returns the least item without removing it, or `None` if the heap is empty,
    /// in O(1) time.
    ///
    /// ```
    /// use campion_graph::FourAryHeap;
    ///
    /// let mut heap = FourAryHeap::new();
    /// assert_eq!(heap.peek(), None);
    /// heap.push(2);
    /// heap.push(1);
    /// assert_eq!(heap.peek(), Some(&1));
    /// assert_eq!(heap.pop(), Some(1));
    /// ```
    pub fn peek(&self) -> Option<&T> {
        self.items.first()
    }

    /// Removes every item and keeps the room reserved for them, so that a reused heap
    /// allocates nothing.
    ///
    /// ```
    /// use campion_graph::FourAryHeap;
    ///
    /// let mut heap = FourAryHeap::new();
    /// heap.push(1);
    /// heap.clear();
    /// assert_eq!(heap.pop(), None);
    /// ```
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Returns how many items the heap holds.
    pub(crate) fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns the items in no particular order.
    pub(crate) fn into_items(self) -> Vec<T> {
        self.items
    }
}

impl<T> Default for FourAryHeap<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: PartialOrd> FourAryHeap<T> {
    /// Adds `item` in O(log n) time.
    pub fn push(&mut self, item: T) {
        self.items.push(item);
        self.sift_up(self.items.len() - 1);
    }

    /// Removes and returns the least item in O(log n) time, or `None` if the heap
    /// is empty.
    pub fn pop(&mut self) -> Option<T> {
        if self.items.is_empty() {
            return None;
        }
        let least = self.items.swap_remove(0);
        self.sift_down();
        Some(least)
    }

    fn sift_up(&mut self, mut position: usize) {
        while position > 0 {
            let parent = (position - 1) / ARITY;
            if self.items[position] < self.items[parent] {
                self.items.swap(position, parent);
                position = parent;
            } else {
                return;
            }
        }
    }

    /// Moves the root down to its place.
    fn sift_down(&mut self) {
        let mut position = 0;
        while let Some(child) = self.least_child(position) {
            if self.items[child] < self.items[position] {
                self.items.swap(position, child);
                position = child;
            } else {
                return;
            }
        }
    }

    fn least_child(&self, position: usize) -> Option<usize> {
        let first = position * ARITY + 1;
        let end = self.items.len().min(first + ARITY);
        (first..end).reduce(|least, child| {
            if self.items[child] < self.items[least] {
                child
            } else {
                least
            }
        })
    }
}
