use alloc::format;
use alloc::string::String;
/// Gets the text of the decimal of the `magnitude` and the sign, with `scale` digits after the
/// point.
///
/// # Note
/// - There is one `0` before the point when the decimal is less than 1. (ex: `-0.05`)
/// - A decimal with a scale has exactly that many digits after the point. (ex: `12.50`)
/// - A decimal without one has no point. (ex: `12`)
pub(crate) fn fixed_text(negative: bool, magnitude: u128, scale: u32) -> String {
    let digits: String = format!("{magnitude:0>width$}", width = scale as usize + 1);
    let (integer, fraction): (&str, &str) = digits.split_at(digits.len() - scale as usize);
    let sign: &str = if negative { "-" } else { "" };
    if fraction.is_empty() {
        format!("{sign}{integer}")
    } else {
        format!("{sign}{integer}.{fraction}")
    }
}

/// Parses the text of a decimal with at most `scale` digits after the point.
///
/// # Note
/// - The text is an optional `-`, digits, and then an optional `.` and from 1 to `scale` digits.
/// - Leading zeros of the integer part are trimmed without allocating.
/// - The result is the sign, the trimmed integer digits, and the fractional digits.
pub(crate) fn parse_fixed_text(text: &str, scale: usize) -> Option<(bool, &str, &str)> {
    let (negative, rest): (bool, &str) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (integer, fraction): (&str, &str) = rest.split_once('.').unwrap_or((rest, ""));
    let is_digits = |part: &str| part.bytes().all(|byte: u8| byte.is_ascii_digit());
    let has_point: bool = rest.contains('.');
    if integer.is_empty() || !is_digits(integer) || !is_digits(fraction) {
        return None;
    }
    if has_point && (fraction.is_empty() || fraction.len() > scale) {
        return None;
    }
    let integer: &str = integer.trim_start_matches('0');
    Some((negative, integer, fraction))
}
