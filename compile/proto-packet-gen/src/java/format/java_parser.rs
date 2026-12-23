use crate::java::format::{JavaExpr, JavaToken, TokenKind};

/// Reads the Java expressions of tokens.
///
/// # Note
/// - Code the formatter doesn't know isn't read, so its line is left as it is.
pub(crate) struct JavaParser<'a> {
    /// The tokens.
    tokens: &'a [JavaToken],

    /// The index of the next token.
    next: usize,
}

impl<'a> JavaParser<'a> {
    //! Constants

    /// The binary operators with their precedences.
    const BINARY: &'static [(&'static str, usize)] = &[
        ("||", 3),
        ("&&", 4),
        ("|", 5),
        ("^", 6),
        ("&", 7),
        ("==", 8),
        ("!=", 8),
        ("<", 9),
        (">", 9),
        ("<=", 9),
        (">=", 9),
        ("<<", 10),
        (">>", 10),
        (">>>", 10),
        ("+", 11),
        ("-", 11),
        ("*", 12),
        ("/", 12),
        ("%", 12),
    ];

    /// The precedence of `instanceof`.
    const INSTANCE_OF: usize = 9;

    /// The assignment operators.
    const ASSIGN: &'static [&'static str] = &[
        "=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>=", ">>>=",
    ];

    /// The primitive types.
    const PRIMITIVES: &'static [&'static str] = &[
        "boolean", "byte", "char", "short", "int", "long", "float", "double",
    ];
}

impl<'a> JavaParser<'a> {
    //! Parsing

    /// Parses the `tokens` as one expression.
    pub(crate) fn parse(tokens: &'a [JavaToken]) -> Option<JavaExpr> {
        let mut parser: Self = Self { tokens, next: 0 };
        let expr: JavaExpr = parser.expr()?;
        (parser.next == tokens.len()).then_some(expr)
    }

    /// Gets the precedence of the binary `op`.
    pub(crate) fn precedence(op: &str) -> usize {
        Self::BINARY
            .iter()
            .find(|(binary, _)| *binary == op)
            .map(|(_, precedence)| *precedence)
            .unwrap_or(Self::INSTANCE_OF)
    }

    /// Checks if the `op` is an assignment operator.
    pub(crate) fn is_assign(op: &str) -> bool {
        Self::ASSIGN.contains(&op)
    }

    /// Parses an expression, with any assignment.
    fn expr(&mut self) -> Option<JavaExpr> {
        let target: JavaExpr = self.conditional()?;
        match self.peek() {
            Some(token) if token.kind == TokenKind::Op && Self::is_assign(&token.text) => {
                let op: String = self.take()?.text.clone();
                let value: JavaExpr = self.expr()?;
                Some(JavaExpr::Assign(Box::new(target), op, Box::new(value)))
            }
            _ => Some(target),
        }
    }

    /// Parses a `?:` expression or anything inside one.
    fn conditional(&mut self) -> Option<JavaExpr> {
        let condition: JavaExpr = self.binary(0)?;
        if !self.eat("?") {
            return Some(condition);
        }
        let then: JavaExpr = self.conditional()?;
        if !self.eat(":") {
            return None;
        }
        let other: JavaExpr = self.conditional()?;
        Some(JavaExpr::Conditional(
            Box::new(condition),
            Box::new(then),
            Box::new(other),
        ))
    }

    /// Parses the binary operators with at least the `min` precedence.
    fn binary(&mut self, min: usize) -> Option<JavaExpr> {
        let mut left: JavaExpr = self.unary()?;
        loop {
            let Some(token) = self.peek() else {
                return Some(left);
            };
            if token.is("instanceof") && Self::INSTANCE_OF >= min {
                self.take();
                let mut pattern: String = self.take()?.text.clone();
                if let Some(binding) = self.peek().filter(|t: &&JavaToken| t.is_word()) {
                    pattern.push(' ');
                    pattern.push_str(binding.text.as_str());
                    self.take();
                }
                left = JavaExpr::InstanceOf(Box::new(left), pattern);
                continue;
            }
            let precedence: Option<usize> = (token.kind == TokenKind::Op)
                .then(|| Self::BINARY.iter().find(|(op, _)| *op == token.text))
                .flatten()
                .map(|(_, precedence)| *precedence);
            match precedence {
                Some(precedence) if precedence >= min => {
                    let op: String = self.take()?.text.clone();
                    let right: JavaExpr = self.binary(precedence + 1)?;
                    left = JavaExpr::Binary(Box::new(left), op, Box::new(right));
                }
                _ => return Some(left),
            }
        }
    }

