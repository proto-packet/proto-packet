use crate::java::{JavaGenerator, Locals, StoredField};
use crate::jvm::{JvmCodecs, JvmFile, JvmTypes};
use code_gen::java::{
    Access, Function, IfStatement, Signature, Var, WithAccess, WithComments, WithResult,
    WithVarParams,
};
use code_gen::{Block, WithStatements};
use proto_packet_tree::TypeTag;

/// How a buf writes a field again with one element changed.
pub(crate) struct Rewrite {
    /// The expression of the range of the field, or -1 if it is absent.
    pub(crate) range: String,

    /// The statements that set the field to the encoded value in the local `writer`.
    pub(crate) set: Vec<String>,
}

impl JavaGenerator {
    //! Element Setters

    /// Generates the element setters of the list, the array, the set or the map `field`.
    ///
    /// # Note
    /// - A native type holds immutable values, so its setters copy the value.
    /// - A buf writes the field again, as the `rewrite` says.
    pub(crate) fn gen_element_setters(
        &self,
        file: &JvmFile<'_>,
        field: &StoredField,
        rewrite: Option<&Rewrite>,
    ) -> Vec<Function> {
        let functions: Vec<Function> = match field.field.type_tag {
            TypeTag::List { base } | TypeTag::Array { base, .. } => {
                vec![self.gen_list_element_setter(file, field, base, rewrite)]
            }
            TypeTag::Set { base } => vec![
                self.gen_set_editor(file, field, base, true, rewrite),
                self.gen_set_editor(file, field, base, false, rewrite),
            ],
            TypeTag::Map { key, value } => vec![
                self.gen_map_entry_setter(file, field, key, value, rewrite),
                self.gen_map_entry_remover(file, field, key, rewrite),
            ],
            _ => Vec::default(),
        };
        functions
            .into_iter()
            .map(|function: Function| self.deprecate_if(function, field.docs.is_deprecated()))
            .collect()
    }

