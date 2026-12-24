use super::CInline;
use crate::c::CGenerator;

impl CGenerator {
    //! Field Functions

    /// Gets the functions of the C value of the message with the C `name` that get and remove a
    /// field by its tag number.
    pub(super) fn value_field_functions(name: &str) -> Vec<CInline> {
        let value: String = format!("const {name} *value");
        let changed: String = format!("{name} *value");
        vec![
            CInline::call(
                format!("{name}_get_field"),
                "const void *",
                Self::params(&value, &["uint16_t tag"]),
                "pp_get_field",
                Self::args(name, &["value", "tag"]),
            ),
            CInline::call(
                format!("{name}_get_unknown_field"),
                "const pp_unknown_field *",
                Self::params(&value, &["uint16_t tag"]),
                "pp_get_unknown_field",
                Self::args(name, &["value", "tag"]),
            ),
            CInline::call(
                format!("{name}_remove_field"),
                "bool",
                Self::params(&changed, &["uint16_t tag"]),
                "pp_remove_field",
                Self::args(name, &["value", "tag"]),
            ),
            CInline::call(
                format!("{name}_remove_unknown_fields"),
                "void",
                vec![changed],
                "pp_remove_unknown_fields",
                Self::args(name, &["value"]),
            ),
        ]
    }

    /// Gets the functions of the buf of the message with the C `name` that remove a field by its
    /// tag number.
    pub(super) fn buf_field_functions(name: &str) -> Vec<CInline> {
        let form: String = format!("{name}Buf *buf");
        vec![
            CInline::call(
                format!("{name}Buf_remove_field"),
                "bool",
                Self::params(&form, &["uint16_t tag"]),
                "pp_buf_remove_message_field",
                Self::args(name, &["buf", "tag"]),
            ),
            CInline::call(
                format!("{name}Buf_remove_unknown_fields"),
                "void",
                vec![form],
                "pp_buf_remove_unknown_fields",
                Self::args(name, &["buf"]),
            ),
        ]
    }
}
