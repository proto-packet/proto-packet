use crate::go::packet::gen_message::GoMessageField;
use crate::go::packet::gen_struct::GoStructField;
use crate::go::{GoCode, GoFile, GoNames};
use crate::{FieldLayout, FieldPresence};
use proto_packet_tree::{TypeTag, WithFieldName, WithTypeTag};

/// Where an element setter of a buf gets the bytes of its field, and how it sets them again.
#[derive(Clone, Debug)]
enum Rewrite {
    /// An entry of the tail of a struct, at the `src` bytes, with the presence of its field.
    Tail {
        src: String,
        layout: FieldLayout,
        presence: FieldPresence,
    },

    /// A field of a message, with its tag number.
    Field { tag: u16 },
}

/// A list, an array, a set or a map field of a buf, whose elements are set.
#[derive(Clone, Copy, Debug)]
struct EditedField<'a> {
    /// The start of a method of the buf. (ex: `func (b *PointBuf)`)
    receiver: &'a str,

    /// The name of the field in the schema.
    field_name: &'a str,

    /// The Go name of the field.
    name: &'a str,

    /// How the field is written again.
    rewrite: &'a Rewrite,
}

impl Rewrite {
    //! Statements

    /// Writes the check that fails the setter of an element of an absent struct field.
    ///
    /// # Note
    /// - An absent array has no elements to set.
    /// - A message field is checked when it is got.
    fn check_present(&self, code: &mut GoCode) {
        if let Self::Tail {
            presence: FieldPresence::Bit { offset, bit },
            ..
        } = self
        {
            code.open(format!("if !protopacket.GetBit(b.b[{offset}], {bit}) {{").as_str());
            code.line("return protopacket.ErrIndexOutOfRange");
            code.close();
        }
    }

    /// Writes the statements that get the bytes of the field as `field`.
    ///
    /// # Note
    /// - An absent message array has no elements to set, so its setter fails with `is_array`.
    /// - An absent list, set or map has no bytes.
    fn get(&self, code: &mut GoCode, is_array: bool) {
        match self {
            Self::Tail { src, .. } => {
                code.line(format!("field := {src}").as_str());
            }
            Self::Field { tag } if is_array => {
                code.line(format!("field, ok := protopacket.MessageField(b.b, {tag})").as_str());
                code.open("if !ok {");
                code.line("return protopacket.ErrIndexOutOfRange");
                code.close();
            }
            Self::Field { tag } => {
                code.line(format!("field, _ := protopacket.MessageField(b.b, {tag})").as_str());
            }
        }
    }

    /// Writes the statements that set the bytes `edited` as the field, which is present after.
    ///
    /// # Note
    /// - The error of a buf that would be too large is returned with the `fail` prefix.
    /// - An array is present already, with `is_array`.
    fn set(&self, code: &mut GoCode, fail: &str, is_array: bool) {
        let set: String = match self {
            Self::Tail { layout, .. } => {
                let FieldLayout::Tail { ends, count, index } = layout else {
                    unreachable!("a rewritten struct field is in the tail")
                };
                format!("protopacket.SetTail(b.b, {ends}, {count}, {index}, edited)")
            }
            Self::Field { tag } => format!("protopacket.SetField(b.b, {tag}, edited, true)"),
        };
        code.line(format!("set, err := {set}").as_str());
        code.open("if err != nil {");
        code.line(format!("{fail}err").as_str());
        code.close();
        code.line("b.b = set");
        if let (
            false,
            Self::Tail {
                presence: FieldPresence::Bit { offset, bit },
                ..
            },
        ) = (is_array, self)
        {
            code.line(format!("protopacket.SetBit(b.b, {offset}, {bit}, true)").as_str());
        }
    }
}

