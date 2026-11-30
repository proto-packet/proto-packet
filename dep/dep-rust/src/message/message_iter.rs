use crate::message::{FieldRef, MessageRef};

/// An iterator of the fields of an encoded message, in the order of the tag numbers.
#[must_use]
#[derive(Clone, Debug)]
pub struct MessageIter<'a> {
    message: MessageRef<'a>,
    index: usize,
    len: usize,
}

impl<'a> MessageIter<'a> {
    //! Construction

    /// Creates a new iterator of the fields of the `message`.
    pub fn new(message: MessageRef<'a>) -> Self {
        Self {
            message,
            index: 0,
            len: message.len(),
        }
    }
}

impl<'a> Iterator for MessageIter<'a> {
    type Item = FieldRef<'a>;

    fn next(&mut self) -> Option<FieldRef<'a>> {
        if self.index < self.len {
            let field: FieldRef<'a> = unsafe { self.message.get_unchecked(self.index) };
            self.index += 1;
            Some(field)
        } else {
            None
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let left: usize = self.len - self.index;
        (left, Some(left))
    }
}

impl ExactSizeIterator for MessageIter<'_> {}
