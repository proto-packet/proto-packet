use crate::java::format::{DocBuilder, Fill, Indent, JavaExpr, JavaParser};

/// Builds the docs of Java expressions, as google-java-format does.
pub(crate) struct ExprDocs<'b> {
    /// The builder of the docs.
    b: &'b mut DocBuilder,
}

impl<'b> ExprDocs<'b> {
    //! Constants

    /// The width an item must be under for a list of items to fill its lines.
    const SHORT_ITEM: usize = 10;

    /// The width of a first name in a chain of calls that is never broken after.
    const SHORT_NAME: usize = 8;
}

impl<'b> ExprDocs<'b> {
    //! Construction

    /// Creates the docs of expressions for the builder `b`.
    pub(crate) fn new(b: &'b mut DocBuilder) -> Self {
        Self { b }
    }
}

impl ExprDocs<'_> {
    //! Expressions

    /// Adds the docs of the `expr`.
    pub(crate) fn expr(&mut self, expr: &JavaExpr) {
        match expr {
            JavaExpr::Name(name) => self.b.token(name.as_str()),
            JavaExpr::Paren(inner) => {
                self.b.token("(");
                self.expr(inner);
                self.b.token(")");
            }
            JavaExpr::Cast(t, operand) => self.cast(t, operand),
            JavaExpr::Prefix(op, operand) => {
                self.b.token(op.as_str());
                self.expr(operand);
            }
            JavaExpr::Postfix(operand, op) => {
                self.expr(operand);
                self.b.token(op.as_str());
            }
            JavaExpr::Binary(_, op, _) => self.binary(expr, JavaParser::precedence(op)),
            JavaExpr::InstanceOf(operand, pattern) => self.instance_of(operand, pattern),
            JavaExpr::Conditional(c, a, b) => self.conditional(c, a, b),
            JavaExpr::Assign(target, op, value) => self.assign(target, op, value),
            JavaExpr::Select(..) | JavaExpr::Call(..) => self.dot(expr),
            JavaExpr::Index(array, index) => {
                self.expr(array);
                self.b.token("[");
                self.expr(index);
                self.b.token("]");
            }
            JavaExpr::Reference(target, name) => self.reference(target, name),
            JavaExpr::NewClass(t, args) => self.new_class(t, args),
            JavaExpr::NewArray(t, dims, init) => self.new_array(t, dims, init.as_deref()),
            JavaExpr::ArrayInit(elements) => self.array_init(elements),
            JavaExpr::Lambda(params, body) => self.lambda(params, body),
        }
    }

    /// Adds the docs of a cast of the `operand` to the type `t`.
    fn cast(&mut self, t: &str, operand: &JavaExpr) {
        self.b.open_fixed(DocBuilder::CONTINUED);
        self.b.token(format!("({t})"));
        self.b.unified(" ");
        self.expr(operand);
        self.b.close();
    }

    /// Adds the docs of the binary `expr`, with the operators of the `precedence` on one level.
    fn binary(&mut self, expr: &JavaExpr, precedence: usize) {
        let mut operands: Vec<&JavaExpr> = Vec::default();
        let mut ops: Vec<&str> = Vec::default();
        Self::infix(expr, precedence, &mut operands, &mut ops);
        let fill: Fill = Self::fill(&operands);
        self.b.open_fixed(DocBuilder::CONTINUED);
        self.expr(operands[0]);
        for (op, operand) in ops.iter().zip(&operands[1..]) {
            self.b.brk(fill, " ", Indent::Fixed(0));
            self.b.token(*op);
            self.b.space();
            self.expr(operand);
        }
        self.b.close();
    }

    /// Collects the `operands` and the `ops` of the binary operators of the `precedence`.
    fn infix<'e>(
        expr: &'e JavaExpr,
        precedence: usize,
        operands: &mut Vec<&'e JavaExpr>,
        ops: &mut Vec<&'e str>,
    ) {
        match expr {
            JavaExpr::Binary(a, op, b) if JavaParser::precedence(op) == precedence => {
                Self::infix(a, precedence, operands, ops);
                ops.push(op.as_str());
                Self::infix(b, precedence, operands, ops);
            }
            _ => operands.push(expr),
        }
    }

    /// Adds the docs of an `instanceof` test of the `operand`.
    fn instance_of(&mut self, operand: &JavaExpr, pattern: &str) {
        self.b.open_fixed(DocBuilder::CONTINUED);
        self.expr(operand);
        self.b.unified(" ");
        self.b.open_fixed(0);
        self.b.token("instanceof");
        self.b.unified(" ");
        self.b.token(pattern);
        self.b.close();
        self.b.close();
    }

    /// Adds the docs of the `?:` expression.
    fn conditional(&mut self, condition: &JavaExpr, then: &JavaExpr, other: &JavaExpr) {
        self.b.open_fixed(DocBuilder::CONTINUED);
        self.expr(condition);
        self.b.unified(" ");
        self.b.token("?");
        self.b.space();
        self.expr(then);
        self.b.unified(" ");
        self.b.token(":");
        self.b.space();
        self.expr(other);
        self.b.close();
    }

    /// Adds the docs of an assignment.
    pub(crate) fn assign(&mut self, target: &JavaExpr, op: &str, value: &JavaExpr) {
        self.b.open_fixed(DocBuilder::CONTINUED);
        self.expr(target);
        self.b.space();
        self.b.token(op);
        self.b.unified(" ");
        self.expr(value);
        self.b.close();
    }

    /// Adds the docs of a method reference.
    fn reference(&mut self, target: &JavaExpr, name: &str) {
        self.b.open_fixed(DocBuilder::CONTINUED);
        self.expr(target);
        self.b.unified("");
        self.b.token("::");
        self.b.token(name);
        self.b.close();
    }

    /// Adds the docs of a new object of the class `t`.
    fn new_class(&mut self, t: &str, args: &[JavaExpr]) {
        self.b.open_fixed(DocBuilder::CONTINUED);
        self.b.token("new");
        self.b.space();
        self.b.token(t);
        self.args(args, Indent::Fixed(0));
        self.b.close();
    }

    /// Adds the docs of a new array.
    fn new_array(&mut self, t: &str, dims: &[JavaExpr], init: Option<&[JavaExpr]>) {
        self.b.open_fixed(DocBuilder::CONTINUED);
        self.b.token("new");
        self.b.space();
        self.b.token(t);
        for dim in dims {
            self.b.token("[");
            self.expr(dim);
            self.b.token("]");
        }
        self.b.close();
        if let Some(init) = init {
            self.b.space();
            self.array_init(init);
        }
    }

    /// Adds the docs of the elements of an array.
    pub(crate) fn array_init(&mut self, elements: &[JavaExpr]) {
        if elements.is_empty() {
            self.b.token("{}");
            return;
        }
        let refs: Vec<&JavaExpr> = elements.iter().collect();
        let fill: Fill = Self::fill(&refs);
        self.b.open_fixed(DocBuilder::BLOCK);
        self.b.token("{");
        self.b.unified("");
        self.b.open_fixed(0);
        for (i, element) in elements.iter().enumerate() {
            if i > 0 {
                self.b.token(",");
                self.b.brk(fill, " ", Indent::Fixed(0));
            }
            self.expr(element);
        }
        self.b.close();
        self.b
            .brk(Fill::Unified, "", Indent::Back(DocBuilder::BLOCK));
        self.b.close();
        self.b.token("}");
    }

    /// Adds the docs of a lambda.
    fn lambda(&mut self, params: &str, body: &JavaExpr) {
        let indent: usize = if params.starts_with('(') {
            DocBuilder::CONTINUED
        } else {
            0
        };
        self.b.open_fixed(indent);
        self.b.token(params);
        self.b.close();
        self.b.space();
        self.b.token("->");
        self.b.open_fixed(DocBuilder::CONTINUED);
        self.b.unified(" ");
        self.expr(body);
        self.b.close();
    }

    /// Adds the docs of the `args` of a call, with the `indent`.
    pub(crate) fn args(&mut self, args: &[JavaExpr], indent: Indent) {
        self.b.open(indent);
        self.b.token("(");
        if !args.is_empty() {
            self.b.unified("");
            let refs: Vec<&JavaExpr> = args.iter().collect();
            let fill: Fill = Self::fill(&refs);
            self.b.open_fixed(0);
            for (i, arg) in args.iter().enumerate() {
                if i > 0 {
                    self.b.token(",");
                    self.b.brk(fill, " ", Indent::Fixed(0));
                }
                self.expr(arg);
            }
            self.b.close();
        }
        self.b.token(")");
        self.b.close();
    }

    /// Gets the fill of the breaks between the `items`, which fill their lines when all are short.
    fn fill(items: &[&JavaExpr]) -> Fill {
        if items
            .iter()
            .all(|item: &&JavaExpr| item.width() < Self::SHORT_ITEM)
        {
            Fill::Independent
        } else {
            Fill::Unified
        }
    }
}

