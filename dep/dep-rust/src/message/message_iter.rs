use crate::message::{FieldRef, MessageRef};
use core::iter::FusedIterator;

/// An iterator of the fields of an encoded message, in the order of the tag numbers.
///
/// # Note
/// - The bits are read once, and each bit is cleared once its field is yielded.
#[must_use]
#[derive(Clone, Debug)]
pub struct MessageIter<'a> {
    message: MessageRef<'a>,
    bits: u64,
    low: usize,
    high: usize,
    front: usize,
    back: usize,
}

impl<'a> MessageIter<'a> {
    //! Construction

    /// Creates a new iterator of the fields of the `message`.
    pub fn new(message: MessageRef<'a>) -> Self {
        let (bits, high): (u64, usize) = if message.is_empty() {
            (0, 0)
        } else {
            unsafe { (message.bits_unchecked(), message.high_len_unchecked()) }
        };
        let low: usize = bits.count_ones() as usize;
        Self {
            message,
            bits,
            low,
            high,
            front: 0,
            back: low + high,
        }
    }
}

impl<'a> Iterator for MessageIter<'a> {
    type Item = FieldRef<'a>;

    fn next(&mut self) -> Option<FieldRef<'a>> {
        if self.front == self.back {
            return None;
        }
        let count: usize = self.low + self.high;
        let tag: u16 = if self.front < self.low {
            let tag: u16 = self.bits.trailing_zeros() as u16 + 1;
            self.bits &= self.bits - 1;
            tag
        } else {
            unsafe { self.message.high_tag_unchecked(self.front - self.low) }
        };
        let value: &'a [u8] = unsafe { self.message.value_unchecked(self.front, count, self.high) };
        self.front += 1;
        Some(FieldRef::new(tag, value))
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        let left: usize = self.back - self.front;
        (left, Some(left))
    }

    fn nth(&mut self, n: usize) -> Option<FieldRef<'a>> {
        let left: usize = self.back - self.front;
        if n >= left {
            self.front = self.back;
            self.bits = 0;
            return None;
        }
        let next_front: usize = self.front + n;
        let skip_low: usize = next_front.min(self.low).saturating_sub(self.front);
        for _ in 0..skip_low {
            self.bits &= self.bits - 1;
        }
        self.front = next_front;
        self.next()
    }
}

impl<'a> DoubleEndedIterator for MessageIter<'a> {
    fn next_back(&mut self) -> Option<FieldRef<'a>> {
        if self.front == self.back {
            return None;
        }
        self.back -= 1;
        let count: usize = self.low + self.high;
        let tag: u16 = if self.back >= self.low {
            unsafe { self.message.high_tag_unchecked(self.back - self.low) }
        } else {
            let bit_index: u32 = 63 - self.bits.leading_zeros();
            self.bits ^= 1u64 << bit_index;
            bit_index as u16 + 1
        };
        let value: &'a [u8] = unsafe { self.message.value_unchecked(self.back, count, self.high) };
        Some(FieldRef::new(tag, value))
    }

    fn nth_back(&mut self, n: usize) -> Option<FieldRef<'a>> {
        let left: usize = self.back - self.front;
        if n >= left {
            self.back = self.front;
            self.bits = 0;
            return None;
        }
        let next_back: usize = self.back - n;
        let skip_low: usize = self.back.min(self.low).saturating_sub(next_back);
        for _ in 0..skip_low {
            let bit_index: u32 = 63 - self.bits.leading_zeros();
            self.bits ^= 1u64 << bit_index;
        }
        self.back = next_back;
        self.next_back()
    }
}

impl ExactSizeIterator for MessageIter<'_> {}

impl FusedIterator for MessageIter<'_> {}