    /// Parses a prefix operator, a cast or anything inside one.
    fn unary(&mut self) -> Option<JavaExpr> {
        let token: &JavaToken = self.peek()?;
        if token.kind == TokenKind::Op && ["!", "-", "+", "~", "++", "--"].contains(&&*token.text) {
            let op: String = self.take()?.text.clone();
            return Some(JavaExpr::Prefix(op, Box::new(self.unary()?)));
        }
        if let Some(cast) = self.cast_type() {
            self.next += 3;
            return Some(JavaExpr::Cast(cast, Box::new(self.unary()?)));
        }
        let primary: JavaExpr = self.primary()?;
        self.postfix(primary)
    }

    /// Gets the type of the cast at the next token, if there is one.
    fn cast_type(&self) -> Option<String> {
        let open: &JavaToken = self.tokens.get(self.next)?;
        let t: &JavaToken = self.tokens.get(self.next + 1)?;
        let close: &JavaToken = self.tokens.get(self.next + 2)?;
        let after: &JavaToken = self.tokens.get(self.next + 3)?;
        if !open.is("(") || !t.is_word() || !close.is(")") {
            return None;
        }
        let is_primitive: bool = Self::PRIMITIVES.contains(&t.text.as_str());
        let is_type: bool = is_primitive || t.text.starts_with(|c: char| c.is_ascii_uppercase());
        let is_operand: bool = after.kind != TokenKind::Op
            || after.is("(")
            || after.is("!")
            || after.is("~")
            || (is_primitive && (after.is("-") || after.is("+")));
        (is_type && is_operand).then(|| t.text.clone())
    }

    /// Parses the selections, the calls and the postfix operators after the `base`.
    fn postfix(&mut self, mut base: JavaExpr) -> Option<JavaExpr> {
        loop {
            if self.eat(".") {
                let name: String = self.name()?;
                base = if self.peek_is("(") {
                    JavaExpr::Call(Some(Box::new(base)), name, self.args()?)
                } else {
                    JavaExpr::Select(Box::new(base), name)
                };
            } else if self.eat("[") {
                let index: JavaExpr = self.expr()?;
                self.expect("]")?;
                base = JavaExpr::Index(Box::new(base), Box::new(index));
            } else if self.eat("::") {
                base = JavaExpr::Reference(Box::new(base), self.take()?.text.clone());
            } else if self.peek_is("++") || self.peek_is("--") {
                base = JavaExpr::Postfix(Box::new(base), self.take()?.text.clone());
            } else {
                return Some(base);
            }
        }
    }

    /// Parses the name of a member, with its type arguments. (ex: `<T>of`)
    fn name(&mut self) -> Option<String> {
        if self.peek_is("<") {
            let mut name: String = String::default();
            while !self.peek_is(">") {
                name.push_str(self.take()?.text.as_str());
            }
            self.take();
            let word: &JavaToken = self.take().filter(|t: &&JavaToken| t.is_word())?;
            return Some(format!("<{name}>{}", word.text));
        }
        self.take()
            .filter(|t: &&JavaToken| t.is_word())
            .map(|t: &JavaToken| t.text.clone())
    }

