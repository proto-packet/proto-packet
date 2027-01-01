use crate::jvm::{JvmCodecs, JvmFile, JvmTypes};
use crate::kotlin::{KotlinGenerator, Locals, StoredField};
use code_gen::WithStatements;
use code_gen::kotlin::{Function, Signature, Var, WithComments, WithResult, WithVarParams};
use proto_packet_tree::TypeTag;

/// How a buf writes a field again with one element changed.
pub(crate) struct Rewrite {
    /// The name of the bytes of the buf.
    pub(crate) bytes: String,

    /// The expression of the range of the field, or -1 if it is absent.
    pub(crate) range: String,

    /// The statements that set the field to the encoded value in the local `writer`.
    pub(crate) set: Vec<String>,
}

impl KotlinGenerator {
    //! Element Setters

    /// Generates the element setters of the list, the array, the set or the map `field` of a buf.
    ///
    /// # Note
    /// - The setters write the whole field again, as the `rewrite` says.
    pub(crate) fn gen_element_setters(
        &self,
        file: &JvmFile<'_>,
        field: &StoredField,
        rewrite: &Rewrite,
    ) -> Vec<Function> {
        let functions: Vec<Function> = match field.type_tag() {
            TypeTag::List { base } | TypeTag::Array { base, .. } => {
                let base: &TypeTag = self.element_type(base);
                vec![self.gen_list_element_setter(file, field, base, rewrite)]
            }
            TypeTag::Set { base } => vec![
                self.gen_set_editor(file, field, base, true, rewrite),
                self.gen_set_editor(file, field, base, false, rewrite),
            ],
            TypeTag::Map { key, value } => vec![
                self.gen_map_entry_setter(file, field, key, value, rewrite),
                self.gen_map_entry_remover(file, field, key, value, rewrite),
            ],
            _ => Vec::default(),
        };
        functions
            .into_iter()
            .map(|mut function: Function| {
                if field.docs.is_deprecated() {
                    self.add_deprecated(file, &mut function);
                }
                function
            })
            .collect()
    }

    /// Generates the setter of an element of the list or the array `field`.
    fn gen_list_element_setter(
        &self,
        file: &JvmFile<'_>,
        field: &StoredField,
        base: &TypeTag,
        rewrite: &Rewrite,
    ) -> Function {
        let index: String = file.local("index");
        let value: String = Locals::new(file).value;
        let edits: String = file.rt("codec.Edits");
        let codec: String = self.codec(file, base);
        let call: String = match field.type_tag() {
            TypeTag::Array { len, .. } => format!(
                "{edits}.arrayWithElement({}, {}, {codec}, {len}, {index}, {value})",
                rewrite.bytes, rewrite.range
            ),
            _ => format!(
                "{edits}.listWithElement({}, {}, {codec}, {index}, {value})",
                rewrite.bytes, rewrite.range
            ),
        };
        let mut function: Function = self.gen_at_setter_start(file, field, base);
        self.add_rewrite(file, &mut function, rewrite, call.as_str(), false);
        function
    }

    /// Generates the setter of an element of the list or the array `field`, without its code.
    ///
    /// # Note
    /// - The elements have the `base` type.
    pub(crate) fn gen_at_setter_start(
        &self,
        file: &JvmFile<'_>,
        field: &StoredField,
        base: &TypeTag,
    ) -> Function {
        let (signature, comments): (Signature, Vec<String>) =
            self.at_setter_signature(file, field, base);
        let mut function: Function = Function::from(signature);
        for comment in comments {
            function.add_comment(comment);
        }
        function
    }

    /// Gets the signature and the doc comment of the setter of an element of the `field`.
    ///
    /// # Note
    /// - The elements have the `base` type.
    pub(crate) fn at_setter_signature(
        &self,
        file: &JvmFile<'_>,
        field: &StoredField,
        base: &TypeTag,
    ) -> (Signature, Vec<String>) {
        let index: String = file.local("index");
        let value: String = Locals::new(file).value;
        let signature: Signature = Signature::from(self.element_name(field, "set", "At"))
            .with_param(Var::from((index.as_str(), file.kt("Int"))))
            .with_param(Var::from((value.as_str(), self.ref_type(file, base))));
        let absent: &str = match (field.type_tag(), field.is_optional()) {
            (TypeTag::Array { .. }, true) => ", or the field is absent",
            _ => "",
        };
        let comments: Vec<String> = vec![
            format!(
                " Sets the element at the `{index}` of the `{}` field.",
                field.name()
            ),
            String::default(),
            format!(
                " @throws IndexOutOfBoundsException if the `{index}` is past the last \
                 element{absent}"
            ),
        ];
        (signature, comments)
    }

