use crate::types::TimeOfDay;

/// Gets the ISO 8601 text of the `time` of day. (ex: `09:30:00` or `09:30:00.25`)
///
/// # Note
/// - The fraction of a second has no trailing zeros, and a time without one has no fraction.
#[must_use]
pub fn time_of_day_to_text(time: TimeOfDay) -> String {
    let text: String = format!(
        "{:02}:{:02}:{:02}",
        time.hour(),
        time.minute(),
        time.second()
    );
    match time.nanosecond() {
        0 => text,
        nanosecond => {
            let fraction: String = format!("{nanosecond:09}");
            format!("{text}.{}", fraction.trim_end_matches('0'))
        }
    }
}

/// Gets the time of day of the ISO 8601 `text`, with a fraction of up to 9 digits.
///
/// Returns `None` if the `text` isn't a time of day. (ex: `24:00:00`)
#[must_use]
pub fn time_of_day_from_text(text: &str) -> Option<TimeOfDay> {
    let (time, fraction): (&str, Option<&str>) = match text.split_once('.') {
        Some((time, fraction)) => (time, Some(fraction)),
        None => (text, None),
    };
    let mut parts: std::str::Split<'_, char> = time.split(':');
    let (hour, minute, second): (&str, &str, &str) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    TimeOfDay::from_parts(
        two_digits(hour)?,
        two_digits(minute)?,
        two_digits(second)?,
        nanoseconds(fraction)?,
    )
}

/// Parses the two digits of a part of a time of day.
fn two_digits(part: &str) -> Option<u8> {
    if part.len() != 2 || !part.bytes().all(|byte: u8| byte.is_ascii_digit()) {
        return None;
    }
    part.parse::<u8>().ok()
}

/// Parses the `fraction` of a second, of 1 to 9 digits, as nanoseconds.
fn nanoseconds(fraction: Option<&str>) -> Option<u32> {
    let Some(fraction) = fraction else {
        return Some(0);
    };
    if fraction.is_empty()
        || fraction.len() > 9
        || !fraction.bytes().all(|byte: u8| byte.is_ascii_digit())
    {
        return None;
    }
    let digits: u32 = fraction.parse::<u32>().ok()?;
    Some(digits * 10u32.pow(9 - fraction.len() as u32))
}
