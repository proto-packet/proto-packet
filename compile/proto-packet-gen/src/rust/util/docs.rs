use crate::rust::RustGenerator;
use code_gen::rust::WithComments;

impl RustGenerator {
    //! Docs

    /// Adds the `schema` declaration of a type to the doc comment of the `result`.
    ///
    /// # Note
    /// - A tab is written as spaces, since clippy lints a tab in a doc comment.
    pub(crate) fn add_schema_docs<R>(&self, result: &mut R, schema: &str)
    where
        R: WithComments,
    {
        result.add_comment(" ```pps");
        for line in schema.lines() {
            if line.is_empty() {
                result.add_comment("");
            } else {
                result.add_comment(format!(" {}", line.replace('\t', "    ")));
            }
        }
        result.add_comment(" ```");
    }
}
