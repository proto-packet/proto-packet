use crate::Config;

/// An element with a config.
pub trait WithConfig {
    /// Gets the config.
    fn config(&self) -> &Config;

    /// Sets the `config`.
    fn set_config(&mut self, config: Config);

    /// Sets the `config`. Returns the element itself.
    #[must_use]
    fn with_config(mut self, config: Config) -> Self
    where
        Self: Sized,
    {
        self.set_config(config);
        self
    }
}

/// Implements [WithConfig] for a type with a `config: Config` field.
macro_rules! impl_with_config {
    ($type:ty) => {
        impl $crate::WithConfig for $type {
            fn config(&self) -> &$crate::Config {
                &self.config
            }

            fn set_config(&mut self, config: $crate::Config) {
                self.config = config;
            }
        }
    };
}
pub(crate) use impl_with_config;
