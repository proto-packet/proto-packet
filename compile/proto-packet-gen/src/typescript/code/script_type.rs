use crate::typescript::{ScriptCode, ScriptDoc, ScriptExpr};

/// The keywords of the types that aren't named types.
const KEYWORDS: [&str; 12] = [
    "any",
    "bigint",
    "boolean",
    "never",
    "null",
    "number",
    "object",
    "string",
    "symbol",
    "undefined",
    "unknown",
    "void",
];

/// A type of the generated code, which is broken over lines like Prettier when too long.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) enum ScriptType {
    /// A keyword, a literal or a named type without type arguments. (ex: `string` or `pp.Point`)
    Name(String),

    /// A named type with its type arguments. (ex: `Map<string, Point>`)
    Generic(String, Vec<ScriptType>),

    /// An array of the element type. (ex: `Point[]`)
    Array(Box<ScriptType>),

    /// A tuple of the element types. (ex: `[Point | null]`)
    Tuple(Vec<ScriptType>),

    /// An object with a type for each key. (ex: `[key: string]` and `Point`)
    Indexed(String, Box<ScriptType>),

    /// A type in parentheses. (ex: `(number | null)`)
    Parens(Box<ScriptType>),

    /// A union of the types. (ex: `Point | null`)
    Union(Vec<ScriptType>),
}

/// The parser of the text of a type, at a byte of the text.
struct TypeParser<'a> {
    text: &'a str,
    at: usize,
}

impl ScriptType {
    //! Parsing

    /// Parses the type of the `text`, which is `None` when it isn't a type the parser knows.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let mut parser: TypeParser = TypeParser { text, at: 0 };
        let parsed: Self = parser.union()?;
        parser.skip_spaces();
        (parser.at == text.len()).then_some(parsed)
    }
}

impl ScriptType {
    //! Docs

    /// Gets the doc of the type as the annotation of a property, a parameter or a return value.
    ///
    /// # Note
    /// - A union that doesn't fit goes to the next line, a level in, like Prettier does.
    pub(crate) fn annotation_doc(&self) -> ScriptDoc {
        match self {
            Self::Union(members) if !self.is_hugged_union() => ScriptDoc::Group(vec![
                ScriptDoc::Indent(vec![ScriptDoc::SoftLine, Self::union_doc(members)]),
            ]),
            _ => self.doc(),
        }
    }

    /// Gets the doc of the type inside another type.
    ///
    /// # Note
    /// - The type arguments are each on a line when they don't fit, unless one is a simple type.
    /// - A union of an object and `null` is never broken, and any other has a line for each type.
    fn doc(&self) -> ScriptDoc {
        match self {
            Self::Name(name) => ScriptDoc::text(name),
            Self::Generic(name, args) => {
                let args_doc: ScriptDoc = match args.as_slice() {
                    [arg] if arg.is_simple() || arg.is_hugged_union() => ScriptDoc::Concat(vec![
                        ScriptDoc::text("<"),
                        arg.doc(),
                        ScriptDoc::text(">"),
                    ]),
                    _ => ScriptDoc::bracketed("<", args.iter().map(Self::doc).collect(), "", ">"),
                };
                ScriptDoc::Concat(vec![ScriptDoc::text(name), args_doc])
            }
            Self::Array(element) => ScriptDoc::Concat(vec![element.doc(), ScriptDoc::text("[]")]),
            Self::Tuple(elements) if elements.is_empty() => ScriptDoc::text("[]"),
            Self::Tuple(elements) => {
                ScriptDoc::bracketed("[", elements.iter().map(Self::doc).collect(), ",", "]")
            }
            Self::Indexed(index, value) => ScriptDoc::Group(vec![
                ScriptDoc::text("{"),
                ScriptDoc::Indent(vec![
                    ScriptDoc::Line,
                    ScriptDoc::text(format!("{index}: ")),
                    value.annotation_doc(),
                ]),
                ScriptDoc::IfBroken(";"),
                ScriptDoc::Line,
                ScriptDoc::text("}"),
            ]),
            Self::Parens(inner) => {
                let inner: ScriptDoc = match inner.as_ref() {
                    Self::Union(members) if !inner.is_hugged_union() => ScriptDoc::Group(vec![
                        ScriptDoc::Indent(vec![ScriptDoc::SoftLine, Self::union_doc(members)]),
                        ScriptDoc::SoftLine,
                    ]),
                    _ => inner.doc(),
                };
                ScriptDoc::Concat(vec![ScriptDoc::text("("), inner, ScriptDoc::text(")")])
            }
            Self::Union(members) if self.is_hugged_union() => {
                let mut docs: Vec<ScriptDoc> = Vec::default();
                for (index, member) in members.iter().enumerate() {
                    if index > 0 {
                        docs.push(ScriptDoc::text(" | "));
                    }
                    docs.push(member.doc());
                }
                ScriptDoc::Concat(docs)
            }
            Self::Union(members) => Self::union_doc(members),
        }
    }

