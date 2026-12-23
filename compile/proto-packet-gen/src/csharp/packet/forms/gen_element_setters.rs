use crate::csharp::{CSharpContext, CSharpField, CSharpGenerator};
use code_gen::csharp::{
    Access, Function, IfStatement, Signature, WithAccess, WithComments, WithVarParams,
};
use code_gen::{Block, WithStatements};
use proto_packet_tree::TypeTag;

/// How the element setters of a field of a buffer get the encoding of the field and set it again.
#[must_use]
#[derive(Copy, Clone, Debug)]
pub(crate) enum FieldRewrite {
    /// A field of the tail of a struct.
    Tail {
        /// The offset of the end list.
        ends: usize,

        /// The number of entries of the tail.
        count: usize,

        /// The index of the entry.
        index: usize,

        /// The offset of the byte and the bit of the presence bit, if the field is optional.
        presence: Option<(usize, u8)>,
    },

    /// A field of a message.
    Message {
        /// The tag number.
        tag: u16,
    },
}

impl CSharpGenerator {
    //! Constants

    /// The runtime setters of the elements of encoded values.
    pub(crate) const ELEMENT_SETTERS: &str = "global::ProtoPacket.Codecs.ElementSetters";

    /// The runtime setters of the fields of an encoded struct.
    pub(crate) const STRUCTS: &str = "global::ProtoPacket.Codecs.Structs";
}

impl CSharpGenerator {
    //! Element Setters

    /// Creates the element setters of the list, array, set or map `field` of a buffer.
    ///
    /// # Note
    /// - The setters write the whole field again, as the `rewrite` says.
    /// - An absent field has no elements, and a set or a map that is absent gets its first one.
    pub(crate) fn rewritten_element_setters(
        &self,
        context: &CSharpContext,
        field: &CSharpField,
        rewrite: FieldRewrite,
    ) -> Vec<Function> {
        let setters: &str = Self::ELEMENT_SETTERS;
        let bytes: &str = self.rewrite_bytes(rewrite);
        match field.value_tag() {
            TypeTag::List { base } => {
                let call: String = format!(
                    "{setters}.ListWith<{}>({bytes}, index, value)",
                    self.element_generics(context, base, false)
                );
                vec![self.rewritten_setter(context, field, rewrite, base, false, call)]
            }
            TypeTag::Array { len, base } => {
                let count: String = match self.rewrite_presence(rewrite) {
                    Some(presence) => format!("{presence} ? {len} : 0"),
                    None => len.to_string(),
                };
                let call: String = format!(
                    "{setters}.ArrayWith<{}>({bytes}, {count}, index, value)",
                    self.element_generics(context, base, false)
                );
                vec![self.rewritten_setter(context, field, rewrite, base, true, call)]
            }
            TypeTag::Set { base } => {
                let generics: String = self.element_generics(context, base, true);
                vec![
                    self.rewritten_set_editor(context, field, rewrite, base, "Add", &generics),
                    self.rewritten_set_editor(context, field, rewrite, base, "Remove", &generics),
                ]
            }
            TypeTag::Map { key, value } => vec![
                self.rewritten_entry_setter(context, field, rewrite, key, value),
                self.rewritten_entry_remover(context, field, rewrite, key, value),
            ],
            _ => Vec::default(),
        }
    }

    /// Creates the setter of the element at an index of the list or the array `field`.
    ///
    /// # Note
    /// - The elements have the `base` type, and the runtime `call` gets the encoding with the
    ///   element.
    fn rewritten_setter(
        &self,
        context: &CSharpContext,
        field: &CSharpField,
        rewrite: FieldRewrite,
        base: &TypeTag,
        is_array: bool,
        call: String,
    ) -> Function {
        let mut function: Function = self
            .element_setter(context, field, base)
            .with_semi(self.rewrite_get(rewrite, is_array))
            .with_semi(format!("byte[] encoded = {call}"));
        for set in self.rewrite_set(rewrite) {
            function.add_semi(set);
        }
        function
    }

