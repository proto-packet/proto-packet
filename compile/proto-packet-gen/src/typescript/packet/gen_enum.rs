use crate::Docs;
use crate::typescript::{FileContext, ScriptCode};
use proto_packet_tree::{Enum, EnumCase, WithCaseName};

impl FileContext<'_> {
    //! Enums

    /// Writes the type of the `enumeration` with the `name`.
    ///
    /// # Note
    /// - A case is its name, & an unknown case its tag number.
    /// - The union is formatted like Prettier, which keeps a doc of only the first case before it.
    pub(crate) fn gen_enum_type(&mut self, code: &mut ScriptCode, name: &str, enumeration: &Enum) {
        let mut cases: Vec<(String, String)> = Vec::default();
        for case in enumeration.cases() {
            let mut doc: ScriptCode = ScriptCode::default();
            doc.docs(&Docs::of_member(case));
            cases.push((
                doc.into(),
                format!("'{}'", self.generator().case_name(case)),
            ));
        }
        let singles: Vec<&str> = cases
            .iter()
            .map(|(_, case): &(String, String)| case.as_str())
            .chain(["number"])
            .collect();
        let line: String = singles.join(" | ");
        let docs: Vec<bool> = cases
            .iter()
            .map(|(doc, _): &(String, String)| !doc.is_empty())
            .collect();
        match docs.split_first() {
            Some((_, others)) if others.contains(&true) => {}
            Some((true, _)) => {
                code.open(format!("export type {name} ="));
                if code.fits(format!("{line};").as_str()) {
                    code.lines(cases[0].0.as_str());
                    code.line(format!("{line};"));
                    code.outdent();
                    return;
                }
                code.outdent();
            }
            _ => {
                let line: String = format!("export type {name} = {line};");
                if code.fits(line.as_str()) {
                    code.line(line);
                    return;
                }
            }
        }
        code.open(format!("export type {name} ="));
        for (doc, case) in &cases {
            code.lines(doc.as_str());
            code.line(format!("| {case}"));
        }
        code.line("| number;");
        code.outdent();
    }

    /// Generates the codec of the `enumeration`, after the `prefix`.
    ///
    /// # Note
    /// - The cases are their schema names & tags, & their names in the code when renamed.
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
