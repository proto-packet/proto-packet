use crate::cpp::FormFunction;
use code_gen::cpp::CommentType;
use code_gen::{Block, CodeBuffer, EmptyLine, Statement, WithStatements};

/// The class of a form, with public members and then private members. (ex: the ref of a struct)
///
/// # Note
/// - A function it declares is defined out of the class, in the public header of the type.
#[must_use]
pub(crate) struct FormClass {
    comments: Vec<String>,
    is_deprecated: bool,
    name: String,
    public: Block,
    private: Block,
    definitions: Vec<Block>,
}

impl FormClass {
    //! Construction

    /// Creates a new [FormClass] with the `name`.
    pub(crate) fn new<S>(name: S) -> Self
    where
        S: Into<String>,
    {
        Self {
            comments: Vec::default(),
            is_deprecated: false,
            name: name.into(),
            public: Block::default(),
            private: Block::default(),
            definitions: Vec::default(),
        }
    }
}

impl FormClass {
    //! Builder

    /// Adds the doc `comment` line. Returns the class itself.
    pub(crate) fn with_comment<S>(mut self, comment: S) -> Self
    where
        S: Into<String>,
    {
        self.comments.push(comment.into());
        self
    }

    /// Sets if the class `is_deprecated`. Returns the class itself.
    pub(crate) fn with_deprecated(mut self, is_deprecated: bool) -> Self {
        self.is_deprecated = is_deprecated;
        self
    }

    /// Adds the public `member`, after an empty line if it isn't the first.
    pub(crate) fn add_public(&mut self, member: Block) {
        Self::add(&mut self.public, member);
    }

    /// Adds the public `function`, which is defined out of the class.
    pub(crate) fn add_function(&mut self, function: FormFunction) {
        self.add_public(function.declaration());
        self.definitions
            .push(function.definition(self.name.as_str()));
    }

    /// Adds the private `member`, after an empty line if it isn't the first.
    pub(crate) fn add_private(&mut self, member: Block) {
        Self::add(&mut self.private, member);
    }

    /// Adds the `member` to the `members`, after an empty line if it isn't the first.
    fn add(members: &mut Block, member: Block) {
        if !members.statements().is_empty() {
            members.add_statement(EmptyLine::default());
        }
        members.add_statement(member);
    }

    /// Takes the definitions of the functions, out of the class.
    pub(crate) fn take_definitions(&mut self) -> Vec<Block> {
        std::mem::take(&mut self.definitions)
    }
}

impl Statement for FormClass {
    fn write(&self, b: &mut CodeBuffer, level: usize) {
        for comment in &self.comments {
            CommentType::LineDoc.write_line(b, level, comment.as_str());
        }
        let deprecated: &str = if self.is_deprecated {
            "[[deprecated]] "
        } else {
            ""
        };
        b.line(
            level,
            format!("class {deprecated}{} {{", self.name).as_str(),
        );
        b.line(level, "public:");
        self.public.write(b, level + 1);
        if !self.private.statements().is_empty() {
            EmptyLine::default().write(b, level);
            b.line(level, "private:");
            self.private.write(b, level + 1);
        }
        b.line(level, "};");
    }
}
