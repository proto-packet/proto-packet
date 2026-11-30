use crate::rust::{
    FieldContext, FieldKind, Form, RustGenerator, StructBit, StructContext, TypeDecContext,
    TypedField,
};
use crate::{FieldLayout, FieldPresence};
use code_gen::WithStatements;
use code_gen::rust::{
    Access, Function, ImplBlock, Receiver, RustType, Signature, UnsafeBlock, Var, WithAccess,
    WithAttributes, WithComments, WithFunctions, WithReceiver, WithResult, WithUnsafeFlag,
    WithVarParams,
};
use proto_packet_tree::{FloatType, GeneralType, IntegerType, TimeType, TypeTag};

impl RustGenerator {
    //! Constants

    /// The path of the decode error of the runtime.
    pub(crate) const DECODE_ERROR: &str = "proto_packet::DecodeError";

    /// The path of the `io` module of the runtime.
    pub(crate) const IO: &str = "proto_packet::io";

    /// The name of the `io` module of the runtime in a function that imports it.
    pub(crate) const IO_LOCAL: &str = "io";

    /// The path of the `message` module of the runtime.
    pub(crate) const MESSAGE: &str = "proto_packet::message";

    /// The path of the `variant` module of the runtime.
    pub(crate) const VARIANT: &str = "proto_packet::variant";
}

impl RustGenerator {
    //! Forms

    /// Generates the start of the validating constructor of the encoded `form`.
    ///
    /// # Note
    /// - The constructor takes bytes of the `bytes` type.
    pub(crate) fn gen_form_new(&self, form: &str, bytes: &str) -> Function {
        let signature: Signature = Signature::from(Self::CONSTRUCTOR)
            .with_param(Var::from(("bytes", bytes)))
            .with_result(format!("Result<Self, {}>", Self::DECODE_ERROR));
        Function::from(signature)
            .with_comment(format!(" Creates a new {form} with the `bytes`."))
            .with_comment("")
            .with_comment(" # Errors")
            .with_comment(" Returns an error if the `bytes` are not a valid encoding.")
            .with_access(Access::Public)
    }

    /// Generates the constructor of the encoded `form` that skips validation.
    ///
    /// # Note
    /// - The constructor takes bytes of the `bytes` type.
    pub(crate) fn gen_form_new_unchecked(&self, form: &str, bytes: &str) -> Function {
        let signature: Signature = Signature::from("new_unchecked")
            .with_unsafe(true)
            .with_param(Var::from(("bytes", bytes)))
            .with_result("Self");
        Function::from(signature)
            .with_comment(format!(
                " Creates a new {form} with the `bytes`, without validating them."
            ))
            .with_comment("")
            .with_comment(" # Safety")
            .with_comment(" The `bytes` must be a valid encoding.")
            .with_attribute("must_use")
            .with_access(Access::Public)
            .with_const(true)
            .with_literal("Self { bytes }")
    }

    /// Generates the start of the getter of the `field` in the `form`, with the `signature`.
    ///
    /// # Note
    /// - A getter is `#[must_use]`, unless the type it returns already is.
    pub(crate) fn gen_field_getter<F>(
        &self,
        field: &F,
        form: Form,
        signature: Signature,
    ) -> Function
    where
        F: TypedField,
    {
        let mut getter: Function = Function::from(signature).with_comment(format!(
            " Gets the `{}` {}.",
            field.name(),
            field.noun()
        ));
        if !self.is_getter_type_must_use(field, form) {
            getter.add_attribute("must_use");
        }
        getter.with_access(Access::Public)
    }

