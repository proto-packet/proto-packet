use crate::Docs;
use crate::csharp::CSharpContext;
use proto_packet_tree::TypeTag;

/// A field of a struct or a message, as the generated code holds it.
///
/// # Note
/// - The value type is the type of a present value. (the base type of an optional struct field)
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct CSharpField<'a> {
    name: &'a str,
    ident: String,
    value_tag: &'a TypeTag,
    is_optional: bool,
    tag_number: u16,
    docs: Docs,
}

impl<'a> CSharpField<'a> {
    //! Construction

    /// Creates a new [CSharpField].
    ///
    /// # Note
    /// - The `name` is in the schema & the `ident` is the C# property.
    /// - The `tag_number` is 0 for a field of a struct.
    pub(crate) fn new(
        name: &'a str,
        ident: String,
        value_tag: &'a TypeTag,
        is_optional: bool,
        tag_number: u16,
        docs: Docs,
    ) -> Self {
        Self {
            name,
            ident,
            value_tag,
            is_optional,
            tag_number,
            docs,
        }
    }
}

impl<'a> CSharpField<'a> {
    //! Properties

    /// Gets the name in the schema, which is also its name in JSON.
    pub(crate) const fn name(&self) -> &'a str {
        self.name
    }

    /// Gets the C# property.
    pub(crate) fn ident(&self) -> &str {
        self.ident.as_str()
    }

    /// Gets the type tag of the value.
    pub(crate) const fn value_tag(&self) -> &'a TypeTag {
        self.value_tag
    }

    /// Checks if the field is optional.
    pub(crate) const fn is_optional(&self) -> bool {
        self.is_optional
    }

    /// Gets the tag number of a message field, or 0 for a struct field.
    pub(crate) const fn tag_number(&self) -> u16 {
        self.tag_number
    }

    /// Gets the docs.
    pub(crate) const fn docs(&self) -> &Docs {
        &self.docs
    }

    /// Checks if the value is an option, so an optional field holds an option of an option.
    pub(crate) const fn is_value_option(&self) -> bool {
        matches!(self.value_tag, TypeTag::Option { .. })
    }
}

impl CSharpField<'_> {
    //! C# Code

    /// Gets the C# type of the property, which is an option if the field is optional.
    pub(crate) fn property_type(&self, context: &CSharpContext) -> String {
        if self.is_optional {
            context.option_type_of(self.value_tag)
        } else {
            context.type_of(self.value_tag)
        }
    }

    /// Gets the C# codec of the property, which is the option codec if the field is optional.
    pub(crate) fn property_codec(&self, context: &CSharpContext) -> String {
        if self.is_optional {
            context.option_codec_of(self.value_tag)
        } else {
            context.codec_of(self.value_tag)
        }
    }

    /// Gets the C# condition that the optional property of the `target` value is present.
    pub(crate) fn presence(&self, target: &str) -> String {
        if self.is_value_option() {
            format!("{target}.{}.HasValue", self.ident)
        } else {
            format!("{target}.{} is not null", self.ident)
        }
    }

    /// Gets the C# condition that binds the present value of the optional property of the `target`
    /// value to the `local` variable.
    pub(crate) fn binding(&self, context: &CSharpContext, target: &str, local: &str) -> String {
        if self.is_value_option() {
            let value_type: String = context.type_of(self.value_tag);
            format!(
                "{target}.{}.TryGetValue(out {value_type} {local})",
                self.ident
            )
        } else {
            format!("{target}.{} is {{ }} {local}", self.ident)
        }
    }
}
