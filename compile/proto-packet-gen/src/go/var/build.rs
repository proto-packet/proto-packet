use crate::TypeLayout;
use crate::go::var::unparen;
use crate::go::{GoCode, GoFile, GoKind, GoNames, Slot};
use proto_packet_tree::TypeTag;

/// The form of a value that is encoded.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub(crate) enum Form {
    /// The native Go value.
    Native,

    /// The builder of the value, which is the native value when its type has no builder.
    Builder,
}

impl GoFile<'_> {
    //! Builder Types

    /// Checks if a value of the `type_tag` has a builder that isn't its Go type.
    pub(crate) fn is_built(&self, type_tag: &TypeTag) -> bool {
        self.context().is_built(type_tag)
    }

    /// Gets the Go type of the builder of a value of the `type_tag`.
    ///
    /// # Note
    /// - A list that isn't of bytes is its elements, which are builders.
    /// - A set is its elements and a map is its entries, whose elements and keys are Go values.
    pub(crate) fn builder_type(&self, type_tag: &TypeTag) -> String {
        if !self.is_built(type_tag) {
            return self.go_type(type_tag);
        }
        match type_tag {
            TypeTag::Named(name) => {
                let go_name: &str = self.context().named(name.to_ref()).name.as_str();
                self.qualify(name.to_ref(), GoNames.builder_name(go_name).as_str())
            }
            TypeTag::List { base } => {
                format!("protopacket.Elements[{}]", self.builder_type(base))
            }
            TypeTag::Set { base } => format!("protopacket.Elements[{}]", self.go_type(base)),
            TypeTag::Map { key, value } => format!(
                "protopacket.Entries[{}, {}]",
                self.go_type(key),
                self.builder_type(value)
            ),
            TypeTag::Array { len, base } => format!("[{len}]{}", self.builder_type(base)),
            TypeTag::Option { base } => {
                format!("protopacket.Option[{}]", self.builder_type(base))
            }
            _ => self.go_type(type_tag),
        }
    }

    /// Gets the Go type of the builder of a member of the `type_tag`, boxed or not.
    pub(crate) fn builder_member_type(&self, is_boxed: bool, type_tag: &TypeTag) -> String {
        if !self.context().is_pointer(is_boxed, type_tag) {
            return self.builder_type(type_tag);
        }
        match type_tag {
            TypeTag::Option { base } => format!("*{}", self.builder_type(base)),
            _ => format!("*{}", self.builder_type(type_tag)),
        }
    }

    /// Gets the Go type of a member of the `type_tag` in the `form`.
    pub(crate) fn form_member_type(
        &self,
        form: Form,
        is_boxed: bool,
        type_tag: &TypeTag,
    ) -> String {
        match form {
            Form::Native => self.member_type(is_boxed, type_tag),
            Form::Builder => self.builder_member_type(is_boxed, type_tag),
        }
    }
}

