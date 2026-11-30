use crate::rust::RustGenerator;

impl RustGenerator {
    //! Constants

    /// The name of the case for a tag number an enum or a variant has no case for.
    pub(crate) const UNRECOGNIZED: &str = "Unrecognized";

    /// The name of the private module with what an unrecognized case holds.
    pub(crate) const UNRECOGNIZED_MOD: &str = "unrecognized";

    /// The path of the type of a tag number.
    pub(crate) const TAG_NUMBER: &str = "std::num::NonZeroU16";
}

impl RustGenerator {
    //! Unrecognized Cases

    /// Generates the private module with the `lines` of what an unrecognized case holds.
    ///
    /// # Note
    /// - The module is private, so only the file of the type can create the case.
    pub(crate) fn gen_unrecognized_mod(&self, lines: &[String]) -> String {
        let mut module: Vec<String> = Vec::default();
        module.push(format!("mod {} {{", Self::UNRECOGNIZED_MOD));
        module.extend(lines.iter().cloned());
        module.push("}".to_string());
        module.join("\n")
    }

    /// Gets the expression of the `tag_number` of a case.
    ///
    /// # Note
    /// - The tag number is made when the code is compiled, so it can't panic.
    pub(crate) fn tag_number_expression(&self, tag_number: u16) -> String {
        format!(
            "const {{ {}::new({tag_number}).unwrap() }}",
            Self::TAG_NUMBER
        )
    }
}
