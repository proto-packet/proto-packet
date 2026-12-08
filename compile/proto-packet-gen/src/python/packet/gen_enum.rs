use crate::python::{ModuleSections, PyCode, PyExpr, PythonGenerator};
use proto_packet_tree::{Enum, EnumCase, TypeDec, WithCaseName};

impl PythonGenerator {
    //! Gen Enum

    /// Adds the code of the `enumeration` to the `sections`.
    ///
    /// # Note
    /// - An enum is an `enum.IntEnum` of its tag numbers.
    /// - A field of an enum also takes an `int`, which is a tag number the enum doesn't know.
    pub(crate) fn gen_enum(
        &self,
        sections: &mut ModuleSections,
        enumeration: &Enum,
        type_dec: &TypeDec,
    ) {
        let class: String = self.class_name(enumeration);
        let mut code: PyCode = PyCode::default();
        code.block(
            format!("class {class}(enum.IntEnum):").as_str(),
            |code: &mut PyCode| {
                self.add_type_docs(code, type_dec);
                for case in enumeration.cases() {
                    code.blank();
                    code.line(format!(
                        "{} = {}",
                        self.enum_member_name(case),
                        case.tag_number()
                    ));
                    self.add_member_docs(code, case);
                }
            },
        );
        sections.classes.push(code);
        sections.codecs.push((
            format!("_{class}"),
            PyExpr::call("pps.EnumCodec", vec![PyExpr::atom(class.as_str())]),
        ));
        let cases: Vec<PyExpr> = enumeration
            .cases()
            .iter()
            .map(|case: &EnumCase| {
                PyExpr::atom(format!(
                    "({class}.{}, \"{}\")",
                    self.enum_member_name(case),
                    case.case_name()
                ))
            })
            .collect();
        sections
            .defines
            .push(PyExpr::exploded_call(format!("_{class}.define"), cases));
    }
}