impl GoFile<'_> {
    //! Builders of Values

    /// Gets an expression of the builder of the Go `value` of the `type_tag`, at a place.
    ///
    /// # Note
    /// - A list is mapped to the builders of its elements when they are got.
    /// - The `depth` makes the names of the parameters of a func literal unique.
    pub(crate) fn builder_of(&self, type_tag: &TypeTag, value: &str, depth: usize) -> String {
        if !self.is_built(type_tag) {
            return value.to_string();
        }
        let e: String = format!("e{depth}");
        let next: usize = depth + 1;
        match type_tag {
            TypeTag::Named(name) => {
                let go_name: &str = self.context().named(name.to_ref()).name.as_str();
                let of: String =
                    self.qualify(name.to_ref(), GoNames.builder_of_name(go_name).as_str());
                if self.kind(type_tag) == Some(GoKind::Variant) {
                    format!("{of}({value})")
                } else {
                    format!("{of}(&{value})")
                }
            }
            TypeTag::List { base } => {
                if self.is_built(base) {
                    let signature: String = format!(
                        "func({e} {}) {}",
                        self.go_type(base),
                        self.builder_type(base)
                    );
                    let element: String = self.builder_of(base, e.as_str(), next);
                    let f: String = Self::closure(signature.as_str(), element.as_str());
                    format!("protopacket.MapList({value}, {f})")
                } else {
                    format!("protopacket.Slice[{}]({value})", self.go_type(base))
                }
            }
            TypeTag::Set { base } => format!("protopacket.Slice[{}]({value})", self.go_type(base)),
            TypeTag::Map {
                key,
                value: map_value,
            } => {
                let entries: String = if self.context().is_comparable(key) {
                    format!("protopacket.EntriesOf({value})")
                } else {
                    value.to_string()
                };
                if self.is_built(map_value) {
                    let signature: String = format!(
                        "func({e} {}) {}",
                        self.go_type(map_value),
                        self.builder_type(map_value)
                    );
                    let element: String = self.builder_of(map_value, e.as_str(), next);
                    let f: String = Self::closure(signature.as_str(), element.as_str());
                    format!("protopacket.MapEntries({entries}, {f})")
                } else if self.context().is_comparable(key) {
                    entries
                } else {
                    format!(
                        "protopacket.EntrySlice[{}, {}]({value})",
                        self.go_type(key),
                        self.go_type(map_value)
                    )
                }
            }
            TypeTag::Array { base, .. } => {
                let go_type: String = self.builder_type(type_tag);
                let (a, i): (String, String) = (format!("a{depth}"), format!("i{depth}"));
                let element: String = self.builder_of(base, format!("{value}[{i}]").as_str(), next);
                format!(
                    "func() {go_type} {{\n\tvar {a} {go_type}\n\tfor {i} := range {a} {{\n\t\t\
                     {a}[{i}] = {}\n\t}}\n\treturn {a}\n}}()",
                    element.replace('\n', "\n\t\t")
                )
            }
            TypeTag::Option { base } => {
                let signature: String = format!(
                    "func({e} {}) {}",
                    self.go_type(base),
                    self.builder_type(base)
                );
                let element: String = self.builder_of(base, e.as_str(), next);
                let f: String = Self::closure(signature.as_str(), element.as_str());
                format!("protopacket.MapOption({value}, {f})")
            }
            _ => value.to_string(),
        }
    }

    /// Gets an expression of the builder of the member of the `type_tag` at the `place`.
    pub(crate) fn builder_of_member(
        &self,
        is_boxed: bool,
        type_tag: &TypeTag,
        place: &str,
        depth: usize,
    ) -> String {
        if !self.context().is_pointer(is_boxed, type_tag) {
            return self.builder_of(type_tag, place, depth);
        }
        let base: &TypeTag = match type_tag {
            TypeTag::Option { base } => base,
            _ => type_tag,
        };
        if !self.is_built(base) {
            return place.to_string();
        }
        let f: String = match (base, self.kind(base)) {
            (TypeTag::Named(name), Some(GoKind::Struct | GoKind::Message)) => {
                let go_name: &str = self.context().named(name.to_ref()).name.as_str();
                self.qualify(name.to_ref(), GoNames.builder_of_name(go_name).as_str())
            }
            _ => {
                let e: String = format!("e{depth}");
                let signature: String = format!(
                    "func({e} *{}) {}",
                    self.go_type(base),
                    self.builder_type(base)
                );
                let value: String = self.builder_of(base, format!("(*{e})").as_str(), depth + 1);
                Self::closure(signature.as_str(), value.as_str())
            }
        };
        format!("protopacket.MapPointer({place}, {f})")
    }
}

