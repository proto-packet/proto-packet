use crate::java::format::{
    DocBuilder, ExprDocs, Fill, Indent, JavaExpr, JavaParser, JavaToken, JavaType, TokenKind,
};

/// Builds the docs of a line of Java code, as google-java-format does.
///
/// # Note
/// - The line holds a whole statement, a declaration or the header of a type or a block.
pub(crate) struct LineDocs<'a> {
    /// The line, with no indent.
    line: &'a str,

    /// The tokens of the line.
    tokens: &'a [JavaToken],

    /// The builder of the docs.
    b: DocBuilder,
}

impl<'a> LineDocs<'a> {
    //! Constants

    /// The keywords of a type declaration.
    const TYPE_KEYWORDS: &'static [&'static str] = &["class", "interface", "record", "enum"];

    /// The keywords that start a statement that isn't a declaration.
    const STATEMENT_KEYWORDS: &'static [&'static str] = &[
        "new",
        "return",
        "throw",
        "yield",
        "case",
        "default",
        "else",
        "if",
        "while",
        "for",
        "switch",
        "try",
        "catch",
        "synchronized",
        "do",
    ];
}

impl<'a> LineDocs<'a> {
    //! Construction

    /// Builds the docs of the `line` with the `tokens`. Returns the builder.
    pub(crate) fn build(line: &'a str, tokens: &'a [JavaToken]) -> Option<DocBuilder> {
        let mut docs: Self = Self {
            line,
            tokens,
            b: DocBuilder::default(),
        };
        docs.line()?;
        Some(docs.b)
    }
}

impl LineDocs<'_> {
    //! Lines

    /// Adds the docs of the line.
    fn line(&mut self) -> Option<()> {
        let first: &JavaToken = self.tokens.first()?;
        let last: &JavaToken = self.tokens.last()?;
        if first.is("case") || first.is("default") {
            return self.case_rule();
        }
        if first.is("return") || first.is("throw") || first.is("yield") {
            return self.keyword_statement();
        }
        if first.is("if") || first.is("while") || first.is("}") {
            return self.control();
        }
        if self.is_type_header() {
            return self.type_header();
        }
        if (last.is("{") || last.is(";")) && self.method_name().is_some() {
            return self.method();
        }
        if !last.is(";") {
            return None;
        }
        match self
            .top_level(|t: &JavaToken| t.kind == TokenKind::Op && JavaParser::is_assign(&t.text))
        {
            Some(i) if self.is_declaration(i) => self.declaration(i),
            Some(i) => self.assignment(i),
            None if self.is_field() => self.field(),
            None => {
                let expr: JavaExpr = self.parse(0, self.tokens.len() - 1)?;
                self.expr(&expr);
                self.b.token(";");
                Some(())
            }
        }
    }

    /// Adds the docs of a rule of a `switch`. (ex: `case 1 -> f(x);`)
    fn case_rule(&mut self) -> Option<()> {
        let arrow: usize = self.top_level(|t: &JavaToken| t.is("->"))?;
        let end: usize = self.tokens.len() - 1;
        if !self.tokens[end].is(";") {
            return None;
        }
        let label: &str = self.line[..self.tokens[arrow].start].trim_end();
        self.b.token(label);
        self.b.space();
        self.b.token("->");
        self.b.open_fixed(DocBuilder::CONTINUED);
        self.b.unified(" ");
        let mut start: usize = arrow + 1;
        if self.tokens[start].is("throw") {
            self.b.token("throw");
            self.b.space();
            start += 1;
        }
        let expr: JavaExpr = self.parse(start, end)?;
        self.expr(&expr);
        self.b.close();
        self.b.token(";");
        Some(())
    }

    /// Adds the docs of a `return`, a `throw` or a `yield` statement.
    fn keyword_statement(&mut self) -> Option<()> {
        let end: usize = self.tokens.len() - 1;
        if !self.tokens[end].is(";") {
            return None;
        }
        let expr: JavaExpr = self.parse(1, end)?;
        self.b.token(self.tokens[0].text.as_str());
        self.b.space();
        self.expr(&expr);
        self.b.token(";");
        Some(())
    }

    /// Adds the docs of the header of an `if` or a `while` block, or of an `else if`.
    fn control(&mut self) -> Option<()> {
        let open: usize = self.top_level(|t: &JavaToken| t.is("("))?;
        let end: usize = self.tokens.len() - 1;
        if !self.tokens[end].is("{") || !self.tokens[end - 1].is(")") {
            return None;
        }
        let head: &str = self.line[..self.tokens[open].start].trim_end();
        let expr: JavaExpr = self.parse(open + 1, end - 1)?;
        self.b.token(head);
        self.b.space();
        self.b.token("(");
        self.expr(&expr);
        self.b.token(")");
        self.b.space();
        self.b.token("{");
        Some(())
    }

    /// Adds the docs of the `expr`.
    fn expr(&mut self, expr: &JavaExpr) {
        ExprDocs::new(&mut self.b).expr(expr);
    }
}

