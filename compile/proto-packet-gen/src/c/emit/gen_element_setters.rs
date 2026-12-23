use super::gen_forms::CInline;
use crate::FieldLayout;
use crate::c::{CContext, CGenerator, CMember, CType};

impl CGenerator {
    //! Element Setters
    //!
    //! An element setter sets an element of a list or an array, or adds or removes an element of a
    //! set or an entry of a map.

    /// Gets the list, the array, the set or the map that a field of the `c_type` holds.
    ///
    /// # Note
    /// - An optional field holds it in its option, and a boxed field in its box.
    fn collection(c_type: &CType) -> Option<&CType> {
        let base: &CType = match c_type {
            CType::Option(base) | CType::OptionBox(base) | CType::Boxed(base) => base,
            _ => c_type,
        };
        match base {
            CType::List(_) | CType::Set(_) | CType::Map(_, _) | CType::Array(_, _) => Some(base),
            CType::Scalar(_)
            | CType::Fixed(_)
            | CType::Named(_)
            | CType::Option(_)
            | CType::OptionBox(_)
            | CType::Boxed(_) => None,
        }
    }

    /// Checks if the field at the `index` is in the header of a struct of the `layouts`.
    pub(crate) fn is_header(layouts: &[FieldLayout], index: usize) -> bool {
        matches!(
            layouts.get(index),
            Some(FieldLayout::Bytes { .. } | FieldLayout::Bit { .. })
        )
    }

    /// Gets the element setters of the buf of the struct or the message with the C `name`.
    ///
    /// # Note
    /// - A struct field is found by its index, and a message field by its tag.
    pub(crate) fn buf_element_setters(
        context: &CContext<'_>,
        name: &str,
        members: &[CMember<'_>],
        is_struct: bool,
    ) -> Vec<CInline> {
        let form: String = format!("{name}Buf *buf");
        let mut functions: Vec<CInline> = Vec::default();
        for (index, member) in members.iter().enumerate() {
            let Some(collection) = member.c_type.as_ref().and_then(Self::collection) else {
                continue;
            };
            let field: String = if is_struct {
                index.to_string()
            } else {
                member.tag.to_string()
            };
            let args: Vec<String> = Self::args(name, &["buf", &field]);
            functions.extend(Self::element_setters(
                context, &form, member, collection, args,
            ));
        }
        functions
    }

    /// Gets the element setters of the `member` of the `form`, which holds the `collection`.
    ///
    /// # Note
    /// - The `args` are the arguments of the runtime before the element.
    fn element_setters(
        context: &CContext<'_>,
        form: &str,
        member: &CMember<'_>,
        collection: &CType,
        args: Vec<String>,
    ) -> Vec<CInline> {
        let owner: &str = form.split_once(' ').map_or(form, |(owner, _)| owner);
        let field: &str = member.member.as_str();
        let call = |suffix: String, runtime: &str, params: &[&str], rest: &[&str]| -> CInline {
            let mut call_args: Vec<String> = args.clone();
            call_args.extend(rest.iter().map(|arg: &&str| arg.to_string()));
            CInline::call(
                format!("{owner}_{suffix}"),
                "pp_error",
                Self::params(form, params),
                runtime,
                call_args,
            )
        };
        match collection {
            CType::List(element) | CType::Array(_, element) => {
                let (param, arg): (String, String) = Self::value_param(context, element, "value");
                vec![call(
                    format!("set_{field}_at"),
                    "pp_buf_set_element",
                    &["size_t index", &param],
                    &["index", &arg],
                )]
            }
            CType::Set(element) => {
                let (param, arg): (String, String) = Self::value_param(context, element, "value");
                vec![
                    call(
                        format!("add_{field}_element"),
                        "pp_buf_add_element",
                        &[&param, "bool *added"],
                        &[&arg, "added"],
                    ),
                    call(
                        format!("remove_{field}_element"),
                        "pp_buf_remove_element",
                        &[&param, "bool *removed"],
                        &[&arg, "removed"],
                    ),
                ]
            }
            CType::Map(key, value) => {
                let (key_param, key_arg): (String, String) = Self::value_param(context, key, "key");
                let (param, arg): (String, String) = Self::value_param(context, value, "value");
                vec![
                    call(
                        format!("set_{field}_entry"),
                        "pp_buf_set_entry",
                        &[&key_param, &param],
                        &[&key_arg, &arg],
                    ),
                    call(
                        format!("remove_{field}_entry"),
                        "pp_buf_remove_entry",
                        &[&key_param, "bool *removed"],
                        &[&key_arg, "removed"],
                    ),
                ]
            }
            _ => Vec::default(),
        }
    }

    /// Gets the setters of the elements of the arrays in the header of a struct, of the `form`.
    ///
    /// # Note
    /// - The `form` is the parameter of a mut or of a view mut.
    /// - The `call` is the runtime and its arguments before the index of the field.
    pub(crate) fn header_element_setters(
        context: &CContext<'_>,
        members: &[CMember<'_>],
        layouts: &[FieldLayout],
        form: &str,
        call: (&str, Vec<String>),
    ) -> Vec<CInline> {
        let owner: &str = form.split_once(' ').map_or(form, |(owner, _)| owner);
        let (runtime, args): (&str, Vec<String>) = call;
        let mut functions: Vec<CInline> = Vec::default();
        for (index, member) in members.iter().enumerate() {
            let collection: Option<&CType> = member.c_type.as_ref().and_then(Self::collection);
            let Some(CType::Array(_, element)) = collection else {
                continue;
            };
            if !Self::is_header(layouts, index) {
                continue;
            }
            let (param, arg): (String, String) = Self::value_param(context, element, "value");
            let mut call_args: Vec<String> = args.clone();
            call_args.extend([index.to_string(), "index".to_string(), arg]);
            functions.push(CInline::call(
                format!("{owner}_set_{}_at", member.member),
                "pp_error",
                Self::params(form, &["size_t index", &param]),
                runtime,
                call_args,
            ));
        }
        functions
    }

    /// Gets the setters of the elements of the arrays in the header of the mut of the struct with
    /// the C `name`.
    pub(crate) fn mut_element_setters(
        context: &CContext<'_>,
        name: &str,
        members: &[CMember<'_>],
        layouts: &[FieldLayout],
    ) -> Vec<CInline> {
        Self::header_element_setters(
            context,
            members,
            layouts,
            &format!("{name}Mut mut"),
            (
                "pp_mut_set_element",
                Self::args(name, &["mut.data", "mut.len"]),
            ),
        )
    }
}
