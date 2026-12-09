use super::gen_forms::CInline;
use crate::SchemaWriter;
use crate::c::{CContext, CGenerator, CType};

impl CGenerator {
    //! Views

    /// Writes the C structs of the views of the shapes: the refs of the arrays, the lists, the sets
    /// & the maps, & then the views of the options.
    ///
    /// # Note
    /// - The view of an option holds the view of its value, so the options are by their depth.
    pub(crate) fn write_view_types(&self, context: &CContext<'_>, code: &mut String) {
        let mut options: Vec<(usize, String, CType)> = Vec::default();
        for (view, (c_type, _)) in context.view_shapes() {
            let text: String = SchemaWriter.type_tag_text(&c_type.type_tag());
            match &c_type {
                CType::Option(_) => options.push((Self::option_depth(&c_type), view, c_type)),
                _ => {
                    let doc: String =
                        format!("The valid encoded bytes of a `{text}`, read in place.");
                    self.write_bytes_struct(&view, &doc, "const uint8_t", code);
                }
            }
        }
        options.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        for (_, view, c_type) in options {
            let CType::Option(base) = &c_type else {
                continue;
            };
            let text: String = SchemaWriter.type_tag_text(&c_type.type_tag());
            code.push('\n');
            self.write_doc(code, 0, &[format!("The view of a `{text}`.")]);
            code.push_str(&format!("typedef struct {view} {{\n"));
            code.push_str(&format!("{}bool present;\n", Self::INDENT));
            let value: String = format!("{} value", context.view_type(base));
            self.write_declaration(code, 1, value.as_str(), ";");
            code.push_str(&format!("}} {view};\n"));
        }
    }

    /// Gets the number of options the `c_type` is in, with the boxes left out.
    fn option_depth(c_type: &CType) -> usize {
        match c_type {
            CType::Option(base) | CType::OptionBox(base) => 1 + Self::option_depth(base),
            CType::Boxed(base) => Self::option_depth(base),
            _ => 0,
        }
    }

    /// Writes the functions of the refs of the arrays, the lists, the sets & the maps.
    pub(crate) fn write_view_functions(&self, context: &CContext<'_>, code: &mut String) {
        for (view, (c_type, _)) in context.view_shapes() {
            for function in Self::view_functions(context, &view, &c_type) {
                self.write_inline(&function, code);
            }
        }
    }

    /// Gets the functions of the `view` of a value of the `c_type`, which are none for an option.
    ///
    /// # Note
    /// - A view gets its length & its element, or the key & the value of its entry, at an index.
    /// - The view of a set or a map finds the index of a key.
    pub(crate) fn view_functions(
        context: &CContext<'_>,
        view: &str,
        c_type: &CType,
    ) -> Vec<CInline> {
        let form: String = format!("{view} ref");
        let descriptor: String = format!("&{}", context.descriptor(c_type));
        let args = |rest: &[&str]| -> Vec<String> {
            let mut args: Vec<String> = vec![
                descriptor.clone(),
                "ref.data".to_string(),
                "ref.len".to_string(),
            ];
            args.extend(rest.iter().map(|arg: &&str| arg.to_string()));
            args
        };
        let at: Vec<String> = Self::params(&form, &["size_t index"]);
        let mut functions: Vec<CInline> = vec![CInline::call(
            format!("{view}_len"),
            "size_t",
            vec![form.clone()],
            "pp_ref_len",
            args(&[]),
        )];
        let (element, key): (&CType, Option<&CType>) = match c_type {
            CType::Array(_, element) => (element, None),
            CType::List(element) => (element, None),
            CType::Set(element) => (element, Some(element.as_ref())),
            CType::Map(key, value) => {
                functions.push(CInline::view(
                    format!("{view}_key"),
                    context.view_type(key).as_str(),
                    at.clone(),
                    "pp_ref_key",
                    args(&["index"]),
                ));
                functions.push(CInline::view(
                    format!("{view}_value"),
                    context.view_type(value).as_str(),
                    at.clone(),
                    "pp_ref_value",
                    args(&["index"]),
                ));
                (key.as_ref(), Some(key.as_ref()))
            }
            _ => return Vec::default(),
        };
        if !matches!(c_type, CType::Map(_, _)) {
            functions.push(CInline::view(
                format!("{view}_get"),
                context.view_type(element).as_str(),
                at,
                "pp_ref_element",
                args(&["index"]),
            ));
        }
        if let Some(key) = key {
            let (param, arg): (String, String) = Self::value_param(context, key, "key");
            functions.push(CInline::call(
                format!("{view}_find"),
                "bool",
                Self::params(&form, &[&param, "size_t *index"]),
                "pp_ref_find",
                args(&[&arg, "index"]),
            ));
        }
        functions
    }
}
