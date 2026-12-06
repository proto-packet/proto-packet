//! Checks any text as a schema file that is formatted.

#![no_main]

use libfuzzer_sys::fuzz_target;
use proto_packet_parse::{SchemaFileTree, SchemaFormatter};
use proto_packet_tree::SchemaFile;
use proto_packet_validate::{SchemaFileValidator, ValidateError};

/// The mods of the config names of a schema file.
const CONFIG_MODS: [&str; 1] = ["rust"];

/// Gets the schema file of the `source`, or the codes of the errors of one that isn't valid.
///
/// # Note
/// - A schema file has the comments above its types & their members, but no positions.
/// - `None` is a `source` that can't be parsed.
fn schema(source: &str) -> Option<Result<SchemaFile, Vec<&'static str>>> {
    let tree: SchemaFileTree = SchemaFileTree::parse_source(source).ok()?;
    let schema: Result<SchemaFile, Vec<ValidateError>> =
        SchemaFileValidator::new(source, &CONFIG_MODS).validate(&tree);
    Some(schema.map_err(|errors: Vec<ValidateError>| {
        errors
            .iter()
            .map(|error: &ValidateError| error.reason().code())
            .collect()
    }))
}

/// Trims the whitespace at the end of each line of the `source`.
///
/// # Note
/// - The formatter trims the end of a comment like this.
/// - A schema file keeps the whitespace at the end of a comment that isn't ASCII.
fn trim_lines(source: &str) -> String {
    let lines: Vec<&str> = source.lines().map(str::trim_end).collect();
    lines.join("\n")
}

/// Checks the `source` as a schema file that is formatted.
///
/// # Note
/// - A file that can't be parsed isn't formatted.
/// - A formatted file formats to itself.
/// - A formatted file is the same schema as the file, or isn't valid in the same way.
/// - The formatter checks that it keeps the tokens, with a debug assertion.
fn check_source(source: &str) {
    let Ok(formatted) = SchemaFormatter.format(source) else {
        return;
    };
    assert_eq!(
        SchemaFormatter.format(&formatted).as_deref(),
        Ok(formatted.as_str()),
        "{source:?}"
    );
    assert!(schema(&formatted).is_some(), "{source:?}");
    assert_eq!(
        schema(&formatted),
        schema(&trim_lines(source)),
        "{source:?}"
    );
}

fuzz_target!(|bytes: &[u8]| {
    if let Ok(source) = std::str::from_utf8(bytes) {
        check_source(source);
    }
});
