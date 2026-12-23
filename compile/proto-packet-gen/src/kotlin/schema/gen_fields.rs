use crate::Docs;
use crate::jvm::{CodecConstants, JvmCodecs, JvmField, JvmFile, JvmNames, JvmTypes};
use crate::kotlin::{KotlinGenerator, Locals, ValueKind};
use crate::upper_snake_case;
use code_gen::kotlin::{
    Access, Class, Constructor, Function, IfStatement, Modifier, Property, Signature, Var,
    WithComments, WithExpression, WithFunctions, WithModifiers, WithResult, WithVarParams,
};
use code_gen::{Block, WithStatements};
use proto_packet_tree::TypeTag;

/// A field of a struct or a message, with how it is stored.
pub(crate) struct StoredField<'a> {
    /// The field.
    pub(crate) field: JvmField<'a>,

    /// The docs.
    pub(crate) docs: Docs,

    /// The kind of its value.
    pub(crate) kind: ValueKind,
}

impl StoredField<'_> {
    //! Properties

    /// Gets the name of the property.
    pub(crate) fn name(&self) -> &str {
        self.field.name.as_str()
    }

    /// Gets the type of a value.
    pub(crate) fn type_tag(&self) -> &TypeTag {
        self.field.type_tag
    }

    /// Checks if the field can be absent.
    pub(crate) fn is_optional(&self) -> bool {
        self.field.is_optional
    }

    /// Gets the expression of the stored value of the `owner`. (ex: `this.x`)
    pub(crate) fn stored(&self, owner: &str) -> String {
        format!("{owner}.{}", self.field.name)
    }

    /// Gets the expression that checks if the value of the `owner` is present.
    pub(crate) fn is_present(&self, owner: &str) -> String {
        format!("{owner}.{} != null", self.field.name)
    }
}

/// The unknown fields of a message, which its class stores after its fields.
pub(crate) struct UnknownFields {
    /// The tag numbers of the fields, which an unknown field can't have.
    pub(crate) tag_numbers: String,
}

impl KotlinGenerator {
    //! Field Types

    /// Gets the hint of the names of the codec constants of the field with the `name`.
    pub(crate) fn field_hint(&self, name: &str) -> String {
        upper_snake_case(name.trim_end_matches('_'))
    }

    /// Gets the type of the property of the `field`.
    pub(crate) fn property_type(&self, file: &JvmFile<'_>, field: &StoredField) -> String {
        let kotlin_type: String = self.ref_type(file, field.type_tag());
        if field.is_optional() {
            format!("{kotlin_type}?")
        } else {
            kotlin_type
        }
    }

    /// Gets the type of the parameter the `field` is created from.
    fn field_param_type(&self, file: &JvmFile<'_>, field: &StoredField) -> String {
        let kotlin_type: String = self.param_type(file, field.type_tag());
        if field.is_optional() {
            format!("{kotlin_type}?")
        } else {
            kotlin_type
        }
    }

    /// Gets the type of the unknown fields.
    pub(crate) fn unknown_fields_type(&self, file: &JvmFile<'_>) -> String {
        format!(
            "{}<{}>",
            self.collection(file, "List"),
            file.rt("types.UnknownField")
        )
    }

    /// Gets the stored value of the `field` of the `param`.
    ///
    /// # Note
    /// - The codec of an element or of a key that isn't a constant is added to the `constants`.
    fn field_stored_value(
        &self,
        file: &JvmFile<'_>,
        constants: &CodecConstants,
        field: &StoredField,
        param: &str,
    ) -> String {
        if !self.is_converted(field.type_tag()) {
            return param.to_string();
        }
        let hint: String = format!("{}_ELEMENT", self.field_hint(field.name()));
        let codec = |type_tag: &TypeTag| -> String {
            self.value_codec(file, constants, hint.as_str(), type_tag)
        };
        if field.is_optional() {
            let stored: String = self.stored_value(file, field.type_tag(), "it", codec);
            format!("{param}?.let {{ {stored} }}")
        } else {
            self.stored_value(file, field.type_tag(), param, codec)
        }
    }
}

impl KotlinGenerator {
    //! Classes

    /// Generates the class of the `fields` and the `unknown` fields of a message.
    ///
    /// # Note
    /// - A class whose values are all stored as they are given has a plain primary constructor.
    /// - Otherwise the primary constructor is private and takes the stored values, then a marker.
    /// - Then the public constructor converts the values, and decoding doesn't convert them again.
    /// - The properties override the getters of the view interface.
    pub(crate) fn gen_fields_class(
        &self,
        file: &JvmFile<'_>,
        constants: &CodecConstants,
        fields: &[StoredField],
        unknown: Option<&UnknownFields>,
        noun: &str,
    ) -> Class {
        let name: &str = file.type_name();
        let has_marker: bool = self.has_marker(fields, unknown.is_some());
        let mut class: Class = Class::from(name);
        for field in fields {
            let mut property: Property =
                Property::from(Var::from((field.name(), self.property_type(file, field))))
                    .with_modifier(Modifier::Override);
            let fallback: String = format!("The `{}` field.", field.field.schema_name);
            self.add_member_docs(file, &mut property, &field.docs, fallback.as_str());
            if field.is_optional() && !has_marker {
                property.set_initializer("null");
            }
            class.add_param(property);
        }
        if unknown.is_some() {
            class.add_param(
                Property::from(Var::from((
                    Self::UNKNOWN_FIELDS,
                    self.unknown_fields_type(file),
                )))
                .with_modifier(Modifier::Override)
                .with_comment(" The fields the message doesn't know, which it writes back.")
                .with_comment("")
                .with_comment(" They are in the order of their tag numbers."),
            );
        }
        if has_marker {
            class.set_constructor_access(Access::Private);
            class.add_plain_param(Var::from((self.marker(fields).as_str(), file.kt("Unit"))));
            class
                .add_constructor(self.gen_converting_constructor(file, constants, fields, unknown));
        }
        class.with_function(self.gen_copy(file, fields, unknown, noun))
    }

