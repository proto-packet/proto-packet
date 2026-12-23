use super::CInline;
use crate::FieldLayout;
use crate::c::{CContext, CGenerator, CMember, CType};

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
    pub(super) fn struct_setters(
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
    pub(super) fn message_setters(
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
    pub(super) fn variant_setters(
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
