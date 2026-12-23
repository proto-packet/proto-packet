use crate::c::{CContext, CGenerator, CMember, CType, CTypeDec, CValue};
use crate::{FieldLayout, FieldPresence, StructLayout};
use proto_packet_tree::TypeDec;

/// A statement of the body of an inline function.
pub(crate) enum CStatement {
    /// A statement on a line of its own, without its `;`. (ex: `return value`)
    Line(String),

    /// A call with the `head` before its arguments, which go on their own lines when it is long.
    Call(String, Vec<String>),

    /// An `if` of the condition, with the statements of its block, each without its `;`.
    If(String, Vec<String>),
}

/// An inline function of the header that calls the runtime.
pub(crate) struct CInline {
    /// The name.
    pub(crate) name: String,

    /// The C type of the result.
    pub(crate) returns: String,

    /// The parameters.
    pub(crate) params: Vec<String>,

    /// The body.
    pub(crate) body: Vec<CStatement>,
}

impl CInline {
    //! Construction

    /// Creates the function that returns the result of a call of the `runtime` with the `args`.
    pub(crate) fn call(
        name: String,
        returns: &str,
        params: Vec<String>,
        runtime: &str,
        args: Vec<String>,
    ) -> Self {
        let head: String = if returns == "void" {
            format!("{runtime}(")
        } else {
            format!("return {runtime}(")
        };
        Self {
            name,
            returns: returns.to_string(),
            params,
            body: vec![CStatement::Call(head, args)],
        }
    }

    /// Creates the function that reads a view of the C type `view` with a call of the `runtime`.
    ///
    /// # Note
    /// - The runtime gets the address and the size of the view after the `args`.
    pub(crate) fn view(
        name: String,
        view: &str,
        params: Vec<String>,
        runtime: &str,
        args: Vec<String>,
    ) -> Self {
        let mut args: Vec<String> = args;
        args.push("&value".to_string());
        args.push("sizeof value".to_string());
        Self {
            name,
            returns: view.to_string(),
            params,
            body: vec![
                CStatement::Line(format!("{view} value")),
                CStatement::Call(format!("{runtime}("), args),
                CStatement::Line("return value".to_string()),
            ],
        }
    }

    /// Creates the getter of a fixed-size field of a struct ref, which gets its `read` in place.
    ///
    /// # Note
    /// - The getter of an optional field gets the `view` of its option when its `presence` is true.
    /// - A ref with no data gets the `zero` of the field.
    pub(crate) fn struct_field(
        name: String,
        view: &str,
        params: Vec<String>,
        read: String,
        presence: Option<String>,
        zero: &str,
    ) -> Self {
        let body: Vec<CStatement> = match presence {
            Some(presence) => vec![
                CStatement::Line(format!("{view} value = {{false, {zero}}}")),
                CStatement::If(
                    format!("ref.data != NULL && {presence}"),
                    vec![
                        "value.present = true".to_string(),
                        format!("value.value = {read}"),
                    ],
                ),
                CStatement::Line("return value".to_string()),
            ],
            None => vec![
                CStatement::If(
                    "ref.data == NULL".to_string(),
                    vec![format!("return {zero}")],
                ),
                CStatement::Line(format!("return {read}")),
            ],
        };
        Self {
            name,
            returns: view.to_string(),
            params,
            body,
        }
    }

    /// Creates the function that gets the C struct `to` of the `data` and the `len` of the `from`.
    pub(crate) fn convert(name: String, to: &str, from: &str, source: &str) -> Self {
        Self {
            name,
            returns: to.to_string(),
            params: vec![from.to_string()],
            body: vec![
                CStatement::Line(format!("{to} form")),
                CStatement::Line(format!("form.data = {source}data")),
                CStatement::Line(format!("form.len = {source}len")),
                CStatement::Line("return form".to_string()),
            ],
        }
    }
}

impl CGenerator {
    //! Forms
    //!
    //! A ref reads the valid encoded bytes of a value in place, a buf owns them and sets its
    //! fields, and a mut sets the fixed-size fields of a struct in the bytes it borrows. A view mut
    //! sets them in a C value or in a mut alike.