    /// Generates the public constructor that converts the `fields` to their stored values.
    fn gen_converting_constructor(
        &self,
        file: &JvmFile<'_>,
        constants: &CodecConstants,
        fields: &[StoredField],
        unknown: Option<&UnknownFields>,
    ) -> Constructor {
        let mut constructor: Constructor =
            Constructor::default().with_comment(format!(" Creates a new [{}].", file.type_name()));
        let mut args: Vec<String> = Vec::default();
        for field in fields {
            let mut param: Var = Var::from((field.name(), self.field_param_type(file, field)));
            if field.is_optional() {
                param.set_default_value("null");
            }
            constructor.add_param(param);
            args.push(self.field_stored_value(file, constants, field, field.name()));
        }
        if let Some(unknown) = unknown {
            constructor.add_param(
                Var::from((Self::UNKNOWN_FIELDS, self.unknown_fields_type(file)))
                    .with_default_value("emptyList()"),
            );
            args.push(format!(
                "if ({0}.isEmpty()) emptyList() else {1}.copyUnknownFields({0}, {2})",
                Self::UNKNOWN_FIELDS,
                file.rt("codec.Messages"),
                unknown.tag_numbers
            ));
        }
        args.push(file.kt("Unit"));
        constructor.with_delegation(args.join(", "))
    }

    /// Gets the name of the marker parameter of a private primary constructor.
    fn marker(&self, fields: &[StoredField]) -> String {
        let names: Vec<&str> = fields.iter().map(StoredField::name).collect();
        self.free_name("unit", names.iter().copied())
    }

    /// Checks if the class of the `fields` and the `unknown` fields has a marker parameter.
    pub(crate) fn has_marker(&self, fields: &[StoredField], has_unknown: bool) -> bool {
        has_unknown
            || fields
                .iter()
                .any(|field: &StoredField| self.is_converted(field.type_tag()))
    }

    /// Generates the `copy` function of the `fields` and the `unknown` fields.
    fn gen_copy(
        &self,
        file: &JvmFile<'_>,
        fields: &[StoredField],
        unknown: Option<&UnknownFields>,
        noun: &str,
    ) -> Function {
        let name: &str = file.type_name();
        let mut signature: Signature = Signature::from("copy").with_result(name);
        let mut args: Vec<String> = Vec::default();
        for field in fields {
            signature.add_param(
                Var::from((field.name(), self.field_param_type(file, field)))
                    .with_default_value(field.stored("this")),
            );
            args.push(field.name().to_string());
        }
        if unknown.is_some() {
            signature.add_param(
                Var::from((Self::UNKNOWN_FIELDS, self.unknown_fields_type(file)))
                    .with_default_value(format!("this.{}", Self::UNKNOWN_FIELDS)),
            );
            args.push(Self::UNKNOWN_FIELDS.to_string());
        }
        Function::from(signature)
            .with_comment(format!(
                " Creates a copy of the {noun}, with the given values in place of its own."
            ))
            .with_expression(format!("{name}({})", args.join(", ")))
    }
}

impl KotlinGenerator {
    //! Objects

    /// Gets the checks of the `equals` function of the `fields`.
    pub(crate) fn field_equal_checks(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        fields: &[StoredField],
    ) -> Vec<String> {
        let other: &str = locals.other.as_str();
        fields
            .iter()
            .map(|field: &StoredField| {
                let a: String = field.stored("this");
                let b: String = field.stored(other);
                if self.is_equal_by_operator(&field.kind) {
                    format!("{a} == {b}")
                } else if field.is_optional() {
                    format!(
                        "(if ({a} == null) {b} == null else {b} != null && {})",
                        self.equal_values(file, &field.kind, a.as_str(), b.as_str())
                    )
                } else {
                    self.equal_values(file, &field.kind, a.as_str(), b.as_str())
                }
            })
            .collect()
    }

    /// Gets the hash codes of the `hashCode` function of the `fields`.
    pub(crate) fn field_hashes(&self, fields: &[StoredField]) -> Vec<String> {
        fields
            .iter()
            .map(|field: &StoredField| {
                let stored: String = field.stored("this");
                let hash: String = self.hash_value(&field.kind, stored.as_str());
                if field.is_optional() {
                    format!("(if ({stored} == null) 0 else {hash})")
                } else {
                    hash
                }
            })
            .collect()
    }

    /// Gets the parts of the `toString` function of the `fields`.
    pub(crate) fn field_text_parts(
        &self,
        file: &JvmFile<'_>,
        locals: &Locals,
        fields: &[StoredField],
    ) -> Vec<(String, Block)> {
        let text: &str = locals.text.as_str();
        fields
            .iter()
            .map(|field: &StoredField| {
                let stored: String = field.stored("this");
                let format: String = self.format_value(file, &field.kind, stored.as_str(), text);
                let block: Block = if field.is_optional() {
                    Block::default().with_statement(
                        IfStatement::from(format!("{stored} == null"))
                            .with_success_statements(
                                Block::default().with_literal(format!("{text}.append(\"null\")")),
                            )
                            .with_else_statements(Block::default().with_literal(format)),
                    )
                } else {
                    Block::default().with_literal(format)
                };
                (field.name().to_string(), block)
            })
            .collect()
    }
}
