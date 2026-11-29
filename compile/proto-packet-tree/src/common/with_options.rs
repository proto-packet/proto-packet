use crate::Options;

/// An element with options.
pub trait WithOptions: Sized {
    /// Gets the options.
    fn options(&self) -> &Options;

    /// Sets the `options`.
    fn set_options(&mut self, options: Options);

    /// Sets the `options`. Returns the element itself.
    #[must_use]
    fn with_options(mut self, options: Options) -> Self {
        self.set_options(options);
        self
    }
}

/// Implements [WithOptions] for a type with an `options: Options` field.
macro_rules! impl_with_options {
    ($type:ty) => {
        impl $crate::WithOptions for $type {
            fn options(&self) -> &$crate::Options {
                &self.options
            }

            fn set_options(&mut self, options: $crate::Options) {
                self.options = options;
            }
        }
    };
}
pub(crate) use impl_with_options;
