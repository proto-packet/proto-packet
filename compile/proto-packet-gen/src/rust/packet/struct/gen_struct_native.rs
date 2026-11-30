use crate::StructLayout;
use crate::rust::{
    FieldKind, Form, RustGenerator, StructContext, StructFieldContext, TypeDecContext, TypedField,
};
use code_gen::rust::{
    Access, ConstInit, Function, ImplBlock, Receiver, Signature, Struct as RustStruct,
    StructField as RustField, Var, WithAccess, WithAttributes, WithComments, WithDerives,
    WithFunctions, WithReceiver, WithResult, WithStructFields, WithUnsafeFlag, WithVarParams,
};
use code_gen::{Block, Literal, WithStatements};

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
        block.add_empty_line();
        block.add_statement(self.gen_native_eq_buf(context));
        for field in context.fields() {
            block.add_empty_line();
            block.add_statement(self.gen_native_field(context, field));
        }
        block.add_empty_line();
        let getter = |field: &StructFieldContext| format!("self.{}()", self.getter_ident(field));
        let len_nested: Option<Function> = context
            .levels()
            .is_counted()
            .then(|| self.gen_struct_len_nested(Self::ELEMENT_LEN_NESTED, context, getter));
        let encoded_len: Function =
            self.gen_encoded_len(context.noun())
                .with_literal(match len_nested {
                    Some(_) => self.native_len_with_levels(),
                    None => self.struct_encoded_len(context, getter),
                });
        block.add_statement(self.gen_encoding(
            type_ident.as_str(),
            context.noun(),
            encoded_len,
            self.struct_encode_to_slice_function(context, getter),
        ));
        block.add_empty_line();
        block.add_statement(self.gen_native_decoding(context));
        block.add_empty_line();
        let mut element_functions: Vec<(&'static str, Function)> =
            self.plain_element_functions(context);
        element_functions.extend(self.struct_order_functions(context));
        block.add_statement(self.gen_native_element(
            context,
            len_nested,
            Vec::default(),
            element_functions,
        ));
        if self.is_serde() {
            self.add_struct_serde(context, block);
        }
    }

    /// Generates the functions of the `Element` impl that compare structs.
    ///
    /// # Note
    /// - A struct is compared to a read struct, & two read structs to each other.
    /// - The fields are compared one at a time, in the order of the struct.
    /// - A field is compared by the `Element` impl of its type, so a read field isn't decoded.
    /// - A struct with no fields keeps the functions of the trait.
    fn struct_order_functions(&self, context: &StructContext) -> Vec<(&'static str, Function)> {
        if context.fields().is_empty() {
            return Vec::default();
        }
        let ref_type: String = self.element_type(context, Form::Ref);
        let element_terms: Vec<String> = context
            .fields()
            .iter()
            .map(|field: &StructFieldContext| self.cmp_element_term(field))
            .collect();
        let ref_terms: Vec<String> = context
            .fields()
            .iter()
            .map(|field: &StructFieldContext| self.cmp_refs_term(field))
            .collect();
        let cmp_element: Function = Function::from(
            Signature::from("cmp_element")
                .with_receiver(Receiver::Borrowed)
                .with_param(Var::from(("element", ref_type.as_str())))
                .with_result(Self::ORDERING),
        )
        .with_literal(self.order_chain(element_terms));
        let cmp_refs: Function = Function::from(
            Signature::from("cmp_refs")
                .with_param(Var::from(("a", ref_type.as_str())))
                .with_param(Var::from(("b", ref_type.as_str())))
                .with_result(Self::ORDERING),
        )
        .with_literal(self.order_chain(ref_terms));
        vec![("cmp_element", cmp_element), ("cmp_refs", cmp_refs)]
    }

    /// Gets the expression that compares the `field` of the struct to the field of a read struct.
    fn cmp_element_term(&self, field: &StructFieldContext) -> String {
        let getter: String = format!("element.{}()", self.getter_ident(field));
        let ident: &str = field.ident();
        if field.is_optional() {
            let borrow: &str = if field.is_boxed() {
                "as_deref"
            } else {
                "as_ref"
            };
            format!(
                "{}::cmp_optional_element(self.{ident}.{borrow}(), {getter})",
                Self::IO
            )
        } else {
            format!(
                "<{} as {}::Element>::cmp_element(&self.{ident}, {getter})",
                self.rust_type(field.type_tag()),
                Self::IO
            )
        }
    }

    /// Gets the expression that compares the `field` of two read structs.
    fn cmp_refs_term(&self, field: &StructFieldContext) -> String {
        let getter: String = self.getter_ident(field);
        format!(
            "<{} as {}::Element>::cmp_refs(a.{getter}(), b.{getter}())",
            field.rust_type(),
            Self::IO
        )
    }

    /// Gets the expression that compares by each of the `terms` in turn.
    fn order_chain(&self, terms: Vec<String>) -> String {
        terms
            .into_iter()
            .enumerate()
            .map(|(index, term): (usize, String)| {
                if index == 0 {
                    term
                } else {
                    format!(".then_with(|| {term})")
                }
            })
            .collect()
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
    /// - The derives are an attribute, since `code-gen` would put its derives above `must_use`.
    /// - A struct without fields also derives `Default`, which clippy asks of its constructor.
    /// - A struct without fields is non-exhaustive, so other crates use its constructor.
    /// - A struct is `Copy` only if every field is.
    /// - A plain struct is `repr(C)`, so its fields are in memory in the declared order.
    /// - A boxed field is held in a `Box`, which the constructor, getter & setters hide.
    fn gen_native_dec(&self, context: &StructContext) -> RustStruct {
        let mut dec: RustStruct = RustStruct::from(self.form_ident(context, Form::Native));
        self.add_schema_docs(&mut dec, context.schema());
        dec.add_attribute("must_use");
        if context.fields().is_empty() {
            dec.add_attribute(
                "derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq, Hash, Debug, Default)",
            );
            dec.add_attribute("non_exhaustive");
        } else if self.is_native_copy(context) {
            for derive in [
                "Copy",
                "Clone",
                "Ord",
                "PartialOrd",
                "Eq",
                "PartialEq",
                "Hash",
                "Debug",
            ] {
                dec.add_derive(derive);
            }
            if context.plain().is_some() {
                dec.add_attribute("repr(C)");
            }
        } else {
            for derive in [
                "Clone",
                "Ord",
                "PartialOrd",
                "Eq",
                "PartialEq",
                "Hash",
                "Debug",
            ] {
                dec.add_derive(derive);
            }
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

    /// Generates the impl block with the constructor.
    fn gen_native_construction(&self, context: &StructContext) -> ImplBlock {
        let type_ident: String = self.form_ident(context, Form::Native);
        let mut signature: Signature = Signature::from(Self::CONSTRUCTOR).with_result("Self");
        let mut fields: Vec<String> = Vec::default();
        for field in context.fields() {
            signature.add_param(Var::from((field.ident(), field.rust_type().clone())));
            fields.push(if field.is_boxed() {
                format!(
                    "{}: {}",
                    field.ident(),
                    self.native_stored_expression(field, field.ident())
                )
            } else {
                field.ident().to_string()
            });
        }
        let is_const: bool = !context.fields().iter().any(StructFieldContext::is_boxed);
        let constructor: Function = Function::from(signature)
            .with_comment(format!(" Creates a new [{type_ident}]."))
            .with_access(Access::Public)
            .with_const(is_const)
            .with_literal(if fields.is_empty() {
                "Self {}".to_string()
            } else {
                format!("Self {{ {} }}", fields.join(", "))
            });
        ImplBlock::from(type_ident)
            .with_comment(" Construction")
            .with_function(constructor)
    }

    /// Generates the equality of the native struct & the ref, which compares each field.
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
        let signature: Signature = Signature::from("eq")
            .with_receiver(Receiver::Borrowed)
            .with_param(Var::from((other, format!("&super::{ref_ident}<'_>"))))
            .with_result("bool");
        ImplBlock::from(type_ident)
            .with_for_trait(format!("PartialEq<super::{ref_ident}<'_>>").as_str())
            .with_function(Function::from(signature).with_literal(equal))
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
            self.rust_type(field.type_tag()),
            Self::IO
        );
        if field.is_optional() {
            format!("{getter}.map({decode})")
        } else {
            format!("{decode}({getter})")
        }
    }

    /// Checks if the native struct is `Copy`.
    pub(crate) fn is_native_copy(&self, context: &StructContext) -> bool {
        context.fields().iter().all(StructFieldContext::is_copy)
    }

    /// Gets the expression of the encoded length of the struct.
    ///
    /// # Note
    /// - The `value` gives what the getter of a field returns.
    /// - A variable-size struct is its header & the length of each entry of its tail.
    pub(crate) fn struct_encoded_len<V>(&self, context: &StructContext, value: V) -> String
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
        format!("{}::check_struct_len({})", Self::IO, terms.join(" + "))
    }

    /// Gets the expression of the encoded length of the `field` of the struct.
    ///
    /// # Note
    /// - The `getter` is what the getter of the field returns.
    /// - A value & a string have no length expression.
    /// - The length of a field that is read & written with its levels has the levels left for it.
    /// - The levels left for a field are one less than the struct has.
    /// - A struct that isn't read & written with its levels gets its own length.
    fn field_len_expression(
        &self,
        context: &StructContext,
        field: &StructFieldContext,
        getter: &str,
    ) -> Option<String> {
        let is_nested: bool = self.is_nested_field(context, field);
        if !is_nested && !field.is_optional() && matches!(field.kind(), FieldKind::Struct { .. }) {
            return Some(format!("{}.encoded_len()", self.method_receiver(getter)));
        }
        let (function, value): (&str, String) = match field.kind() {
            FieldKind::Struct { .. } | FieldKind::Element { .. } => {
                ("struct_len", self.field_some_expression(field, getter))
            }
            FieldKind::Map { .. } => ("map_len", self.field_some_expression(field, getter)),
            FieldKind::Array { .. } => ("array_len", self.field_some_expression(field, getter)),
            FieldKind::List { .. } => ("list_len", self.field_stored_expression(field, getter)),
            FieldKind::Value | FieldKind::String | FieldKind::Enum => return None,
        };
        Some(if is_nested {
            format!(
                "{}::{function}_nested({value}, {})",
                Self::IO,
                Self::LEVELS_BELOW
            )
        } else {
            format!("{}::{function}({value})", Self::IO)
        })
    }

    /// Generates the function with the `name` that gets the encoded length of a struct.
    ///
    /// # Note
    /// - The struct counts its levels.
    /// - The function takes the levels that are left for the struct.
    /// - The `value` gives what the getter of a field returns.
    /// - The length of a struct doesn't need its header.
    /// - The levels of a field in the header are checked first, with the length of the field.
    pub(crate) fn gen_struct_len_nested<V>(
        &self,
        name: &str,
        context: &StructContext,
        value: V,
    ) -> Function
    where
        V: Fn(&StructFieldContext) -> String,
    {
        let mut len: Function = self.gen_len_nested(name);
        for field in context.header_fields() {
            if self.is_nested_field(context, field)
                && let Some(field_len) =
                    self.field_len_expression(context, field, value(field).as_str())
            {
                len.add_semi(format!("{field_len}?"));
            }
        }
        len.with_literal(self.struct_encoded_len(context, value))
    }

    /// Generates the `encode_to_slice_unchecked` function of a struct.
    ///
    /// # Note
    /// - The function encodes the header & then each entry of the tail.
    /// - The `value` gives what the getter of a field returns.
    /// - The end of each entry except the last is encoded to the end table.
    /// - A variable-size struct ends with the unsafe block, which gives the end of the last entry.
    pub(crate) fn struct_encode_to_slice_function<V>(
        &self,
        context: &StructContext,
        value: V,
    ) -> Function
    where
        V: Fn(&StructFieldContext) -> String,
    {
        let size: usize = context.layout().size();
        let mut statements: Vec<String> = self.encode_statements(context, "target", &value);
        if context.layout().is_fixed_size() {
            return self.gen_encode_to_slice_unchecked_with(
                context.noun(),
                statements,
                size.to_string(),
            );
        }
        for (index, field) in context.tail_fields().into_iter().enumerate() {
            let start: String = if index == 0 {
                size.to_string()
            } else {
                "end".to_string()
            };
            statements.push(self.encode_tail_entry(field, value(field).as_str(), start.as_str()));
            if index < context.layout().ends_count() {
                statements.push(self.encode_tail_end(context, index));
            }
        }
        self.encode_tail_function(context.noun(), statements)
    }

    /// Gets the statement that encodes the entry of the tail `field` at the `start`.
    ///
    /// # Note
    /// - The `getter` gets what the getter of the field returns.
    fn encode_tail_entry(&self, field: &StructFieldContext, getter: &str, start: &str) -> String {
        let io: &str = Self::IO_LOCAL;
        let some: String = self.field_some_expression(field, getter);
        let stored: String = self.field_stored_expression(field, getter);
        match field.kind() {
            FieldKind::Struct { .. } if field.is_optional() => format!(
                "let end: usize = {io}::encode_tail_value_unchecked({some}, target, {start})"
            ),
            FieldKind::Struct { .. } if start == "0" => format!(
                "let end: usize = {}.encode_to_slice_unchecked(target)",
                self.method_receiver(getter)
            ),
            FieldKind::Struct { .. } => format!(
                "let end: usize = {start} + {}.encode_to_slice_unchecked(target.get_unchecked_mut({start}..))",
                self.method_receiver(getter)
            ),
            FieldKind::Element { .. } => format!(
                "let end: usize = {io}::encode_tail_value_unchecked({some}, target, {start})"
            ),
            FieldKind::Map { .. } => {
                format!("let end: usize = {io}::encode_map_unchecked({some}, target, {start})")
            }
            FieldKind::Array { .. } => format!(
                "let end: usize = {io}::encode_tail_array_unchecked({some}, target, {start})"
            ),
            FieldKind::List { .. } => {
                format!("let end: usize = {io}::encode_list_unchecked({stored}, target, {start})")
            }
            _ => format!(
                "let end: usize = {io}::encode_{}_unchecked({stored}, target, {start})",
                self.io_name(field)
            ),
        }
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
            Self::IO_LOCAL,
            ends_offset + StructLayout::END_SIZE * index
        )
    }

    /// Generates the `encode_to_slice_unchecked` function of a variable-size `noun`.
    ///
    /// # Note
    /// - The `statements` go in the unsafe block, which gives the end of the last entry.
    fn encode_tail_function(&self, noun: &str, statements: Vec<String>) -> Function {
        let mut function: Function = self.gen_encode_to_slice_unchecked(noun, "target");
        let prefix: String = format!("{}::", Self::IO_LOCAL);
        if statements
            .iter()
            .any(|statement: &String| statement.contains(prefix.as_str()))
        {
            self.add_io_import(&mut function);
        }
        if let Some(mut block) = self.unsafe_block(statements) {
            block.add_literal("end");
            function.add_statement(block);
        }
        function
    }

    /// Generates the impl block with the decoding.
    fn gen_native_decoding(&self, context: &StructContext) -> ImplBlock {
        let type_ident: String = self.form_ident(context, Form::Native);
        let ref_ident: String = self.form_ident(context, Form::Ref);

        let signature: Signature = Signature::from("decode_unchecked")
            .with_unsafe(true)
            .with_param(Var::from(("bytes", "&[u8]")))
            .with_result("Self");
        let decode_from_slice: Function = self.gen_decode_from_slice(
            context.noun(),
            format!("Ok(super::{ref_ident}::new(bytes)?.decode())"),
        );
        let mut decode_unchecked: Function = Function::from(signature)
            .with_comment(" Decodes the struct from the `bytes`, without validating them.")
            .with_comment("")
            .with_comment(" # Safety")
            .with_comment(" The `bytes` must be a valid encoding.")
            .with_access(Access::Public);
        if context.fields().is_empty() {
            decode_unchecked.add_semi("let _ = bytes");
            decode_unchecked.add_literal("Self {}");
        } else {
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
            decode_unchecked.add_semi(format!(
                "let encoded: super::{ref_ident}<'_> = unsafe {{ super::{ref_ident}::new_unchecked(bytes) }}"
            ));
            decode_unchecked.add_literal(format!("Self {{ {} }}", fields.join(", ")));
        }

        ImplBlock::from(type_ident)
            .with_comment(" Decoding")
            .with_function(decode_from_slice)
            .with_function(decode_unchecked)
    }
}
