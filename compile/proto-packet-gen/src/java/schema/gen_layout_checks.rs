use crate::java::JavaGenerator;

impl JavaGenerator {
    //! Layout Checks
    //!
    //! # Note
    //! - The code of a dependency is in another jar, which can be of another version of its schema.
    //! - The code of a struct has the sizes of the types it holds in the offsets of its fields.
    //! - So a class with the offsets doesn't load when a type isn't stored the way it was before.

    /// Adds the `checks` to the `code` of a class, in a block that runs when the class is loaded.
    ///
    /// # Note
    /// - The block is the first member of the class.
    pub(crate) fn add_layout_checks(&self, code: String, checks: &[String]) -> String {
        if checks.is_empty() {
            return code;
        }
        let mut lines: Vec<String> = Vec::default();
        for line in code.lines() {
            lines.push(line.to_string());
            if line.starts_with("public final class ") {
                lines.push(
                    "    // The dependencies must be of the same schemas as this code.".into(),
                );
                lines.push("    static {".into());
                lines.extend(
                    checks
                        .iter()
                        .map(|check: &String| format!("        {check};")),
                );
                lines.extend(["    }".into(), String::default()]);
            }
        }
        lines.push(String::default());
        lines.join("\n")
    }
}
