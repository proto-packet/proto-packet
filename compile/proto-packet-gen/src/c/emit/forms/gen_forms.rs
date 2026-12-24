use super::{CInline, CStatement};
use crate::c::{CContext, CGenerator, CMember, CTypeDec};
use crate::{FieldLayout, StructLayout};
use proto_packet_tree::TypeDec;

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
        let space: &str = if function.returns.ends_with('*') {
            ""
        } else {
            " "
        };
        let mut head: String = format!(
            "static inline {}{space}{}(",
            function.returns, function.name
        );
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
    ///
    /// # Note
    /// - The C value of a message has functions here too, for its fields by tag number.
    pub(crate) fn form_functions(context: &CContext<'_>, type_dec: &CTypeDec<'_>) -> Vec<CInline> {
        let name: &str = context.type_dec_name(type_dec);
        let members: Vec<CMember<'_>> = context.members(type_dec.type_dec);
        let mut functions: Vec<CInline> = match type_dec.type_dec {
            TypeDec::Message(_) => Self::value_field_functions(name),
            TypeDec::Struct(_) | TypeDec::Variant(_) => Vec::default(),
            TypeDec::Enum(_) | TypeDec::Service(_) => return Vec::default(),
        };
        functions.extend(Self::ref_functions(name));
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
                functions.extend(Self::buf_field_functions(name));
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
