use crate::java::format::DocBuilder;

/// A Java type, as the formatter of long lines reads it.
#[derive(Clone, Debug)]
pub(crate) enum JavaType {
    /// A type with its type arguments, if it has any, and the `[]` of its dimensions.
    Named(String, Option<Vec<JavaType>>, String),

    /// A wildcard with its bound, if it has one. (ex: `? extends Point`)
    Wildcard(Option<(String, Box<JavaType>)>),
}

impl JavaType {
    //! Parsing

    /// Parses the `text` as a type.
    pub(crate) fn parse(text: &str) -> Option<JavaType> {
        let mut rest: &str = text.trim();
        let t: JavaType = Self::parse_type(&mut rest)?;
        rest.trim().is_empty().then_some(t)
    }

    /// Parses the type at the start of the `rest`.
    fn parse_type(rest: &mut &str) -> Option<JavaType> {
        *rest = rest.trim_start();
        if let Some(after) = rest.strip_prefix('?') {
            *rest = after.trim_start();
            for keyword in ["extends", "super"] {
                if let Some(after) = rest.strip_prefix(keyword) {
                    *rest = after;
                    let bound: JavaType = Self::parse_type(rest)?;
                    return Some(Self::Wildcard(Some((keyword.to_string(), Box::new(bound)))));
                }
            }
            return Some(Self::Wildcard(None));
        }
        let end: usize = rest
            .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$' || c == '.'))
            .unwrap_or(rest.len());
        if end == 0 {
            return None;
        }
        let name: String = rest[..end].to_string();
        *rest = &rest[end..];
        let args: Option<Vec<JavaType>> = if rest.starts_with('<') {
            Some(Self::parse_args(rest)?)
        } else {
            None
        };
        let mut dims: String = String::default();
        while let Some(after) = rest.strip_prefix("[]") {
            dims.push_str("[]");
            *rest = after;
        }
        Some(Self::Named(name, args, dims))
    }

    /// Parses the type arguments at the start of the `rest`.
    fn parse_args(rest: &mut &str) -> Option<Vec<JavaType>> {
        *rest = &rest[1..];
        let mut args: Vec<JavaType> = Vec::default();
        loop {
            *rest = rest.trim_start();
            if let Some(after) = rest.strip_prefix('>') {
                *rest = after;
                return Some(args);
            }
            if !args.is_empty() {
                *rest = rest.strip_prefix(',')?;
            }
            args.push(Self::parse_type(rest)?);
        }
    }
}

impl JavaType {
    //! Docs

    /// Adds the docs of the type to the builder `b`, as google-java-format does.
    pub(crate) fn docs(&self, b: &mut DocBuilder) {
        match self {
            Self::Named(name, None, dims) => b.token(format!("{name}{dims}")),
            Self::Named(name, Some(args), dims) => {
                if args.is_empty() {
                    b.token(format!("{name}<>"));
                } else {
                    b.open_fixed(DocBuilder::CONTINUED);
                    b.token(format!("{name}<"));
                    b.unified("");
                    b.open_fixed(0);
                    for (i, arg) in args.iter().enumerate() {
                        if i > 0 {
                            b.token(",");
                            b.unified(" ");
                        }
                        arg.docs(b);
                    }
                    b.close();
                    b.close();
                    b.token(">");
                }
                if !dims.is_empty() {
                    b.token(dims.as_str());
                }
            }
            Self::Wildcard(None) => b.token("?"),
            Self::Wildcard(Some((keyword, bound))) => {
                b.open_fixed(0);
                b.token("?");
                b.open_fixed(DocBuilder::CONTINUED);
                b.space();
                b.token(keyword.as_str());
                b.unified(" ");
                bound.docs(b);
                b.close();
                b.close();
            }
        }
    }
}
