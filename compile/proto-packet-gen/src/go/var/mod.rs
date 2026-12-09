pub(crate) use build::Form;
pub(crate) use decode::Dec;
pub(crate) use slot::*;

mod slot;

mod build;
mod compare;
mod decode;
mod encode;
mod json_read;
mod json_write;
mod member;
mod validate;
mod view;

/// Gets the `expression` without the parentheses around all of it, which `gofmt` drops in places.
/// (ex: `(*x)` in a range clause)
pub(crate) fn unparen(expression: &str) -> &str {
    let Some(inner) = expression
        .strip_prefix('(')
        .and_then(|e| e.strip_suffix(')'))
    else {
        return expression;
    };
    let mut depth: usize = 0;
    for c in inner.chars() {
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => return expression,
            ')' => depth -= 1,
            _ => {}
        }
    }
    inner
}

/// Gets the receiver of a method call on the value at the `place`.
///
/// # Note
/// - The receiver of the value of a pointer is the pointer itself. (ex: `x` for `(*x)`)
pub(crate) fn receiver(place: &str) -> &str {
    match unparen(place).strip_prefix('*') {
        Some(pointer) if place.starts_with("(*") => pointer,
        _ => place,
    }
}
