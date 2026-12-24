//! Writes the checks that the fuzz targets run over each generated type.
//!
//! # Note
//! - The generated types have no trait in common, so they are listed from their files.
//! - `types.rs` has `check_types`, which dispatches by selector to `check_type`.
//! - `setters.rs` has `check_setters`, which dispatches by selector to `check_setters`, `check_muts`
//!   and `check_removal`.

use std::ffi::OsStr;
use std::io::{Error, Result};
use std::path::{Path, PathBuf};

/// The folder of the generated code.
const SOURCE: &str = "../test-rust/src";

/// The mod path of the generated code.
const MOD_PATH: &str = "proto_packet_test";

/// The forms with functions to check, each with its macro and type suffixes.
const FORMS: [(&str, &str, &[&str]); 2] = [
    ("buf", "check_setters", &["", "Ref", "Buf"]),
    ("mut", "check_muts", &["", "Ref", "Buf", "Mut", "ViewMut"]),
];

/// The type of a map, as a getter names it.
const MAP: &str = "std::collections::BTreeMap<";

/// The type of a set, as a getter names it.
const SET: &str = "std::collections::BTreeSet<";

/// A generated type and its setter checks.
struct TypeChecks {
    name: String,
    setters: Vec<String>,
}

fn main() -> Result<()> {
    println!("cargo:rerun-if-changed={SOURCE}");

    let mut entries: Vec<TypeChecks> = Vec::default();
    add_checks(Path::new(SOURCE), MOD_PATH, &mut entries)?;
    entries.sort_by(|a: &TypeChecks, b: &TypeChecks| a.name.cmp(&b.name));

    let out_dir: PathBuf = std::env::var_os("OUT_DIR")
        .map(PathBuf::from)
        .ok_or_else(|| Error::other("OUT_DIR isn't set"))?;
    let count: usize = entries.len();

    let mut type_arms: String = String::default();
    let mut setter_arms: String = String::default();
    for (index, entry) in entries.iter().enumerate() {
        let name: &str = entry.name.as_str();
        type_arms.push_str(&format!(
            "        {index} => check_type!(bytes, {name}, {name}Ref, {name}View),\n"
        ));
        if !entry.setters.is_empty() {
            setter_arms.push_str(&format!("        {index} => {{\n"));
            for check in &entry.setters {
                setter_arms.push_str("            ");
                setter_arms.push_str(check.as_str());
                setter_arms.push('\n');
            }
            setter_arms.push_str("        }\n");
        }
    }

    let types: String = format!(
        "fn check_types(selector: usize, bytes: &[u8]) {{\n    match selector % {count} {{\n{type_arms}        _ => unreachable!(),\n    }}\n}}\n"
    );
    std::fs::write(out_dir.join("types.rs"), types)?;

    let setters: String = format!(
        "fn check_setters(selector: usize, first: &[u8], second: &[u8], index: usize) {{\n    match selector % {count} {{\n{setter_arms}        _ => {{}}\n    }}\n}}\n"
    );
    std::fs::write(out_dir.join("setters.rs"), setters)
}

