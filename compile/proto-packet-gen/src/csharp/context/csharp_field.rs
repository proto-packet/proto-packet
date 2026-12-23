use crate::Docs;
use crate::csharp::CSharpContext;
use proto_packet_tree::TypeTag;

/// The form of the values that a codec writes.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub(crate) enum ValueForm {
    /// The native values.
    Native,

    /// The builders.
    Builder,
}

/// A field of a struct or a message, as the generated code holds it.
///
/// # Note
/// - The value type is the type of a present value. (the base type of an optional struct field)
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct CSharpField<'a> {
    name: &'a str,
    ident: String,
    form_ident: String,
    value_tag: &'a TypeTag,
    is_optional: bool,
    is_boxed: bool,
    tag_number: u16,
    docs: Docs,
}

impl<'a> CSharpField<'a> {
    //! Construction

    /// Creates a new [CSharpField].
    ///
    /// # Note
    /// - The `name` is in the schema and the `ident` is the C# property.
    /// - The `form_ident` is the C# property of the ref, the builder and the view.
    /// - The `tag_number` is 0 for a field of a struct.
    /// - The field isn't boxed. (see [Self::with_boxed])
    pub(crate) fn new(
        name: &'a str,
        ident: String,
        form_ident: String,
        value_tag: &'a TypeTag,
        is_optional: bool,
        tag_number: u16,
        docs: Docs,
    ) -> Self {
        Self {
            name,
            ident,
            form_ident,
            value_tag,
            is_optional,
            is_boxed: false,
            tag_number,
            docs,
        }
    }

    /// Sets if the field `is_boxed`. Returns the field itself.
    pub(crate) fn with_boxed(mut self, is_boxed: bool) -> Self {
        self.is_boxed = is_boxed;
        self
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

    /// Gets the C# property of the ref, the builder and the view.
    pub(crate) fn form_ident(&self) -> &str {
        self.form_ident.as_str()
    }

    /// Gets the type tag of the value.
    pub(crate) const fn value_tag(&self) -> &'a TypeTag {
        self.value_tag
    }

    /// Checks if the field is optional.
    pub(crate) const fn is_optional(&self) -> bool {
        self.is_optional
    }

    /// Checks if the field is boxed in the schema.
    pub(crate) const fn is_boxed(&self) -> bool {
        self.is_boxed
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

    /// Gets the type tag of the property, which is an option if the field is optional.
    pub(crate) fn property_tag(&self) -> TypeTag {
        if self.is_optional {
            TypeTag::Option {
                base: Box::new(self.value_tag.clone()),
            }
        } else {
            self.value_tag.clone()
        }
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

    /// Gets the C# condition that binds the present value of the optional property of the `target`
    /// value to the `local` variable.
    pub(crate) fn binding(&self, context: &CSharpContext, target: &str, local: &str) -> String {
        self.form_binding(context, ValueForm::Native, target, local)
    }

    /// Gets the C# condition that binds the present value of the optional native `value` of the
    /// field to the `local` variable.
    pub(crate) fn value_binding(
        &self,
        context: &CSharpContext,
        value: &str,
        local: &str,
    ) -> String {
        if self.is_value_option() {
            let value_type: String = context.type_of(self.value_tag);
            format!("{value}.TryGetValue(out {value_type} {local})")
        } else {
            format!("{value} is {{ }} {local}")
        }
    }
}

impl CSharpField<'_> {
    //! Forms

    /// Gets the C# type of the ref of the property.
    pub(crate) fn ref_type(&self, context: &CSharpContext) -> String {
        if self.is_optional {
            context.ref_option_type_of(self.value_tag)
        } else {
            context.ref_type_of(self.value_tag)
        }
    }

    /// Gets the C# type of the builder of the property.
    pub(crate) fn builder_type(&self, context: &CSharpContext) -> String {
        if self.is_optional {
            context.builder_option_type_of(self.value_tag, self.is_boxed)
        } else {
            context.builder_type_of(self.value_tag, self.is_boxed)
        }
    }

    /// Gets the C# type of the view of the property.
    pub(crate) fn view_type(&self, context: &CSharpContext) -> String {
        if self.is_optional {
            context.view_option_type_of(self.value_tag)
        } else {
            context.view_type_of(self.value_tag)
        }
    }

    /// Gets the C# type of a present value of the `form`.
    pub(crate) fn value_type(&self, context: &CSharpContext, form: ValueForm) -> String {
        match form {
            ValueForm::Native => context.type_of(self.value_tag),
            ValueForm::Builder => context.builder_type_of(self.value_tag, self.is_boxed),
        }
    }

    /// Gets the C# type of an optional value of the `form`.
    pub(crate) fn option_type(&self, context: &CSharpContext, form: ValueForm) -> String {
        match form {
            ValueForm::Native => context.option_type_of(self.value_tag),
            ValueForm::Builder => context.builder_option_type_of(self.value_tag, self.is_boxed),
        }
    }

    /// Gets the C# encoder of a present value of the `form`.
    pub(crate) fn value_encoder(&self, context: &CSharpContext, form: ValueForm) -> String {
        match form {
            ValueForm::Native => context.codec_of(self.value_tag),
            ValueForm::Builder => context.builder_encoder_of(self.value_tag, self.is_boxed),
        }
    }

    /// Gets the C# encoder of an optional value of the `form`.
    pub(crate) fn option_encoder(&self, context: &CSharpContext, form: ValueForm) -> String {
        match form {
            ValueForm::Native => context.option_codec_of(self.value_tag),
            ValueForm::Builder => context.builder_option_encoder_of(self.value_tag, self.is_boxed),
        }
    }

    /// Gets the C# condition that binds the present value of the optional property of the `target`
    /// value of the `form` to the `local` variable.
    pub(crate) fn form_binding(
        &self,
        context: &CSharpContext,
        form: ValueForm,
        target: &str,
        local: &str,
    ) -> String {
        let value: String = format!("{target}.{}", self.form_property(form));
        if self.is_value_option() {
            let value_type: String = self.value_type(context, form);
            format!("{value}.TryGetValue(out {value_type} {local})")
        } else {
            format!("{value} is {{ }} {local}")
        }
    }

    /// Gets the C# property of the `form`.
    pub(crate) fn form_property(&self, form: ValueForm) -> &str {
        match form {
            ValueForm::Native => self.ident(),
            ValueForm::Builder => self.form_ident(),
        }
    }

    /// Gets the C# condition that the optional property of the `target` value of the `form` is
    /// present.
    pub(crate) fn form_presence(&self, form: ValueForm, target: &str) -> String {
        let ident: &str = self.form_property(form);
        if self.is_value_option() {
            format!("{target}.{ident}.HasValue")
        } else {
            format!("{target}.{ident} is not null")
        }
    }
}
