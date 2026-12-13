use crate::io::MAX_NESTED_LEVELS;
use serde::de::Error;
use std::cell::Cell;
use std::marker::PhantomData;

thread_local! {
    /// The levels of the values that are being deserialized on the thread.
    static LEVELS: Cell<usize> = const { Cell::new(0) };
}

/// A level of a struct, a message or a variant that is being deserialized.
///
/// # Note
/// - serde reads a value on one thread, so the levels of the thread are the levels of the value.
/// - The level is left when it is dropped, so an error or a panic leaves it too.
/// - A value read through serde has the levels a reader of its encoding allows.
#[must_use]
pub(crate) struct Level {
    _not_send: PhantomData<*const ()>,
}

impl Level {
    //! Construction

    /// Enters a level.
    ///
    /// # Errors
    /// Returns an error if every level is in use.
    pub(crate) fn enter<E>() -> Result<Self, E>
    where
        E: Error,
    {
        LEVELS.with(|levels: &Cell<usize>| {
            if levels.get() >= MAX_NESTED_LEVELS {
                return Err(E::custom(crate::Error::NestedTooDeep));
            }
            levels.set(levels.get() + 1);
            Ok(Self {
                _not_send: PhantomData,
            })
        })
    }
}

impl Level {
    //! Properties

    /// Gets the levels that are left for a value in the levels that are in use.
    #[must_use]
    pub(crate) fn left() -> usize {
        MAX_NESTED_LEVELS - LEVELS.with(Cell::get)
    }
}

impl Drop for Level {
    fn drop(&mut self) {
        LEVELS.with(|levels: &Cell<usize>| levels.set(levels.get() - 1));
    }
}