impl GoFile<'_> {
    //! Element Setters

    /// Writes the setters of the elements of the fixed-size arrays of the header of a struct.
    ///
    /// # Note
    /// - The `receiver` is the start of a method of the struct of the `bytes`.
    /// - An element is set in place, and an absent array has no elements to set.
    pub(super) fn gen_header_element_setters(
        &self,
        code: &mut GoCode,
        receiver: &str,
        bytes: &str,
        (fields, names): (&[GoStructField<'_>], &[String]),
    ) {
        for (field, name) in fields.iter().zip(names) {
            let (FieldLayout::Bytes { offset, .. }, TypeTag::Array { len, base }) =
                (field.layout, field.field.base_type_tag())
            else {
                continue;
            };
            let setter: String = GoNames.element_setter_name(name);
            let field_name: &str = field.field.field_name().value();
            code.start_fn();
            code.blank();
            code.line(
                format!(
                    "// {setter} sets the element at the index of the field `{field_name}`, \
                     in place."
                )
                .as_str(),
            );
            let param: String = self.element_type(base);
            code.open(format!("{receiver} {setter}(i int, v {param}) error {{").as_str());
            if let FieldPresence::Bit { offset, bit } = field.presence {
                code.open(format!("if !protopacket.GetBit({bytes}[{offset}], {bit}) {{").as_str());
                code.line("return protopacket.ErrIndexOutOfRange");
                code.close();
            }
            self.encode_element(code, base, ("v", "value"), "return err");
            let size: String = self.element_size(base);
            code.line(
                format!(
                    "return protopacket.SetArrayElement({bytes}, {offset}, {len}, {size}, i, value)"
                )
                .as_str(),
            );
            code.close();
        }
    }

    /// Writes the element setters of the lists, the arrays, the sets and the maps in the tail of
    /// the struct buf with the `buf_name`.
    ///
    /// # Note
    /// - An element is set by writing the field again, with the encodings of its other elements.
    /// - An absent field has no elements, and a set or a map that is absent gets its first one.
    pub(super) fn gen_tail_element_setters(
        &self,
        code: &mut GoCode,
        buf_name: &str,
        (fields, names): (&[GoStructField<'_>], &[String]),
    ) {
        let receiver: String = format!("func (b *{buf_name})");
        for (field, name) in fields.iter().zip(names) {
            if let FieldLayout::Tail { .. } = field.layout {
                let (src, _): (String, bool) = Self::struct_field_src(field, "b.b");
                let rewrite: Rewrite = Rewrite::Tail {
                    src,
                    layout: field.layout,
                    presence: field.presence,
                };
                let edited: EditedField<'_> = EditedField {
                    receiver: receiver.as_str(),
                    field_name: field.field.field_name().value(),
                    name,
                    rewrite: &rewrite,
                };
                self.gen_rewritten_setters(code, edited, field.field.base_type_tag());
            }
        }
    }

    /// Writes the element setters of the lists, the arrays, the sets and the maps of the message
    /// buf with the `buf_name`.
    ///
    /// # Note
    /// - An element is set by writing the field again, with the encodings of its other elements.
    /// - An absent field has no elements, and a set or a map that is absent gets its first one.
    pub(super) fn gen_message_element_setters(
        &self,
        code: &mut GoCode,
        buf_name: &str,
        fields: &[GoMessageField<'_>],
    ) {
        let receiver: String = format!("func (b *{buf_name})");
        for field in fields {
            let rewrite: Rewrite = Rewrite::Field { tag: field.tag() };
            let edited: EditedField<'_> = EditedField {
                receiver: receiver.as_str(),
                field_name: field.field.field_name().value(),
                name: field.name,
                rewrite: &rewrite,
            };
            self.gen_rewritten_setters(code, edited, field.field.type_tag());
        }
    }

    /// Writes the element setters of the `field` of the `type_tag`.
    ///
    /// # Note
    /// - A field that isn't a list, an array, a set or a map has none.
    fn gen_rewritten_setters(&self, code: &mut GoCode, field: EditedField<'_>, type_tag: &TypeTag) {
        match type_tag {
            TypeTag::List { base } => {
                let size: String = self.element_size(base);
                let edit: String = format!("protopacket.ListWithElement(field, {size}, i, value)");
                self.gen_rewritten_element_setter(code, field, base, edit.as_str(), false);
            }
            TypeTag::Array { len, base } => {
                let size: String = self.element_size(base);
                let edit: String =
                    format!("protopacket.ArrayWithElement(field, {len}, {size}, i, value)");
                self.gen_rewritten_element_setter(code, field, base, edit.as_str(), true);
            }
            TypeTag::Set { base } => {
                let set: String = self.view_expr(type_tag, "field", 0);
                self.gen_set_editor(code, field, base, set.as_str(), true);
                self.gen_set_editor(code, field, base, set.as_str(), false);
            }
            TypeTag::Map { key, value } => {
                let map: String = self.view_expr(type_tag, "field", 0);
                self.gen_entry_setter(code, field, (key, value), map.as_str());
                self.gen_entry_remover(code, field, key, map.as_str());
            }
            _ => {}
        }
    }

    /// Writes the setter of an element of the `base` type of the list or the array `field`.
    ///
    /// # Note
    /// - The `edit` call of the runtime gets the encoding of the field with the element.
    /// - An absent array has no elements to set, with `is_array`.
    fn gen_rewritten_element_setter(
        &self,
        code: &mut GoCode,
        field: EditedField<'_>,
        base: &TypeTag,
        edit: &str,
        is_array: bool,
    ) {
        let setter: String = GoNames.element_setter_name(field.name);
        let param: String = self.element_type(base);
        code.start_fn();
        code.blank();
        code.line(
            format!(
                "// {setter} sets the element at the index of the field `{}`.",
                field.field_name
            )
            .as_str(),
        );
        code.open(format!("{} {setter}(i int, v {param}) error {{", field.receiver).as_str());
        if is_array {
            field.rewrite.check_present(code);
        }
        self.encode_element(code, base, ("v", "value"), "return err");
        field.rewrite.get(code, is_array);
        code.line(format!("edited, err := {edit}").as_str());
        code.open("if err != nil {");
        code.line("return err");
        code.close();
        field.rewrite.set(code, "return ", is_array);
        code.line("return nil");
        code.close();
    }

    /// Writes the adder, or the remover, of an element of the `base` type of the set `field`.
    ///
    /// # Note
    /// - The `set` is the ref of the bytes `field`.
    /// - A value that can't be encoded isn't in the set, so the remover gets `false`.
    fn gen_set_editor(
        &self,
        code: &mut GoCode,
        field: EditedField<'_>,
        base: &TypeTag,
        set: &str,
        is_adder: bool,
    ) {
        let field_name: &str = field.field_name;
        let (method, doc, edit, fail): (String, String, &str, &str) = if is_adder {
            let adder: String = GoNames.element_adder_name(field.name);
            let doc: String = format!(
                "// {adder} adds the value to the field `{field_name}`, and gets if it is new."
            );
            (adder, doc, "SetWithElement", "return false, err")
        } else {
            let remover: String = GoNames.element_remover_name(field.name);
            let doc: String = format!(
                "// {remover} removes the value from the field `{field_name}`, \
                 & gets if it was there."
            );
            (remover, doc, "SetWithoutElement", "return false, nil")
        };
        let param: String = self.element_type(base);
        code.start_fn();
        code.blank();
        code.line(doc.as_str());
        code.open(format!("{} {method}(v {param}) (bool, error) {{", field.receiver).as_str());
        self.encode_element(code, base, ("v", "value"), fail);
        field.rewrite.get(code, false);
        code.line(format!("edited, ok, err := protopacket.{edit}({set}, value)").as_str());
        code.open("if !ok {");
        code.line("return false, err");
        code.close();
        field.rewrite.set(code, "return false, ", false);
        code.line("return true, nil");
        code.close();
    }

    /// Writes the setter of an entry of the `key` and `value` types of the map `field`.
    ///
    /// # Note
    /// - The `map` is the ref of the bytes `field`.
    fn gen_entry_setter(
        &self,
        code: &mut GoCode,
        field: EditedField<'_>,
        (key, value): (&TypeTag, &TypeTag),
        map: &str,
    ) {
        let setter: String = GoNames.entry_setter_name(field.name);
        let (key_type, value_type): (String, String) = (self.go_type(key), self.go_type(value));
        code.start_fn();
        code.blank();
        code.line(
            format!(
                "// {setter} sets the value of the key of the field `{}`.",
                field.field_name
            )
            .as_str(),
        );
        code.open(
            format!(
                "{} {setter}(k {key_type}, v {value_type}) error {{",
                field.receiver
            )
            .as_str(),
        );
        self.encode_element(code, key, ("k", "key"), "return err");
        code.line("e = protopacket.FieldEncoder(nil)");
        self.encode(code, value, "v");
        Self::finish_element(code, "value", "return err");
        field.rewrite.get(code, false);
        code.line(format!("edited, err := protopacket.MapWithEntry({map}, key, value)").as_str());
        code.open("if err != nil {");
        code.line("return err");
        code.close();
        field.rewrite.set(code, "return ", false);
        code.line("return nil");
        code.close();
    }

    /// Writes the remover of an entry of the `key` type of the map `field`.
    ///
    /// # Note
    /// - The `map` is the ref of the bytes `field`.
    /// - A key that can't be encoded isn't in the map, so the remover gets `false`.
    fn gen_entry_remover(
        &self,
        code: &mut GoCode,
        field: EditedField<'_>,
        key: &TypeTag,
        map: &str,
    ) {
        let remover: String = GoNames.entry_remover_name(field.name);
        code.start_fn();
        code.blank();
        code.line(
            format!(
                "// {remover} removes the key from the field `{}`, and gets if it was there.",
                field.field_name
            )
            .as_str(),
        );
        let key_type: String = self.go_type(key);
        code.open(
            format!(
                "{} {remover}(k {key_type}) (bool, error) {{",
                field.receiver
            )
            .as_str(),
        );
        self.encode_element(code, key, ("k", "key"), "return false, nil");
        field.rewrite.get(code, false);
        code.line(format!("edited, ok, err := protopacket.MapWithoutEntry({map}, key)").as_str());
        code.open("if !ok {");
        code.line("return false, err");
        code.close();
        field.rewrite.set(code, "return false, ", false);
        code.line("return true, nil");
        code.close();
    }

    /// Writes the encoding of the element of the `type_tag` at the `place`, into the `target`.
    ///
    /// # Note
    /// - An element is a field of a value that nothing holds, so it has a level less.
    /// - The encoding fails with the `fail` statement.
    fn encode_element(
        &self,
        code: &mut GoCode,
        type_tag: &TypeTag,
        (place, target): (&str, &str),
        fail: &str,
    ) {
        code.line("e := protopacket.FieldEncoder(nil)");
        self.encode(code, type_tag, place);
        Self::finish_element(code, target, fail);
    }

    /// Writes the end of the encoding of an element into the `target`, which fails with `fail`.
    fn finish_element(code: &mut GoCode, target: &str, fail: &str) {
        code.line(format!("{target}, err := e.Finish(nil)").as_str());
        code.open("if err != nil {");
        code.line(fail);
        code.close();
    }
}
