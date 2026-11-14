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

/// Marks an empty bucket, the end of a bucket's list and an item outside the queue. An
/// item id is below the item count, which a `u32` holds, so none can equal this.
const ABSENT: u32 = u32::MAX;

/// A priority queue of the items `0..items`, each with an integer priority from zero to
/// a maximum fixed up front, kept in one bucket per priority.
///
/// An item's priority can move either way while it is queued. Popping scans from the
/// lowest or highest priority that any operation since the last pop of that end could
/// have left, so a pop costs one step plus the distance that scan covers. For orders
/// whose priorities move by one at a time, such as peeling nodes by degree, maximum
/// cardinality search and DSATUR, every operation then costs amortised O(1), and the
/// whole order takes time linear in the items and the priority changes.
///
/// Items of one priority come out last in first: the item pushed or moved there last
/// comes out first. So the order of [`pop_min`](Self::pop_min) and
/// [`pop_max`](Self::pop_max) depends only on the operations, which keeps a caller
/// deterministic.
///
/// ```
/// use campion_graph::BucketQueue;
///
/// let mut queue = BucketQueue::new(3, 5);
/// queue.push(0, 4);
/// queue.push(1, 2);
/// queue.push(2, 5);
/// queue.set_priority(2, 1);
///
/// assert_eq!(queue.priority(2), Some(1));
/// assert_eq!(queue.pop_min(), Some((2, 1)));
/// assert_eq!(queue.pop_max(), Some((0, 4)));
/// assert_eq!(queue.pop_min(), Some((1, 2)));
/// assert_eq!(queue.pop_min(), None);
/// ```
#[derive(Debug, Clone)]
pub struct BucketQueue {
    /// Per priority, the item at the front of its bucket, or [`ABSENT`].
    fronts: Vec<u32>,
    /// Per item, the next item in its bucket, or [`ABSENT`].
    next: Vec<u32>,
    /// Per item, the item before it in its bucket, or [`ABSENT`] at the front.
    previous: Vec<u32>,
    /// Per item, its priority, or [`ABSENT`] outside the queue.
    priorities: Vec<u32>,
    len: usize,
    /// No queued item has a lower priority.
    lowest: u32,
    /// No queued item has a higher priority.
    highest: u32,
}

impl BucketQueue {
    /// Creates an empty queue for the items `0..items` and the priorities
    /// `0..=max_priority`, in O(items + max_priority) time.
    ///
    /// # Panics
    ///
    /// Panics if `items` or `max_priority` is `u32::MAX`, which the queue uses to mark
    /// absence.
    pub fn new(items: u32, max_priority: u32) -> Self {
        let mut queue = Self {
            fronts: Vec::new(),
            next: Vec::new(),
            previous: Vec::new(),
            priorities: Vec::new(),
            len: 0,
            lowest: 0,
            highest: 0,
        };
        queue.reset(items, max_priority);
        queue
    }

    /// Empties the queue and prepares it for the items `0..items` and the priorities
    /// `0..=max_priority`, as [`new`](Self::new) would, in O(items + max_priority) time.
    /// It keeps its buffers, so it allocates only when they must grow.
    ///
    /// # Panics
    ///
    /// Panics if `items` or `max_priority` is `u32::MAX`, which the queue uses to mark
    /// absence.
    pub fn reset(&mut self, items: u32, max_priority: u32) {
        assert!(items < ABSENT && max_priority < ABSENT, "u32::MAX marks absence");
        for (buffer, size) in [
            (&mut self.fronts, max_priority as usize + 1),
            (&mut self.next, items as usize),
            (&mut self.previous, items as usize),
            (&mut self.priorities, items as usize),
        ] {
            buffer.clear();
            buffer.resize(size, ABSENT);
        }
        self.len = 0;
        self.lowest = 0;
        self.highest = 0;
    }

    /// Returns how many items the queue holds.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Returns whether the queue holds no item.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Returns the priority of `item`, or `None` if it is not in the queue.
    ///
    /// # Panics
    ///
    /// Panics if `item` is not below the item count.
    pub fn priority(&self, item: u32) -> Option<u32> {
        let priority = self.priorities[item as usize];
        (priority != ABSENT).then_some(priority)
    }

    /// Adds `item` with `priority` in O(1) time.
    ///
    /// # Panics
    ///
    /// Panics if `item` is already in the queue or not below the item count, or if
    /// `priority` is above the maximum.
    pub fn push(&mut self, item: u32, priority: u32) {
        assert!(self.priority(item).is_none(), "item {item} is already queued");
        if self.is_empty() {
            self.lowest = priority;
            self.highest = priority;
        }
        self.link(item, priority);
        self.len += 1;
    }

    /// Moves the queued `item` to `priority` in O(1) time.
    ///
    /// # Panics
    ///
    /// Panics if `item` is not in the queue or if `priority` is above the maximum.
    pub fn set_priority(&mut self, item: u32, priority: u32) {
        assert!(self.priority(item).is_some(), "item {item} is not queued");
        self.unlink(item);
        self.link(item, priority);
    }

    /// Takes the queued `item` out of the queue in O(1) time.
    ///
    /// # Panics
    ///
    /// Panics if `item` is not in the queue.
    pub fn remove(&mut self, item: u32) {
        assert!(self.priority(item).is_some(), "item {item} is not queued");
        self.unlink(item);
        self.len -= 1;
    }

    /// Removes and returns an item of the lowest priority, with that priority, or `None`
    /// if the queue is empty.
    pub fn pop_min(&mut self) -> Option<(u32, u32)> {
        if self.is_empty() {
            return None;
        }
        while self.fronts[self.lowest as usize] == ABSENT {
            self.lowest += 1;
        }
        Some(self.pop_front(self.lowest))
    }

    /// Removes and returns an item of the highest priority, with that priority, or
    /// `None` if the queue is empty.
    pub fn pop_max(&mut self) -> Option<(u32, u32)> {
        if self.is_empty() {
            return None;
        }
        while self.fronts[self.highest as usize] == ABSENT {
            self.highest -= 1;
        }
        Some(self.pop_front(self.highest))
    }

    /// Removes the front item of the bucket of `priority`, which holds one.
    fn pop_front(&mut self, priority: u32) -> (u32, u32) {
        let item = self.fronts[priority as usize];
        self.unlink(item);
        self.len -= 1;
        (item, priority)
    }

    /// Puts `item`, which is in no bucket, at the front of the bucket of `priority`.
    fn link(&mut self, item: u32, priority: u32) {
        assert!(
            (priority as usize) < self.fronts.len(),
            "priority {priority} is above the maximum"
        );
        let front = self.fronts[priority as usize];
        if front != ABSENT {
            self.previous[front as usize] = item;
        }
        self.next[item as usize] = front;
        self.previous[item as usize] = ABSENT;
        self.fronts[priority as usize] = item;
        self.priorities[item as usize] = priority;
        self.lowest = self.lowest.min(priority);
        self.highest = self.highest.max(priority);
    }

    /// Takes `item` out of its bucket.
    fn unlink(&mut self, item: u32) {
        let (before, after) = (self.previous[item as usize], self.next[item as usize]);
        match before {
            ABSENT => self.fronts[self.priorities[item as usize] as usize] = after,
            before => self.next[before as usize] = after,
        }
        if after != ABSENT {
            self.previous[after as usize] = before;
        }
        self.priorities[item as usize] = ABSENT;
    }
}
