use crate::TypeLevels;
use crate::rust::{Form, MessageFieldContext, TypeDecContext};

/// What the generator knows about a message.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct MessageContext {
    name: String,
    rust_name: String,
    schema: String,
    fields: Vec<MessageFieldContext>,
    by_tag: Vec<usize>,
    levels: TypeLevels,
    is_builder_borrowed: bool,
    is_deprecated: bool,
}

impl MessageContext {
    //! Construction

    /// Creates the [MessageContext].
    ///
    /// # Note
    /// - The `by_tag` indexes are of the `fields`, in the order of their tag numbers.
    pub(crate) const fn new(
        name: String,
        rust_name: String,
        schema: String,
        fields: Vec<MessageFieldContext>,
        by_tag: Vec<usize>,
        levels: TypeLevels,
    ) -> Self {
        Self {
            name,
            rust_name,
            schema,
            fields,
            by_tag,
            levels,
            is_builder_borrowed: false,
            is_deprecated: false,
        }
    }

    /// Sets if the builder borrows data. Returns the context itself.
    pub(crate) const fn with_builder_borrowed(mut self, is_builder_borrowed: bool) -> Self {
        self.is_builder_borrowed = is_builder_borrowed;
        self
    }

    /// Sets if the type `is_deprecated`. Returns the context itself.
    pub(crate) const fn with_deprecated(mut self, is_deprecated: bool) -> Self {
        self.is_deprecated = is_deprecated;
        self
    }
}

impl MessageContext {
    //! Properties

    /// Gets the declaration of the message in the schema.
    pub(crate) fn schema(&self) -> &str {
        self.schema.as_str()
    }

    /// Gets the fields in the order of their tag numbers, as they are stored.
    pub(crate) fn fields_by_tag(&self) -> impl Iterator<Item = &MessageFieldContext> {
        self.by_tag.iter().map(|index: &usize| &self.fields[*index])
    }
}

impl TypeDecContext for MessageContext {
    type Field = MessageFieldContext;

    fn name(&self) -> &str {
        self.name.as_str()
    }

    fn rust_name(&self) -> &str {
        self.rust_name.as_str()
    }

    fn noun(&self) -> &'static str {
        "message"
    }

    fn forms(&self) -> &'static [Form] {
        &Form::MESSAGE
    }

    fn fixed_size(&self) -> Option<usize> {
        None
    }

    fn levels(&self) -> TypeLevels {
        self.levels
    }

    fn fields(&self) -> &[MessageFieldContext] {
        self.fields.as_slice()
    }

    fn is_builder_borrowed(&self) -> bool {
        self.is_builder_borrowed
    }

    fn is_deprecated(&self) -> bool {
        self.is_deprecated
    }
}
