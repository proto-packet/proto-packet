use crate::csharp::packet::forms::FormNames;
use crate::csharp::{CSharpContext, CSharpField, CSharpGenerator, ValueForm, ViewSource};
use crate::{FieldLayout, FieldPresence, StructLayout};
use code_gen::csharp::{
    Access, Class, Function, IfStatement, Modifier, Signature, Struct, WithAccess, WithBaseTypes,
    WithComments, WithFunctions, WithModifiers, WithProperties, WithVarParams,
};
use code_gen::{Block, WithStatements};

/// The form whose fields a setter sets.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
enum SetTarget {
    /// The buffer, which owns its bytes & can resize them.
    Buf,

    /// The mutable ref, whose bytes have a fixed size.
    Mut,
}

impl CSharpGenerator {
    //! Struct Forms

    /// Generates the ref of a struct with the `names`, the `fields` & the `layout`.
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

    /// Generates the buffer of a struct with the `names`, the `fields` & the `layout`.
    pub(super) fn gen_struct_buf(
        &self,
        context: &CSharpContext,
        names: &FormNames,
        fields: &[CSharpField],
        layout: &StructLayout,
    ) -> Class {
        let mut result: Class = self.buf_class(names, true);
        let members = fields.iter().zip(layout.fields()).zip(layout.presences());
        for ((field, field_layout), presence) in members {
            let setter: Option<Function> =
                self.struct_setter(context, field, *field_layout, *presence, SetTarget::Buf);
            if let Some(setter) = setter {
                result.add_function(setter);
            }
        }
        for property in
            self.field_view_properties(context, names, fields, ViewSource::Ref, "AsRef().")
        {
            result.add_property(property);
        }
        result
    }

    /// Generates the mutable ref of a struct with the `names`, the `fields` & the `layout`.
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
        let mut result: Struct = self.mut_struct(names);
        let members = fields.iter().zip(layout.fields()).zip(layout.presences());
        for ((field, field_layout), presence) in members {
            let setter: Option<Function> =
                self.struct_setter(context, field, *field_layout, *presence, SetTarget::Mut);
            if let Some(setter) = setter {
                result.add_function(setter);
            }
        }
        result
    }

    /// Generates the builder of a struct with the `names`, the `fields` & the `layout`.
    pub(super) fn gen_struct_builder(
        &self,
        context: &CSharpContext,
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

    /// Creates the setter of the `field` with the `field_layout` & the `presence`, of the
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
        let structs: &str = "global::ProtoPacket.Codecs.Structs";
        let bits: &str = match target {
            SetTarget::Buf => "_bytes",
            SetTarget::Mut => "_bytes.Span",
        };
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
                let slice: String = match target {
                    SetTarget::Buf => {
                        format!("new global::System.Span<byte>(_bytes, {offset}, {size})")
                    }
                    SetTarget::Mut => format!("_bytes.Span.Slice({offset}, {size})"),
                };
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
        let signature: Signature = Signature::from(format!("Set{}", field.ident()))
            .with_param(("value", field.property_type(context)));
        let function: Function = Function::from(signature)
            .with_comment(format!(
                " Sets the <c>{}</c> field to the <paramref name=\"value\"/>.",
                field.name()
            ))
            .with_access(Access::Public);
        self.with_obsolete(function, field.docs().is_deprecated())
    }
}