impl<'a> LineDocs<'a> {
    //! Declarations

    /// Checks if the tokens before the `end` index are the modifiers, the type and the name of a
    /// declaration.
    fn is_head(&self, end: usize) -> bool {
        end >= 2
            && self.tokens[..end]
                .iter()
                .all(|t: &JavaToken| t.is_word() || t.is("."))
            && self.tokens[end - 1].is_word()
            && self.tokens[end - 2].is_word()
            && !Self::STATEMENT_KEYWORDS.contains(&self.tokens[0].text.as_str())
    }

    /// Checks if the line declares a variable, with the assignment operator at the `op` index.
    fn is_declaration(&self, op: usize) -> bool {
        self.is_head(op) && self.tokens[op].is("=")
    }

    /// Adds the docs of the declaration of a variable, with the `=` at the `op` index.
    ///
    /// # Note
    /// - The name goes on the next line when it doesn't fit after the type.
    fn declaration(&mut self, op: usize) -> Option<()> {
        let end: usize = self.tokens.len() - 1;
        let value: JavaExpr = self.parse(op + 1, end)?;
        let t: JavaType = self.modifiers(op - 1)?;
        let type_tag: usize = self.b.tag();
        self.b.open_fixed(DocBuilder::CONTINUED);
        self.variable(&t, self.tokens[op - 1].text.as_str(), type_tag);
        self.b.space();
        self.b.token("=");
        if let JavaExpr::ArrayInit(elements) = &value {
            self.b.open(Indent::Back(DocBuilder::CONTINUED));
            self.b.space();
            ExprDocs::new(&mut self.b).array_init(elements);
            self.b.close();
        } else {
            self.b.open(Indent::If(type_tag, DocBuilder::CONTINUED, 0));
            self.b.independent(" ");
            self.expr(&value);
            self.b.close();
        }
        self.b.close();
        self.b.token(";");
        Some(())
    }

    /// Checks if the line declares a field with no value. (ex: `private Point point;`)
    fn is_field(&self) -> bool {
        let end: usize = self.tokens.len() - 1;
        end >= 3
            && Self::is_modifier(&self.tokens[0].text)
            && self.tokens[end].is(";")
            && self.tokens[end - 1].is_word()
    }

    /// Adds the docs of the declaration of a field with no value.
    fn field(&mut self) -> Option<()> {
        let name: usize = self.tokens.len() - 2;
        let t: JavaType = self.modifiers(name)?;
        let type_tag: usize = self.b.tag();
        self.b.open_fixed(DocBuilder::CONTINUED);
        self.variable(&t, self.tokens[name].text.as_str(), type_tag);
        self.b.close();
        self.b.token(";");
        Some(())
    }

    /// Adds the docs of the modifiers of a declaration whose name is at the `name` index, and gets
    /// the type after them.
    fn modifiers(&mut self, name: usize) -> Option<JavaType> {
        let count: usize = self
            .tokens
            .iter()
            .take_while(|t: &&JavaToken| Self::is_modifier(&t.text))
            .count();
        let t: JavaType = self.type_between(count, name)?;
        if count > 0 {
            self.b
                .token(self.line[..self.tokens[count - 1].end].to_string());
            self.b.space();
        }
        Some(t)
    }

    /// Adds the docs of the type `t` and the `name` of a variable.
    ///
    /// # Note
    /// - The break between them has the `type_tag`.
    fn variable(&mut self, t: &JavaType, name: &str, type_tag: usize) {
        self.b.open_fixed(0);
        t.docs(&mut self.b);
        self.b.tagged_brk(Fill::Independent, " ", type_tag);
        self.b.token(name);
        self.b.close();
    }

    /// Parses the type of the tokens from the `start` to the `end` index.
    fn type_between(&self, start: usize, end: usize) -> Option<JavaType> {
        if start >= end {
            return None;
        }
        JavaType::parse(&self.line[self.tokens[start].start..self.tokens[end - 1].end])
    }

