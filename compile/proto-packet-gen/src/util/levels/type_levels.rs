/// The levels of the values of a type.
///
/// # Note
/// - A struct, a message or a variant is a level, and a value in it is a level below it.
/// - A collection or an optional value isn't a level.
/// - So its values are at the level of what holds it.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub struct TypeLevels {
    most: Option<usize>,
    least: usize,
    is_counted: bool,
}

impl TypeLevels {
    //! Construction

    /// Creates the levels of a type whose values have at most the `most` and at least the `least`.
    ///
    /// # Note
    /// - The type doesn't count its levels.
    pub(crate) const fn new(most: Option<usize>, least: usize) -> Self {
        Self {
            most,
            least,
            is_counted: false,
        }
    }

    /// Sets if the type counts its levels. Returns the levels themselves.
    pub(crate) const fn with_counted(mut self, is_counted: bool) -> Self {
        self.is_counted = is_counted;
        self
    }
}

impl TypeLevels {
    //! Properties

    /// Gets the most levels a value of the type has, counting itself.
    ///
    /// Returns `None` when the values of the type have no most. (ex: a struct that holds itself)
    #[must_use]
    pub const fn most(self) -> Option<usize> {
        self.most
    }

    /// Gets the least levels a value of the type has, counting itself.
    #[must_use]
    pub const fn least(self) -> usize {
        self.least
    }

    /// Checks if every value of the type has the same levels.
    #[must_use]
    pub const fn is_exact(self) -> bool {
        matches!(self.most, Some(most) if most == self.least)
    }

    /// Checks if a value of the type is or can hold a struct, a message or a variant.
    #[must_use]
    pub const fn is_nesting(self) -> bool {
        !matches!(self.most, Some(0))
    }

    /// Checks if the levels of a value of the type are counted when it is read and written.
    ///
    /// # Note
    /// - A type counts its levels when a value of it can have more levels than are left for it.
    /// - That is when its values have no most levels, or more than a value nests.
    /// - It is also when a type that counts holds it and its values don't all have the same levels.
    /// - The values of any other type fit wherever the type does, so its most levels are checked.
    #[must_use]
    pub const fn is_counted(self) -> bool {
        self.is_counted
    }
}
