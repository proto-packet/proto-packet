use crate::csharp::packet::forms::{FieldRewrite, FormNames};
use crate::csharp::{CSharpContext, CSharpField, CSharpGenerator, ValueForm, ViewSource};
use crate::{FieldLayout, FieldPresence, StructLayout};
use code_gen::csharp::{
    Access, Class, Function, IfStatement, Modifier, Signature, Struct, WithAccess, WithBaseTypes,
    WithComments, WithConstructors, WithFunctions, WithModifiers, WithProperties, WithVarParams,
};
use code_gen::{Block, WithStatements};
use proto_packet_tree::{QualifiedNameRef, TypeTag};

/// The form whose fields a setter sets.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
enum SetTarget {
    /// The buffer, which owns its bytes and can resize them.
    Buf,

    /// The mutable ref, whose bytes have a fixed size.
    Mut,
}

impl CSharpGenerator {
    //! Struct Forms

    /// Generates the ref of a struct with the `names`, the `fields` and the `layout`.
    pub(super) fn gen_struct_ref(
        &self,
        context: &CSharpContext,
        names: &FormNames,
        fields: &[CSharpField],
        layout: &StructLayout,
    ) -> Struct {
        let mut result: Struct = self.ref_struct(names);
        let members = fields.iter().zip(layout.fields()).zip(layout.presences());
        for ((field, field_layout), presence) in members {
            let value: String = self.struct_field_ref(context, field, *field_layout, *presence);
            result.add_property(self.ref_property(context, field, value));
        }
        for property in self.field_view_properties(context, names, fields, ViewSource::Ref, "") {
            result.add_property(property);
        }
        result
    }

    /// Generates the buffer of a struct with the `names`, the `fields` and the `layout`.
    pub(super) fn gen_struct_buf(
        &self,
        context: &CSharpContext,
        names: &FormNames,
        fields: &[CSharpField],
        layout: &StructLayout,
    ) -> Class {
        let mut result: Class = self
            .buf_class(names, true)
            .with_base_type(names.view_mut_path())
            .with_function(
                self.form_function("AsView", names.view_path(), &[], "Gets the read-only view.")
                    .with_semi("return this"),
            );
        let members = fields.iter().zip(layout.fields()).zip(layout.presences());
        for ((field, field_layout), presence) in members {
            let setter: Option<Function> =
                self.struct_setter(context, field, *field_layout, *presence, SetTarget::Buf);
            if let Some(setter) = setter {
                result.add_function(setter);
            }
        }
        for setter in self.struct_element_setters(context, fields, layout, SetTarget::Buf) {
            result.add_function(setter);
        }
        for property in
            self.field_view_properties(context, names, fields, ViewSource::Ref, "AsRef().")
        {
            result.add_property(property);
        }
        result
    }

    /// Generates the mutable ref of a struct with the `names`, the `fields` and the `layout`.
    ///
    /// # Note
    /// - Only a field of a fixed size has a setter.
    pub(super) fn gen_struct_mut(
        &self,
        context: &CSharpContext,
        names: &FormNames,
        fields: &[CSharpField],
        layout: &StructLayout,
    ) -> Struct {
        let mut result: Struct = self
            .mut_struct(names)
            .with_base_type(names.view_mut_path())
            .with_function(
                self.form_function("AsView", names.view_path(), &[], "Gets the read-only view.")
                    .with_semi("return AsRef()"),
            );
        let members = fields.iter().zip(layout.fields()).zip(layout.presences());
        for ((field, field_layout), presence) in members {
            let setter: Option<Function> =
                self.struct_setter(context, field, *field_layout, *presence, SetTarget::Mut);
            if let Some(setter) = setter {
                result.add_function(setter);
            }
        }
        for setter in self.struct_element_setters(context, fields, layout, SetTarget::Mut) {
            result.add_function(setter);
        }
        result
    }

    /// Generates the builder of a struct with the `names`, the `fields` and the `layout`.
    pub(super) fn gen_struct_builder(
        &self,
        context: &CSharpContext,
        name: QualifiedNameRef<'_>,
        names: &FormNames,
        fields: &[CSharpField],
        layout: &StructLayout,
    ) -> Struct {
        let type_ident: &str = names.type_ident();
        let mut result: Struct = Struct::from(names.builder_ident())
            .with_comment(format!(
                " A builder of an encoded <see cref=\"{type_ident}\"/>, from the values of the \
                 program."
            ))
            .with_access(Access::Public)
            .with_modifier(Modifier::Readonly)
            .with_base_type(self.encoder_interface(names));
        if let Some(ctor) = self.gen_layout_constructor(context, name, names.builder_ident()) {
            result.add_constructor(ctor);
        }
        for field in fields {
            result.add_property(self.builder_property(context, field));
        }
        let size: Option<usize> = layout.is_fixed_size().then_some(layout.size());
        self.add_builder_members(&mut result, names, size);
        result.add_function(self.fields_builder_from(context, names, fields, None));
        let mut write: Function = self.encoder_write(names);
        self.add_struct_write(&mut write, context, fields, layout, ValueForm::Builder);
        result.with_function(write)
    }
}

