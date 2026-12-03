use crate::TypeLevels;
use crate::rust::{Form, TypedField};

/// What the generator knows about a struct, a message or a variant.
pub(crate) trait TypeDecContext {
    /// The fields of the type declaration, or the cases of a variant.
    type Field: TypedField;

    /// Gets the name of the type declaration in the schema.
    fn name(&self) -> &str;

    /// Gets the name of the type declaration in Rust, from its `rust.name` config or its name.
    fn rust_name(&self) -> &str;

    /// Gets the word for the kind of the type declaration in a comment. (ex: `struct`)
    fn noun(&self) -> &'static str;

    /// Gets the title of the impl block with the getters of the fields.
    fn fields_title(&self) -> &'static str {
        "Fields"
    }

    /// Gets the forms that are generated.
    fn forms(&self) -> &'static [Form];

    /// Gets the size of every encoded value of a fixed-size type.
    fn fixed_size(&self) -> Option<usize>;

    /// Gets the levels of the values of the type.
    fn levels(&self) -> TypeLevels;

    /// Gets the fields, in the declared order.
    fn fields(&self) -> &[Self::Field];

    /// Checks if the builder borrows data, so it has a lifetime.
    fn is_builder_borrowed(&self) -> bool;

    /// Checks if the type declaration is deprecated.
    fn is_deprecated(&self) -> bool;

    /// Gets the field with the `name` in Rust.
    fn field_with_rust_name(&self, name: &str) -> Option<&Self::Field> {
        self.fields()
            .iter()
            .find(|field: &&Self::Field| field.rust_name() == name)
    }

    /// Checks if a member of the type declaration has the `name` in Rust.
    ///
    /// # Note
    /// - A variant replaces this, since its cases without a value aren't fields.
    fn is_member_named(&self, name: &str) -> bool {
        self.field_with_rust_name(name).is_some()
    }
}
