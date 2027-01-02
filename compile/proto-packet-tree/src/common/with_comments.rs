/// An element with comment lines.
pub trait WithComments {
    /// Gets the comment lines.
    fn comments(&self) -> &[String];

    /// Adds the `comment` line.
    fn add_comment<S>(&mut self, comment: S)
    where
        Self: Sized,
        S: Into<String>;
}

/// Implements [WithComments] for a type with a `comments: Vec<String>` field.
macro_rules! impl_with_comments {
    ($type:ty) => {
        impl $crate::WithComments for $type {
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
    };
}
pub(crate) use impl_with_comments;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Message, type_name};

    #[test]
    fn works_as_a_trait_object() {
        let mut message: Message = Message::new(type_name("Note"));
        message.add_comment("A note.");
        let element: &dyn WithComments = &message;
        assert_eq!(element.comments(), ["A note."]);
    }
}
