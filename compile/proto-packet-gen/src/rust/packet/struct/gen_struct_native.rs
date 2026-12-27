use crate::StructLayout;
use crate::rust::{
    FieldKind, Form, RustGenerator, StructContext, StructFieldContext, TypeDecContext, TypedField,
};
use code_gen::rust::{
    Access, ConstInit, Function, ImplBlock, Receiver, RustType, Signature, Struct as RustStruct,
    StructField as RustField, UnsafeBlock, Var, WithAccess, WithAttributes, WithComments,
    WithDerives, WithFunctions, WithReceiver, WithResult, WithStructFields, WithVarParams,
};
use code_gen::{Block, Literal, WithStatements};

impl RustGenerator {
    //! Constants

    /// The derives of every native struct.
    const NATIVE_DERIVES: [&str; 7] = [
        "Clone",
        "Ord",
        "PartialOrd",
        "Eq",
        "PartialEq",
        "Hash",
        "Debug",
    ];
}

impl RustGenerator {
    //! Native Structs

    /// Generates the code of the native form of the struct into the `block`.
    pub(crate) fn gen_struct_native(&self, context: &StructContext, block: &mut Block) {
        let type_ident: String = self.form_ident(context, Form::Native);
        block.add_statement(self.gen_native_dec(context));
        block.add_empty_line();
        if let Some(assertion) = self.plain_size_assertion(context, type_ident.as_str()) {
            block.add_literal(assertion);
            block.add_empty_line();
        }
        if let Some(size) = context.fixed_size() {
            block.add_statement(self.gen_native_constants(type_ident.as_str(), size));
            block.add_empty_line();
        }
        block.add_statement(self.gen_native_construction(context));
        block.add_empty_line();
        block.add_statement(self.gen_native_eq_ref(context));
        if self.has_writers() {
            block.add_empty_line();
            block.add_statement(self.gen_native_eq_buf(context));
        }
        for field in context.fields() {
            block.add_empty_line();
            block.add_statement(self.gen_native_field(context, field));
        }
        block.add_empty_line();
        let len_nested: Option<Function> = self.add_struct_native_encoding(context, block);
        block.add_empty_line();
        let decode_unchecked: Function = self.gen_struct_decode_unchecked(context);
        block.add_statement(self.gen_native_decoding(context, decode_unchecked));
        block.add_empty_line();
        self.add_struct_native_element(context, len_nested, block);
        if self.is_serde() {
            self.add_struct_serde(context, block);
        }
    }

    /// Adds the impl block with the encoding to the `block`.
    ///
    /// # Note
    /// - The length function with levels is returned, for the `Source` impl.
    fn add_struct_native_encoding(
        &self,
        context: &StructContext,
        block: &mut Block,
    ) -> Option<Function> {
        let getter = |field: &StructFieldContext| format!("self.{}()", self.getter_ident(field));
        let (encoded_len, len_nested): (Function, Option<Function>) =
            self.gen_struct_len_functions(context, context.noun(), getter);
        block.add_statement(self.gen_encoding(
            self.form_ident(context, Form::Native),
            context.noun(),
            encoded_len,
            self.struct_encode_to_slice_function(context, context.noun(), getter),
        ));
        len_nested
    }

    /// Adds the `Source` and the `Element` impls to the `block`.
    ///
    /// # Note
    /// - The `len_nested` function is the length function with levels, if the struct has one.
    fn add_struct_native_element(
        &self,
        context: &StructContext,
        len_nested: Option<Function>,
        block: &mut Block,
    ) {
        let mut constants: Vec<ConstInit> = Vec::default();
        if context.plain().is_some() {
            constants.push(ConstInit::from((
                Var::from(("IS_PLAIN", "bool")),
                Literal::from("true"),
            )));
        }
        let mut element_functions: Vec<(&'static str, Function)> =
            self.plain_element_functions(context);
        element_functions.extend(self.struct_order_functions(context));
        let [source, element]: [ImplBlock; 2] =
            self.gen_native_element(context, len_nested, constants, element_functions);
        block.add_statement(source);
        block.add_empty_line();
        block.add_statement(element);
    }

    /// Generates the functions of the `Element` impl that compare structs.
    ///
    /// # Note
    /// - A struct is compared to a read struct, and two read structs to each other.
    /// - The fields are compared one at a time, in the order of the struct.
    /// - A field is compared by the `Element` impl of its type, so a read field isn't decoded.
    /// - A struct with no fields keeps the functions of the trait.
    fn struct_order_functions(&self, context: &StructContext) -> Vec<(&'static str, Function)> {
        if context.fields().is_empty() {
            return Vec::default();
        }
        let ref_type: String = self.element_type(context, Form::Ref);
        let cmp_element: Signature = Signature::from("cmp_element")
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from(("element", ref_type.as_str())));
        let cmp_refs: Signature = Signature::from("cmp_refs")
            .with_param(Var::from(("a", ref_type.as_str())))
            .with_param(Var::from(("b", ref_type.as_str())));
        vec![
            (
                "cmp_element",
                self.gen_order_function(context, cmp_element, Self::cmp_element_term),
            ),
            (
                "cmp_refs",
                self.gen_order_function(context, cmp_refs, Self::cmp_refs_term),
            ),
        ]
    }

