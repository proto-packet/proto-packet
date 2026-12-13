/// Gets the text of the decimal of the `magnitude` & the sign, with `scale` digits after the point.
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
/// - The text is an optional `-`, digits, & then an optional `.` & from 1 to `scale` digits.
/// - The result is the sign, the digits without the point, & the number after the point.
pub(crate) fn parse_fixed_text(text: &str, scale: usize) -> Option<(bool, String, usize)> {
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
    Some((negative, format!("{integer}{fraction}"), fraction.len()))
}