/// Adds the checks of each type in the `folder` of the module with the `mod_path`.
///
/// # Note
/// - A type is in a folder of its own, which isn't in its mod path.
fn add_checks(folder: &Path, mod_path: &str, entries: &mut Vec<TypeChecks>) -> Result<()> {
    for entry in std::fs::read_dir(folder)? {
        let path: PathBuf = entry?.path();
        let name: &str = path.file_name().and_then(OsStr::to_str).unwrap_or_default();
        let ref_file: PathBuf = path.join(format!("{name}_ref.rs"));
        if ref_file.is_file() {
            let name: String = format!("{mod_path}::{}", type_name(ref_file.as_path())?);
            let setters: Vec<String> = setters_checks(path.as_path(), name.as_str())?;
            entries.push(TypeChecks { name, setters });
        } else if path.is_dir() {
            let mod_path: String = format!("{mod_path}::{name}");
            add_checks(path.as_path(), mod_path.as_str(), entries)?;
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

/// Gets the checks of the functions that change a form of the type with the `name` in the `folder`.
///
/// # Note
/// - A form without a function to check has no check.
/// - Only a message has functions that remove fields.
fn setters_checks(folder: &Path, name: &str) -> Result<Vec<String>> {
    let file: &str = folder
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or_default();
    let native: String = compact_source(folder.join(format!("{file}.rs")).as_path())?;

    let mut checks: Vec<String> = Vec::default();
    for (form, check, suffixes) in FORMS {
        let form_file: PathBuf = folder.join(format!("{file}_{form}.rs"));
        if form_file.is_file() {
            let functions: String = functions_check(form_file.as_path(), native.as_str())?;
            let types: Vec<String> = suffixes
                .iter()
                .map(|s: &&str| format!("{name}{s}"))
                .collect();
            let types: String = types.join(", ");
            let check: String =
                format!("{check}!(first, second, index, {types}, {{ {functions} }});");
            checks.extend((!functions.is_empty()).then_some(check));
        }
    }
    if native.contains("pubfnremove_field(") {
        checks.push(format!(
            "check_removal!(first, second, index, {name}, {name}Ref, {name}Buf);"
        ));
    }
    Ok(checks)
}

/// Gets the checks of the functions of the `form_file` that change the form.
fn functions_check(form_file: &Path, native: &str) -> Result<String> {
    let form: String = compact_source(form_file)?;
    let functions: Vec<String> = form
        .split("pubfn")
        .skip(1)
        .filter_map(|function: &str| function_check(function, native, form.as_str()))
        .collect();
    Ok(functions.join(" "))
}

/// Gets the check of the `function` of the `form` source, which starts at its name.
///
/// # Note
/// - A function is checked with the getter of its field or its case in the `native` source.
/// - A function without a getter of the type it takes isn't checked.
fn function_check(function: &str, native: &str, form: &str) -> Option<String> {
    let (name, rest): (&str, &str) = function.split_once('(')?;
    let name: &str = name.split('<').next()?;
    let (params, rest): (&str, &str) = rest.split_once(')')?;
    let (rest, _): (&str, &str) = rest.split_once('{')?;
    let params: &str = params.strip_prefix("&mutself")?;

    element_check(name, params, native)
        .or_else(|| entry_check(name, params, native, form))
        .or_else(|| member_check(name, params, native, form))
        .or_else(|| case_check(name, params, rest, native))
        .or_else(|| field_check(name, params, rest, native, form))
}

/// Gets the check of a setter of an element of a list or an array field.
fn element_check(name: &str, params: &str, native: &str) -> Option<String> {
    let field: &str = name.strip_prefix("set_")?.strip_suffix("_at")?;
    params.strip_prefix(",index:usize,value:")?;
    let getter: String = getter(native, "", field, |held: &str| is_held(held, "["))?;
    Some(format!("at {name}({getter});"))
}

/// Gets the check of a setter of an entry of a map field.
///
/// # Note
/// - It is checked with the function that removes the entry.
fn entry_check(name: &str, params: &str, native: &str, form: &str) -> Option<String> {
    let field: &str = name.strip_prefix("set_")?.strip_suffix("_entry")?;
    params.strip_prefix(",key:")?;
    let remove: String = format!("remove_{field}_entry");
    let getter: String = getter(native, "", field, |held: &str| is_held(held, MAP))?;
    (form.contains(&format!("pubfn{remove}(")) || form.contains(&format!("pubfn{remove}<")))
        .then(|| format!("entry {name}({remove}, {getter});"))
}

/// Gets the check of a function that adds an element to a set field.
///
/// # Note
/// - It is checked with the function that removes the element.
fn member_check(name: &str, params: &str, native: &str, form: &str) -> Option<String> {
    let field: &str = name.strip_prefix("add_")?.strip_suffix("_element")?;
    params.strip_prefix(",value:")?;
    let remove: String = format!("remove_{field}_element");
    let getter: String = getter(native, "", field, |held: &str| is_held(held, SET))?;
    (form.contains(&format!("pubfn{remove}(")) || form.contains(&format!("pubfn{remove}<")))
        .then(|| format!("member {name}({remove}, {getter});"))
}

/// Gets the check of a setter of a case of a variant.
///
/// # Note
/// - A case with a value is checked with its `as_` getter.
/// - An empty case is checked with its `is_` getter.
fn case_check(name: &str, params: &str, rest: &str, native: &str) -> Option<String> {
    let case: &str = name.strip_prefix("set_")?;
    if params.is_empty() {
        let getter: String = getter(native, "is_", case, |held: &str| held == "bool")?;
        return Some(format!("empty {name}({getter});"));
    }
    let value: String = format!("Option<{}>", value_type(params, rest)?);
    let getter: String = getter(native, "as_", case, |held: &str| held == value)?;
    Some(format!("case {name}({getter});"))
}

/// Gets the check of a setter of a field.
///
/// # Note
/// - A setter that takes what the getter gets is checked by itself.
/// - A setter of the value of an optional field is checked with the function that clears it.
fn field_check(name: &str, params: &str, rest: &str, native: &str, form: &str) -> Option<String> {
    let field: &str = name.strip_prefix("set_")?;
    let value: String = value_type(params, rest)?;
    if let Some(getter) = getter(native, "", field, |held: &str| held == value) {
        let kind: &str = if rest.starts_with("->") {
            "try_set"
        } else {
            "set"
        };
        return Some(format!("{kind} {name}({getter});"));
    }
    let clear: String = format!("clear_{field}");
    let value: String = format!("Option<{value}>");
    let getter: String = getter(native, "", field, |held: &str| held == value)?;
    form.contains(&format!("pubfn{clear}(&mutself){{"))
        .then(|| format!("optional {name}({clear}, {getter});"))
}

/// Gets the type of the value that a setter with `params` and `rest` takes.
///
/// # Note
/// - A generic setter takes a source of a native type, which is what a getter of the type gets.
fn value_type(params: &str, rest: &str) -> Option<String> {
    let value: &str = params.strip_prefix(",value:")?;
    if value != "&S" {
        return Some(value.to_string());
    }
    let (_, native): (&str, &str) = rest.split_once("Source<Native=")?;
    let native: &str = native.strip_suffix(">+?Sized")?;
    let elements: Option<&str> = native
        .strip_prefix("Vec<")
        .and_then(|n: &str| n.strip_suffix('>'));
    Some(elements.map_or_else(
        || format!("&{native}"),
        |element: &str| format!("&[{element}]"),
    ))
}

/// Gets the name of the getter of the `field` in the `native` source whose type `is_type`.
///
/// # Note
/// - The `prefix` is the one of the getter of a case.
/// - A getter named like a keyword is raw.
/// - One named like another function ends with `_`.
fn getter<F>(native: &str, prefix: &str, field: &str, is_type: F) -> Option<String>
where
    F: Fn(&str) -> bool,
{
    let names: [String; 3] = [
        format!("{prefix}{field}"),
        format!("{prefix}{field}_"),
        format!("r#{prefix}{field}"),
    ];
    names.into_iter().find(|name: &String| {
        let signature: String = format!("fn{name}(&self)->");
        let rest: Option<&str> = native.split_once(signature.as_str()).map(|(_, rest)| rest);
        rest.and_then(|rest: &str| rest.split_once('{'))
            .is_some_and(|(held, _)| is_type(held))
    })
}

/// Checks if the type a getter gets is a reference to the `held` type, or an option of one.
fn is_held(getter_type: &str, held: &str) -> bool {
    let getter_type: &str = getter_type.strip_prefix("Option<").unwrap_or(getter_type);
    getter_type
        .strip_prefix('&')
        .is_some_and(|referenced: &str| referenced.starts_with(held))
}

/// Reads the source `file` without its whitespace and trailing commas.
///
/// # Note
/// - A signature is the same text however it was formatted over lines.
fn compact_source(file: &Path) -> Result<String> {
    let source: String = std::fs::read_to_string(file)?;
    let source: String = source.split_whitespace().collect();
    Ok(source
        .replace(",)", ")")
        .replace(",>", ">")
        .replace(",{", "{"))
}