    /// Generates the setter of an element of the list or the array `field`.
    fn gen_list_element_setter(
        &self,
        file: &JvmFile<'_>,
        field: &StoredField,
        base: &TypeTag,
        rewrite: Option<&Rewrite>,
    ) -> Function {
        let locals: Locals = Locals::new(file);
        let index: String = file.local("index");
        let value: &str = locals.value.as_str();
        let mut function: Function = self.gen_at_setter_start(file, field, base);
        let edits: String = file.rt("codec.Edits");
        let Some(rewrite) = rewrite else {
            let stored: String = field.stored("this");
            let checked: String = self.checked_element(file, base, value);
            return function.with_semi(format!(
                "{stored} = {edits}.withElement({stored}, {index}, {checked})"
            ));
        };
        let codec: String = self.codec(file, base);
        let call: String = match field.field.type_tag {
            TypeTag::Array { len, .. } => format!(
                "{edits}.arrayWithElement(this.bytes, {}, {codec}, {len}, {index}, {value})",
                rewrite.range
            ),
            _ => format!(
                "{edits}.listWithElement(this.bytes, {}, {codec}, {index}, {value})",
                rewrite.range
            ),
        };
        self.add_rewrite(file, &mut function, rewrite, call.as_str());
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
        let mut function: Function = Function::from(signature).with_access(Access::Public);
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
        let signature: Signature = Signature::from(field.field.at_setter())
            .with_param(Var::from((index.as_str(), "int")))
            .with_param(Var::from((
                value.as_str(),
                self.value_type(file, base).as_str(),
            )));
        let absent: &str = match (field.field.type_tag, field.field.is_optional) {
            (TypeTag::Array { .. }, true) => ", or the field is absent",
            _ => "",
        };
        let comments: Vec<String> = vec![
            format!(
                " Sets the element at the {{@code {index}}} of {}.",
                self.doc_name(field)
            ),
            String::default(),
            format!(" @param {index} the index"),
            format!(" @param {value} the element"),
            format!(
                " @throws IndexOutOfBoundsException if the {{@code {index}}} is past the last \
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
        rewrite: Option<&Rewrite>,
    ) -> Function {
        let locals: Locals = Locals::new(file);
        let value: &str = locals.value.as_str();
        let (name, verb, returns): (String, &str, &str) = if is_adder {
            (
                field.field.element_adder(),
                "Adds the {@code value} to",
                "it wasn't",
            )
        } else {
            (
                field.field.element_remover(),
                "Removes the {@code value} from",
                "it was",
            )
        };
        let mut function: Function = self.gen_element_setter_start(
            name.as_str(),
            &[(value, self.value_type(file, base))],
            Some("boolean"),
        );
        let verb: String = verb.replace("value", value);
        function.add_comment(format!(" {verb} {}.", self.doc_name(field)));
        function.add_comment("");
        function.add_comment(format!(" @param {value} the element"));
        function.add_comment(format!(" @return whether {returns} in the set"));
        let edits: String = file.rt("codec.Edits");
        let codec: String = self.codec(file, base);
        match rewrite {
            None => {
                let call: String = if is_adder {
                    let checked: String = self.checked_element(file, base, value);
                    format!("{edits}.withElement({{}}, {checked}, {codec})")
                } else {
                    format!("{edits}.withoutElement({{}}, {value})")
                };
                let set_type: String = self.ref_type(file, field.field.type_tag);
                self.add_native_edit(file, &mut function, field, set_type.as_str(), &call);
            }
            Some(rewrite) => {
                let function_name: &str = if is_adder {
                    "setWithElement"
                } else {
                    "setWithoutElement"
                };
                let call: String = format!(
                    "{edits}.{function_name}(this.bytes, {}, {codec}, {value})",
                    rewrite.range
                );
                self.add_rewrite_if_changed(file, &mut function, rewrite, call.as_str());
            }
        }
        function
    }

    /// Generates the setter of an entry of the map `field`.
    fn gen_map_entry_setter(
        &self,
        file: &JvmFile<'_>,
        field: &StoredField,
        key: &TypeTag,
        value_tag: &TypeTag,
        rewrite: Option<&Rewrite>,
    ) -> Function {
        let locals: Locals = Locals::new(file);
        let key_name: String = file.local("key");
        let value: &str = locals.value.as_str();
        let mut function: Function = self.gen_element_setter_start(
            field.field.entry_setter().as_str(),
            &[
                (key_name.as_str(), self.value_type(file, key)),
                (value, self.value_type(file, value_tag)),
            ],
            None,
        );
        function.add_comment(format!(
            " Sets the value of the {{@code {key_name}}} of {}.",
            self.doc_name(field)
        ));
        function.add_comment("");
        function.add_comment(format!(" @param {key_name} the key"));
        function.add_comment(format!(" @param {value} the value"));
        let edits: String = file.rt("codec.Edits");
        let key_codec: String = self.codec(file, key);
        let Some(rewrite) = rewrite else {
            let stored: String = field.stored("this");
            let checked_key: String = self.checked_element(file, key, key_name.as_str());
            let checked_value: String = self.checked_element(file, value_tag, value);
            return function.with_semi(format!(
                "{stored} = {edits}.withEntry({stored}, {checked_key}, {checked_value}, {key_codec})"
            ));
        };
        let call: String = format!(
            "{edits}.mapWithEntry(this.bytes, {}, {key_codec}, {}, {key_name}, {value})",
            rewrite.range,
            self.codec(file, value_tag)
        );
        self.add_rewrite(file, &mut function, rewrite, call.as_str());
        function
    }

    /// Generates the remover of an entry of the map `field`.
    fn gen_map_entry_remover(
        &self,
        file: &JvmFile<'_>,
        field: &StoredField,
        key: &TypeTag,
        rewrite: Option<&Rewrite>,
    ) -> Function {
        let key_name: String = file.local("key");
        let mut function: Function = self.gen_element_setter_start(
            field.field.entry_remover().as_str(),
            &[(key_name.as_str(), self.value_type(file, key))],
            Some("boolean"),
        );
        function.add_comment(format!(
            " Removes the {{@code {key_name}}} from {}.",
            self.doc_name(field)
        ));
        function.add_comment("");
        function.add_comment(format!(" @param {key_name} the key"));
        function.add_comment(" @return whether it was in the map");
        let edits: String = file.rt("codec.Edits");
        match rewrite {
            None => {
                let call: String = format!("{edits}.withoutEntry({{}}, {key_name})");
                let map_type: String = self.ref_type(file, field.field.type_tag);
                self.add_native_edit(file, &mut function, field, map_type.as_str(), &call);
            }
            Some(rewrite) => {
                let TypeTag::Map { value, .. } = field.field.type_tag else {
                    unreachable!("the field is a map");
                };
                let call: String = format!(
                    "{edits}.mapWithoutEntry(this.bytes, {}, {}, {}, {key_name})",
                    rewrite.range,
                    self.codec(file, key),
                    self.codec(file, value)
                );
                self.add_rewrite_if_changed(file, &mut function, rewrite, call.as_str());
            }
        }
        function
    }

    /// Creates the public element setter with the `name`, the `params` and the `result`.
    fn gen_element_setter_start(
        &self,
        name: &str,
        params: &[(&str, String)],
        result: Option<&str>,
    ) -> Function {
        let mut signature: Signature = Signature::from(name);
        if let Some(result) = result {
            signature.set_result(result);
        }
        for (param, java_type) in params {
            signature.add_param(Var::from((*param, java_type.as_str())));
        }
        Function::from(signature).with_access(Access::Public)
    }

    /// Adds the statements that set the `field` of a native type to the copy the `call` gets.
    ///
    /// # Note
    /// - The `call` has `{}` where the stored value goes, and gets the same value if it is
    ///   unchanged.
    /// - The function returns if the value changed.
    fn add_native_edit(
        &self,
        file: &JvmFile<'_>,
        function: &mut Function,
        field: &StoredField,
        java_type: &str,
        call: &str,
    ) {
        let stored: String = field.stored("this");
        let edited: String = file.local("edited");
        let is_changed: String = file.local("isChanged");
        function.add_semi(format!(
            "{java_type} {edited} = {}",
            call.replace("{}", stored.as_str())
        ));
        function.add_semi(format!("boolean {is_changed} = {edited} != {stored}"));
        function.add_semi(format!("{stored} = {edited}"));
        function.add_semi(format!("return {is_changed}"));
    }

    /// Adds the statements that set the field to the encoded value the `call` gets.
    fn add_rewrite(
        &self,
        file: &JvmFile<'_>,
        function: &mut Function,
        rewrite: &Rewrite,
        call: &str,
    ) {
        let java_writer: String = file.rt("Writer");
        let writer: String = Locals::new(file).writer;
        function.add_semi(format!("{java_writer} {writer} = {call}"));
        for statement in &rewrite.set {
            function.add_semi(statement.as_str());
        }
    }

    /// Adds the statements that set the field to the encoded value the `call` gets, if it changed.
    ///
    /// # Note
    /// - The `call` gets `null` if the field is unchanged.
    /// - The function returns if the field changed.
    fn add_rewrite_if_changed(
        &self,
        file: &JvmFile<'_>,
        function: &mut Function,
        rewrite: &Rewrite,
        call: &str,
    ) {
        let java_writer: String = file.rt("Writer");
        let writer: String = Locals::new(file).writer;
        function.add_semi(format!("{java_writer} {writer} = {call}"));
        function.add_statement(
            IfStatement::from(format!("{writer} == null"))
                .with_success_statements(Block::default().with_semi("return false")),
        );
        for statement in &rewrite.set {
            function.add_semi(statement.as_str());
        }
        function.add_semi("return true");
    }
}
