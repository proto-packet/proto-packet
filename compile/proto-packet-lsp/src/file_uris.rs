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
    let path: &str = strip_windows_leading_slash(path.as_ref());
    Some(PathBuf::from(path))
}

/// Gets a normalized lookup key for the `uri`.
pub(crate) fn uri_key(uri: &Uri) -> String {
    match uri_path(uri) {
        Some(path) => format!("file:{}", normalize_key_path(path.as_path())),
        None => uri.as_str().to_string(),
    }
}

/// Gets a synthetic path for a non-file `uri`.
pub(crate) fn synthetic_path(uri: &Uri) -> PathBuf {
    PathBuf::from(format!("<{}>", uri.as_str()))
}

/// Gets the `file` URI of the file at the absolute `path`.
///
/// # Note
/// - A path that isn't UTF-8 has no URI.
pub(crate) fn path_uri(path: &Path) -> Option<Uri> {
    path_str_uri(path.to_str()?, cfg!(windows))
}

/// Converts an absolute path string into a `file` URI.
fn path_str_uri(path: &str, is_windows: bool) -> Option<Uri> {
    let normalized: Cow<'_, str> = if is_windows || is_windows_drive(path) {
        Cow::Owned(path.replace('\\', "/"))
    } else {
        Cow::Borrowed(path)
    };
    let is_drive: bool = is_windows_drive(normalized.as_ref());
    if !is_drive && !normalized.starts_with('/') {
        return None;
    }
    let mut uri: String = String::from("file://");
    if is_drive {
        uri.push('/');
    }
    for (index, byte) in normalized.bytes().enumerate() {
        let is_drive_colon: bool = is_drive && index == 1 && byte == b':';
        if is_drive_colon || byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
            uri.push(byte as char);
        } else {
            write!(uri, "%{byte:02X}").ok()?;
        }
    }
    Uri::from_str(uri.as_str()).ok()
}

/// Strips the leading `/` before a Windows drive prefix.
fn strip_windows_leading_slash(path: &str) -> &str {
    let bytes: &[u8] = path.as_bytes();
    if bytes.len() >= 3
        && bytes[0] == b'/'
        && bytes[1].is_ascii_alphabetic()
        && bytes[2] == b':'
        && (bytes.len() == 3 || bytes[3] == b'/' || bytes[3] == b'\\')
    {
        &path[1..]
    } else {
        path
    }
}

/// Checks if the `path` starts with a Windows drive prefix.
fn is_windows_drive(path: &str) -> bool {
    let bytes: &[u8] = path.as_bytes();
    bytes.len() >= 2
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes.len() == 2 || bytes[2] == b'/' || bytes[2] == b'\\')
}

/// Normalizes a file path for URI map keys.
fn normalize_key_path(path: &Path) -> String {
    let text: String = path.to_string_lossy().into_owned();
    if is_windows_drive(text.as_str()) {
        let mut normalized: String = text.replace('\\', "/");
        if let Some(first) = normalized.as_bytes().first().copied() {
            let lower: u8 = first.to_ascii_lowercase();
            // SAFETY: ASCII lowercase keeps the first byte valid UTF-8.
            unsafe {
                normalized.as_bytes_mut()[0] = lower;
            }
        }
        normalized
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_uri_round_trip() {
        let uri: Uri = path_str_uri("C:\\Users\\Alice\\my schemas\\a.pps", true).expect("a URI");
        assert_eq!(uri.as_str(), "file:///C:/Users/Alice/my%20schemas/a.pps");
        let path: PathBuf = uri_path(&uri).expect("a path");
        assert_eq!(path, PathBuf::from("C:/Users/Alice/my schemas/a.pps"));

        let encoded: Uri =
            Uri::from_str("file:///c%3A/Users/Alice/my%20schemas/a.pps").expect("the URI is valid");
        assert_eq!(uri_key(&uri), uri_key(&encoded));
    }

    #[test]
    fn unix_uri_normalization() {
        let plain: Uri = Uri::from_str("file:///tmp/a%20b/test.pps").expect("the URI is valid");
        let alt: Uri = Uri::from_str("file:///tmp/a%20b/test%2Epps").expect("the URI is valid");
        assert_eq!(uri_key(&plain), uri_key(&alt));
        assert!(path_str_uri("relative/a.pps", false).is_none());
    }
}
