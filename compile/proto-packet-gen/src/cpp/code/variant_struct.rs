use code_gen::cpp::{Class, CommentType, Field};
use code_gen::{CodeBuffer, Statement};

/// The struct of a variant, with a struct for each case and the member with the case.
#[must_use]
pub(crate) struct VariantStruct {
    comments: Vec<String>,
    name: String,
    cases: Vec<Class>,
    member: Field,
}

impl VariantStruct {
    //! Construction

    /// Creates a new [VariantStruct] with the `name`, the `cases` and the `member` with the case.
    pub(crate) fn new<S>(name: S, cases: Vec<Class>, member: Field) -> Self
    where
        S: Into<String>,
    {
        Self {
            comments: Vec::default(),
            name: name.into(),
            cases,
            member,
        }
    }
}

impl VariantStruct {
    //! Builder

    /// Sets the doc `comments`. Returns the struct itself.
    pub(crate) fn with_comments(mut self, comments: Vec<String>) -> Self {
        self.comments = comments;
        self
    }
}

impl Statement for VariantStruct {
    fn write(&self, b: &mut CodeBuffer, level: usize) {
        for comment in &self.comments {
            CommentType::LineDoc.write_line(b, level, comment.as_str());
        }
        b.indent(level);
        b.write("struct ");
        b.write(self.name.as_str());
        b.write(" {");
        b.end_line();
        for case in &self.cases {
            case.write(b, level + 1);
            b.end_line();
        }
        self.member.write(b, level + 1);
        b.line(level, "};");
    }
}
