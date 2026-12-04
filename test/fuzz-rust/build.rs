//! Writes the checks that the fuzz targets run over each generated type.
//!
//! # Note
//! - The generated types have no trait in common, so they are listed from their files.
//! - `types.rs` has the `check_types` function, which calls the `check_type` macro of a target.
//! - `setters.rs` has the `check_setters` function, which calls its `check_setters` macro.

use std::ffi::OsStr;
use std::io::{Error, Result};
use std::path::{Path, PathBuf};

/// The folder of the generated code.
const SOURCE: &str = "../test-rust/src";

/// The mod path of the generated code.
const MOD_PATH: &str = "proto_packet_test";

fn main() -> Result<()> {
    println!("cargo:rerun-if-changed={SOURCE}");

    let mut types: Vec<String> = Vec::default();
    let mut setters: Vec<String> = Vec::default();
    add_checks(Path::new(SOURCE), MOD_PATH, &mut types, &mut setters)?;
    types.sort();
    setters.sort();

    let out_dir: PathBuf = std::env::var_os("OUT_DIR")
        .map(PathBuf::from)
        .ok_or_else(|| Error::other("OUT_DIR isn't set"))?;
    let types: String = format!("fn check_types(bytes: &[u8]) {{\n{}}}\n", types.concat());
    std::fs::write(out_dir.join("types.rs"), types)?;
    let setters: String = format!(
        "fn check_setters(first: &[u8], second: &[u8]) {{\n{}}}\n",
        setters.concat()
    );
    std::fs::write(out_dir.join("setters.rs"), setters)
}

/// Adds the checks of each type in the `folder` of the module with the `mod_path`.
///
/// # Note
/// - A type is in a folder of its own, which isn't in its mod path.
fn add_checks(
    folder: &Path,
    mod_path: &str,
    types: &mut Vec<String>,
    setters: &mut Vec<String>,
) -> Result<()> {
    for entry in std::fs::read_dir(folder)? {
        let path: PathBuf = entry?.path();
        let name: &str = path.file_name().and_then(OsStr::to_str).unwrap_or_default();
        let ref_file: PathBuf = path.join(format!("{name}_ref.rs"));
        if ref_file.is_file() {
            let name: String = format!("{mod_path}::{}", type_name(ref_file.as_path())?);
            types.push(format!(
                "    check_type!(bytes, {name}, {name}Ref, {name}View);\n"
            ));
            setters.extend(setters_check(path.as_path(), name.as_str())?);
        } else if path.is_dir() {
            let mod_path: String = format!("{mod_path}::{name}");
            add_checks(path.as_path(), mod_path.as_str(), types, setters)?;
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

/// Gets the check of the setters of the buf of the type with the `name` in the `folder`.
///
/// # Note
/// - The setters that can't fail are listed first, then the ones that can.
/// - A type without a setter to check has no check.
fn setters_check(folder: &Path, name: &str) -> Result<Option<String>> {
    let file: &str = folder
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or_default();
    let native: String = compact_source(folder.join(format!("{file}.rs")).as_path())?;
    let buf: String = compact_source(folder.join(format!("{file}_buf.rs")).as_path())?;

    let mut setters: [Vec<String>; 2] = Default::default();
    for signature in buf.split("pubfnset_").skip(1) {
        if let Some((setter, fallible)) = setter(signature, native.as_str()) {
            setters[usize::from(fallible)].push(setter);
        }
    }
    let [infallible, fallible]: [String; 2] =
        setters.map(|setters: Vec<String>| setters.join(", "));
    let types: String = format!("{name}, {name}Ref, {name}Buf");
    let check: String =
        format!("    check_setters!(first, second, {types}, [{infallible}], [{fallible}]);\n");
    Ok((!infallible.is_empty() || !fallible.is_empty()).then_some(check))
}

/// Gets the setter with the `signature` after `set_` with its getter, & if it can fail.
///
/// # Note
/// - The getter is the one of the `native` source that gets the type the setter takes.
/// - A setter of an element or an entry isn't checked, since it takes an index or a key too.
/// - A setter of a variant isn't checked, since a variant has no getter to match.
fn setter(signature: &str, native: &str) -> Option<(String, bool)> {
    let (field, rest): (&str, &str) = signature.split_once("(&mutself,value:")?;
    if !field.chars().all(|c: char| c.is_alphanumeric() || c == '_') {
        return None;
    }
    let (value_type, rest): (&str, &str) = rest.split_once(')')?;
    let getter: String = [field.to_string(), format!("r#{field}"), format!("{field}_")]
        .into_iter()
        .find(|getter: &String| native.contains(&format!("fn{getter}(&self)->{value_type}{{")))?;
    Some((format!("set_{field}({getter})"), rest.starts_with("->")))
}

/// Reads the source `file` without its whitespace & its trailing commas.
///
/// # Note
/// - A signature is the same text however it was formatted over lines.
fn compact_source(file: &Path) -> Result<String> {
    let source: String = std::fs::read_to_string(file)?;
    let source: String = source.split_whitespace().collect();
    Ok(source.replace(",)", ")").replace(",>", ">"))
}