    /// Writes the C structs of the forms of each struct, message and variant.
    pub(crate) fn write_form_types(&self, context: &CContext<'_>, code: &mut String) {
        for type_dec in context.type_decs() {
            if matches!(type_dec.type_dec, TypeDec::Enum(_)) {
                continue;
            }
            let name: &str = context.type_dec_name(type_dec);
            let text: String = type_dec.schema_name();
            let ref_doc: String = format!("The valid encoded bytes of a `{text}`, read in place.");
            self.write_bytes_struct(&format!("{name}Ref"), &ref_doc, "const uint8_t", code);
            let buf_doc: String =
                format!("The valid encoded bytes of a `{text}` from `malloc`, which it owns.");
            self.write_form_struct(&format!("{name}Buf"), &buf_doc, true, code);
            if matches!(type_dec.type_dec, TypeDec::Struct(_)) {
                let mut_doc: String = format!(
                    "The valid encoded bytes of a `{text}`, whose fixed-size fields are set in place."
                );
                self.write_form_struct(&format!("{name}Mut"), &mut_doc, false, code);
                self.write_view_mut_struct(name, &text, code);
            }
        }
    }

    /// Writes the C struct with the `name` of the `data` and the `len` of encoded bytes.
    pub(crate) fn write_bytes_struct(&self, name: &str, doc: &str, byte: &str, code: &mut String) {
        code.push('\n');
        self.write_doc(code, 0, &[doc.to_string()]);
        code.push_str(&format!("typedef struct {name} {{\n"));
        code.push_str(&format!("{}{byte} *data;\n", Self::INDENT));
        code.push_str(&format!("{}size_t len;\n", Self::INDENT));
        code.push_str(&format!("}} {name};\n"));
    }

    /// Writes the C struct of a buf, with its `capacity` when it owns its bytes, or of a mut.
    fn write_form_struct(&self, name: &str, doc: &str, is_owned: bool, code: &mut String) {
        code.push('\n');
        self.write_doc(code, 0, &[doc.to_string()]);
        code.push_str(&format!("typedef struct {name} {{\n"));
        code.push_str(&format!("{}uint8_t *data;\n", Self::INDENT));
        code.push_str(&format!("{}size_t len;\n", Self::INDENT));
        if is_owned {
            code.push_str(&format!("{}size_t capacity;\n", Self::INDENT));
        }
        code.push_str(&format!("}} {name};\n"));
    }

    /// Writes the functions of the forms of the `type_dec`.
    pub(crate) fn write_form_functions(
        &self,
        context: &CContext<'_>,
        type_dec: &CTypeDec<'_>,
        code: &mut String,
    ) {
        for function in Self::form_functions(context, type_dec) {
            self.write_inline(&function, code);
        }
    }

    /// Writes the inline `function`.
    ///
    /// # Note
    /// - A head too long for a line is broken after the C type of the result.
    pub(crate) fn write_inline(&self, function: &CInline, code: &mut String) {
        code.push('\n');
        let mut head: String = format!("static inline {} {}(", function.returns, function.name);
        if head.chars().count() > Self::LINE_LEN {
            code.push_str(&format!("static inline {}\n", function.returns));
            head = format!("{}(", function.name);
        }
        self.write_list(code, 0, head.as_str(), &function.params, ") {", false);
        for statement in &function.body {
            match statement {
                CStatement::Line(line) => self.write_declaration(code, 1, line.as_str(), ";"),
                CStatement::Call(head, args) => {
                    self.write_list(code, 1, head.as_str(), args, ");", false)
                }
                CStatement::If(condition, lines) => {
                    code.push_str(&format!("{}if ({condition}) {{\n", Self::INDENT));
                    for line in lines {
                        self.write_declaration(code, 2, line.as_str(), ";");
                    }
                    code.push_str(&format!("{}}}\n", Self::INDENT));
                }
            }
        }
        code.push_str("}\n");
    }

