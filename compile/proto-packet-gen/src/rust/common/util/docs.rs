use crate::rust::RustGenerator;
use code_gen::rust::WithComments;

impl RustGenerator {
    //! Docs

    /// Adds the `schema` declaration of a type to the doc comment of the `item`.
    ///
    /// # Note
    /// - A tab is written as spaces, since clippy lints a tab in a doc comment.
    pub(crate) fn add_schema_docs<I>(&self, item: &mut I, schema: &str)
    where
        I: WithComments,
    {
        item.add_comment(" ```pps");
        for line in schema.lines() {
            if line.is_empty() {
                item.add_comment("");
            } else {
                item.add_comment(format!(" {}", line.replace('\t', "    ")));
            }
        }
        item.add_comment(" ```");
    }
}
