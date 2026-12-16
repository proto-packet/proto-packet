use std::path::{Component, Path, PathBuf};

/// Gets the `path` without its `.` and `..` parts, where it can be. (ex: `a/../b` is `b`)
///
/// # Note
/// - A `..` part at the start stays.
/// - The folders aren't read, so a symbolic link is a folder like any other.
#[must_use]
pub fn normalize_path(path: &Path) -> PathBuf {
    let mut normalized: PathBuf = PathBuf::default();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => match normalized.components().next_back() {
                Some(Component::Normal(_)) => {
                    normalized.pop();
                }
                Some(Component::RootDir | Component::Prefix(_)) => {}
                Some(Component::ParentDir | Component::CurDir) | None => normalized.push(".."),
            },
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => {
                normalized.push(component);
            }
        }
    }
    if normalized.as_os_str().is_empty() {
        normalized.push(".");
    }
    normalized
}