impl CSharpGenerator {
    //! Struct Setters

    /// Creates the setter of the `field` with the `field_layout` and the `presence`, of the
    /// `target`.
    ///
    /// # Note
    /// - A mutable ref has no setter of a field of the tail.
    fn struct_setter(
        &self,
        context: &CSharpContext,
        field: &CSharpField,
        field_layout: FieldLayout,
        presence: FieldPresence,
        target: SetTarget,
    ) -> Option<Function> {
        let structs: &str = Self::STRUCTS;
        let bits: &str = self.target_bytes(target);
        let set_bit = |offset: usize, bit: u8, value: &str| {
            format!("{structs}.SetBit({bits}, {offset}, {bit}, {value})")
        };
        let value_generics: String = format!(
            "<{}, {}>",
            context.type_of(field.value_tag()),
            context.codec_of(field.value_tag())
        );
        let option_generics: String = format!(
            "<{}, {}>",
            context.option_type_of(field.value_tag()),
            context.option_codec_of(field.value_tag())
        );
        let binding: String = field.value_binding(context, "value", "present");
        let mut function: Function = self.setter_function(context, field);
        match (field_layout, presence) {
            (FieldLayout::Bytes { offset, size }, presence) => {
                let slice: String = self.target_slice(target, offset, size);
                match presence {
                    FieldPresence::Required => function.add_semi(format!(
                        "{structs}.SetValue{value_generics}({slice}, value)"
                    )),
                    FieldPresence::Bit { offset, bit } => function.add_statement(
                        IfStatement::from(binding)
                            .with_success_statements(
                                Block::default()
                                    .with_semi(format!(
                                        "{structs}.SetValue{value_generics}({slice}, present)"
                                    ))
                                    .with_semi(set_bit(offset, bit, "true")),
                            )
                            .with_else_statements(
                                Block::default()
                                    .with_semi(format!("{slice}.Clear()"))
                                    .with_semi(set_bit(offset, bit, "false")),
                            ),
                    ),
                    FieldPresence::Zero | FieldPresence::Empty => function.add_semi(format!(
                        "{structs}.SetValue{option_generics}({slice}, value)"
                    )),
                }
            }
            (FieldLayout::Bit { offset, bit }, FieldPresence::Required) => {
                function.add_semi(set_bit(offset, bit, "value"));
            }
            (
                FieldLayout::Bit { offset, bit },
                FieldPresence::Bit {
                    offset: presence_offset,
                    bit: presence_bit,
                },
            ) => {
                function.add_semi(set_bit(presence_offset, presence_bit, "value.HasValue"));
                function.add_semi(set_bit(offset, bit, "value == true"));
            }
            (FieldLayout::Bit { .. }, _) => return None,
            (FieldLayout::Tail { .. }, _) if target == SetTarget::Mut => return None,
            (FieldLayout::Tail { ends, count, index }, presence) => {
                let entry: String = format!("ref _bytes, {ends}, {}, {index}", count + 1);
                match presence {
                    FieldPresence::Required => function.add_semi(format!(
                        "{structs}.SetEntry{value_generics}({entry}, value)"
                    )),
                    FieldPresence::Bit { offset, bit } => function.add_statement(
                        IfStatement::from(binding)
                            .with_success_statements(
                                Block::default()
                                    .with_semi(format!(
                                        "{structs}.SetEntry{value_generics}({entry}, present)"
                                    ))
                                    .with_semi(set_bit(offset, bit, "true")),
                            )
                            .with_else_statements(
                                Block::default()
                                    .with_semi(format!("{structs}.ClearEntry({entry})"))
                                    .with_semi(set_bit(offset, bit, "false")),
                            ),
                    ),
                    FieldPresence::Zero | FieldPresence::Empty => function.add_semi(format!(
                        "{structs}.SetEntry{option_generics}({entry}, value)"
                    )),
                }
            }
        }
        Some(function)
    }

