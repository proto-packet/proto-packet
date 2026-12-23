/// Checks if the `package` is a dotted package of JVM identifiers.
pub(crate) fn is_jvm_package(package: &str) -> bool {
    !package.is_empty()
        && package.split('.').all(|name: &str| {
            name.starts_with(|c: char| c.is_ascii_alphabetic())
                && name
                    .chars()
                    .all(|c: char| c.is_ascii_alphanumeric() || c == '_')
        })
}