    /// Parses a primary expression.
    fn primary(&mut self) -> Option<JavaExpr> {
        let token: &JavaToken = self.peek()?;
        if token.is("(") {
            if let Some(lambda) = self.lambda() {
                return Some(lambda);
            }
            self.take();
            let inner: JavaExpr = self.expr()?;
            self.expect(")")?;
            return Some(JavaExpr::Paren(Box::new(inner)));
        }
        if token.is("{") {
            return Some(JavaExpr::ArrayInit(self.list("{", "}")?));
        }
        if token.is("new") {
            return self.new_expr();
        }
        if token.is("switch") || token.kind == TokenKind::Op {
            return None;
        }
        let name: String = self.take()?.text.clone();
        if self.peek_is("->") {
            self.next -= 1;
            return self.lambda();
        }
        if self.peek_is("(") {
            return Some(JavaExpr::Call(None, name, self.args()?));
        }
        Some(JavaExpr::Name(name))
    }

    /// Parses a lambda at the next token, if there is one.
    fn lambda(&mut self) -> Option<JavaExpr> {
        let start: usize = self.next;
        let params: String = if self.peek_is("(") {
            let mut depth: usize = 0;
            let mut params: Vec<String> = Vec::default();
            loop {
                let token: &JavaToken = self.take()?;
                depth = match token.text.as_str() {
                    "(" => depth + 1,
                    ")" => depth - 1,
                    _ => depth,
                };
                params.push(token.text.clone());
                if depth == 0 {
                    break;
                }
            }
            params.join("").replace(',', ", ")
        } else {
            self.take()?.text.clone()
        };
        if !self.eat("->") || self.peek_is("{") {
            self.next = start;
            return None;
        }
        let body: JavaExpr = self.expr()?;
        Some(JavaExpr::Lambda(params, Box::new(body)))
    }

    /// Parses a `new` expression.
    fn new_expr(&mut self) -> Option<JavaExpr> {
        self.take();
        let t: String = self
            .take()
            .filter(|t: &&JavaToken| t.is_word())?
            .text
            .clone();
        if self.peek_is("(") {
            let args: Vec<JavaExpr> = self.args()?;
            return (!self.peek_is("{")).then_some(JavaExpr::NewClass(t, args));
        }
        let mut dims: Vec<JavaExpr> = Vec::default();
        while self.eat("[") {
            dims.push(self.expr()?);
            self.expect("]")?;
        }
        let init: Option<Vec<JavaExpr>> = if self.peek_is("{") {
            Some(self.list("{", "}")?)
        } else {
            None
        };
        Some(JavaExpr::NewArray(t, dims, init))
    }

    /// Parses the arguments of a call.
    fn args(&mut self) -> Option<Vec<JavaExpr>> {
        self.list("(", ")")
    }

    /// Parses the expressions between the `open` and the `close` tokens, between commas.
    fn list(&mut self, open: &str, close: &str) -> Option<Vec<JavaExpr>> {
        self.expect(open)?;
        let mut list: Vec<JavaExpr> = Vec::default();
        if self.eat(close) {
            return Some(list);
        }
        loop {
            list.push(self.expr()?);
            if self.eat(close) {
                return Some(list);
            }
            self.expect(",")?;
        }
    }
}

impl<'a> JavaParser<'a> {
    //! Tokens

    /// Gets the next token.
    fn peek(&self) -> Option<&'a JavaToken> {
        self.tokens.get(self.next)
    }

    /// Checks if the next token is the word or the operator with the `text`.
    fn peek_is(&self, text: &str) -> bool {
        self.peek().is_some_and(|token: &JavaToken| token.is(text))
    }

    /// Takes the next token.
    fn take(&mut self) -> Option<&'a JavaToken> {
        let token: &JavaToken = self.tokens.get(self.next)?;
        self.next += 1;
        Some(token)
    }

    /// Takes the next token if it is the word or the operator with the `text`.
    fn eat(&mut self, text: &str) -> bool {
        let is_next: bool = self.peek_is(text);
        if is_next {
            self.next += 1;
        }
        is_next
    }

    /// Takes the next token, which must be the word or the operator with the `text`.
    fn expect(&mut self, text: &str) -> Option<()> {
        self.eat(text).then_some(())
    }
}
