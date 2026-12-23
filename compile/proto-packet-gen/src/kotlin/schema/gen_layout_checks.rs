use crate::kotlin::KotlinGenerator;

impl KotlinGenerator {
    //! Layout Checks
    //!
    //! # Note
    //! - The code of a dependency is in another jar, which can be of another version of its schema.
    //! - The code of a struct has the sizes of the types it holds in the offsets of its fields.
    //! - So a class with the offsets doesn't load when a type isn't stored the way it was before.

    /// Adds the `checks` to the `code` of a class, in an `init` block of its companion object.
    ///
    /// # Note
    /// - The `init` block runs when the class is loaded, before any static call or constructor.
    pub(crate) fn add_layout_checks(&self, code: String, checks: &[String]) -> String {
        if checks.is_empty() {
            return code;
        }
        let mut lines: Vec<String> = Vec::default();
        let mut added: bool = false;
        for line in code.lines() {
            lines.push(line.to_string());
            if !added && line == "    companion object {" {
                lines.push(
                    "        // The dependencies must be of the same schemas as this code.".into(),
                );
                lines.push("        init {".into());
                lines.extend(
                    checks
                        .iter()
                        .map(|check: &String| format!("            {check}")),
                );
                lines.extend(["        }".into(), String::default()]);
                added = true;
            }
        }
        if !added {
            let closing: Option<String> = lines.pop();
            lines.push(String::default());
            lines.push("    companion object {".into());
            lines.push(
                "        // The dependencies must be of the same schemas as this code.".into(),
            );
            lines.push("        init {".into());
            lines.extend(
                checks
                    .iter()
                    .map(|check: &String| format!("            {check}")),
            );
            lines.push("        }".into());
            lines.push("    }".into());
            if let Some(closing) = closing {
                lines.push(closing);
            }
        }
        lines.push(String::default());
        lines.join("\n")
    }
}