    /// Creates the setter of the `field` of a struct or a message, without its body.
    pub(crate) fn setter_function(&self, context: &CSharpContext, field: &CSharpField) -> Function {
        let function: Function = Function::from(self.setter_signature(context, field))
            .with_comment(self.setter_comment(field))
            .with_access(Access::Public);
        self.with_obsolete(function, field.docs().is_deprecated())
    }

    /// Creates the signature of the setter of the `field` of a struct or a message.
    pub(crate) fn setter_signature(
        &self,
        context: &CSharpContext,
        field: &CSharpField,
    ) -> Signature {
        Signature::from(format!("Set{}", field.ident()))
            .with_param(("value", field.property_type(context)))
    }

    /// Gets the comment of the setter of the `field` of a struct or a message.
    pub(crate) fn setter_comment(&self, field: &CSharpField) -> String {
        format!(
            " Sets the <c>{}</c> field to the <paramref name=\"value\"/>.",
            field.name()
        )
    }
}

impl CSharpGenerator {
    //! Struct Element Setters

    /// Creates the element setters of the `fields` of the `layout`, of the `target`.
    ///
    /// # Note
    /// - An element of an array of the header is set in place.
    /// - An element of a field of the tail is set by writing the field again, by a buffer.
    fn struct_element_setters(
        &self,
        context: &CSharpContext,
        fields: &[CSharpField],
        layout: &StructLayout,
        target: SetTarget,
    ) -> Vec<Function> {
        let mut setters: Vec<Function> = Vec::default();
        let members = fields.iter().zip(layout.fields()).zip(layout.presences());
        for ((field, field_layout), presence) in members {
            if let Some(setter) =
                self.array_element_setter(context, field, *field_layout, *presence, target)
            {
                setters.push(setter);
            }
            if target == SetTarget::Buf
                && let Some(rewrite) = self.tail_rewrite(*field_layout, *presence)
            {
                setters.extend(self.rewritten_element_setters(context, field, rewrite));
            }
        }
        setters
    }

    /// Creates the setter of an element of the array `field` of the header, of the `target`.
    ///
    /// # Note
    /// - An absent array has no elements, so its count is 0.
    fn array_element_setter(
        &self,
        context: &CSharpContext,
        field: &CSharpField,
        field_layout: FieldLayout,
        presence: FieldPresence,
        target: SetTarget,
    ) -> Option<Function> {
        let (FieldLayout::Bytes { offset, size }, TypeTag::Array { len, base }) =
            (field_layout, field.value_tag())
        else {
            return None;
        };
        let count: String = match presence {
            FieldPresence::Bit { offset, bit } => {
                let bytes: &str = self.target_bytes(target);
                format!("{} ? {len} : 0", self.byte_bit(bytes, offset, bit))
            }
            FieldPresence::Required | FieldPresence::Zero | FieldPresence::Empty => len.to_string(),
        };
        let set: String = format!(
            "{}.SetArrayElement<{}>({}, {count}, index, value)",
            Self::ELEMENT_SETTERS,
            self.element_generics(context, base, false),
            self.target_slice(target, offset, size)
        );
        Some(self.element_setter(context, field, base).with_semi(set))
    }

    /// Gets how the element setters of a field get its encoding and set it again.
    ///
    /// # Note
    /// - The field has the `field_layout` and the `presence`.
    /// - A field that isn't in the tail, or is absent when its entry is empty, has none.
    fn tail_rewrite(
        &self,
        field_layout: FieldLayout,
        presence: FieldPresence,
    ) -> Option<FieldRewrite> {
        let FieldLayout::Tail { ends, count, index } = field_layout else {
            return None;
        };
        let presence: Option<(usize, u8)> = match presence {
            FieldPresence::Required => None,
            FieldPresence::Bit { offset, bit } => Some((offset, bit)),
            FieldPresence::Zero | FieldPresence::Empty => return None,
        };
        Some(FieldRewrite::Tail {
            ends,
            count,
            index,
            presence,
        })
    }

    /// Gets the C# bytes of the `target`, as a span or an array.
    fn target_bytes(&self, target: SetTarget) -> &'static str {
        match target {
            SetTarget::Buf => "_bytes",
            SetTarget::Mut => "_bytes.Span",
        }
    }

    /// Gets the C# span of the `size` of bytes at the `offset` of the bytes of the `target`.
    fn target_slice(&self, target: SetTarget, offset: usize, size: usize) -> String {
        match target {
            SetTarget::Buf => format!("new global::System.Span<byte>(_bytes, {offset}, {size})"),
            SetTarget::Mut => format!("_bytes.Span.Slice({offset}, {size})"),
        }
    }
}