    /// Gets the functions of the forms of the `type_dec`, which are none for an enum or a service.
    pub(crate) fn form_functions(context: &CContext<'_>, type_dec: &CTypeDec<'_>) -> Vec<CInline> {
        let name: &str = context.type_dec_name(type_dec);
        let members: Vec<CMember<'_>> = context.members(type_dec.type_dec);
        let mut functions: Vec<CInline> = match type_dec.type_dec {
            TypeDec::Struct(_) | TypeDec::Message(_) | TypeDec::Variant(_) => {
                Self::ref_functions(name)
            }
            TypeDec::Enum(_) | TypeDec::Service(_) => return Vec::default(),
        };
        match type_dec.type_dec {
            TypeDec::Struct(structure) => {
                let layout: StructLayout = StructLayout::new(context.layout(), structure);
                let layouts: &[FieldLayout] = layout.fields();
                functions.extend(Self::struct_getters(context, name, &members, &layout));
                functions.extend(Self::buf_functions(name, true));
                functions.extend(Self::struct_setters(context, name, &members, None));
                functions.extend(Self::buf_element_setters(context, name, &members, true));
                functions.extend(Self::mut_functions(name));
                functions.extend(Self::struct_setters(context, name, &members, Some(layouts)));
                functions.extend(Self::mut_element_setters(context, name, &members, layouts));
                functions.extend(Self::view_mut_functions(context, name, &members, layouts));
            }
            TypeDec::Message(_) => {
                functions.extend(Self::message_getters(context, name, &members));
                functions.extend(Self::buf_functions(name, false));
                functions.extend(Self::message_setters(context, name, &members));
                functions.extend(Self::buf_element_setters(context, name, &members, false));
            }
            TypeDec::Variant(_) => {
                functions.extend(Self::variant_getters(context, name, &members));
                functions.extend(Self::buf_functions(name, false));
                functions.extend(Self::variant_setters(context, name, &members));
            }
            TypeDec::Enum(_) | TypeDec::Service(_) => {}
        }
        functions
    }

    /// Gets the functions of the ref of the type with the C `name` that every type has.
    fn ref_functions(name: &str) -> Vec<CInline> {
        let form: String = format!("{name}Ref ref");
        vec![
            CInline::call(
                format!("{name}Ref_new"),
                "pp_error",
                Self::params(
                    "const uint8_t *bytes",
                    &["size_t len", &format!("{name}Ref *ref")],
                ),
                "pp_ref_new",
                Self::args(name, &["bytes", "len", "ref"]),
            ),
            Self::decode_function(name, "Ref", form.clone(), "ref."),
            Self::encode_function(name, "Ref", form, "ref."),
        ]
    }

    /// Gets the function that decodes the `form` of the type with the C `name`.
    fn decode_function(name: &str, form: &str, param: String, source: &str) -> CInline {
        CInline::call(
            format!("{name}{form}_decode"),
            "pp_error",
            Self::params(&param, &["pp_arena *arena", &format!("{name} *value")]),
            "pp_decode",
            Self::args(
                name,
                &[
                    &format!("{source}data"),
                    &format!("{source}len"),
                    "arena",
                    "value",
                ],
            ),
        )
    }

    /// Gets the function that copies the bytes of the `form` of the type with the C `name`.
    fn encode_function(name: &str, form: &str, param: String, source: &str) -> CInline {
        CInline::call(
            format!("{name}{form}_encode"),
            "pp_error",
            Self::params(
                &param,
                &["uint8_t *buffer", "size_t capacity", "size_t *len"],
            ),
            "pp_ref_encode",
            vec![
                format!("{source}data"),
                format!("{source}len"),
                "buffer".to_string(),
                "capacity".to_string(),
                "len".to_string(),
            ],
        )
    }

    /// Gets the arguments of a call of the runtime, which are the `pp_type` of the C `name` and the
    /// `rest`.
    pub(crate) fn args(name: &str, rest: &[&str]) -> Vec<String> {
        let mut args: Vec<String> = vec![format!("&{name}_type")];
        args.extend(rest.iter().map(|arg: &&str| arg.to_string()));
        args
    }

    /// Gets the functions of the buf of the type with the C `name`, with its mut for a struct.
    fn buf_functions(name: &str, is_struct: bool) -> Vec<CInline> {
        let form: String = format!("const {name}Buf *buf");
        let mut functions: Vec<CInline> = vec![
            CInline::call(
                format!("{name}Buf_new"),
                "pp_error",
                Self::params(
                    "const uint8_t *bytes",
                    &["size_t len", &format!("{name}Buf *buf")],
                ),
                "pp_buf_new",
                Self::args(name, &["bytes", "len", "buf"]),
            ),
            CInline::call(
                format!("{name}Buf_from_value"),
                "pp_error",
                Self::params(
                    &format!("const {name} *value"),
                    &[&format!("{name}Buf *buf")],
                ),
                "pp_buf_from_value",
                Self::args(name, &["value", "buf"]),
            ),
            CInline::call(
                format!("{name}Buf_from_ref"),
                "pp_error",
                Self::params(&format!("{name}Ref ref"), &[&format!("{name}Buf *buf")]),
                "pp_buf_copy",
                vec![
                    "ref.data".to_string(),
                    "ref.len".to_string(),
                    "buf".to_string(),
                ],
            ),
            CInline::convert(
                format!("{name}Buf_ref"),
                &format!("{name}Ref"),
                &form,
                "buf->",
            ),
        ];
        if is_struct {
            functions.push(CInline::convert(
                format!("{name}Buf_mut"),
                &format!("{name}Mut"),
                &format!("{name}Buf *buf"),
                "buf->",
            ));
        }
        functions.push(CInline::call(
            format!("{name}Buf_free"),
            "void",
            vec![format!("{name}Buf *buf")],
            "pp_buf_free",
            vec!["buf".to_string()],
        ));
        functions.push(Self::decode_function(name, "Buf", form.clone(), "buf->"));
        functions.push(Self::encode_function(name, "Buf", form, "buf->"));
        functions
    }