    /// Gets the doc of a union of the `members`, which are each on a line after `| ` when broken.
    fn union_doc(members: &[Self]) -> ScriptDoc {
        let mut docs: Vec<ScriptDoc> = vec![ScriptDoc::IfBroken("| ")];
        for (index, member) in members.iter().enumerate() {
            if index > 0 {
                docs.push(ScriptDoc::Line);
                docs.push(ScriptDoc::text("| "));
            }
            docs.push(ScriptDoc::Indent(vec![member.doc()]));
        }
        ScriptDoc::Group(docs)
    }

    /// Checks if the type is a keyword, a literal or a named type without type arguments.
    fn is_simple(&self) -> bool {
        matches!(self, Self::Name(_))
    }

    /// Checks if the type is an object, which can be a named type.
    fn is_object(&self) -> bool {
        match self {
            Self::Name(name) => !KEYWORDS.contains(&name.as_str()) && !name.starts_with('\''),
            Self::Generic(..) | Self::Indexed(..) => true,
            _ => false,
        }
    }

    /// Checks if the type is a union of an object and of `null` or `void`, which Prettier never
    /// breaks.
    fn is_hugged_union(&self) -> bool {
        let Self::Union(members) = self else {
            return false;
        };
        let Some(object) = members.iter().position(Self::is_object) else {
            return false;
        };
        members
            .iter()
            .enumerate()
            .all(|(index, member): (usize, &Self)| {
                index == object
                    || matches!(member, Self::Name(name) if name == "null" || name == "void")
            })
    }
}

impl TypeParser<'_> {
    //! Parsing

    /// Parses a union, or the one type it has.
    fn union(&mut self) -> Option<ScriptType> {
        let mut members: Vec<ScriptType> = vec![self.postfix()?];
        while self.eat("|") {
            members.push(self.postfix()?);
        }
        match members.len() {
            1 => members.pop(),
            _ => Some(ScriptType::Union(members)),
        }
    }

    /// Parses a type and the arrays of it. (ex: `Point[][]`)
    fn postfix(&mut self) -> Option<ScriptType> {
        let mut parsed: ScriptType = self.primary()?;
        while self.eat("[]") {
            parsed = ScriptType::Array(Box::new(parsed));
        }
        Some(parsed)
    }

    /// Parses a tuple, an object, a type in parentheses, or a name with its type arguments.
    fn primary(&mut self) -> Option<ScriptType> {
        if self.eat("[]") {
            return Some(ScriptType::Tuple(Vec::default()));
        }
        if self.eat("[") {
            return Some(ScriptType::Tuple(self.list("]")?));
        }
        if self.eat("{") {
            let index: String = self.index()?;
            let value: ScriptType = self.eat(":").then(|| self.union())??;
            return self
                .eat("}")
                .then(|| ScriptType::Indexed(index, Box::new(value)));
        }
        if self.eat("(") {
            let inner: ScriptType = self.union()?;
            return self.eat(")").then(|| ScriptType::Parens(Box::new(inner)));
        }
        let name: String = self.name()?;
        if self.eat("<") {
            Some(ScriptType::Generic(name, self.list(">")?))
        } else {
            Some(ScriptType::Name(name))
        }
    }

    /// Parses the types separated by commas, and the `close` bracket after them.
    fn list(&mut self, close: &str) -> Option<Vec<ScriptType>> {
        let mut items: Vec<ScriptType> = vec![self.union()?];
        while self.eat(",") {
            items.push(self.union()?);
        }
        self.eat(close).then_some(items)
    }

    /// Parses the key of an object in brackets. (ex: `[key: string]` or `[key in Color]?`)
    fn index(&mut self) -> Option<String> {
        self.skip_spaces();
        let rest: &str = &self.text[self.at..];
        let key: usize = rest.starts_with('[').then(|| rest.find(']'))?? + 1;
        let len: usize = key + usize::from(rest[key..].starts_with('?'));
        self.at += len;
        Some(rest[..len].to_string())
    }

    /// Parses a name or a string literal. (ex: `pp.Point` or `'Circle'`)
    fn name(&mut self) -> Option<String> {
        self.skip_spaces();
        let rest: &str = &self.text[self.at..];
        let len: usize = match rest.strip_prefix('\'') {
            Some(literal) => literal.find('\'')? + 2,
            None => rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '$' || c == '.'))
                .unwrap_or(rest.len()),
        };
        self.at += len;
        (len > 0).then(|| rest[..len].to_string())
    }

    /// Skips the `token` and gets `true` when it is next, after any spaces.
    fn eat(&mut self, token: &str) -> bool {
        self.skip_spaces();
        let is_next: bool = self.text[self.at..].starts_with(token);
        if is_next {
            self.at += token.len();
        }
        is_next
    }

    /// Skips the spaces.
    fn skip_spaces(&mut self) {
        while self.text[self.at..].starts_with(' ') {
            self.at += 1;
        }
    }
}

