//! Allocation-free bitmap with bounds-checked operations.

/// Error returned by bitmap operations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BitmapError {
    /// Bit index is outside the bitmap capacity.
    OutOfBounds,
}

/// Fixed-capacity bitmap backed entirely by inline machine words.
///
/// The representation performs no heap allocation and has deterministic memory use. Bounds are
/// checked in safe Rust, so out-of-range accesses cannot corrupt adjacent kernel memory.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Bitmap<const WORDS: usize> {
    words: [usize; WORDS],
}

impl<const WORDS: usize> Bitmap<WORDS> {
    /// Number of addressable bits in this bitmap.
    pub const BITS: usize = WORDS * usize::BITS as usize;

    /// Create an empty bitmap.
    pub const fn new() -> Self {
        Self { words: [0; WORDS] }
    }

    /// Return the bitmap capacity in bits.
    pub const fn capacity(&self) -> usize {
        Self::BITS
    }

    /// Return the number of set bits.
    pub fn len(&self) -> usize {
        self.words
            .iter()
            .map(|word| word.count_ones() as usize)
            .sum()
    }

    /// Return true when no bits are set.
    pub fn is_empty(&self) -> bool {
        self.words.iter().all(|word| *word == 0)
    }

    /// Test whether `index` is set.
    pub fn get(&self, index: usize) -> Result<bool, BitmapError> {
        let (word, mask) = self.location(index)?;
        Ok((self.words[word] & mask) != 0)
    }

    /// Set `index` and return whether it changed.
    pub fn set(&mut self, index: usize) -> Result<bool, BitmapError> {
        let (word, mask) = self.location(index)?;
        let old = self.words[word];
        self.words[word] |= mask;
        Ok(old & mask == 0)
    }

    /// Clear `index` and return whether it changed.
    pub fn clear(&mut self, index: usize) -> Result<bool, BitmapError> {
        let (word, mask) = self.location(index)?;
        let old = self.words[word];
        self.words[word] &= !mask;
        Ok(old & mask != 0)
    }

    /// Clear every bit.
    pub fn clear_all(&mut self) {
        self.words.fill(0);
    }

    /// Find the first zero bit, commonly needed by small fixed allocators.
    pub fn first_zero(&self) -> Option<usize> {
        for (word_index, word) in self.words.iter().copied().enumerate() {
            if word != usize::MAX {
                let bit = (!word).trailing_zeros() as usize;
                let index = word_index * usize::BITS as usize + bit;
                return (index < Self::BITS).then_some(index);
            }
        }
        None
    }

    fn location(&self, index: usize) -> Result<(usize, usize), BitmapError> {
        if index >= Self::BITS {
            return Err(BitmapError::OutOfBounds);
        }
        let word_bits = usize::BITS as usize;
        Ok((index / word_bits, 1usize << (index % word_bits)))
    }
}

impl<const WORDS: usize> Default for Bitmap<WORDS> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{Bitmap, BitmapError};

    #[test]
    fn set_get_clear_round_trip() {
        let mut bitmap = Bitmap::<2>::new();
        assert_eq!(bitmap.capacity(), 2 * usize::BITS as usize);
        assert!(bitmap.is_empty());
        assert_eq!(bitmap.set(3), Ok(true));
        assert_eq!(bitmap.set(3), Ok(false));
        assert_eq!(bitmap.get(3), Ok(true));
        assert_eq!(bitmap.len(), 1);
        assert_eq!(bitmap.clear(3), Ok(true));
        assert_eq!(bitmap.get(3), Ok(false));
        assert!(bitmap.is_empty());
    }

    #[test]
    fn rejects_out_of_bounds_access() {
        let mut bitmap = Bitmap::<1>::new();
        let capacity = bitmap.capacity();
        assert_eq!(bitmap.set(capacity), Err(BitmapError::OutOfBounds));
        assert_eq!(bitmap.get(usize::MAX), Err(BitmapError::OutOfBounds));
    }

    #[test]
    fn finds_first_zero_in_order() {
        let mut bitmap = Bitmap::<1>::new();
        assert_eq!(bitmap.first_zero(), Some(0));
        bitmap.set(0).unwrap();
        bitmap.set(1).unwrap();
        assert_eq!(bitmap.first_zero(), Some(2));
    }

    #[test]
    fn deterministic_generated_operations_match_word_model() {
        let mut bitmap = Bitmap::<2>::new();
        let mut model = 0u128;
        let mut state = 0x243f_6a88_85a3_08d3u64;
        for step in 0..2048u32 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let index = (state % 128) as usize;
            if state & 1 == 0 {
                let changed = bitmap.set(index).unwrap();
                assert_eq!(
                    changed,
                    model & (1u128 << index) == 0,
                    "set mismatch at step {step}"
                );
                model |= 1u128 << index;
            } else {
                let changed = bitmap.clear(index).unwrap();
                assert_eq!(
                    changed,
                    model & (1u128 << index) != 0,
                    "clear mismatch at step {step}"
                );
                model &= !(1u128 << index);
            }
            assert_eq!(bitmap.get(index).unwrap(), model & (1u128 << index) != 0);
            assert_eq!(bitmap.len(), model.count_ones() as usize);
        }
    }

    #[test]
    fn first_zero_is_none_when_full() {
        let mut bitmap = Bitmap::<1>::new();
        for index in 0..bitmap.capacity() {
            bitmap.set(index).unwrap();
        }
        assert_eq!(bitmap.len(), bitmap.capacity());
        assert_eq!(bitmap.first_zero(), None);
    }
}