    /// Checks if the type the getter of the `field` returns in the `form` is `#[must_use]`.
    ///
    /// # Note
    /// - A float, a time type or an enum is returned whole from every form.
    /// - A struct, a slice or an array is borrowed from a native type.
    /// - An encoded form returns a ref or a view, which isn't `#[must_use]`.
    /// - An `Option` isn't `#[must_use]`.
    fn is_getter_type_must_use<F>(&self, field: &F, form: Form) -> bool
    where
        F: TypedField,
    {
        if field.is_optional() {
            return false;
        }
        if *field.kind() == FieldKind::Enum {
            return true;
        }
        match field.type_tag() {
            type_tag @ (TypeTag::General(_)
            | TypeTag::Integer(_)
            | TypeTag::Float(_)
            | TypeTag::Time(_)) => self.is_type_must_use(type_tag),
            TypeTag::List { base } => form == Form::Native && self.is_type_must_use(base),
            type_tag @ (TypeTag::Named(_) | TypeTag::Array { .. }) => {
                form == Form::Native && self.is_type_must_use(type_tag)
            }
            TypeTag::Map { .. } | TypeTag::Option { .. } => false,
        }
    }

    /// Checks if the native Rust type of the `type_tag` is `#[must_use]`.
    ///
    /// # Note
    /// - A struct, a float & a time type are. An array is when its base type is.
    fn is_type_must_use(&self, type_tag: &TypeTag) -> bool {
        match type_tag {
            TypeTag::Named(_)
            | TypeTag::Float(_)
            | TypeTag::Time(_)
            | TypeTag::General(GeneralType::Bitset) => true,
            TypeTag::Array { base, .. } => self.is_type_must_use(base),
            TypeTag::General(_)
            | TypeTag::Integer(_)
            | TypeTag::List { .. }
            | TypeTag::Map { .. }
            | TypeTag::Option { .. } => false,
        }
    }
}

impl RustGenerator {
    //! Encoding

    /// Generates the `Encoding` impl block of the `target` type, which is a `noun`.
    ///
    /// # Note
    /// - The block has the `encoded_len` & the `unchecked` encoding functions.
    /// - The function that checks the `target` slice is the same for every form.
    pub(crate) fn gen_encoding<T>(
        &self,
        target: T,
        noun: &str,
        encoded_len: Function,
        unchecked: Function,
    ) -> ImplBlock
    where
        T: Into<RustType>,
    {
        let signature: Signature = Signature::from("encode_to_slice")
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from(("target", "&mut [u8]")))
            .with_result(format!("Result<usize, {}>", Self::DECODE_ERROR));
        let encode_to_slice: Function = Function::from(signature)
            .with_comment(format!(" Encodes the {noun} to the `target` slice."))
            .with_comment("")
            .with_comment(" Returns the encoded length.")
            .with_comment("")
            .with_comment(" # Errors")
            .with_comment(format!(
                " Returns an error if the {noun} can't be encoded or the `target` is too short."
            ))
            .with_access(Access::Public)
            .with_semi(format!(
                "{}::check_len(target, self.encoded_len()?)?",
                Self::IO
            ))
            .with_literal("Ok(unsafe { self.encode_to_slice_unchecked(target) })");