    /// Adds the docs of an assignment statement, with the operator at the `op` index.
    fn assignment(&mut self, op: usize) -> Option<()> {
        let end: usize = self.tokens.len() - 1;
        let target: JavaExpr = self.parse(0, op)?;
        let value: JavaExpr = self.parse(op + 1, end)?;
        ExprDocs::new(&mut self.b).assign(&target, &self.tokens[op].text, &value);
        self.b.token(";");
        Some(())
    }

    /// Gets the index of the name of the declared method or constructor, if the line declares one.
    fn method_name(&self) -> Option<usize> {
        let open: usize = self.tokens.iter().position(|t: &JavaToken| t.is("("))?;
        self.is_head(open).then_some(open - 1)
    }

    /// Adds the docs of the header of a method or a constructor.
    fn method(&mut self) -> Option<()> {
        let name: usize = self.method_name()?;
        let close: usize = self.closing(name + 1)?;
        let end: usize = self.tokens.len() - 1;
        let params: Vec<&str> = self.list(name + 2, close);
        let throws: Vec<&str> = if self.tokens.get(close + 1)?.is("throws") {
            self.list(close + 2, end)
        } else if close + 1 == end {
            Vec::default()
        } else {
            return None;
        };
        let has_type: bool = self.tokens[..name]
            .iter()
            .any(|t: &JavaToken| !Self::is_modifier(&t.text));
        let head: &str = self.line[..self.tokens[name].start].trim_end();
        let name_tag: usize = self.b.tag();
        self.b.open_fixed(DocBuilder::CONTINUED);
        self.b.open_fixed(0);
        self.b.token(head);
        if has_type {
            self.b.tagged_brk(Fill::Independent, " ", name_tag);
        } else {
            self.b.space();
        }
        self.b.open_fixed(0);
        self.b.token(self.tokens[name].text.as_str());
        self.b.token("(");
        self.b.close();
        self.b.close();
        self.b.open(Indent::If(name_tag, DocBuilder::CONTINUED, 0));
        self.params(&params);
        self.b.token(")");
        self.throws(&throws);
        self.b.close();
        self.b.close();
        if self.tokens[end].is("{") {
            self.b.space();
        }
        self.b.token(self.tokens[end].text.as_str());
        Some(())
    }

    /// Adds the docs of the `params` of a method.
    fn params(&mut self, params: &[&str]) {
        if params.is_empty() {
            return;
        }
        self.b.independent("");
        self.b.open_fixed(0);
        for (i, param) in params.iter().enumerate() {
            if i > 0 {
                self.b.token(",");
                self.b.unified(" ");
            }
            self.param(param);
        }
        self.b.close();
    }

    /// Adds the docs of the `param` of a method. (ex: `Point point`)
    ///
    /// # Note
    /// - The name goes on the next line when it doesn't fit after the type.
    fn param(&mut self, param: &str) {
        let parts: Option<(JavaType, &str)> = param
            .rsplit_once(' ')
            .and_then(|(t, name): (&str, &str)| Some((JavaType::parse(t)?, name)));
        let Some((t, name)) = parts else {
            self.b.token(param);
            return;
        };
        let type_tag: usize = self.b.tag();
        self.b.open_fixed(DocBuilder::CONTINUED);
        self.variable(&t, name, type_tag);
        self.b.close();
    }

    /// Adds the docs of the `throws` clause of a method, if it has one.
    fn throws(&mut self, throws: &[&str]) {
        if throws.is_empty() {
            return;
        }
        self.b.independent(" ");
        self.b.open_fixed(DocBuilder::CONTINUED);
        self.b.token("throws");
        for (i, t) in throws.iter().enumerate() {
            if i > 0 {
                self.b.token(",");
            }
            self.b.independent(" ");
            self.b.token(*t);
        }
        self.b.close();
    }

    /// Checks if the `word` is a modifier.
    fn is_modifier(word: &str) -> bool {
        [
            "public",
            "protected",
            "private",
            "static",
            "final",
            "abstract",
            "default",
            "synchronized",
            "native",
            "sealed",
            "non",
            "strictfp",
        ]
        .contains(&word)
    }
}

impl<'a> LineDocs<'a> {
    //! Types

