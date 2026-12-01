use crate::rust::RustGenerator;

impl RustGenerator {
    //! Constants

    /// The name of the case for a tag number an enum or a variant has no case for.
    pub(crate) const UNRECOGNIZED: &str = "Unrecognized";

    /// The name of the private module with what an unrecognized case holds.
    pub(crate) const UNRECOGNIZED_MOD: &str = "unrecognized";
}

impl RustGenerator {
    //! Unrecognized Cases

    /// Generates the private module with the `lines` of what an unrecognized case holds.
    ///
    /// # Note
    /// - The module is private, so only the file of the type can create the case.
    pub(crate) fn gen_unrecognized_mod(&self, lines: &[String]) -> String {
        format!(
            "mod {} {{\n{}\n}}",
            Self::UNRECOGNIZED_MOD,
            lines.join("\n")
        )
    }
}