impl ExprDocs<'_> {
    //! Chains

    /// Adds the docs of a chain of selections and calls.
    fn dot(&mut self, expr: &JavaExpr) {
        let (base, items): (Option<&JavaExpr>, Vec<&JavaExpr>) = Self::chain(expr);
        let mut need_dot: bool = false;
        if let Some(base) = base {
            self.b.open_fixed(DocBuilder::CONTINUED);
            self.expr(base);
            self.b.unified("");
            need_dot = true;
        }
        let mut prefixes: Vec<usize> = Vec::default();
        if let Some(prefix) = Self::type_prefix(&items) {
            prefixes.push(prefix);
        }
        let calls: Vec<usize> = items
            .iter()
            .enumerate()
            .filter(|(_, item)| matches!(item, JavaExpr::Call(..)))
            .map(|(i, _)| i)
            .collect();
        let count: usize = calls
            .iter()
            .filter(|i: &&usize| **i > 0 || base.is_some())
            .count();
        if count == 1
            && let Some(first) = calls.first().filter(|first: &&usize| **first > 0)
        {
            prefixes.push(*first);
        }
        if prefixes.is_empty()
            && base.is_none()
            && matches!(items[0], JavaExpr::Name(name) if name == "this" || name == "super")
        {
            prefixes.push(1);
        }
        prefixes.sort_unstable();
        prefixes.dedup();
        if prefixes.is_empty() {
            self.regular_dot(&items, need_dot);
        } else {
            self.prefix_dot(&items, need_dot, &prefixes);
        }
        if base.is_some() {
            self.b.close();
        }
    }

    /// Gets the base and the items of the chain of the `expr`.
    ///
    /// # Note
    /// - The base is the expression the chain starts with, when it isn't a name.
    fn chain(expr: &JavaExpr) -> (Option<&JavaExpr>, Vec<&JavaExpr>) {
        let mut items: Vec<&JavaExpr> = Vec::default();
        let mut node: &JavaExpr = expr;
        let base: Option<&JavaExpr> = loop {
            match node {
                JavaExpr::Select(target, _) | JavaExpr::Call(Some(target), _, _) => {
                    items.push(node);
                    node = target;
                }
                JavaExpr::Call(None, _, _) => {
                    items.push(node);
                    break None;
                }
                _ if node.is_identifier() => {
                    items.push(node);
                    break None;
                }
                _ => break Some(node),
            }
        };
        items.reverse();
        (base, items)
    }

    /// Gets the index of the last item of the chain's prefix that names a type, if it has one.
    ///
    /// # Note
    /// - The prefix ends with the type or with the first member of the type. (ex: `Point.CODEC`)
    fn type_prefix(items: &[&JavaExpr]) -> Option<usize> {
        let mut state: TypeState = TypeState::Start;
        let mut prefix: Option<usize> = None;
        for (i, item) in items.iter().enumerate() {
            let (name, is_call): (&str, bool) = match item {
                JavaExpr::Name(name) => (name.as_str(), false),
                JavaExpr::Select(_, name) => (name.as_str(), false),
                JavaExpr::Call(_, name, _) => (name.as_str(), true),
                _ => break,
            };
            state = state.next(NameCase::of(name));
            if state == TypeState::Reject {
                break;
            }
            if matches!(state, TypeState::Type | TypeState::Member) {
                prefix = Some(i);
            }
            if is_call {
                break;
            }
        }
        prefix
    }

    /// Adds the docs of a chain with no prefix.
    fn regular_dot(&mut self, items: &[&JavaExpr], need_dot: bool) {
        let is_trailing: bool = items.len() > 1;
        let had_base: bool = need_dot;
        let mut need_dot: bool = need_dot;
        if !had_base {
            self.b.open_fixed(DocBuilder::CONTINUED);
        }
        let mut length: usize = if had_base { Self::SHORT_NAME } else { 0 };
        for item in items {
            if need_dot {
                if length > Self::SHORT_NAME {
                    self.b.unified("");
                }
                self.b.token(".");
                length += 1;
            }
            self.item_name(item);
            let indent: usize = if is_trailing || need_dot {
                DocBuilder::CONTINUED
            } else {
                0
            };
            self.item_args(item, Indent::Fixed(indent));
            length += item.width();
            need_dot = true;
        }
        if !had_base {
            self.b.close();
        }
    }

    /// Adds the docs of a chain with the `prefixes`, the indexes of the ends of its prefixes.
    fn prefix_dot(&mut self, items: &[&JavaExpr], need_dot: bool, prefixes: &[usize]) {
        let is_trailing: bool = prefixes
            .last()
            .is_some_and(|last: &usize| *last + 1 < items.len());
        self.b.open_fixed(DocBuilder::CONTINUED);
        for _ in prefixes {
            self.b.open_fixed(0);
        }
        let name_tag: usize = self.b.tag();
        let mut need_dot: bool = need_dot;
        let mut unconsumed: std::collections::VecDeque<usize> = prefixes.iter().copied().collect();
        for (i, item) in items.iter().enumerate() {
            if need_dot {
                let fill: Fill = match unconsumed.front() {
                    Some(prefix) if i <= *prefix => Fill::Independent,
                    _ => Fill::Unified,
                };
                self.b.tagged_brk(fill, "", name_tag);
                self.b.token(".");
            }
            self.item_name(item);
            if unconsumed.front() == Some(&i) {
                self.b.close();
                unconsumed.pop_front();
            }
            let not_taken: usize = if is_trailing {
                DocBuilder::CONTINUED
            } else {
                0
            };
            self.item_args(item, Indent::If(name_tag, DocBuilder::CONTINUED, not_taken));
            need_dot = true;
        }
        self.b.close();
    }

    /// Adds the name of the `item` of a chain.
    fn item_name(&mut self, item: &JavaExpr) {
        match item {
            JavaExpr::Name(name) | JavaExpr::Select(_, name) | JavaExpr::Call(_, name, _) => {
                self.b.token(name.as_str());
            }
            _ => self.expr(item),
        }
    }

    /// Adds the arguments of the `item` of a chain, if it is a call, with the `indent`.
    fn item_args(&mut self, item: &JavaExpr, indent: Indent) {
        if let JavaExpr::Call(_, _, args) = item {
            self.args(args, indent);
        }
    }
}

