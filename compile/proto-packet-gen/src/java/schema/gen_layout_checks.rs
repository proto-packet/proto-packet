use crate::java::{JavaFile, JavaGenerator};
use proto_packet_tree::{ModPath, QualifiedName, TypeDec, TypeTag, WithTypeName};

impl JavaGenerator {
    //! Layout Checks
    //!
    //! # Note
    //! - The code of a dependency is in another jar, which can be of another version of its schema.
    //! - The code of a struct has the sizes of the types it holds in the offsets of its fields.
    //! - So a class with the offsets doesn't load when a type isn't stored the way it was before.

    /// Generates the check of each type of a dependency that the layout of the `type_dec` depends on.
    ///
    /// # Note
    /// - Only a struct has a layout, so any other type has no checks.
    /// - A buf or a mut checks its bytes with the ref of the struct, so it has no checks of its own.
    pub(crate) fn gen_layout_checks(
        &self,
        file: &JavaFile,
        mod_path: &ModPath,
        type_dec: &TypeDec,
    ) -> Vec<String> {
        let name: QualifiedName =
            QualifiedName::from_parts(mod_path.to_ref(), type_dec.type_name());
        file.context()
            .struct_dependencies()
            .types(&name)
            .map(|name: &QualifiedName| self.gen_layout_check(file, name))
            .collect()
    }

    /// Generates the statement that checks the type of a dependency with the `name`.
    fn gen_layout_check(&self, file: &JavaFile, name: &QualifiedName) -> String {
        let type_tag: TypeTag = TypeTag::Named(name.clone());
        let codec: String = file.rt("codec.Codec");
        let size: String = match file.context().layout().fixed_size(name.to_ref()) {
            Some(size) => size.to_string(),
            None => format!("{codec}.VARIABLE"),
        };
        let absence: &str = if file.context().layout().is_enum(&type_tag) {
            "ZERO_TAG"
        } else if file.context().layout().is_variant(&type_tag) {
            "EMPTY"
        } else {
            "PRESENCE_BYTE"
        };
        format!(
            "{}.check({}, {}, {size}, {codec}.Absence.{absence})",
            file.rt("codec.Dependencies"),
            self.string_literal(name.value()),
            self.codec(file, &type_tag),
        )
    }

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
