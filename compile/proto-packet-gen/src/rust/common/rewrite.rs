/// How an element setter writes its whole field again.
#[must_use]
#[derive(Copy, Clone, Debug)]
pub(crate) struct Rewrite<'a> {
    noun: &'a str,
    bytes: &'a str,
    set: &'a str,
}

impl<'a> Rewrite<'a> {
    //! Construction

    /// Creates the [Rewrite].
    ///
    /// # Note
    /// - The `noun` is the word for the type of the field in a comment. (ex: `struct`)
    /// - The `bytes` is the expression that gets the encoding of the field.
    /// - The `set` is the unsafe call that sets the field to the `encoded` bytes.
    /// - The calls of a setter are in one unsafe block.
    pub(crate) const fn new(noun: &'a str, bytes: &'a str, set: &'a str) -> Self {
        Self { noun, bytes, set }
    }
}

impl<'a> Rewrite<'a> {
    //! Properties

    /// Gets the word for the type of the field in a comment.
    pub(crate) const fn noun(self) -> &'a str {
        self.noun
    }

    /// Gets the expression that gets the encoding of the field.
    pub(crate) const fn bytes(self) -> &'a str {
        self.bytes
    }

    /// Gets the unsafe call that sets the field to the `encoded` bytes.
    pub(crate) const fn set(self) -> &'a str {
        self.set
    }
}