/// The case of a name, as google-java-format reads it.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
enum NameCase {
    /// All upper case. (ex: `CODEC`)
    Upper,

    /// Upper camel case. (ex: `Point`)
    UpperCamel,

    /// Lower camel case. (ex: `tagNumber`)
    LowerCamel,

    /// All lower case. (ex: `value`)
    Lower,
}

impl NameCase {
    //! Construction

    /// Gets the case of the `name`.
    fn of(name: &str) -> Self {
        let letters: Vec<char> = name.chars().filter(|c: &char| c.is_alphabetic()).collect();
        let has_upper: bool = letters.iter().any(|c: &char| c.is_uppercase());
        let has_lower: bool = letters.iter().any(|c: &char| c.is_lowercase());
        if letters.first().is_some_and(|c: &char| c.is_uppercase()) {
            if has_lower || name.chars().count() == 1 {
                Self::UpperCamel
            } else {
                Self::Upper
            }
        } else if has_upper {
            Self::LowerCamel
        } else {
            Self::Lower
        }
    }
}

/// The state of reading the names of a chain as a type, as google-java-format does.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
enum TypeState {
    /// The start, or a package name.
    Start,

    /// A type.
    Type,

    /// The first member of a type.
    Member,

    /// A name that could be a type or a constant.
    Ambiguous,

    /// Not a type.
    Reject,
}

impl TypeState {
    //! Reading

    /// Gets the state after the name with the `case`.
    fn next(self, case: NameCase) -> Self {
        match (self, case) {
            (Self::Start, NameCase::Upper) => Self::Ambiguous,
            (Self::Start, NameCase::LowerCamel) => Self::Reject,
            (Self::Start, NameCase::Lower) => Self::Start,
            (Self::Start, NameCase::UpperCamel) => Self::Type,
            (Self::Type, NameCase::UpperCamel) => Self::Type,
            (Self::Type, _) => Self::Member,
            (Self::Ambiguous, NameCase::Upper) => Self::Ambiguous,
            (Self::Ambiguous, NameCase::UpperCamel) => Self::Type,
            (Self::Member | Self::Reject | Self::Ambiguous, _) => Self::Reject,
        }
    }
}
