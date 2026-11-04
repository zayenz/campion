use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

/// Stores each distinct item once and numbers the items in insertion order.
#[derive(Debug)]
pub(crate) struct Interner<T> {
    items: Vec<T>,
    ids: BTreeMap<Key<T>, usize>,
}

impl<T: Clone + PartialOrd> Interner<T> {
    pub(crate) fn new() -> Self {
        Self {
            items: Vec::new(),
            ids: BTreeMap::new(),
        }
    }

    /// Returns the index of `item`, adding it if it is new.
    ///
    /// Every item must be comparable with every other, which rules out items
    /// that contain invalid costs.
    pub(crate) fn intern(&mut self, item: T) -> usize {
        match self.ids.entry(Key(item)) {
            Entry::Occupied(entry) => *entry.get(),
            Entry::Vacant(entry) => {
                let index = self.items.len();
                self.items.push(entry.key().0.clone());
                entry.insert(index);
                index
            }
        }
    }

    pub(crate) fn items(&self) -> &[T] {
        &self.items
    }

    /// Drops the index and returns the items.
    pub(crate) fn into_items(self) -> Vec<T> {
        self.items
    }
}

/// Orders items that are only `PartialOrd`. `Cost` has no `Ord` or `Hash`, but
/// its order is total on valid costs.
#[derive(Debug)]
struct Key<T>(T);

impl<T: PartialOrd> PartialEq for Key<T> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<T: PartialOrd> Eq for Key<T> {}

impl<T: PartialOrd> PartialOrd for Key<T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<T: PartialOrd> Ord for Key<T> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0
            .partial_cmp(&other.0)
            .expect("the builder interns only valid costs, which are totally ordered")
    }
}
