use code_gen::java::{CommentType, Signature, WithAnnotations, WithComments};
use code_gen::{CodeBuffer, Expression, Statement};

/// The declaration of the function of a call, in the interface of a service.
///
/// # Note
/// - It can have annotations, which a code-gen signature dec can't have. (ex: `@Deprecated`)
pub(crate) struct CallDec {
    comments: Vec<String>,
    annotations: Vec<String>,
    signature: Signature,
}

impl From<Signature> for CallDec {
    fn from(signature: Signature) -> Self {
        Self {
            comments: Vec::default(),
            annotations: Vec::default(),
            signature,
        }
    }
}

impl WithComments for CallDec {
    fn comments(&self) -> &[String] {
        self.comments.as_slice()
    }

    fn add_comment<S>(&mut self, comment: S)
    where
        S: Into<String>,
    {
        self.comments.push(comment.into());
    }
}

impl WithAnnotations for CallDec {
    fn annotations(&self) -> &[String] {
        self.annotations.as_slice()
    }

    fn add_annotation<S>(&mut self, annotation: S)
    where
        S: Into<String>,
    {
        self.annotations.push(annotation.into());
    }
}

impl Statement for CallDec {
    fn write(&self, b: &mut CodeBuffer, level: usize) {
        self.write_comments(CommentType::Doc, b, level);
        self.write_annotations(b, level);
        b.indent(level);
        self.signature.write(b);
        b.push(';');
        b.end_line();
    }
}

/// The public interface of a service, with the declaration of the function of each call.
///
/// # Note
/// - A code-gen interface can't have the declarations, since they can have annotations.
pub(crate) struct ServiceInterface {
    comments: Vec<String>,
    annotations: Vec<String>,
    name: String,
    calls: Vec<CallDec>,
}

impl<S: Into<String>> From<S> for ServiceInterface {
    fn from(name: S) -> Self {
        Self {
            comments: Vec::default(),
            annotations: Vec::default(),
            name: name.into(),
            calls: Vec::default(),
        }
    }
}

impl ServiceInterface {
    //! Calls

    /// Adds the declaration of the function of a call.
    pub(crate) fn add_call(&mut self, call: CallDec) {
        self.calls.push(call);
    }
}

impl WithComments for ServiceInterface {
    fn comments(&self) -> &[String] {
        self.comments.as_slice()
    }

    fn add_comment<S>(&mut self, comment: S)
    where
        S: Into<String>,
    {
        self.comments.push(comment.into());
    }
}

impl WithAnnotations for ServiceInterface {
    fn annotations(&self) -> &[String] {
        self.annotations.as_slice()
    }

    fn add_annotation<S>(&mut self, annotation: S)
    where
        S: Into<String>,
    {
        self.annotations.push(annotation.into());
    }
}

impl Statement for ServiceInterface {
    fn write(&self, b: &mut CodeBuffer, level: usize) {
        self.write_comments(CommentType::Doc, b, level);
        self.write_annotations(b, level);
        b.indent(level);
        b.write("public interface ");
        b.write(self.name.as_str());
        if self.calls.is_empty() {
            b.write(" {}");
            b.end_line();
            return;
        }
        b.write(" {");
        b.end_line();
        for (index, call) in self.calls.iter().enumerate() {
            if index != 0 {
                b.end_line();
            }
            call.write(b, level + 1);
        }
        b.line(level, "}");
    }
}
