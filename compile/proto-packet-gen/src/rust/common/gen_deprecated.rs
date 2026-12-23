use crate::rust::RustGenerator;
use code_gen::rust::{Access, WithAccess, WithAttributes, WithDerives};

impl RustGenerator {
    //! Deprecated

    /// Adds the `deprecated` attribute to the `item` if it `is_deprecated`.
    pub(crate) fn add_deprecated<T>(&self, item: &mut T, is_deprecated: bool)
    where
        T: WithAttributes,
    {
        if is_deprecated {
            item.add_attribute("deprecated");
        }
    }

    /// Adds the `deprecated` attribute to the `item` if it `is_deprecated`. Returns the item.
    pub(crate) fn with_deprecated<T>(&self, mut item: T, is_deprecated: bool) -> T
    where
        T: WithAttributes,
    {
        self.add_deprecated(&mut item, is_deprecated);
        item
    }

    /// Adds the attributes, the `derives` and the public access of a type declaration to the `dec`.
    ///
    /// # Note
    /// - A type is `#[must_use]`, and `#[deprecated]` if it `is_deprecated`.
    pub(crate) fn add_type_attributes<D>(&self, dec: &mut D, is_deprecated: bool, derives: &[&str])
    where
        D: WithAccess + WithAttributes + WithDerives,
    {
        dec.add_attribute("must_use");
        self.add_deprecated(dec, is_deprecated);
        for derive in derives {
            dec.add_derive(*derive);
        }
        dec.set_access(Access::Public);
    }
}
