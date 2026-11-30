/// Gets the ISO 8601 calendar date of the `days` since 1970-01-01. (ex: `2026-11-22`)
///
/// # Note
/// - A year before 0 or after 9999 has a sign & at least 4 digits. (ex: `-0001-01-01` or
///   `+10000-01-01`)
/// - The calendar is the proleptic Gregorian calendar.
#[must_use]
pub fn date_to_text(days: i32) -> String {
    let (year, month, day): (i64, u32, u32) = civil_from_days(i64::from(days));
    if (0..=9999).contains(&year) {
        format!("{year:04}-{month:02}-{day:02}")
    } else if year < 0 {
        format!("-{:04}-{month:02}-{day:02}", -year)
    } else {
        format!("+{year:04}-{month:02}-{day:02}")
    }
}

/// Gets the days since 1970-01-01 of the ISO 8601 calendar date `text`.
///
/// Returns `None` when the `text` isn't a day of the calendar or is out of the range of a
/// `date`.
#[must_use]
pub fn date_from_text(text: &str) -> Option<i32> {
    let (sign, rest): (i64, &str) = match text.as_bytes().first()? {
        b'-' => (-1, &text[1..]),
        b'+' => (1, &text[1..]),
        _ => (1, text),
    };
    let mut parts = rest.split('-');
    let (year, month, day): (&str, &str, &str) = (parts.next()?, parts.next()?, parts.next()?);
    let is_digits = |part: &str| !part.is_empty() && part.bytes().all(|c: u8| c.is_ascii_digit());
    if parts.next().is_some()
        || !is_digits(year)
        || year.len() < 4
        || month.len() != 2
        || day.len() != 2
        || !is_digits(month)
        || !is_digits(day)
    {
        return None;
    }
    let year: i64 = sign * year.parse::<i64>().ok()?;
    let is_signed: bool = text.starts_with(['-', '+']);
    if is_signed == (0..=9999).contains(&year) {
        return None;
    }
    let (month, day): (u32, u32) = (month.parse().ok()?, day.parse().ok()?);
    if !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
        return None;
    }
    i32::try_from(days_from_civil(year, month, day)).ok()
}

/// Gets the number of days in the `month` of the `year`.
const fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Gets the days since 1970-01-01 of the `year`, the `month` & the `day`.
///
/// # Note
/// - This is the algorithm of Howard Hinnant's `days_from_civil`.
const fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year: i64 = if month <= 2 { year - 1 } else { year };
    let era: i64 = year.div_euclid(400);
    let year_of_era: i64 = year - era * 400;
    let month: i64 = month as i64;
    let day_of_year: i64 =
        (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day as i64 - 1;
    let day_of_era: i64 = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// Gets the year, the month & the day of the `days` since 1970-01-01.
///
/// # Note
/// - This is the algorithm of Howard Hinnant's `civil_from_days`.
const fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let days: i64 = days + 719_468;
    let era: i64 = days.div_euclid(146_097);
    let day_of_era: i64 = days - era * 146_097;
    let year_of_era: i64 =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year: i64 = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month: i64 = (5 * day_of_year + 2) / 153;
    let day: u32 = (day_of_year - (153 * shifted_month + 2) / 5 + 1) as u32;
    let month: u32 = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    } as u32;
    let year: i64 = year_of_era + era * 400 + if month <= 2 { 1 } else { 0 };
    (year, month, day)
}
