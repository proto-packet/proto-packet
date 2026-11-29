use crate::SchemaFileValidator;
use lex::lexer::Span;
use proto_packet_tree::WithComments;

impl SchemaFileValidator<'_> {
    //! Comments

    /// Adds the `comments` to the `element`.
    pub(crate) fn add_comments<E>(&self, element: &mut E, comments: &[Span])
    where
        E: WithComments,
    {
        for comment in comments {
            element.add_comment(comment.text(self.source()));
        }
    }
}