        ImplBlock::from(target)
            .with_comment(" Encoding")
            .with_function(encoded_len)
            .with_function(encode_to_slice)
            .with_function(unchecked)
    }

    /// Generates the start of the function that gets the encoded length of a `noun`.
    pub(crate) fn gen_encoded_len(&self, noun: &str) -> Function {
        let signature: Signature = Signature::from("encoded_len")
            .with_receiver(Receiver::Borrowed)
            .with_result(format!("Result<usize, {}>", Self::DECODE_ERROR));
        Function::from(signature)
            .with_comment(" Gets the encoded length.")
            .with_comment("")
            .with_comment(" # Errors")
            .with_comment(format!(" Returns an error if the {noun} can't be encoded."))
            .with_access(Access::Public)
    }

    /// Generates the start of the function that encodes a `noun` to a slice without checking it.
    ///
    /// # Note
    /// - The `target` is the name of the slice parameter.
    pub(crate) fn gen_encode_to_slice_unchecked(&self, noun: &str, target: &str) -> Function {
        let signature: Signature = Signature::from("encode_to_slice_unchecked")
            .with_unsafe(true)
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from((target, "&mut [u8]")))
            .with_result("usize");
        Function::from(signature)
            .with_comment(format!(
                " Encodes the {noun} to the `target` slice, without checking it."
            ))
            .with_comment("")
            .with_comment(" Returns the encoded length.")
            .with_comment("")
            .with_comment(" # Safety")
            .with_comment(" The `target` must be at least the encoded length.")
            .with_access(Access::Public)
    }

    /// Generates the function that encodes a `noun` to a slice without checking it.
    ///
    /// # Note
    /// - The function runs the unsafe `statements` on the `target` slice & ends with the `result`.
    /// - The statements are one unsafe block, & the `io` module is imported when they use it.
    pub(crate) fn gen_encode_to_slice_unchecked_with(
        &self,
        noun: &str,
        statements: Vec<String>,
        result: String,
    ) -> Function {
        let target: &str = if statements.is_empty() {
            "_target"
        } else {
            "target"
        };
        let mut function: Function = self.gen_encode_to_slice_unchecked(noun, target);
        self.add_unsafe_statements(&mut function, statements);
        function.add_literal(result);
        function
    }

    /// Adds the unsafe `statements` to the `function`, as one unsafe block & an empty line.
    ///
    /// # Note
    /// - The `io` module is imported before the block when the statements use it.
    pub(crate) fn add_unsafe_statements(&self, function: &mut Function, statements: Vec<String>) {
        let prefix: String = format!("{}::", Self::IO_LOCAL);
        if statements
            .iter()
            .any(|statement: &String| statement.contains(prefix.as_str()))
        {
            self.add_io_import(function);
        }
        if let Some(block) = self.unsafe_block(statements) {
            function.add_statement(block);
            function.add_empty_line();
        }
    }

    /// Generates the `Encoding` impl block of the encoded `target` type, which copies its bytes.
    pub(crate) fn gen_encoded_form_encoding<C, T>(&self, context: &C, target: T) -> ImplBlock
    where
        C: TypeDecContext,
        T: Into<RustType>,
    {
        let noun: &str = context.noun();
        match context.fixed_size() {
            Some(size) => {
                let encoded_len: Function = self
                    .gen_encoded_len(noun)
                    .with_literal(format!("Ok({size})"));
                let unchecked: Function = self
                    .gen_encode_to_slice_unchecked(noun, "target")
                    .with_semi(format!("target[..{size}].copy_from_slice(self.as_bytes())"))
                    .with_literal(size.to_string());
                self.gen_encoding(target, noun, encoded_len, unchecked)
            }
            None => {
                let encoded_len: Function = self
                    .gen_encoded_len(noun)
                    .with_literal("Ok(self.as_bytes().len())");
                let unchecked: Function = self
                    .gen_encode_to_slice_unchecked(noun, "target")
                    .with_semi("let bytes: &[u8] = self.as_bytes()")
                    .with_semi("target[..bytes.len()].copy_from_slice(bytes)")
                    .with_literal("bytes.len()");
                self.gen_encoding(target, noun, encoded_len, unchecked)
            }
        }
    }

    /// Adds the import of the `io` module of the runtime to the start of the `function`.
    ///
    /// # Note
    /// - The import is in the function, since the name could be taken in the file.
    pub(crate) fn add_io_import(&self, function: &mut Function) {
        function.add_semi(format!("use {}", Self::IO));
        function.add_empty_line();
    }

    /// Gets the one unsafe block of the `statements`, if there are any.
    pub(crate) fn unsafe_block(&self, statements: Vec<String>) -> Option<UnsafeBlock> {
        if statements.is_empty() {
            return None;
        }
        let mut block: UnsafeBlock = UnsafeBlock::default();
        for statement in statements {
            block.add_semi(statement);
        }
        Some(block)
    }

    /// Gets the statements that encode each stored part of the header to the `target`.
    ///
    /// # Note
    /// - The `value` gives what the getter of a field returns.
    /// - The statements are unsafe calls, & the `io` module is the local one.
    /// - Every byte of the bits is encoded whole, so the `target` is never read.
    /// - An absent field is encoded as zeros, with its presence bit as 0.
    pub(crate) fn encode_statements<F>(
        &self,
        context: &StructContext,
        target: &str,
        value: F,
    ) -> Vec<String>
    where
        F: Fn(&FieldContext) -> String,
    {
        let mut statements: Vec<String> = Vec::default();
        for field in context.byte_fields() {
            statements.extend(self.encode_field_statement(
                field,
                target,
                value(field).as_str(),
                Self::IO_LOCAL,
            ));
        }
        for (index, byte) in context.bits().into_iter().enumerate() {
            let bits: Vec<String> = byte
                .into_iter()
                .map(|(bit, struct_bit): (u8, StructBit<'_>)| {
                    let is_set: String = match struct_bit {
                        StructBit::Value(field) => {
                            self.field_stored_expression(field, value(field).as_str())
                        }
                        StructBit::Presence(field) => format!("{}.is_some()", value(field)),
                    };
                    if bit == 0 {
                        format!("u8::from({is_set})")
                    } else {
                        format!("(u8::from({is_set}) << {bit})")
                    }
                })
                .collect();
            statements.push(format!(
                "{}::encode_u8_unchecked({}, {target}, {})",
                Self::IO_LOCAL,
                bits.join(" | "),
                context.layout().bits_offset() + index
            ));
        }
        statements
    }

    /// Gets the expression that reads the `field` from the `bytes`.
    ///
    /// # Note
    /// - A struct, a list, an array or a map is read as a ref of its header bytes or tail entry.
    /// - An optional value is read through its `Element` impl.
    /// - A field that is absent when it is zeros is an optional enum, which is read as an `Option`.
    /// - A field that is absent when its entry is empty is read as an `Option` of its ref.
    /// - A field with a presence bit is read as its value, which the caller makes an `Option`.
    pub(crate) fn read_expression(&self, field: &FieldContext, bytes: &str) -> String {
        let new_unchecked: Option<String> = match field.kind() {
            FieldKind::Struct { ref_path, .. } => Some(format!("{ref_path}::new_unchecked")),
            FieldKind::Array { .. } => Some(format!("{}::EncodedArray::new_unchecked", Self::IO)),
            FieldKind::List { .. } => Some(format!("{}::EncodedList::new_unchecked", Self::IO)),
            FieldKind::Map { .. } => Some(format!("{}::EncodedMap::new_unchecked", Self::IO)),
            FieldKind::Element { element } => Some(format!(
                "<{element} as {}::Element>::read_element_unchecked",
                Self::IO
            )),
            FieldKind::Value | FieldKind::String | FieldKind::Enum => None,
        };
        match (field.layout(), new_unchecked) {
            (FieldLayout::Bytes { offset, .. }, None)
                if field.presence() == FieldPresence::Zero =>
            {
                format!(
                    "unsafe {{ {}::decode_optional_enum_unchecked({bytes}, {offset}) }}",
                    Self::IO
                )
            }
            (FieldLayout::Tail { ends, count, index }, Some(new_unchecked))
                if field.presence() == FieldPresence::Empty =>
            {
                format!(
                    "unsafe {{ {}::read_optional_tail_unchecked({bytes}, {ends}, {count}, {index}) }}.map(|entry: &[u8]| unsafe {{ {new_unchecked}(entry) }})",
                    Self::IO
                )
            }
            (FieldLayout::Bytes { offset, size }, Some(new_unchecked)) => format!(
                "unsafe {{ {new_unchecked}({bytes}.get_unchecked({offset}..{})) }}",
                offset + size
            ),
            (FieldLayout::Bytes { offset, .. }, None) => format!(
                "unsafe {{ {}::decode_{}_unchecked({bytes}, {offset}) }}",
                Self::IO,
                self.io_name(field)
            ),
            (FieldLayout::Bit { offset, bit }, _) => format!(
                "unsafe {{ {}::decode_bool_bit_unchecked({bytes}, {offset}, {bit}) }}",
                Self::IO
            ),
            (layout @ FieldLayout::Tail { .. }, Some(new_unchecked)) => format!(
                "unsafe {{ {new_unchecked}({}) }}",
                self.tail_entry_expression(layout, bytes, Self::IO)
            ),
            (FieldLayout::Tail { ends, count, index }, None) => format!(
                "unsafe {{ {}::read_{}_unchecked({bytes}, {ends}, {count}, {index}) }}",
                Self::IO,
                self.io_name(field)
            ),
        }
    }

    /// Gets the expression of the entry of the tail with the `layout` in the `bytes`.
    ///
    /// # Note
    /// - The `io` is the path of the `io` module of the runtime.
    /// - A field in the header has no entry, so its expression is the `bytes`.
    pub(crate) fn tail_entry_expression(
        &self,
        layout: FieldLayout,
        bytes: &str,
        io: &str,
    ) -> String {
        match layout {
            FieldLayout::Tail { ends, count, index } => {
                format!("{io}::read_tail_unchecked({bytes}, {ends}, {count}, {index})")
            }
            FieldLayout::Bytes { .. } | FieldLayout::Bit { .. } => bytes.to_string(),
        }
    }

    /// Gets the unsafe call that encodes the `value` of the `field` to the `bytes`.
    ///
    /// # Note
    /// - The `value` is what the getter of the field returns.
    /// - The `io` is the path of the `io` module of the runtime.
    /// - A field in the tail can't be encoded in place, since its size can change.
    /// - A struct in the header encodes itself.
    /// - An absent field is encoded as zeros. Its presence bit isn't encoded here.
    pub(crate) fn encode_field_statement(
        &self,
        field: &FieldContext,
        bytes: &str,
        value: &str,
        io: &str,
    ) -> Option<String> {
        match (field.layout(), field.kind()) {
            (FieldLayout::Bytes { offset, size }, FieldKind::Struct { .. })
                if !field.is_optional() =>
            {
                Some(format!(
                    "{}.encode_to_slice_unchecked({bytes}.get_unchecked_mut({offset}..{}))",
                    self.method_receiver(value),
                    offset + size
                ))
            }
            (
                FieldLayout::Bytes { offset, size },
                FieldKind::Struct { .. } | FieldKind::Element { .. },
            ) => Some(format!(
                "{io}::encode_value_unchecked({}, {bytes}, {offset}, {size})",
                self.field_some_expression(field, value)
            )),
            (FieldLayout::Bytes { offset, size }, FieldKind::Array { .. }) => Some(format!(
                "{io}::encode_array_unchecked({}, {bytes}, {offset}, {size})",
                self.field_some_expression(field, value)
            )),
            (FieldLayout::Bytes { offset, .. }, FieldKind::Enum) if field.is_optional() => Some(
                format!("{io}::encode_optional_enum_unchecked({value}, {bytes}, {offset})"),
            ),
            (FieldLayout::Bytes { offset, .. }, _) => Some(format!(
                "{io}::encode_{}_unchecked({}, {bytes}, {offset})",
                self.io_name(field),
                self.field_stored_expression(field, value)
            )),
            (FieldLayout::Bit { offset, bit }, _) => Some(format!(
                "{io}::encode_bool_bit_unchecked({}, {bytes}, {offset}, {bit})",
                self.field_stored_expression(field, value)
            )),
            (FieldLayout::Tail { .. }, _) => None,
        }
    }

    /// Gets the unsafe calls that set the `field` in the header of the `bytes` to the `value`.
    ///
    /// # Note
    /// - The `value` is what the getter of the field returns.
    /// - The `io` is the path of the `io` module of the runtime.
    /// - An absent field is set to zeros, & its presence bit is set too if it has one.
    /// - A field in the tail has no calls, since it can't be set in place.
    pub(crate) fn setter_statements(
        &self,
        field: &FieldContext,
        bytes: &str,
        value: &str,
        io: &str,
    ) -> Vec<String> {
        let mut statements: Vec<String> = Vec::default();
        if let Some(encode) = self.encode_field_statement(field, bytes, value, io) {
            statements.push(encode);
            if let FieldPresence::Bit { offset, bit } = field.presence() {
                statements.push(format!(
                    "{io}::encode_bool_bit_unchecked({value}.is_some(), {bytes}, {offset}, {bit})"
                ));
            }
        }
        statements
    }

    /// Gets the expression of the `value` a getter of the `field` returned, as it is stored.
    ///
    /// # Note
    /// - An absent value is stored as its default, which is zeros.
    pub(crate) fn field_stored_expression(&self, field: &FieldContext, value: &str) -> String {
        if field.is_optional() {
            format!("{value}.unwrap_or_default()")
        } else {
            value.to_string()
        }
    }

    /// Gets the expression of the `value` a getter of the `field` returned, as an `Option`.
    pub(crate) fn field_some_expression(&self, field: &FieldContext, value: &str) -> String {
        if field.is_optional() {
            value.to_string()
        } else {
            format!("Some({value})")
        }
    }

    /// Gets the receiver of a method call on the `value`, which a method call borrows itself.
    ///
    /// # Note
    /// - A borrowed value would be the borrow of the call, since a method call binds tighter.
    pub(crate) fn method_receiver<'a>(&self, value: &'a str) -> &'a str {
        value.strip_prefix('&').unwrap_or(value)
    }

    /// Gets the Rust type the getter of the `field` returns in the `form`.
    ///
    /// # Note
    /// - A value is returned whole, & a string is borrowed for the `lifetime`, which can be empty.
    /// - A struct, a message, an array or a map is borrowed from a native type.
    /// - A list is a slice from a native type.
    /// - An encoded form returns the ref of a struct, a message, a list, an array or a map.
    /// - A view returns the view of a struct, a message, a list, an array or a map.
    /// - An optional value is borrowed from a native type.
    /// - An optional value is the ref or the view of its `Element` impl in the other forms.
    pub(crate) fn field_getter_type<F>(&self, field: &F, form: Form, lifetime: &str) -> RustType
    where
        F: TypedField,
    {
        let getter: RustType = self.field_value_getter_type(field, form, lifetime);
        if field.is_optional() {
            getter.to_option()
        } else {
            getter
        }
    }

    /// Gets the type a getter of the `field` gives in the `form` when the field is present.
    ///
    /// # Note
    /// - The `lifetime` is of the borrowed data.
    /// - The type is the one of [RustGenerator::field_getter_type], without the `Option`.
    pub(crate) fn field_value_getter_type<F>(
        &self,
        field: &F,
        form: Form,
        lifetime: &str,
    ) -> RustType
    where
        F: TypedField,
    {
        let (reference, generic): (String, String) = if lifetime.is_empty() {
            ("&".to_string(), "<'_>".to_string())
        } else {
            (format!("&{lifetime} "), format!("<{lifetime}>"))
        };
        let life: &str = if lifetime.is_empty() { "'_" } else { lifetime };
        match field.kind() {
            FieldKind::Map { map, key, value } => match form {
                Form::Native | Form::Builder => RustType::from(format!("{reference}{map}")),
                Form::Ref | Form::Mut | Form::Buf => {
                    RustType::from(format!("{}::EncodedMap<{life}, {key}, {value}>", Self::IO))
                }
                Form::View | Form::ViewMut => {
                    RustType::from(format!("{}::MapView<{life}, {key}, {value}>", Self::IO))
                }
            },
            FieldKind::Array { array, base, len } => match form {
                Form::Native | Form::Builder => RustType::from(format!("{reference}{array}")),
                Form::Ref | Form::Mut | Form::Buf => {
                    RustType::from(format!("{}::EncodedArray<{life}, {base}, {len}>", Self::IO))
                }
                Form::View | Form::ViewMut => {
                    RustType::from(format!("{}::ArrayView<{life}, {base}, {len}>", Self::IO))
                }
            },
            FieldKind::List { base } => match form {
                Form::Native | Form::Builder => RustType::from(format!("{reference}[{base}]")),
                Form::Ref | Form::Mut | Form::Buf => {
                    RustType::from(format!("{}::EncodedList<{life}, {base}>", Self::IO))
                }
                Form::View | Form::ViewMut => {
                    RustType::from(format!("{}::ListView<{life}, {base}>", Self::IO))
                }
            },
            FieldKind::Element { element } => match form {
                Form::Native | Form::Builder => RustType::from(format!("{reference}{element}")),
                Form::Ref | Form::Mut | Form::Buf => {
                    RustType::from(format!("<{element} as {}::Element>::Ref<{life}>", Self::IO))
                }
                Form::View | Form::ViewMut => RustType::from(format!(
                    "<{element} as {}::Element>::View<{life}>",
                    Self::IO
                )),
            },
            FieldKind::Value | FieldKind::Enum => self.rust_type(field.type_tag()),
            FieldKind::String => RustType::from(format!("{reference}str")),
            FieldKind::Struct {
                path,
                ref_path,
                view_path,
                ..
            } => match form {
                Form::Native | Form::Builder => RustType::from(format!("{reference}{path}")),
                Form::Ref | Form::Mut | Form::Buf => RustType::from(format!("{ref_path}{generic}")),
                Form::View | Form::ViewMut => RustType::from(format!("{view_path}{generic}")),
            },
        }
    }

    /// Gets the expression the getter of a native type returns for the `field`.
    ///
    /// # Note
    /// - The `value` is the field of the type.
    /// - A boxed field is borrowed as its value, so the `Box` is hidden.
    pub(crate) fn field_borrowed_expression<F>(&self, field: &F, value: &str) -> String
    where
        F: TypedField,
    {
        if field.is_boxed() && field.is_optional() {
            return format!("{value}.as_deref()");
        }
        match (field.kind(), field.is_optional()) {
            (FieldKind::Value | FieldKind::Enum, _) => value.to_string(),
            (FieldKind::String, false) => format!("{value}.as_str()"),
            (FieldKind::String, true) => format!("{value}.as_deref()"),
            (
                FieldKind::Struct { .. }
                | FieldKind::Array { .. }
                | FieldKind::Map { .. }
                | FieldKind::Element { .. },
                false,
            ) => format!("&{value}"),
            (
                FieldKind::Struct { .. }
                | FieldKind::Array { .. }
                | FieldKind::Map { .. }
                | FieldKind::Element { .. },
                true,
            ) => format!("{value}.as_ref()"),
            (FieldKind::List { .. }, false) => format!("{value}.as_slice()"),
            (FieldKind::List { .. }, true) => format!("{value}.as_deref()"),
        }
    }

    /// Gets the expression that owns the `value` a getter of a ref returned for the `field`.
    pub(crate) fn field_owned_expression<F>(&self, field: &F, value: &str) -> String
    where
        F: TypedField,
    {
        match (field.kind(), field.is_optional()) {
            (FieldKind::Value | FieldKind::Enum, _) => value.to_string(),
            (FieldKind::String, false) => format!("{value}.to_string()"),
            (FieldKind::String, true) => format!("{value}.map(str::to_string)"),
            (
                FieldKind::Struct { .. }
                | FieldKind::List { .. }
                | FieldKind::Map { .. }
                | FieldKind::Array { .. },
                false,
            ) => format!("{value}.decode()"),
            (
                FieldKind::Struct { .. }
                | FieldKind::List { .. }
                | FieldKind::Map { .. }
                | FieldKind::Array { .. },
                true,
            ) => format!("{value}.map(|value| value.decode())"),
            (FieldKind::Element { element }, false) => {
                format!(
                    "<{element} as {}::Element>::decode_element({value})",
                    Self::IO
                )
            }
            (FieldKind::Element { element }, true) => {
                format!(
                    "{value}.map(<{element} as {}::Element>::decode_element)",
                    Self::IO
                )
            }
        }
    }

    /// Gets the path of the function that converts a field of the `kind` to its view.
    ///
    /// # Note
    /// - The function converts from a native type if `is_native` & from an encoded form if not.
    /// - A struct, a list, an array, a map & an optional value have a view.
    /// - A field with a view is a native value in one form & a ref in the other.
    /// - A value & a string are the same in both forms.
    /// - An optional value has its view from its `Element` impl, with a function for each form.
    pub(crate) fn view_from(&self, kind: &FieldKind, is_native: bool) -> Option<String> {
        match kind {
            FieldKind::Struct { view_from, .. } => Some(view_from.clone()),
            FieldKind::Map { .. } => Some(format!("{}::MapView::from", Self::IO)),
            FieldKind::Array { .. } => Some(format!("{}::ArrayView::from", Self::IO)),
            FieldKind::List { .. } => Some(format!("{}::ListView::from", Self::IO)),
            FieldKind::Element { element } => Some(format!(
                "<{element} as {}::Element>::{}",
                Self::IO,
                if is_native {
                    "element_view"
                } else {
                    "ref_view"
                }
            )),
            FieldKind::Value | FieldKind::String | FieldKind::Enum => None,
        }
    }

    /// Gets the name of the type of the `field` in the names of the runtime's functions.
    ///
    /// # Note
    /// - A struct has functions of its own, which take more than a value does.
    /// - An enum & a struct are both named types, so an enum is told apart by its kind.
    pub(crate) fn io_name(&self, field: &FieldContext) -> &'static str {
        if *field.kind() == FieldKind::Enum {
            return "enum";
        }
        match field.type_tag() {
            TypeTag::General(general) => self.io_general_name(*general),
            TypeTag::Integer(integer) => IntegerType::name(*integer),
            TypeTag::Float(float) => FloatType::name(*float),
            TypeTag::Time(time) => TimeType::name(*time),
            TypeTag::Named(_) => "struct",
            TypeTag::List { .. } => "list",
            TypeTag::Array { .. } => "array",
            TypeTag::Map { .. } => "map",
            TypeTag::Option { .. } => "optional",
        }
    }

    /// Gets the name of the `general` type in the names of the runtime's functions.
    ///
    /// # Note
    /// - A `bool` in whole bytes is a `bool` byte.
    fn io_general_name(&self, general: GeneralType) -> &'static str {
        match general {
            GeneralType::Boolean => "bool_byte",
            GeneralType::Uuid
            | GeneralType::Character
            | GeneralType::String
            | GeneralType::Bitset => general.name(),
        }
    }
}

impl RustGenerator {
    //! Decoding

    /// Generates the function that decodes the `form` from a slice with the `expression`.
    pub(crate) fn gen_decode_from_slice(&self, form: &str, expression: String) -> Function {
        let signature: Signature = Signature::from("decode_from_slice")
            .with_param(Var::from(("bytes", "&[u8]")))
            .with_result(format!("Result<Self, {}>", Self::DECODE_ERROR));
        Function::from(signature)
            .with_comment(format!(" Decodes the {form} from the `bytes`."))
            .with_comment("")
            .with_comment(" # Errors")
            .with_comment(" Returns an error if the `bytes` are not a valid encoding.")
            .with_access(Access::Public)
            .with_literal(expression)
    }
}
