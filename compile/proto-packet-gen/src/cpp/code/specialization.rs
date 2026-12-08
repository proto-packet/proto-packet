use code_gen::cpp::CommentType;
use code_gen::{Block, CodeBuffer, Statement, WithStatements};

/// An explicit specialization of a class template. (ex: `template <> struct Type<Point> {...};`)
#[must_use]
pub(crate) struct Specialization {
    comments: Vec<String>,
    name: String,
    base: Option<String>,
    body: Block,
}

impl Specialization {
    //! Construction

    /// Creates a new [Specialization] with the `name`, which has the template arguments.
    pub(crate) fn new<S>(name: S) -> Self
    where
        S: Into<String>,
    {
        Self {
            comments: Vec::default(),
            name: name.into(),
            base: None,
            body: Block::default(),
        }
    }
}

impl Specialization {
    //! Builder

    /// Adds the doc `comment` line. Returns the specialization itself.
    pub(crate) fn with_comment<S>(mut self, comment: S) -> Self
    where
        S: Into<String>,
    {
        self.comments.push(comment.into());
        self
    }

    /// Sets the `base` class. Returns the specialization itself.
    pub(crate) fn with_base<S>(mut self, base: S) -> Self
    where
        S: Into<String>,
    {
        self.base = Some(base.into());
        self
    }

    /// Sets the `body`. Returns the specialization itself.
    pub(crate) fn with_body(mut self, body: Block) -> Self {
        self.body = body;
        self
    }
}

impl Statement for Specialization {
    fn write(&self, b: &mut CodeBuffer, level: usize) {
        for comment in &self.comments {
            CommentType::LineDoc.write_line(b, level, comment.as_str());
        }
        b.line(level, "template <>");
        b.indent(level);
        b.write("struct ");
        b.write(self.name.as_str());
        if let Some(base) = &self.base {
            b.write(" : ");
            b.write(base.as_str());
        }
        b.write(" {");
        b.end_line();
        self.body.write_statements(b, level + 1);
        b.line(level, "};");
    }
}
