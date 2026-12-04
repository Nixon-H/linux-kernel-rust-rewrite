//! Fixed-capacity circular queue suitable for allocation-free kernel paths.

use core::array;

/// Error returned when pushing into a full [`RingBuffer`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PushFull<T>(pub T);

/// Inline circular queue with deterministic capacity and no heap allocation.
///
/// Indices and occupancy are explicit invariants maintained by safe methods. Slots use `Option`
/// rather than uninitialised memory, trading one discriminant per slot for memory safety and a
/// simple auditable implementation suitable as a migration baseline.
#[derive(Debug)]
pub struct RingBuffer<T, const CAP: usize> {
    slots: [Option<T>; CAP],
    head: usize,
    tail: usize,
    len: usize,
}

impl<T, const CAP: usize> RingBuffer<T, CAP> {
    /// Create an empty ring buffer.
    pub fn new() -> Self {
        assert!(CAP > 0, "RingBuffer capacity must be nonzero");
        Self {
            slots: array::from_fn(|_| None),
            head: 0,
            tail: 0,
            len: 0,
        }
    }

    /// Maximum number of elements.
    pub const fn capacity(&self) -> usize {
        CAP
    }

    /// Current number of elements.
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Whether the buffer is empty.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Whether the buffer is full.
    pub const fn is_full(&self) -> bool {
        self.len == CAP
    }

    /// Push a value at the back, returning it to the caller if the queue is full.
    pub fn push(&mut self, value: T) -> Result<(), PushFull<T>> {
        if self.is_full() {
            return Err(PushFull(value));
        }
        self.slots[self.tail] = Some(value);
        self.tail = (self.tail + 1) % CAP;
        self.len += 1;
        Ok(())
    }

    /// Pop the oldest value.
    pub fn pop(&mut self) -> Option<T> {
        if self.is_empty() {
            return None;
        }
        let value = self.slots[self.head].take();
        self.head = (self.head + 1) % CAP;
        self.len -= 1;
        value
    }

    /// Inspect the oldest value without removing it.
    pub fn peek(&self) -> Option<&T> {
        if self.is_empty() {
            None
        } else {
            self.slots[self.head].as_ref()
        }
    }

    /// Remove all values.
    pub fn clear(&mut self) {
        while self.pop().is_some() {}
    }
}

impl<T, const CAP: usize> Default for RingBuffer<T, CAP> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{PushFull, RingBuffer};

    #[test]
    fn preserves_fifo_order() {
        let mut queue = RingBuffer::<u32, 3>::new();
        queue.push(10).unwrap();
        queue.push(20).unwrap();
        queue.push(30).unwrap();
        assert!(queue.is_full());
        assert_eq!(queue.peek(), Some(&10));
        assert_eq!(queue.pop(), Some(10));
        assert_eq!(queue.pop(), Some(20));
        assert_eq!(queue.pop(), Some(30));
        assert_eq!(queue.pop(), None);
    }

    #[test]
    fn returns_value_when_full() {
        let mut queue = RingBuffer::<u32, 1>::new();
        queue.push(1).unwrap();
        assert_eq!(queue.push(2), Err(PushFull(2)));
        assert_eq!(queue.len(), 1);
    }

    #[test]
    fn wraps_indices_correctly() {
        let mut queue = RingBuffer::<u32, 2>::new();
        for round in 0..8 {
            queue.push(round).unwrap();
            queue.push(round + 100).unwrap();
            assert_eq!(queue.pop(), Some(round));
            assert_eq!(queue.pop(), Some(round + 100));
        }
        assert!(queue.is_empty());
    }
}
