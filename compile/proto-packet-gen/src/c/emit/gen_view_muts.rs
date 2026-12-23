use super::gen_forms::{CInline, CStatement};
use crate::FieldLayout;
use crate::c::{CContext, CGenerator, CMember, CType};

impl CGenerator {
    //! View Muts
    //!
    //! A view mut is a C value of a struct or a mut of it, whose fixed-size fields are set alike.

    /// Writes the C struct of the view mut of the struct with the C `name` and the schema `text`.
    pub(crate) fn write_view_mut_struct(&self, name: &str, text: &str, code: &mut String) {
        code.push('\n');
        let doc: String =
            format!("The fixed-size fields of a `{text}`, in its C value or in its mut alike.");
        self.write_doc(code, 0, &[doc]);
        code.push_str(&format!("typedef struct {name}ViewMut {{\n"));
        self.write_doc(
            code,
            1,
            &["The C value, or `NULL` for the mut.".to_string()],
        );
        self.write_declaration(code, 1, format!("{name} *value").as_str(), ";");
        code.push('\n');
        self.write_doc(code, 1, &["The mut, when there is no C value.".to_string()]);
        self.write_declaration(code, 1, format!("{name}Mut mut").as_str(), ";");
        code.push_str(&format!("}} {name}ViewMut;\n"));
    }

    /// Gets the functions of the view mut of the struct with the C `name`.
    ///
    /// # Note
    /// - The C value, the buf and the mut each get their view mut.
    /// - A view mut has the setters of the fields in the header of the `layouts`, and of the
    ///   elements of their arrays.
    pub(crate) fn view_mut_functions(
        context: &CContext<'_>,
        name: &str,
        members: &[CMember<'_>],
        layouts: &[FieldLayout],
    ) -> Vec<CInline> {
        let mut functions: Vec<CInline> = vec![
            Self::view_mut_of(name, "", format!("{name} *value"), "value", None),
            Self::view_mut_of(
                name,
                "Buf",
                format!("{name}Buf *buf"),
                "NULL",
                Some(format!("{name}Buf_mut(buf)")),
            ),
            Self::view_mut_of(
                name,
                "Mut",
                format!("{name}Mut mut"),
                "NULL",
                Some("mut".to_string()),
            ),
        ];
        let form: String = format!("{name}ViewMut view");
        let args: Vec<String> = Self::args(name, &["view.value", "view.mut.data", "view.mut.len"]);
        for (index, member) in members.iter().enumerate() {
            let Some(c_type) = &member.c_type else {
                continue;
            };
            if !Self::is_header(layouts, index) {
                continue;
            }
            let mut call_args: Vec<String> = args.clone();
            call_args.push(index.to_string());
            functions.extend(Self::setters(
                &form,
                member,
                c_type,
                Self::view_mut_value(context, c_type),
                ("pp_view_mut_set_struct_field", call_args),
            ));
        }
        functions.extend(Self::header_element_setters(
            context,
            members,
            layouts,
            &form,
            ("pp_view_mut_set_element", args),
        ));
        functions
    }

    /// Gets the function that gets the view mut of the `form` of the struct with the C `name`.
    ///
    /// # Note
    /// - The `param` is the form, and the `value` is the C value of the view mut.
    /// - The `mut_expression` gets the mut of the view mut, and is none for a C value.
    fn view_mut_of(
        name: &str,
        form: &str,
        param: String,
        value: &str,
        mut_expression: Option<String>,
    ) -> CInline {
        let mut body: Vec<CStatement> = vec![
            CStatement::Line(format!("{name}ViewMut view")),
            CStatement::Line(format!("view.value = {value}")),
        ];
        match mut_expression {
            Some(expression) => body.push(CStatement::Line(format!("view.mut = {expression}"))),
            None => {
                body.push(CStatement::Line("view.mut.data = NULL".to_string()));
                body.push(CStatement::Line("view.mut.len = 0".to_string()));
            }
        }
        body.push(CStatement::Line("return view".to_string()));
        CInline {
            name: format!("{name}{form}_view_mut"),
            returns: format!("{name}ViewMut"),
            params: vec![param],
            body,
        }
    }

    /// Gets the parameter of the value of a setter of a view mut of a field of the `c_type`, and
    /// its argument.
    ///
    /// # Note
    /// - A boxed field takes the pointer the C value keeps, which isn't `const`.
    fn view_mut_value(context: &CContext<'_>, c_type: &CType) -> (String, String) {
        match c_type {
            CType::Boxed(_) | CType::OptionBox(_) => {
                (context.declare(c_type, "value"), "value".to_string())
            }
            _ => Self::setter_value(context, c_type),
        }
    }
}