impl GoFile<'_> {
    //! Encode Builders

    /// Writes the encoding of the `value` of the `type_tag` in the `form`.
    pub(crate) fn encode_form(
        &self,
        form: Form,
        code: &mut GoCode,
        type_tag: &TypeTag,
        value: &str,
    ) {
        match form {
            Form::Native => self.encode(code, type_tag, value),
            Form::Builder => self.encode_builder(code, type_tag, value),
        }
    }

    /// Writes the encoding of an optional value of the `base` type in the `form`, in its `slot`.
    pub(crate) fn encode_option_form(
        &self,
        form: Form,
        code: &mut GoCode,
        base: &TypeTag,
        slot: &Slot,
    ) {
        match form {
            Form::Native => self.encode_option(code, base, slot),
            Form::Builder => self.encode_builder_option(code, base, slot),
        }
    }

    /// Writes the encoding of the member at the `place` in the `form`.
    pub(crate) fn encode_member_form(
        &self,
        form: Form,
        code: &mut GoCode,
        is_boxed: bool,
        type_tag: &TypeTag,
        place: &str,
    ) {
        if form == Form::Native || !self.is_built(type_tag) {
            return self.encode_member(code, is_boxed, type_tag, place);
        }
        let is_pointer: bool = self.context().is_pointer(is_boxed, type_tag);
        match type_tag {
            TypeTag::Option { base } if is_pointer => {
                self.encode_builder_option(code, base, &Slot::Pointer(place.to_string()));
            }
            _ if is_pointer => {
                let value: String = format!("(*protopacket.OrZero({place}))");
                self.encode_builder(code, type_tag, value.as_str());
            }
            _ => self.encode_builder(code, type_tag, place),
        }
    }

    /// Writes the encoding of the builder `value` of the `type_tag`, at a place.
    ///
    /// # Note
    /// - A value whose type has no builder is encoded like its Go value.
    fn encode_builder(&self, code: &mut GoCode, type_tag: &TypeTag, value: &str) {
        if !self.is_built(type_tag) {
            return self.encode(code, type_tag, value);
        }
        match type_tag {
            TypeTag::List { base } => {
                let count: String = format!("protopacket.Len({value})");
                let element = |index: &str| format!("{value}.At({index})");
                self.encode_builder_elements(code, base, count.as_str(), &element, Form::Builder);
            }
            TypeTag::Set { base } => self.encode_builder_set(code, base, value),
            TypeTag::Map {
                key,
                value: map_value,
            } => self.encode_builder_map(code, key, map_value, value),
            TypeTag::Array { len, base } => self.encode_builder_array(code, base, len.get(), value),
            TypeTag::Option { base } => {
                self.encode_builder_option(code, base, &Slot::Option(value.to_string()));
            }
            _ => self.encode(code, type_tag, value),
        }
    }

    /// Writes the encoding of an optional builder of the `base` type, in its `slot`.
    fn encode_builder_option(&self, code: &mut GoCode, base: &TypeTag, slot: &Slot) {
        if !self.is_built(base) {
            return self.encode_option(code, base, slot);
        }
        let present: String = slot.present();
        let value: String = slot.value();
        code.open(format!("if {present} {{").as_str());
        if self.kind(base) == Some(GoKind::Variant) {
            self.encode_builder(code, base, value.as_str());
            code.close();
            return;
        }
        code.line("e.Uint8(1)");
        self.encode_builder(code, base, value.as_str());
        code.reopen("} else {");
        match TypeLayout::option(self.layout(), base) {
            TypeLayout::Bytes { size } if size > 1 => {
                code.line(format!("e.Zeros({size})").as_str())
            }
            _ => code.line("e.Uint8(0)"),
        }
        code.close();
    }

    /// Writes the encoding of the `count` of elements of the `base` type in the `form`, as a list.
    ///
    /// # Note
    /// - An element is put in a variable, so a method with a pointer receiver can be called on it.
    fn encode_builder_elements(
        &self,
        code: &mut GoCode,
        base: &TypeTag,
        count: &str,
        element: &dyn Fn(&str) -> String,
        form: Form,
    ) {
        let n: usize = code.temp();
        let index: String = format!("i{n}");
        let el: String = format!("el{n}");
        match self.type_layout(base) {
            TypeLayout::Bit => {
                code.line(format!("bits{n} := make([]bool, {count})").as_str());
                code.open(format!("for {index} := range bits{n} {{").as_str());
                code.line(format!("bits{n}[{index}] = {}", element(index.as_str())).as_str());
                code.close();
                code.line(format!("e.BitList(bits{n})").as_str());
            }
            TypeLayout::Bytes { size } if size > 0 => {
                code.open(format!("for {index} := range {count} {{").as_str());
                code.line(format!("{el} := {}", element(index.as_str())).as_str());
                self.encode_form(form, code, base, el.as_str());
                code.close();
            }
            _ => {
                code.open(format!("if count{n} := {count}; count{n} > 0 {{").as_str());
                code.line(format!("start{n} := e.Len()").as_str());
                code.line(format!("e.Count(count{n})").as_str());
                code.line(format!("ends{n} := e.Reserve(4 * (count{n} - 1))").as_str());
                code.open(format!("for {index} := range count{n} {{").as_str());
                code.open(format!("if {index} > 0 {{").as_str());
                code.line(format!("e.End(ends{n}, {index}-1)").as_str());
                code.close();
                code.line(format!("{el} := {}", element(index.as_str())).as_str());
                self.encode_form(form, code, base, el.as_str());
                code.close();
                code.line(format!("e.Limit(start{n})").as_str());
                code.close();
            }
        }
    }

    /// Writes the encoding of the elements of a set of the `base` type, in the order of the format.
    fn encode_builder_set(&self, code: &mut GoCode, base: &TypeTag, value: &str) {
        let n: usize = code.temp();
        code.line(format!("count{n} := protopacket.Len({value})").as_str());
        code.line(format!("compare{n} := {}", self.compare_fn(base, 0)).as_str());
        code.open(
            format!("order{n}, ok{n} := protopacket.Order(count{n}, func(i, j int) int {{")
                .as_str(),
        );
        code.line(format!("return compare{n}({value}.At(i), {value}.At(j))").as_str());
        code.close_with("})");
        code.open(format!("if !ok{n} {{").as_str());
        code.line("e.Fail(protopacket.ErrInvalidSet)");
        code.close();
        let element = |index: &str| format!("{value}.At(protopacket.At(order{n}, {index}))");
        let count: String = format!("count{n}");
        self.encode_builder_elements(code, base, count.as_str(), &element, Form::Native);
    }

    /// Writes the encoding of the entries of a map of the `key` and `value` types, in key order.
    fn encode_builder_map(&self, code: &mut GoCode, key: &TypeTag, value: &TypeTag, map: &str) {
        let n: usize = code.temp();
        code.line(format!("count{n} := protopacket.Len({map})").as_str());
        code.line(format!("compare{n} := {}", self.compare_fn(key, 0)).as_str());
        code.open(
            format!("order{n}, ok{n} := protopacket.Order(count{n}, func(i, j int) int {{")
                .as_str(),
        );
        code.line(format!("return compare{n}({map}.Key(i), {map}.Key(j))").as_str());
        code.close_with("})");
        code.open(format!("if !ok{n} {{").as_str());
        code.line("e.Fail(protopacket.ErrInvalidMap)");
        code.close();
        code.open(format!("if count{n} > 0 {{").as_str());
        code.line(format!("start{n} := e.Reserve(4)").as_str());
        let key_element = |index: &str| format!("{map}.Key(protopacket.At(order{n}, {index}))");
        let count: String = format!("count{n}");
        self.encode_builder_elements(code, key, count.as_str(), &key_element, Form::Native);
        code.line(format!("e.End(start{n}, 0)").as_str());
        let element: String = format!("{map}.Value(protopacket.At(order{n}, i{n}))");
        let el: String = format!("el{n}");
        match self.type_layout(value) {
            TypeLayout::Bit => {
                code.line(format!("bits{n} := make([]bool, count{n})").as_str());
                code.open(format!("for i{n} := range bits{n} {{").as_str());
                code.line(format!("bits{n}[i{n}] = {element}").as_str());
                code.close();
                code.line(format!("e.BitArray(bits{n})").as_str());
            }
            TypeLayout::Bytes { .. } => {
                code.open(format!("for i{n} := range count{n} {{").as_str());
                code.line(format!("{el} := {element}").as_str());
                self.encode_builder(code, value, el.as_str());
                code.close();
            }
            TypeLayout::Tail => {
                code.line(format!("ends{n} := e.Reserve(4 * (count{n} - 1))").as_str());
                code.open(format!("for i{n} := range count{n} {{").as_str());
                code.open(format!("if i{n} > 0 {{").as_str());
                code.line(format!("e.End(ends{n}, i{n}-1)").as_str());
                code.close();
                code.line(format!("{el} := {element}").as_str());
                self.encode_builder(code, value, el.as_str());
                code.close();
            }
        }
        code.line(format!("e.Limit(start{n})").as_str());
        code.close();
    }

    /// Writes the encoding of an array of the `len` of builders of the `base` type.
    fn encode_builder_array(&self, code: &mut GoCode, base: &TypeTag, len: u32, value: &str) {
        let n: usize = code.temp();
        let element: String = format!("{value}[i{n}]");
        match self.type_layout(base) {
            TypeLayout::Tail => {
                code.line(format!("ends{n} := e.Reserve({})", 4 * (u64::from(len) - 1)).as_str());
                code.open(format!("for i{n} := range {} {{", unparen(value)).as_str());
                code.open(format!("if i{n} > 0 {{").as_str());
                code.line(format!("e.End(ends{n}, i{n}-1)").as_str());
                code.close();
                self.encode_builder(code, base, element.as_str());
                code.close();
                code.line(format!("e.Limit(ends{n})").as_str());
            }
            _ => {
                code.open(format!("for i{n} := range {} {{", unparen(value)).as_str());
                self.encode_builder(code, base, element.as_str());
                code.close();
            }
        }
    }
}
