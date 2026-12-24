use crate::typescript::{FileContext, ScriptCode};

/// A case of an enum or a variant in a type, with its doc comment.
#[derive(Clone, Eq, PartialEq, Debug)]
pub(super) struct CaseType {
    /// The doc comment, which is empty when the case has none.
    pub(super) doc: String,

    /// The type of the case, without its doc comment.
    pub(super) shape: CaseShape,
}

/// The type of a case, without its doc comment.
#[derive(Clone, Eq, PartialEq, Debug)]
pub(super) enum CaseShape {
    /// The literal of its name. (ex: `'Red'`)
    Literal(String),

    /// An object, with the key and the type of each property. (ex: `readonly case` and `'Circle'`)
    Object(Vec<(String, String)>),
}

impl CaseType {
    //! Properties

    /// Checks if the case has a doc comment.
    fn has_doc(&self) -> bool {
        !self.doc.is_empty()
    }

    /// Gets the type of the case on one line. (ex: `{ case: 'Circle'; value: number }`)
    fn single(&self) -> String {
        match &self.shape {
            CaseShape::Literal(literal) => literal.clone(),
            CaseShape::Object(properties) => {
                let properties: Vec<String> = properties
                    .iter()
                    .map(|(key, annotation): &(String, String)| format!("{key}: {annotation}"))
                    .collect();
                format!("{{ {} }}", properties.join("; "))
            }
        }
    }
}

impl FileContext<'_> {
    //! Cases

    /// Writes the union type with the `name` of the `cases` and of the `unknown` case.
    ///
    /// # Note
    /// - The union is formatted like Prettier, which breaks it before its first case when that makes
    ///   it fit.
    /// - A union with docs has a line for each case, unless only its first case has one and is a
    ///   literal.
    pub(super) fn gen_cases_type(
        code: &mut ScriptCode,
        name: &str,
        cases: &[CaseType],
        unknown: &str,
    ) {
        let union: String = Self::cases_union(cases, unknown);
        let line: String = format!("export type {name} = {union};");
        if !cases.iter().any(CaseType::has_doc) && code.fits(line.as_str()) {
            code.line(line);
            return;
        }
        code.open(format!("export type {name} ="));
        let line: String = format!("{union};");
        match cases {
            [first, others @ ..]
                if (!first.has_doc() || matches!(first.shape, CaseShape::Literal(_)))
                    && !others.iter().any(CaseType::has_doc)
                    && code.fits(line.as_str()) =>
            {
                code.lines(first.doc.as_str());
                code.line(line);
            }
            _ => Self::gen_case_lines(code, cases, format!("{unknown};").as_str()),
        }
        code.outdent();
    }

    /// Gets the union of the `cases` and the `unknown` case on one line.
    pub(super) fn cases_union(cases: &[CaseType], unknown: &str) -> String {
        let singles: Vec<String> = cases
            .iter()
            .map(CaseType::single)
            .chain([unknown.to_string()])
            .collect();
        singles.join(" | ")
    }

    /// Writes each of the `cases` and then the `last` type after `| `.
    ///
    /// # Note
    /// - The `last` type is the unknown case, with the text after the union.
    /// - A literal has its doc before it, and an object has its doc before its first property.
    /// - An object is on one line when it fits and has no doc, and else each property is on its own
    ///   line.
    pub(super) fn gen_case_lines(code: &mut ScriptCode, cases: &[CaseType], last: &str) {
        for case in cases {
            let line: String = format!("| {}", case.single());
            match &case.shape {
                CaseShape::Literal(_) => {
                    code.lines(case.doc.as_str());
                    code.line(line);
                }
                CaseShape::Object(_) if !case.has_doc() && code.fits(line.as_str()) => {
                    code.line(line);
                }
                CaseShape::Object(properties) => {
                    code.line("| {");
                    code.level_in();
                    code.level_in();
                    code.lines(case.doc.as_str());
                    for (key, annotation) in properties {
                        code.annotated(format!("{key}: ").as_str(), annotation, ";");
                    }
                    code.outdent();
                    code.line("}");
                    code.outdent();
                }
            }
        }
        code.line(format!("| {last}"));
    }
}
