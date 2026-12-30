const WORD_BITS: usize = u64::BITS as usize;

/// A set of indices below a length fixed at creation, one bit per index.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Bitset {
    len: usize,
    words: Vec<u64>,
}

/// `clone_from` reuses the words' allocation, so a scratch set sized for the
/// longest set it will hold takes on sets of any length without allocating.
/// `clone` keeps that capacity, so a cloned scratch set does not allocate
/// either.
impl Clone for Bitset {
    fn clone(&self) -> Self {
        let mut words = Vec::with_capacity(self.words.capacity());
        words.extend_from_slice(&self.words);
        Self { len: self.len, words }
    }

    fn clone_from(&mut self, source: &Self) {
        self.len = source.len;
        self.words.clone_from(&source.words);
    }
}

/// The indices in a [`Bitset`] in ascending order, from [`Bitset::iter`].
#[derive(Debug, Clone)]
pub(crate) struct Iter<'a> {
    /// The words after the one in `rest`.
    words: std::slice::Iter<'a, u64>,
    /// The first index of the word in `rest`.
    base: usize,
    /// The bits of the current word not yet returned.
    rest: u64,
}

impl Iterator for Iter<'_> {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        while self.rest == 0 {
            self.rest = *self.words.next()?;
            self.base += WORD_BITS;
        }
        let bit = self.rest.trailing_zeros() as usize;
        self.rest &= self.rest - 1;
        Some(self.base + bit)
    }

    /// Runs over each word's bits in an inner loop, which a fold compiles
    /// to more tightly than repeated calls to [`next`](Self::next).
    fn fold<B, F: FnMut(B, usize) -> B>(self, init: B, mut f: F) -> B {
        let Self {
            words,
            mut base,
            mut rest,
        } = self;
        let mut acc = init;
        let mut words = words.copied();
        loop {
            while rest != 0 {
                let bit = rest.trailing_zeros() as usize;
                rest &= rest - 1;
                acc = f(acc, base + bit);
            }
            match words.next() {
                Some(word) => {
                    rest = word;
                    base += WORD_BITS;
                }
                None => return acc,
            }
        }
    }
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
    pub(crate) fn iter(&self) -> Iter<'_> {
        let (&rest, words) = self.words.split_first().unwrap_or((&0, &[]));
        Iter {
            words: words.iter(),
            base: 0,
            rest,
        }
    }

    /// Returns whether `index` is in the set.
    ///
    /// # Panics
    ///
    /// Panics if `index` is not below [`len`](Bitset::len).
    #[inline]
    pub(crate) fn contains(&self, index: usize) -> bool {
        let (word, bit) = self.position(index);
        self.words[word] & bit != 0
    }

    #[inline]
    pub(crate) fn insert(&mut self, index: usize) {
        let (word, bit) = self.position(index);
        self.words[word] |= bit;
    }

    #[inline]
    pub(crate) fn remove(&mut self, index: usize) {
        let (word, bit) = self.position(index);
        self.words[word] &= !bit;
    }

    /// Removes every index, keeping the length.
    pub(crate) fn clear(&mut self) {
        self.words.fill(0);
    }

    /// Adds every index of `other`, which must have the same length.
    pub(crate) fn union_with(&mut self, other: &Bitset) {
        assert_eq!(self.len, other.len, "bitsets of different lengths");
        for (word, other) in self.words.iter_mut().zip(&other.words) {
            *word |= other;
        }
    }

    /// Keeps only the indices that are also in `other`, which must have the
    /// same length.
    pub(crate) fn intersect_with(&mut self, other: &Bitset) {
        assert_eq!(self.len, other.len, "bitsets of different lengths");
        for (word, other) in self.words.iter_mut().zip(&other.words) {
            *word &= other;
        }
    }

    /// Removes every index of `other`, which must have the same length.
    pub(crate) fn subtract(&mut self, other: &Bitset) {
        assert_eq!(self.len, other.len, "bitsets of different lengths");
        for (word, other) in self.words.iter_mut().zip(&other.words) {
            *word &= !other;
        }
    }

    #[inline]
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
    fn next_and_fold_return_the_same_indices() {
        let sparse = [0, 63, 64, 127, 128, 199];
        let cases: [(usize, &[usize]); 4] = [
            (0, &[]),
            (130, &[]),
            (200, &sparse),
            (200, &(0..200).collect::<Vec<_>>()),
        ];
        for (len, indices) in cases {
            let mut set = Bitset::new(len);
            for &index in indices {
                set.insert(index);
            }
            let by_next: Vec<usize> = set.iter().collect();
            let by_fold = set.iter().fold(Vec::new(), |mut seen, index| {
                seen.push(index);
                seen
            });
            assert_eq!(by_next, indices);
            assert_eq!(by_fold, indices);

            // A fold after some calls to next returns the rest.
            let mut iter = set.iter();
            let first: Vec<usize> = iter.by_ref().take(2).collect();
            let rest = iter.fold(Vec::new(), |mut seen, index| {
                seen.push(index);
                seen
            });
            assert_eq!([first, rest].concat(), indices);
        }
    }

    #[test]
    fn clear_removes_every_index_and_keeps_the_length() {
        let mut set = Bitset::new(130);
        set.insert(0);
        set.insert(129);
        set.clear();

        assert_eq!(set, Bitset::new(130));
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
    fn intersection_keeps_the_common_indices() {
        let mut set = Bitset::new(70);
        set.insert(1);
        set.insert(69);
        let mut other = Bitset::new(70);
        other.insert(69);
        set.intersect_with(&other);

        assert_eq!(set.iter().collect::<Vec<_>>(), [69]);
        set.intersect_with(&Bitset::new(70));
        assert_eq!(set.count(), 0);
    }

    #[test]
    fn clone_from_takes_the_length_and_indices_of_the_source() {
        let mut set = Bitset::new(130);
        set.insert(129);
        let mut source = Bitset::new(3);
        source.insert(2);
        set.clone_from(&source);

        assert_eq!(set, source);
    }

    #[test]
    fn clone_keeps_the_capacity_of_a_scratch_set() {
        let mut scratch = Bitset::new(130);
        scratch.clone_from(&Bitset::new(3));
        let mut copy = scratch.clone();
        let words = copy.words.as_ptr();
        copy.clone_from(&Bitset::new(130));

        assert_eq!(copy.words.as_ptr(), words);
    }

    #[test]
    #[should_panic(expected = "bitset index out of range")]
    fn rejects_an_index_past_the_length() {
        Bitset::new(64).insert(64);
    }
}
