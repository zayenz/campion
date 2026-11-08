use std::iter::zip;

const WORD_BITS: usize = u64::BITS as usize;

/// A set of indices below a length fixed at creation, one bit per index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Bitset {
    len: usize,
    words: Vec<u64>,
}

impl Bitset {
    /// Creates an empty set for the indices `0..len`.
    pub(crate) fn new(len: usize) -> Self {
        Self {
            len,
            words: vec![0; len.div_ceil(WORD_BITS)],
        }
    }

    /// Returns the number of indices the set can hold.
    pub(crate) fn len(&self) -> usize {
        self.len
    }

    /// Returns the number of indices in the set.
    pub(crate) fn count(&self) -> usize {
        self.words.iter().map(|word| word.count_ones() as usize).sum()
    }

    /// Returns the indices in the set in ascending order.
    pub(crate) fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        self.words.iter().enumerate().flat_map(|(position, &word)| {
            let mut rest = word;
            std::iter::from_fn(move || {
                if rest == 0 {
                    return None;
                }
                let bit = rest.trailing_zeros() as usize;
                rest &= rest - 1;
                Some(position * WORD_BITS + bit)
            })
        })
    }

    /// Returns whether `index` is in the set.
    ///
    /// # Panics
    ///
    /// Panics if `index` is not below [`len`](Bitset::len).
    pub(crate) fn contains(&self, index: usize) -> bool {
        let (word, bit) = self.position(index);
        self.words[word] & bit != 0
    }

    pub(crate) fn insert(&mut self, index: usize) {
        let (word, bit) = self.position(index);
        self.words[word] |= bit;
    }

    pub(crate) fn remove(&mut self, index: usize) {
        let (word, bit) = self.position(index);
        self.words[word] &= !bit;
    }

    /// Adds every index of `other`, which must have the same length.
    pub(crate) fn union_with(&mut self, other: &Bitset) {
        assert_eq!(self.len, other.len, "bitsets of different lengths");
        for (word, other) in self.words.iter_mut().zip(&other.words) {
            *word |= other;
        }
    }

    /// Returns whether every index of `self` is in `other`, which must have
    /// the same length.
    pub(crate) fn is_subset(&self, other: &Bitset) -> bool {
        assert_eq!(self.len, other.len, "bitsets of different lengths");
        zip(&self.words, &other.words).all(|(word, other)| word & !other == 0)
    }

    fn position(&self, index: usize) -> (usize, u64) {
        assert!(index < self.len, "bitset index out of range");
        (index / WORD_BITS, 1 << (index % WORD_BITS))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holds_indices_across_word_boundaries() {
        let mut set = Bitset::new(130);
        for index in [0, 63, 64, 129] {
            set.insert(index);
        }
        set.remove(63);

        assert_eq!(set.len(), 130);
        assert_eq!(set.count(), 3);
        assert_eq!(set.iter().collect::<Vec<_>>(), [0, 64, 129]);
        assert!(set.contains(0) && set.contains(64) && set.contains(129));
        assert!(!set.contains(63) && !set.contains(1));
    }

    #[test]
    fn union_adds_the_other_indices() {
        let mut set = Bitset::new(70);
        set.insert(1);
        let mut other = Bitset::new(70);
        other.insert(69);
        set.union_with(&other);

        assert_eq!(set.count(), 2);
        assert!(set.contains(1) && set.contains(69));
    }

    #[test]
    fn subset_holds_when_every_index_is_in_the_other() {
        let mut set = Bitset::new(70);
        set.insert(69);
        let mut other = set.clone();
        assert!(set.is_subset(&other));
        other.remove(69);
        other.insert(1);
        assert!(!set.is_subset(&other));
        assert!(Bitset::new(70).is_subset(&other));
    }

    #[test]
    #[should_panic(expected = "bitset index out of range")]
    fn rejects_an_index_past_the_length() {
        Bitset::new(64).insert(64);
    }
}
