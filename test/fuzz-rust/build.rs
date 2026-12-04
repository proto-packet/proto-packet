//! Writes the `check_types` function, which checks bytes as an encoding of each generated type.
//!
//! # Note
//! - The generated types have no trait in common, so they are listed from their files.

use std::ffi::OsStr;
use std::io::{Error, Result};
use std::path::{Path, PathBuf};

/// The folder of the generated code.
const SOURCE: &str = "../test-rust/src";

/// The mod path of the generated code.
const MOD_PATH: &str = "proto_packet_test";

fn main() -> Result<()> {
    println!("cargo:rerun-if-changed={SOURCE}");

    let mut checks: Vec<String> = Vec::default();
    add_checks(Path::new(SOURCE), MOD_PATH, &mut checks)?;
    checks.sort();

    let out_dir: PathBuf = std::env::var_os("OUT_DIR")
        .map(PathBuf::from)
        .ok_or_else(|| Error::other("OUT_DIR isn't set"))?;
    let source: String = format!("fn check_types(bytes: &[u8]) {{\n{}}}\n", checks.concat());
    std::fs::write(out_dir.join("types.rs"), source)
}

/// Adds the check of each type in the `folder` of the module with the `mod_path` to the `checks`.
///
/// # Note
/// - A type is in a folder of its own, which isn't in its mod path.
fn add_checks(folder: &Path, mod_path: &str, checks: &mut Vec<String>) -> Result<()> {
    for entry in std::fs::read_dir(folder)? {
        let path: PathBuf = entry?.path();
        let name: &str = path.file_name().and_then(OsStr::to_str).unwrap_or_default();
        let ref_file: PathBuf = path.join(format!("{name}_ref.rs"));
        if ref_file.is_file() {
            let name: String = format!("{mod_path}::{}", type_name(ref_file.as_path())?);
            checks.push(format!(
                "    check_type!(bytes, {name}, {name}Ref, {name}View);\n"
            ));
        } else if path.is_dir() {
            add_checks(
                path.as_path(),
                format!("{mod_path}::{name}").as_str(),
                checks,
            )?;
        }
    }
    Ok(())
}

/// Gets the name of the type with the `ref_file`.
fn type_name(ref_file: &Path) -> Result<String> {
    let source: String = std::fs::read_to_string(ref_file)?;
    source
        .lines()
        .find_map(|line: &str| line.strip_prefix("pub struct ")?.split_once("Ref<"))
        .map(|(name, _): (&str, &str)| name.to_string())
        .ok_or_else(|| Error::other(format!("no ref type: {}", ref_file.display())))
}
