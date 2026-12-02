use lsp_types::Uri;
use std::borrow::Cow;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::str::FromStr;

/// Gets the path of the file at the `uri`.
///
/// # Note
/// - Only a `file` URI has a path.
pub(crate) fn uri_path(uri: &Uri) -> Option<PathBuf> {
    if !uri
        .scheme()
        .is_some_and(|scheme| scheme.as_str().eq_ignore_ascii_case("file"))
    {
        return None;
    }
    let path: Cow<'_, str> = uri.path().as_estr().decode().into_string().ok()?;
    Some(PathBuf::from(path.as_ref()))
}

/// Gets the `file` URI of the file at the absolute `path`.
///
/// # Note
/// - A path that isn't UTF-8 has no URI.
pub(crate) fn path_uri(path: &Path) -> Option<Uri> {
    let path: &str = path.to_str()?;
    let mut uri: String = String::from("file://");
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
            uri.push(byte as char);
        } else {
            write!(uri, "%{byte:02X}").ok()?;
        }
    }
    Uri::from_str(uri.as_str()).ok()
}