    /// Generates the order function with the `signature`, from the `term` of each field.
    ///
    /// # Note
    /// - The `support` module is imported.
    fn gen_order_function(
        &self,
        context: &StructContext,
        signature: Signature,
        term: fn(&Self, &StructFieldContext) -> String,
    ) -> Function {
        let terms: Vec<String> = context
            .fields()
            .iter()
            .map(|field: &StructFieldContext| term(self, field))
            .collect();
        let mut function: Function = Function::from(signature.with_result(Self::ORDERING));
        self.add_support_import(&mut function);
        function.with_literal(self.order_chain(&terms))
    }

    /// Gets the expression that compares the `field` of the struct to the field of a read struct.
    ///
    /// # Note
    /// - The type of the field picks the impl, and the `support` module is imported.
    fn cmp_element_term(&self, field: &StructFieldContext) -> String {
        let (support, ident): (&str, &str) = (Self::SUPPORT_LOCAL, field.ident());
        let getter: String = format!("element.{}()", self.getter_ident(field));
        match (field.is_optional(), field.is_boxed()) {
            (true, true) => {
                format!("{support}::cmp_optional_element(self.{ident}.as_deref(), {getter})")
            }
            (true, false) => {
                format!("{support}::cmp_optional_element(self.{ident}.as_ref(), {getter})")
            }
            (false, true) => format!("{support}::Element::cmp_element(&*self.{ident}, {getter})"),
            (false, false) => format!("{support}::Element::cmp_element(&self.{ident}, {getter})"),
        }
    }

    /// Gets the expression that compares the `field` of two read structs.
    ///
    /// # Note
    /// - The type of the field is named, since it can't be inferred from the read fields.
    fn cmp_refs_term(&self, field: &StructFieldContext) -> String {
        let getter: String = self.getter_ident(field);
        format!(
            "{}::cmp_refs::<{}>(a.{getter}(), b.{getter}())",
            Self::SUPPORT_LOCAL,
            field.rust_type()
        )
    }

    /// Generates the impl block with the encoded length of a fixed-size struct with the `size`.
    ///
    /// # Note
    /// - The encoded length can size a buffer on the stack. (ex: `[0u8; Point::ENCODED_LEN]`)
    fn gen_native_constants(&self, type_ident: &str, size: usize) -> ImplBlock {
        let encoded_len: ConstInit = ConstInit::from((
            Var::from(("ENCODED_LEN", "usize")),
            Literal::from(size.to_string()),
        ))
        .with_comment(" The encoded length of every value.")
        .with_access(Access::Public);
        ImplBlock::from(type_ident)
            .with_comment(" Constants")
            .with_constant(encoded_len)
    }

    /// Generates the declaration.
    ///
    /// # Note
    /// - A struct without fields is non-exhaustive, so other crates use its constructor.
    /// - A plain struct is `repr(C)`, so its fields are in memory in the declared order.
    /// - A boxed field is held in a `Box`, which the getter hides.
    fn gen_native_dec(&self, context: &StructContext) -> RustStruct {
        let mut dec: RustStruct = RustStruct::from(self.form_ident(context, Form::Native));
        self.add_schema_docs(&mut dec, context.schema());
        dec.add_attribute("must_use");
        self.add_deprecated(&mut dec, context.is_deprecated());
        if context.fields().is_empty() {
            dec.add_attribute("non_exhaustive");
        }
        if context.plain().is_some() {
            dec.add_attribute("repr(C)");
        }
        for derive in self.native_derives(context) {
            dec.add_derive(derive);
        }
        dec.set_access(Access::Public);
        for field in context.fields() {
            dec.add_field(RustField::from(Var::from((
                field.ident(),
                self.native_stored_type(field),
            ))));
        }
        dec
    }