    /// Generates the adder or the remover of an element of the set `field`.
    fn gen_set_editor(
        &self,
        file: &JvmFile<'_>,
        field: &StoredField,
        base: &TypeTag,
        is_adder: bool,
        rewrite: &Rewrite,
    ) -> Function {
        let value: String = Locals::new(file).value;
        let (name, function_name, doc): (String, &str, String) = if is_adder {
            (
                self.element_name(field, "add", "Element"),
                "setWithElement",
                format!(
                    " Adds the `{value}` to the `{}` field. Returns if it wasn't in the set.",
                    field.name()
                ),
            )
        } else {
            (
                self.element_name(field, "remove", "Element"),
                "setWithoutElement",
                format!(
                    " Removes the `{value}` from the `{}` field. Returns if it was in the set.",
                    field.name()
                ),
            )
        };
        let call: String = format!(
            "{}.{function_name}({}, {}, {}, {value})",
            file.rt("codec.Edits"),
            rewrite.bytes,
            rewrite.range,
            self.codec(file, base)
        );
        let mut function: Function = Function::from(
            Signature::from(name)
                .with_param(Var::from((value.as_str(), self.ref_type(file, base))))
                .with_result(file.kt("Boolean")),
        )
        .with_comment(doc);
        self.add_rewrite(file, &mut function, rewrite, call.as_str(), true);
        function
    }

    /// Generates the setter of an entry of the map `field`.
    fn gen_map_entry_setter(
        &self,
        file: &JvmFile<'_>,
        field: &StoredField,
        key: &TypeTag,
        value_tag: &TypeTag,
        rewrite: &Rewrite,
    ) -> Function {
        let key_name: String = file.local("key");
        let value: String = Locals::new(file).value;
        let call: String = format!(
            "{}.mapWithEntry({}, {}, {}, {}, {key_name}, {value})",
            file.rt("codec.Edits"),
            rewrite.bytes,
            rewrite.range,
            self.codec(file, key),
            self.codec(file, value_tag)
        );
        let mut function: Function = Function::from(
            Signature::from(self.element_name(field, "set", "Entry"))
                .with_param(Var::from((key_name.as_str(), self.ref_type(file, key))))
                .with_param(Var::from((value.as_str(), self.ref_type(file, value_tag)))),
        )
        .with_comment(format!(
            " Sets the value of the `{key_name}` of the `{}` field.",
            field.name()
        ));
        self.add_rewrite(file, &mut function, rewrite, call.as_str(), false);
        function
    }

    /// Generates the remover of an entry of the map `field`.
    fn gen_map_entry_remover(
        &self,
        file: &JvmFile<'_>,
        field: &StoredField,
        key: &TypeTag,
        value_tag: &TypeTag,
        rewrite: &Rewrite,
    ) -> Function {
        let key_name: String = file.local("key");
        let call: String = format!(
            "{}.mapWithoutEntry({}, {}, {}, {}, {key_name})",
            file.rt("codec.Edits"),
            rewrite.bytes,
            rewrite.range,
            self.codec(file, key),
            self.codec(file, value_tag)
        );
        let mut function: Function = Function::from(
            Signature::from(self.element_name(field, "remove", "Entry"))
                .with_param(Var::from((key_name.as_str(), self.ref_type(file, key))))
                .with_result(file.kt("Boolean")),
        )
        .with_comment(format!(
            " Removes the `{key_name}` from the `{}` field. Returns if it was in the map.",
            field.name()
        ));
        self.add_rewrite(file, &mut function, rewrite, call.as_str(), true);
        function
    }

    /// Adds the statements that set the field to the encoded value the `call` gets.
    ///
    /// # Note
    /// - If `is_editor`, the `call` gets `null` when the field is unchanged, and the function
    ///   returns if it changed.
    fn add_rewrite(
        &self,
        file: &JvmFile<'_>,
        function: &mut Function,
        rewrite: &Rewrite,
        call: &str,
        is_editor: bool,
    ) {
        let writer: String = Locals::new(file).writer;
        let unchanged: &str = if is_editor { " ?: return false" } else { "" };
        function.add_literal(format!(
            "val {writer}: {} = {call}{unchanged}",
            file.rt("Writer")
        ));
        for statement in &rewrite.set {
            function.add_literal(statement.as_str());
        }
        if is_editor {
            function.add_literal("return true");
        }
    }

    /// Gets the name of an element function of the `field`. (ex: `setNamesAt`)
    pub(crate) fn element_name(&self, field: &StoredField, verb: &str, suffix: &str) -> String {
        let setter: String = self.setter_name(field.name());
        let upper: &str = setter.strip_prefix("set").unwrap_or(setter.as_str());
        format!("{verb}{upper}{suffix}")
    }
}
