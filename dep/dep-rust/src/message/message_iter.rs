use crate::message::{FieldRef, MessageRef};

/// An iterator of the fields of an encoded message, in the order of the tag numbers.
///
/// # Note
/// - The bits are read once, & each bit is cleared once its field is next.
#[must_use]
#[derive(Clone, Debug)]
pub struct MessageIter<'a> {
    message: MessageRef<'a>,
    bits: u64,
    low: usize,
    high: usize,
    index: usize,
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
        Self {
            message,
            bits,
            low: bits.count_ones() as usize,
            high,
            index: 0,
        }
    }
}

impl<'a> Iterator for MessageIter<'a> {
    type Item = FieldRef<'a>;

    fn next(&mut self) -> Option<FieldRef<'a>> {
        let count: usize = self.low + self.high;
        if self.index == count {
            return None;
        }
        let tag: u16 = if self.bits != 0 {
            let tag: u16 = self.bits.trailing_zeros() as u16 + 1;
            self.bits &= self.bits - 1;
            tag
        } else {
            unsafe { self.message.high_tag_unchecked(self.index - self.low) }
        };
        let value: &'a [u8] = unsafe { self.message.value_unchecked(self.index, count, self.high) };
        self.index += 1;
        Some(FieldRef::new(tag, value))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let left: usize = self.low + self.high - self.index;
        (left, Some(left))
    }
}

impl ExactSizeIterator for MessageIter<'_> {}