    /// Creates the adder or the remover of an element of the set `field`, with the `verb`.
    ///
    /// # Note
    /// - The elements have the `base` type, and the `generics` of the runtime functions.
    fn rewritten_set_editor(
        &self,
        context: &CSharpContext,
        field: &CSharpField,
        rewrite: FieldRewrite,
        base: &TypeTag,
        verb: &str,
        generics: &str,
    ) -> Function {
        let (function, doc): (&str, String) = if verb == "Add" {
            (
                "SetWith",
                format!(
                    " Adds the <paramref name=\"value\"/> to the <c>{}</c> field. Returns \
                     <c>false</c> if it is in the set.",
                    field.name()
                ),
            )
        } else {
            (
                "SetWithout",
                format!(
                    " Removes the <paramref name=\"value\"/> from the <c>{}</c> field. Returns \
                     <c>false</c> if it isn't in the set.",
                    field.name()
                ),
            )
        };
        let signature: Signature = Signature::from(format!("{verb}{}Element", field.ident()))
            .with_result("bool")
            .with_param(("value", context.key_type_of(base)));
        let call: String = format!(
            "{}.{function}<{generics}>({}, value)",
            Self::ELEMENT_SETTERS,
            self.rewrite_bytes(rewrite)
        );
        self.with_obsolete(
            self.rewritten_editor(Function::from(signature), rewrite, doc, call),
            field.docs().is_deprecated(),
        )
    }

    /// Creates the setter of the value of a key of the map `field`, of the `key` and `value` types.
    fn rewritten_entry_setter(
        &self,
        context: &CSharpContext,
        field: &CSharpField,
        rewrite: FieldRewrite,
        key: &TypeTag,
        value: &TypeTag,
    ) -> Function {
        let signature: Signature = Signature::from(format!("Set{}Entry", field.ident()))
            .with_param(("key", context.key_type_of(key)))
            .with_param(("value", context.type_of(value)));
        let call: String = format!(
            "{}.MapWith<{}>({}, key, value)",
            Self::ELEMENT_SETTERS,
            self.entry_generics(context, key, value),
            self.rewrite_bytes(rewrite)
        );
        let mut function: Function = Function::from(signature)
            .with_comment(format!(
                " Sets the value of the <paramref name=\"key\"/> of the <c>{}</c> field to the \
                 <paramref name=\"value\"/>.",
                field.name()
            ))
            .with_access(Access::Public)
            .with_semi(self.rewrite_get(rewrite, false))
            .with_semi(format!("byte[] encoded = {call}"));
        for set in self.rewrite_set(rewrite) {
            function.add_semi(set);
        }
        self.with_obsolete(function, field.docs().is_deprecated())
    }

    /// Creates the remover of the entry of a key of the map `field`, of the `key` and `value`
    /// types.
    fn rewritten_entry_remover(
        &self,
        context: &CSharpContext,
        field: &CSharpField,
        rewrite: FieldRewrite,
        key: &TypeTag,
        value: &TypeTag,
    ) -> Function {
        let signature: Signature = Signature::from(format!("Remove{}Entry", field.ident()))
            .with_result("bool")
            .with_param(("key", context.key_type_of(key)));
        let doc: String = format!(
            " Removes the <paramref name=\"key\"/> from the <c>{}</c> field. Returns <c>false</c> \
             if it isn't in the map.",
            field.name()
        );
        let call: String = format!(
            "{}.MapWithout<{}>({}, key)",
            Self::ELEMENT_SETTERS,
            self.entry_generics(context, key, value),
            self.rewrite_bytes(rewrite)
        );
        self.with_obsolete(
            self.rewritten_editor(Function::from(signature), rewrite, doc, call),
            field.docs().is_deprecated(),
        )
    }

    /// Adds the `doc` and the body of an editor to the `function`.
    ///
    /// # Note
    /// - The editor returns if it changed the field.
    /// - The runtime `call` gets the encoding of the changed field, or `null` if it is the same.
    fn rewritten_editor(
        &self,
        function: Function,
        rewrite: FieldRewrite,
        doc: String,
        call: String,
    ) -> Function {
        let mut function: Function = function
            .with_comment(doc)
            .with_access(Access::Public)
            .with_semi(self.rewrite_get(rewrite, false))
            .with_statement(
                IfStatement::from(format!("{call} is not {{ }} encoded"))
                    .with_success_statements(Block::default().with_semi("return false")),
            );
        for set in self.rewrite_set(rewrite) {
            function.add_semi(set);
        }
        function.with_semi("return true")
    }

    /// Creates the setter of an element of the list or the array `field`, without its body.
    ///
    /// # Note
    /// - The elements have the `base` type.
    pub(crate) fn element_setter(
        &self,
        context: &CSharpContext,
        field: &CSharpField,
        base: &TypeTag,
    ) -> Function {
        let function: Function =
            Function::from(self.element_setter_signature(context, field, base))
                .with_comment(self.element_setter_comment(field))
                .with_access(Access::Public);
        self.with_obsolete(function, field.docs().is_deprecated())
    }

