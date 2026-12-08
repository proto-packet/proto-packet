/// The suffix of an escaped name, which keeps it from a name it would conflict with. (ex: `type_`)
pub(crate) const ESCAPE: &str = "_";

/// Gets the `name`, with the [ESCAPE] suffix if it `is_reserved`.
pub(crate) fn escape(name: &str, is_reserved: bool) -> String {
    if is_reserved {
        format!("{name}{ESCAPE}")
    } else {
        name.to_string()
    }
}

/// Checks if the `name` is a line of the `list`. (ex: a list of keywords from a text file)
pub(crate) fn is_listed(list: &str, name: &str) -> bool {
    list.lines().any(|line: &str| line == name)
}