    /// Gets the functions of the mut of the struct with the C `name`, but its setters.
    fn mut_functions(name: &str) -> Vec<CInline> {
        let form: String = format!("{name}Mut mut");
        vec![
            CInline::call(
                format!("{name}Mut_new"),
                "pp_error",
                Self::params(
                    "uint8_t *bytes",
                    &["size_t len", &format!("{name}Mut *mut")],
                ),
                "pp_mut_new",
                Self::args(name, &["bytes", "len", "mut"]),
            ),
            CInline::convert(
                format!("{name}Mut_ref"),
                &format!("{name}Ref"),
                &form,
                "mut.",
            ),
            Self::decode_function(name, "Mut", form.clone(), "mut."),
            Self::encode_function(name, "Mut", form, "mut."),
        ]
    }
}

impl CGenerator {
    //! Form Getters

    /// Gets the getter of each field of the struct with the C `name` and the `layout`.
    ///
    /// # Note
    /// - A field the runtime doesn't need to read is read in place, for speed.
    fn struct_getters(
        context: &CContext<'_>,
        name: &str,
        members: &[CMember<'_>],
        layout: &StructLayout,
    ) -> Vec<CInline> {
        members
            .iter()
            .enumerate()
            .filter_map(|(index, member): (usize, &CMember<'_>)| {
                let c_type: &CType = member.c_type.as_ref()?;
                let getter: String = format!("{name}Ref_get_{}", member.member);
                let view: String = context.view_type(c_type);
                let params: Vec<String> = vec![format!("{name}Ref ref")];
                let field: FieldLayout = layout.fields()[index];
                let presence: FieldPresence = layout.presences()[index];
                if let Some((read, zero)) = Self::field_read(context, c_type, field, presence) {
                    let presence: Option<String> = Self::field_presence(&read, presence);
                    return Some(CInline::struct_field(
                        getter, &view, params, read, presence, zero,
                    ));
                }
                Some(CInline::view(
                    getter,
                    view.as_str(),
                    params,
                    "pp_ref_struct_field",
                    Self::args(name, &["ref.data", "ref.len", &index.to_string()]),
                ))
            })
            .collect()
    }

    /// Gets the C expression that reads the field of the `c_type` in place, and its zero.
    ///
    /// # Note
    /// - It is `None` for a field the runtime reads, which isn't a number, a `bool` or an enum.
    fn field_read(
        context: &CContext<'_>,
        c_type: &CType,
        field: FieldLayout,
        presence: FieldPresence,
    ) -> Option<(String, &'static str)> {
        let base: &CType = match (c_type, presence) {
            (CType::Option(base), FieldPresence::Bit { .. } | FieldPresence::Zero) => base,
            (c_type, FieldPresence::Required) => c_type,
            _ => return None,
        };
        let (kind, zero): (&str, &str) = CValue::in_place(context, base)?;
        match field {
            FieldLayout::Bit { offset, bit } if kind == "bool" => {
                Some((format!("pp_read_bit(ref.data, {offset}, {bit})"), zero))
            }
            FieldLayout::Bytes { offset, .. } if kind != "bool" => {
                let at: String = if offset == 0 {
                    "ref.data".to_string()
                } else {
                    format!("ref.data + {offset}")
                };
                Some((format!("pp_read_{kind}({at})"), zero))
            }
            _ => None,
        }
    }

    /// Gets the C expression of whether an optional field whose value has the `read` is present.
    fn field_presence(read: &str, presence: FieldPresence) -> Option<String> {
        match presence {
            FieldPresence::Bit { offset, bit } => {
                Some(format!("pp_read_bit(ref.data, {offset}, {bit})"))
            }
            FieldPresence::Zero => Some(format!("{read} != 0")),
            FieldPresence::Required | FieldPresence::Empty => None,
        }
    }

    /// Gets the getter of each field of the message with the C `name`, and of its unknown fields.
    fn message_getters(
        context: &CContext<'_>,
        name: &str,
        members: &[CMember<'_>],
    ) -> Vec<CInline> {
        let mut functions: Vec<CInline> = members
            .iter()
            .filter_map(|member: &CMember<'_>| {
                let c_type: &CType = member.c_type.as_ref()?;
                Some(CInline::view(
                    format!("{name}Ref_get_{}", member.member),
                    context.view_type(c_type).as_str(),
                    vec![format!("{name}Ref ref")],
                    "pp_ref_message_field",
                    Self::args(name, &["ref.data", "ref.len", &member.tag.to_string()]),
                ))
            })
            .collect();
        functions.push(CInline::call(
            format!("{name}Ref_unknown_fields"),
            "pp_error",
            Self::params(
                &format!("{name}Ref ref"),
                &["pp_arena *arena", "pp_unknown_fields *fields"],
            ),
            "pp_ref_unknown_fields",
            Self::args(name, &["ref.data", "ref.len", "arena", "fields"]),
        ));
        functions
    }

    /// Gets the tag and the getter of each case of the variant with the C `name`, and of an unknown
    /// one.
    ///
    /// # Note
    /// - A getter gets whether the variant is its case, and the view of the value of a case with
    ///   one.
    fn variant_getters(
        context: &CContext<'_>,
        name: &str,
        members: &[CMember<'_>],
    ) -> Vec<CInline> {
        let form: String = format!("{name}Ref ref");
        let mut functions: Vec<CInline> = vec![CInline::call(
            format!("{name}Ref_tag"),
            "uint16_t",
            vec![form.clone()],
            "pp_ref_variant_tag",
            vec!["ref.data".to_string(), "ref.len".to_string()],
        )];
        for member in members {
            let (params, view, size): (Vec<String>, &str, &str) = match &member.c_type {
                Some(c_type) => (
                    Self::params(&form, &[&format!("{} *value", context.view_type(c_type))]),
                    "value",
                    "sizeof *value",
                ),
                None => (vec![form.clone()], "NULL", "0"),
            };
            functions.push(CInline::call(
                format!("{name}Ref_get_{}", member.member),
                "bool",
                params,
                "pp_ref_variant_case",
                Self::args(name, &["ref.data", "ref.len", &member.constant, view, size]),
            ));
        }
        functions.push(CInline::call(
            format!("{name}Ref_unknown"),
            "bool",
            Self::params(&form, &["pp_bytes *value"]),
            "pp_ref_variant_unknown",
            Self::args(name, &["ref.data", "ref.len", "value"]),
        ));
        functions
    }
}

impl CGenerator {
    //! Form Setters

    /// Gets the parameter of a value of the `c_type` with the `name`, and the argument of its
    /// address.
    ///
    /// # Note
    /// - A scalar or an enum is by value, and a box by the value in it.
    /// - An array is a pointer to its first element.
    /// - An optional value in a box is its pointer, which is `NULL` when it is absent.
    pub(crate) fn value_param(
        context: &CContext<'_>,
        c_type: &CType,
        name: &str,
    ) -> (String, String) {
        match c_type {
            CType::Scalar(_) | CType::Fixed(_) => {
                (context.declare(c_type, name), format!("&{name}"))
            }
            CType::Named(type_name) if context.is_enum(type_name) => {
                (context.declare(c_type, name), format!("&{name}"))
            }
            CType::Boxed(base) => Self::value_param(context, base, name),
            CType::Array(_, element) => (
                format!("const {}", context.declare(element, &format!("*{name}"))),
                name.to_string(),
            ),
            CType::OptionBox(_) => (
                format!("const {}", context.declare(c_type, name)),
                format!("(const void *)&{name}"),
            ),
            _ => (
                format!("const {}", context.declare(c_type, &format!("*{name}"))),
                name.to_string(),
            ),
        }
    }

    /// Gets the C type of the value an optional `c_type` holds, or `None` when it isn't optional.
    pub(crate) fn option_base(c_type: &CType) -> Option<&CType> {
        match c_type {
            CType::Option(base) | CType::OptionBox(base) => Some(base),
            _ => None,
        }
    }

    /// Gets the parameter of the value of a setter of a field of the `c_type`, and its argument.
    ///
    /// # Note
    /// - An optional field is set by the value it holds.
    pub(crate) fn setter_value(context: &CContext<'_>, c_type: &CType) -> (String, String) {
        let base: &CType = Self::option_base(c_type).unwrap_or(c_type);
        Self::value_param(context, base, "value")
    }

    /// Gets the setter of the field of the `member` of a form, and its clearer when the field of
    /// the `c_type` is optional.
    ///
    /// # Note
    /// - The `value` is the parameter of the value and its argument.
    /// - The `call` is the runtime and its arguments before the value, which is `NULL` to clear.
    pub(crate) fn setters(
        form: &str,
        member: &CMember<'_>,
        c_type: &CType,
        value: (String, String),
        call: (&str, Vec<String>),
    ) -> Vec<CInline> {
        let (runtime, args): (&str, Vec<String>) = call;
        let first: String = form.to_string();
        let owner: &str = form.split_once(' ').map_or(form, |(owner, _)| owner);
        let (param, arg): (String, String) = value;
        let mut set_args: Vec<String> = args.clone();
        set_args.push(arg);
        let mut functions: Vec<CInline> = vec![CInline::call(
            format!("{owner}_set_{}", member.member),
            "pp_error",
            vec![first.clone(), param],
            runtime,
            set_args,
        )];
        if Self::option_base(c_type).is_some() {
            let mut clear_args: Vec<String> = args;
            clear_args.push("NULL".to_string());
            functions.push(CInline::call(
                format!("{owner}_clear_{}", member.member),
                "pp_error",
                vec![first],
                runtime,
                clear_args,
            ));
        }
        functions
    }

    /// Gets the setters of the fields of the struct with the C `name`, of its buf or of its mut.
    ///
    /// # Note
    /// - A mut has the setters of the fields stored in bytes or bits, of the `layouts`.
    fn struct_setters(
        context: &CContext<'_>,
        name: &str,
        members: &[CMember<'_>],
        layouts: Option<&[FieldLayout]>,
    ) -> Vec<CInline> {
        let mut functions: Vec<CInline> = Vec::default();
        for (index, member) in members.iter().enumerate() {
            let Some(c_type) = &member.c_type else {
                continue;
            };
            if layouts.is_some_and(|layouts: &[FieldLayout]| !Self::is_header(layouts, index)) {
                continue;
            }
            let index: String = index.to_string();
            let (form, call): (String, (&str, Vec<String>)) = match layouts {
                Some(_) => (
                    format!("{name}Mut mut"),
                    (
                        "pp_mut_set_struct_field",
                        Self::args(name, &["mut.data", "mut.len", &index]),
                    ),
                ),
                None => (
                    format!("{name}Buf *buf"),
                    (
                        "pp_buf_set_struct_field",
                        Self::args(name, &["buf", &index]),
                    ),
                ),
            };
            let value: (String, String) = Self::setter_value(context, c_type);
            functions.extend(Self::setters(&form, member, c_type, value, call));
        }
        functions
    }

    /// Gets the setters and the clearers of the fields of the message with the C `name`.
    fn message_setters(
        context: &CContext<'_>,
        name: &str,
        members: &[CMember<'_>],
    ) -> Vec<CInline> {
        let mut functions: Vec<CInline> = Vec::default();
        for member in members {
            if let Some(c_type) = &member.c_type {
                let args: Vec<String> = Self::args(name, &["buf", &member.tag.to_string()]);
                functions.extend(Self::setters(
                    &format!("{name}Buf *buf"),
                    member,
                    c_type,
                    Self::setter_value(context, c_type),
                    ("pp_buf_set_message_field", args),
                ));
            }
        }
        functions
    }

    /// Gets the setter of each case of the variant with the C `name`.
    fn variant_setters(
        context: &CContext<'_>,
        name: &str,
        members: &[CMember<'_>],
    ) -> Vec<CInline> {
        members
            .iter()
            .map(|member: &CMember<'_>| {
                let mut args: Vec<String> = Self::args(name, &["buf", &member.constant]);
                let mut params: Vec<String> = vec![format!("{name}Buf *buf")];
                match &member.c_type {
                    Some(c_type) => {
                        let (param, arg): (String, String) =
                            Self::value_param(context, c_type, "value");
                        params.push(param);
                        args.push(arg);
                    }
                    None => args.push("NULL".to_string()),
                }
                CInline::call(
                    format!("{name}Buf_set_{}", member.member),
                    "pp_error",
                    params,
                    "pp_buf_set_variant_case",
                    args,
                )
            })
            .collect()
    }
}