    /// Gets the comment of the setter of the element at an index of the list or the array `field`.
    pub(crate) fn element_setter_comment(&self, field: &CSharpField) -> String {
        format!(
            " Sets the element at the <paramref name=\"index\"/> of the <c>{}</c> field to the \
             <paramref name=\"value\"/>.",
            field.name()
        )
    }

    /// Creates the signature of the setter of an element of the list or the array `field`.
    ///
    /// # Note
    /// - The elements have the `base` type.
    pub(crate) fn element_setter_signature(
        &self,
        context: &CSharpContext,
        field: &CSharpField,
        base: &TypeTag,
    ) -> Signature {
        Signature::from(format!("Set{}At", field.ident()))
            .with_param(("index", "int"))
            .with_param(("value", context.type_of(base)))
    }

    /// Gets the generic arguments of the runtime functions of the elements of the `base` type.
    ///
    /// # Note
    /// - With `is_key`, the elements are of a set, with the types and the codecs of keys.
    pub(crate) fn element_generics(
        &self,
        context: &CSharpContext,
        base: &TypeTag,
        is_key: bool,
    ) -> String {
        if is_key {
            format!(
                "{}, {}",
                context.key_type_of(base),
                context.key_codec_of(base)
            )
        } else {
            format!("{}, {}", context.type_of(base), context.codec_of(base))
        }
    }

    /// Gets the generic arguments of the runtime functions of entries of the `key` and `value`
    /// types.
    fn entry_generics(&self, context: &CSharpContext, key: &TypeTag, value: &TypeTag) -> String {
        format!(
            "{}, {}",
            self.element_generics(context, key, true),
            self.element_generics(context, value, false)
        )
    }
}

impl CSharpGenerator {
    //! Field Rewrites

    /// Gets the statement that gets the encoding of the field of the `rewrite` as `field`.
    ///
    /// # Note
    /// - An absent field is no bytes.
    /// - With `is_array`, a message also gets if the field is present, as `isPresent`.
    fn rewrite_get(&self, rewrite: FieldRewrite, is_array: bool) -> String {
        match rewrite {
            FieldRewrite::Tail {
                ends, count, index, ..
            } => format!(
                "{} field = {}.Entry(_bytes, {ends}, {}, {index})",
                Self::BYTES,
                Self::STRUCTS,
                count + 1
            ),
            FieldRewrite::Message { tag } => {
                let target: &str = if is_array { "bool isPresent" } else { "_" };
                format!(
                    "{target} = {}.TryGet(_bytes, {tag}, out {} field)",
                    Self::ENCODED_MESSAGES,
                    CSharpContext::MEMORY
                )
            }
        }
    }

    /// Gets the C# bytes of the encoding the statement of [Self::rewrite_get] gets.
    fn rewrite_bytes(&self, rewrite: FieldRewrite) -> &'static str {
        match rewrite {
            FieldRewrite::Tail { .. } => "field",
            FieldRewrite::Message { .. } => "field.Span",
        }
    }

    /// Gets the C# condition that the optional field of the `rewrite` is present.
    ///
    /// # Note
    /// - It follows the statement of [Self::rewrite_get] for an array.
    fn rewrite_presence(&self, rewrite: FieldRewrite) -> Option<String> {
        match rewrite {
            FieldRewrite::Tail { presence, .. } => {
                presence.map(|(offset, bit)| self.byte_bit("_bytes", offset, bit))
            }
            FieldRewrite::Message { .. } => Some("isPresent".to_string()),
        }
    }

    /// Gets the statements that set the field of the `rewrite` to the `encoded` bytes.
    ///
    /// # Note
    /// - An optional field of a struct sets its presence bit too.
    fn rewrite_set(&self, rewrite: FieldRewrite) -> Vec<String> {
        match rewrite {
            FieldRewrite::Tail {
                ends,
                count,
                index,
                presence,
            } => {
                let mut statements: Vec<String> = vec![format!(
                    "{}.SetEncodedEntry(ref _bytes, {ends}, {}, {index}, encoded)",
                    Self::STRUCTS,
                    count + 1
                )];
                if let Some((offset, bit)) = presence {
                    statements.push(format!(
                        "{}.SetBit(_bytes, {offset}, {bit}, true)",
                        Self::STRUCTS
                    ));
                }
                statements
            }
            FieldRewrite::Message { tag } => vec![format!(
                "{}.SetEncoded(ref _bytes, {tag}, encoded)",
                Self::ENCODED_MESSAGES
            )],
        }
    }
}