    /// Checks if the line is the header of a type.
    fn is_type_header(&self) -> bool {
        let is_type: bool = self
            .tokens
            .iter()
            .take_while(|t: &&JavaToken| t.is_word())
            .any(|t: &JavaToken| Self::TYPE_KEYWORDS.contains(&t.text.as_str()));
        is_type && self.tokens.last().is_some_and(|t: &JavaToken| t.is("{"))
    }

    /// Adds the docs of the header of a type.
    fn type_header(&mut self) -> Option<()> {
        let end: usize = self.tokens.len() - 1;
        let name: usize = self
            .tokens
            .iter()
            .position(|t: &JavaToken| Self::TYPE_KEYWORDS.contains(&t.text.as_str()))?
            + 1;
        let is_record: bool = self.tokens[name - 1].is("record");
        let is_interface: bool = self.tokens[name - 1].is("interface");
        self.b.token(&self.line[..self.tokens[name].end]);
        self.b.open_fixed(DocBuilder::CONTINUED);
        let mut next: usize = name + 1;
        if is_record {
            let close: usize = self.closing(next)?;
            let components: Vec<&str> = self.list(next + 1, close);
            self.b.token("(");
            self.params(&components);
            self.b.token(")");
            next = close + 1;
        }
        if !is_interface && self.tokens[next].is("extends") {
            self.b.independent(" ");
            self.b.token("extends");
            self.b.space();
            self.b.token(self.tokens.get(next + 1)?.text.as_str());
            next += 2;
        }
        if next < end {
            let tokens: &'a [JavaToken] = self.tokens;
            let keyword: &str = tokens[next].text.as_str();
            let types: Vec<&str> = self.list(next + 1, end);
            self.type_list(keyword, &types);
        }
        self.b.close();
        self.b.space();
        self.b.token("{");
        Some(())
    }

    /// Adds the docs of the `types` after the `keyword` in the header of a type.
    fn type_list(&mut self, keyword: &str, types: &[&str]) {
        self.b.independent(" ");
        self.b.open_fixed(if types.len() > 1 {
            DocBuilder::CONTINUED
        } else {
            0
        });
        self.b.token(keyword);
        self.b.space();
        for (i, t) in types.iter().enumerate() {
            if i > 0 {
                self.b.token(",");
                self.b.unified(" ");
            }
            self.b.token(*t);
        }
        self.b.close();
    }
}

impl<'a> LineDocs<'a> {
    //! Tokens

    /// Parses the tokens from the `start` to the `end` as an expression.
    fn parse(&self, start: usize, end: usize) -> Option<JavaExpr> {
        JavaParser::parse(self.tokens.get(start..end)?)
    }

    /// Gets the index of the first token outside of brackets that matches the `is_match` fn.
    fn top_level<F>(&self, is_match: F) -> Option<usize>
    where
        F: Fn(&JavaToken) -> bool,
    {
        let mut depth: usize = 0;
        for (i, token) in self.tokens.iter().enumerate() {
            if depth == 0 && is_match(token) {
                return Some(i);
            }
            if token.kind == TokenKind::Op {
                match token.text.as_str() {
                    "(" | "[" | "{" => depth += 1,
                    ")" | "]" | "}" => depth = depth.saturating_sub(1),
                    _ => {}
                }
            }
        }
        None
    }

    /// Gets the index of the bracket that closes the one at the `open` index.
    fn closing(&self, open: usize) -> Option<usize> {
        let mut depth: usize = 0;
        for (i, token) in self.tokens.iter().enumerate().skip(open) {
            if token.kind == TokenKind::Op {
                match token.text.as_str() {
                    "(" | "[" | "{" => depth += 1,
                    ")" | "]" | "}" => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(i);
                        }
                    }
                    _ => {}
                }
            }
        }
        None
    }

    /// Gets the texts of the items between commas, from the `start` to the `end` token.
    fn list(&self, start: usize, end: usize) -> Vec<&'a str> {
        let line: &'a str = self.line;
        if start >= end {
            return Vec::default();
        }
        let mut items: Vec<&'a str> = Vec::default();
        let mut depth: usize = 0;
        let mut item_start: usize = self.tokens[start].start;
        for token in &self.tokens[start..end] {
            if token.kind != TokenKind::Op {
                continue;
            }
            match token.text.as_str() {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth = depth.saturating_sub(1),
                "," if depth == 0 => {
                    items.push(line[item_start..token.start].trim());
                    item_start = token.end;
                }
                _ => {}
            }
        }
        items.push(line[item_start..self.tokens[end].start].trim());
        items
    }
}