impl ScriptCode {
    //! Annotations

    /// Writes the `prefix`, the type `annotation` and the `suffix`, with the type broken like
    /// Prettier.
    ///
    /// # Note
    /// - (ex: `readonly x: `, `Map<string, Point>` and `;`)
    /// - A type the parser doesn't know is written as it is.
    pub(crate) fn annotated(&mut self, prefix: &str, annotation: &str, suffix: &str) {
        match ScriptType::parse(annotation) {
            Some(parsed) => self.doc_code(&ScriptDoc::Concat(vec![
                ScriptDoc::text(prefix),
                parsed.annotation_doc(),
                ScriptDoc::text(suffix),
            ])),
            None => self.line(format!("{prefix}{annotation}{suffix}")),
        }
    }

    /// Writes the declaration of the `head` and its type `annotation`, of the text `value`.
    ///
    /// # Note
    /// - (ex: `export const ShapeRef: `, `pp.PacketClass<Shape, ShapeRef>` and `Shape.Ref`)
    /// - The value is on the next line when only it doesn't fit, and else the type is broken.
    pub(crate) fn declare(&mut self, head: &str, annotation: &str, value: &str) {
        let target: String = format!("{head}{annotation} = ");
        if self.fits(target.trim_end()) {
            self.assign(target.as_str(), &ScriptExpr::text(value), ";");
        } else {
            self.annotated(head, annotation, format!(" = {value};").as_str());
        }
    }

    /// Writes the `head` of a function with the one `param` of the type `annotation`, and the
    /// `suffix`.
    ///
    /// # Note
    /// - (ex: `set x`, `value`, `Map<string, Point>` and ` {`)
    /// - The parameter is on its own line with a comma when the head doesn't fit, like Prettier.
    pub(crate) fn annotated_param(
        &mut self,
        head: &str,
        param: &str,
        annotation: &str,
        suffix: &str,
    ) {
        match ScriptType::parse(annotation) {
            Some(parsed) => {
                let param: ScriptDoc = ScriptDoc::Concat(vec![
                    ScriptDoc::text(format!("{param}: ")),
                    parsed.annotation_doc(),
                ]);
                self.doc_code(&ScriptDoc::Concat(vec![
                    ScriptDoc::text(head),
                    ScriptDoc::bracketed("(", vec![param], ",", ")"),
                    ScriptDoc::text(suffix),
                ]));
            }
            None => self.line(format!("{head}({param}: {annotation}){suffix}")),
        }
    }
}
