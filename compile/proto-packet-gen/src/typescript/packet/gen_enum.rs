use crate::Docs;
use crate::typescript::packet::gen_cases::{CaseShape, CaseType};
use crate::typescript::{FileContext, ScriptCode};
use proto_packet_tree::{Enum, EnumCase, WithCaseName};

impl FileContext<'_> {
    //! Enums

    /// Writes the type of the `enumeration` with the `name`.
    ///
    /// # Note
    /// - A case is its name, and an unknown case its tag number.
    pub(crate) fn gen_enum_type(&mut self, code: &mut ScriptCode, name: &str, enumeration: &Enum) {
        let cases: Vec<CaseType> = Self::enum_cases(enumeration, |case: &EnumCase| {
            self.generator().case_name(case)
        });
        Self::gen_cases_type(code, name, cases.as_slice(), "number");
    }

    /// Gets each case of the `enumeration`, which is the literal of its name from the `name` fn.
    pub(super) fn enum_cases<'a, N>(enumeration: &'a Enum, name: N) -> Vec<CaseType>
    where
        N: Fn(&'a EnumCase) -> &'a str,
    {
        enumeration
            .cases()
            .iter()
            .map(|case: &EnumCase| {
                let mut doc: ScriptCode = ScriptCode::default();
                doc.docs(&Docs::of_member(case));
                CaseType {
                    doc: doc.into(),
                    shape: CaseShape::Literal(format!("'{}'", name(case))),
                }
            })
            .collect()
    }

    /// Generates the codec of the `enumeration`, after the `prefix`.
    ///
    /// # Note
    /// - The cases are their schema names and tags, and their names in the code when renamed.
    /// - (ex: `Red:1` or `Dark:2:Deep`)
    pub(crate) fn gen_enum_codec(&mut self, prefix: &str, enumeration: &Enum) -> String {
        let cases: Vec<String> = enumeration
            .cases()
            .iter()
            .map(|case: &EnumCase| {
                let schema_name: &str = case.case_name().value();
                let tag: u16 = case.tag_number().get();
                match self.generator().case_name(case) {
                    name if name == schema_name => format!("'{schema_name}:{tag}'"),
                    name => format!("'{schema_name}:{tag}:{name}'"),
                }
            })
            .collect();
        let mut code: ScriptCode = ScriptCode::default();
        let open: String = format!("{prefix}pp.enumeration(");
        if code.fits(format!("{open}[").as_str()) {
            code.list(open.as_str(), ["[", "", "]"], cases.as_slice(), ");");
        } else {
            code.open(prefix.trim_end());
            code.list("pp.enumeration(", ["[", "", "]"], cases.as_slice(), ");");
            code.outdent();
        }
        code.into()
    }
}