    /// Gets the derives of the native struct.
    ///
    /// # Note
    /// - A struct is `Copy` only if every field is.
    /// - A struct without fields also derives `Default`.
    /// - Clippy asks for `Default` next to a constructor without params.
    fn native_derives(&self, context: &StructContext) -> Vec<&'static str> {
        let mut derives: Vec<&str> = Vec::default();
        if context.is_copy() {
            derives.push("Copy");
        }
        derives.extend(Self::NATIVE_DERIVES);
        if context.fields().is_empty() {
            derives.push("Default");
        }
        derives
    }

    /// Generates the impl block with the constructor.
    ///
    /// # Note
    /// - A boxed field is given as its `Box`, so a large value is never on the stack.
    fn gen_native_construction(&self, context: &StructContext) -> ImplBlock {
        let type_ident: String = self.form_ident(context, Form::Native);
        let mut signature: Signature = Signature::from(Self::CONSTRUCTOR).with_result("Self");
        for field in context.fields() {
            signature.add_param(Var::from((field.ident(), self.native_stored_type(field))));
        }
        let mut constructor: Function = Function::from(signature)
            .with_comment(format!(" Creates a new [{type_ident}]."))
            .with_access(Access::Public)
            .with_const(true)
            .with_literal(self.native_construction_literal(context));
        if context.fields().len() > 7 {
            constructor.add_attribute("allow(clippy::too_many_arguments)");
        }
        ImplBlock::from(type_ident)
            .with_comment(" Construction")
            .with_function(constructor)
    }

    /// Gets the struct literal the constructor makes from its params.
    fn native_construction_literal(&self, context: &StructContext) -> String {
        let fields: Vec<&str> = context
            .fields()
            .iter()
            .map(|field: &StructFieldContext| field.ident())
            .collect();
        if fields.is_empty() {
            "Self {}".to_string()
        } else {
            format!("Self {{ {} }}", fields.join(", "))
        }
    }

    /// Generates the equality of the native struct and the ref, field by field.
    fn gen_native_eq_ref(&self, context: &StructContext) -> ImplBlock {
        let type_ident: String = self.form_ident(context, Form::Native);
        let ref_ident: String = self.form_ident(context, Form::Ref);
        let fields: Vec<String> = context
            .fields()
            .iter()
            .map(|field: &StructFieldContext| self.native_eq_ref_term(field))
            .collect();
        let (other, equal): (&str, String) = if fields.is_empty() {
            ("_other", "true".to_string())
        } else {
            ("other", fields.join(" && "))
        };
        let ref_type: String = format!("super::{ref_ident}<'_>");
        self.gen_partial_eq(type_ident, ref_type.as_str(), other, equal.as_str())
    }

    /// Gets the expression that decodes the `field` as the native type holds it.
    ///
    /// # Note
    /// - The field is decoded from the `getter` of the ref.
    /// - A boxed field is decoded into its `Box`, so a large array is never on the stack.
    fn native_decode_expression(&self, field: &StructFieldContext, getter: &str) -> String {
        if !field.is_boxed() {
            return self.field_owned_expression(field, getter);
        }
        let decode: String = format!(
            "<{} as {}::Element>::decode_element_boxed",
            field.value_type(),
            Self::IO
        );
        if field.is_optional() {
            format!("{getter}.map({decode})")
        } else {
            format!("{decode}({getter})")
        }
    }

    /// Gets the expression of the encoded length of the struct.
    ///
    /// # Note
    /// - The `value` gives what the getter of a field returns.
    /// - A variable-size struct is its header and the length of each entry of its tail.
    /// - The lengths are summed by the runtime, so the sum can't wrap.
    fn struct_encoded_len<V>(&self, context: &StructContext, value: V) -> String
    where
        V: Fn(&StructFieldContext) -> String,
    {
        let size: usize = context.layout().size();
        if context.layout().is_fixed_size() {
            return format!("Ok({size})");
        }
        let mut terms: Vec<String> = Vec::default();
        if size > 0 {
            terms.push(size.to_string());
        }
        for field in context.tail_fields() {
            let getter: String = value(field);
            terms.push(
                match self.field_len_expression(context, field, getter.as_str()) {
                    Some(len) => format!("{len}?"),
                    None => format!(
                        "{}.len()",
                        self.field_stored_expression(field, getter.as_str())
                    ),
                },
            );
        }
        format!(
            "{}::check_struct_lens([{}])",
            Self::SUPPORT,
            terms.join(", ")
        )
    }

    /// Gets the expression of the encoded length of the `field` of the struct.
    ///
    /// # Note
    /// - The `getter` is what the getter of the field returns.
    /// - A value, a string and an enum have no length expression.
    /// - The length of a field that is read and written with its levels has the levels left for it.
    /// - The levels left for a field are one less than the struct has.
    /// - A struct, a message or a variant that isn't nested gets its own length.
    fn field_len_expression(
        &self,
        context: &StructContext,
        field: &StructFieldContext,
        getter: &str,
    ) -> Option<String> {
        let support: &str = Self::SUPPORT;
        let levels: &str = Self::LEVELS_BELOW;
        let source: String = self.source_expression(field, getter);
        let is_nested: bool = self.is_nested_field(context, field);
        Some(match (field.kind(), field.is_optional(), is_nested) {
            (FieldKind::Value | FieldKind::String | FieldKind::Enum, _, _) => return None,
            (FieldKind::TypeDec { .. }, false, false) => {
                format!("{}.encoded_len()", self.method_receiver(getter))
            }
            (_, false, false) => format!("{support}::Source::source_len({source})"),
            (_, false, true) => format!("{support}::Source::source_len_nested({source}, {levels})"),
            (_, true, false) => format!("{support}::optional_value_len({source})"),
            (_, true, true) => format!("{support}::optional_value_len_nested({source}, {levels})"),
        })
    }

    /// Generates the `encoded_len` function of a `noun`, and its length function with levels.
    ///
    /// # Note
    /// - The `value` gives what the getter of a field returns.
    pub(crate) fn gen_struct_len_functions<V>(
        &self,
        context: &StructContext,
        noun: &str,
        value: V,
    ) -> (Function, Option<Function>)
    where
        V: Fn(&StructFieldContext) -> String,
    {
        self.gen_len_functions(context, noun, |len: &mut Function| {
            self.add_struct_len(context, len, &value);
        })
    }

    /// Adds the statements that get the encoded length of the struct to the `len` function.
    ///
    /// # Note
    /// - The `value` gives what the getter of a field returns.
    /// - A field in the header is fixed-size, so its length is only gotten to check its levels.
    fn add_struct_len<V>(&self, context: &StructContext, len: &mut Function, value: V)
    where
        V: Fn(&StructFieldContext) -> String,
    {
        for field in context.header_fields() {
            if self.is_nested_field(context, field)
                && let Some(field_len) =
                    self.field_len_expression(context, field, value(field).as_str())
            {
                len.add_semi(format!("{field_len}?"));
            }
        }
        len.add_literal(self.struct_encoded_len(context, value));
    }

    /// Generates the `encode_to_slice_unchecked` function of a struct.
    ///
    /// # Note
    /// - The function encodes the header and then each entry of the tail.
    /// - The function encodes a `noun`, and the `value` gives what the getter of a field returns.
    /// - The end of each entry except the last is encoded to the end list.
    /// - The unsafe block of a variable-size struct gives the end of its last entry.
    pub(crate) fn struct_encode_to_slice_function<V>(
        &self,
        context: &StructContext,
        noun: &str,
        value: V,
    ) -> Function
    where
        V: Fn(&StructFieldContext) -> String,
    {
        let size: usize = context.layout().size();
        let mut statements: Vec<String> = self.encode_statements(context, "target", &value);
        if context.layout().is_fixed_size() {
            return self.gen_encode_to_slice_unchecked_with(noun, statements, size.to_string());
        }
        let mut last: String = String::default();
        for (index, field) in context.tail_fields().enumerate() {
            let start: String = if index == 0 {
                size.to_string()
            } else {
                "end".to_string()
            };
            let entry: String =
                self.encode_tail_entry(field, value(field).as_str(), start.as_str());
            if index < context.layout().ends_count() {
                statements.push(format!("let end: usize = {entry}"));
                statements.push(self.encode_tail_end(context, index));
            } else {
                last = entry;
            }
        }
        self.encode_tail_function(noun, statements, last)
    }

    /// Gets the call that encodes the entry of the tail `field` at the `start`, and gives its end.
    ///
    /// # Note
    /// - The `getter` gets what the getter of the field returns.
    fn encode_tail_entry(&self, field: &StructFieldContext, getter: &str, start: &str) -> String {
        format!(
            "{}::{}({}, target, {start})",
            Self::SUPPORT_LOCAL,
            self.write_function(field),
            self.source_expression(field, getter)
        )
    }

    /// Gets the statement that encodes the end of the entry of the tail at the `index`.
    fn encode_tail_end(&self, context: &StructContext, index: usize) -> String {
        let ends_offset: usize = context.layout().ends_offset();
        let end: String = if ends_offset == 0 {
            "end".to_string()
        } else {
            format!("end - {ends_offset}")
        };
        format!(
            "{}::encode_end_unchecked({end}, target, {})",
            Self::SUPPORT_LOCAL,
            ends_offset + StructLayout::END_SIZE * index
        )
    }

    /// Generates the `encode_to_slice_unchecked` function of a variable-size `noun`.
    ///
    /// # Note
    /// - The `statements` go in the unsafe block, and the `last` call gives the value of the block.
    /// - The `last` call encodes the last entry, and gives its end.
    fn encode_tail_function(&self, noun: &str, statements: Vec<String>, last: String) -> Function {
        debug_assert!(!last.is_empty());

        let mut function: Function = self.gen_encode_to_slice_unchecked(noun, "target");
        self.add_support_import(&mut function);
        let mut block: UnsafeBlock = UnsafeBlock::default();
        for statement in statements {
            block.add_semi(statement);
        }
        block.add_literal(last);
        function.with_statement(block)
    }

    /// Generates the `decode_unchecked` function.
    ///
    /// # Note
    /// - Each field is decoded from the getter of the ref.
    fn gen_struct_decode_unchecked(&self, context: &StructContext) -> Function {
        let mut decode_unchecked: Function = self.gen_decode_unchecked(context.noun());
        if context.fields().is_empty() {
            decode_unchecked.add_semi("let _ = bytes");
            return decode_unchecked.with_literal("Self {}");
        }
        let ref_ident: String = self.form_ident(context, Form::Ref);
        decode_unchecked.add_semi(format!(
            "let encoded: super::{ref_ident}<'_> = unsafe {{ super::{ref_ident}::new_unchecked(bytes) }}"
        ));
        decode_unchecked.with_literal(format!("Self {{ {} }}", self.native_decode_fields(context)))
    }

    /// Gets the fields of the struct literal that decodes the struct from the `encoded` ref.
    fn native_decode_fields(&self, context: &StructContext) -> String {
        let fields: Vec<String> = context
            .fields()
            .iter()
            .map(|field: &StructFieldContext| {
                let getter: String = format!("encoded.{}()", self.getter_ident(field));
                format!(
                    "{}: {}",
                    field.ident(),
                    self.native_decode_expression(field, getter.as_str())
                )
            })
            .collect();
        fields.join(", ")
    }

    /// Gets the expression that owns the `value` a getter of a ref returned for the `field`.
    fn field_owned_expression(&self, field: &StructFieldContext, value: &str) -> String {
        let is_optional: bool = field.is_optional();
        match field.kind() {
            FieldKind::Value | FieldKind::Enum => value.to_string(),
            FieldKind::String if is_optional => format!("{value}.map(str::to_string)"),
            FieldKind::String => format!("{value}.to_string()"),
            FieldKind::TypeDec { .. }
            | FieldKind::List { .. }
            | FieldKind::Set { .. }
            | FieldKind::Map { .. }
            | FieldKind::Array { .. } => {
                if is_optional {
                    let ref_type: RustType = self.field_value_getter_type(field, Form::Ref, "'_");
                    format!("{value}.map(|value: {ref_type}| value.decode())")
                } else {
                    format!("{value}.decode()")
                }
            }
            FieldKind::Element { element } => {
                let decode: String =
                    format!("<{element} as {}::Element>::decode_element", Self::IO);
                if is_optional {
                    format!("{value}.map({decode})")
                } else {
                    format!("{decode}({value})")
                }
            }
        }
    }

    /// Gets the receiver of a method call on the `value`, without its borrow.
    ///
    /// # Note
    /// - A borrowed value would be the borrow of the call, since a method call binds tighter.
    fn method_receiver<'a>(&self, value: &'a str) -> &'a str {
        value.strip_prefix('&').unwrap_or(value)
    }
}
