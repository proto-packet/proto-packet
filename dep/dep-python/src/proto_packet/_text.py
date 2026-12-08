"""The text forms of values: floats, base-64, dates, times of day & integers."""

from __future__ import annotations

import base64
import binascii
import re
import struct

_F32: struct.Struct = struct.Struct("<f")

_UNSIGNED: re.Pattern[str] = re.compile(r"\+?[0-9]+")
_SIGNED: re.Pattern[str] = re.compile(r"[+-]?[0-9]+")
_TAG: re.Pattern[str] = re.compile(r"[1-9][0-9]{0,4}")
_DIGITS: re.Pattern[str] = re.compile(r"[0-9]+")


def to_f32(value: float) -> float:
    """Rounds the `value` to the nearest `f32`.

    - Raises `OverflowError` for a finite value too large for an `f32`.
    """
    result: float = _F32.unpack(_F32.pack(value))[0]
    return result


def _split(text: str) -> tuple[str, int]:
    """Splits the `repr` of a positive float into its digits & the exponent of its first digit."""
    mantissa, _, exponent = text.partition("e")
    whole, _, fraction = mantissa.partition(".")
    joined: str = whole + fraction
    stripped: str = joined.lstrip("0")
    first: int = (
        (int(exponent) if exponent else 0)
        + len(whole)
        - 1
        - (len(joined) - len(stripped))
    )
    return stripped.rstrip("0"), first


def _layout(
    negative: bool, digits: str, exponent: int, fixed_low: int, fixed_high: int
) -> str:
    """Writes the `digits` with the `exponent` of the first, like Rust's `serde_json` does.

    - An exponent from `fixed_low` to `fixed_high` is written without one. (ex: `0.001` or `1.0`)
    - Any other is written as `1.5e-7` or `1e+16`.
    """
    sign: str = "-" if negative else ""
    count: int = len(digits)
    if fixed_low <= exponent <= fixed_high:
        if count - 1 <= exponent:
            return f"{sign}{digits}{'0' * (exponent - count + 1)}.0"
        if exponent >= 0:
            return f"{sign}{digits[: exponent + 1]}.{digits[exponent + 1 :]}"
        return f"{sign}0.{'0' * (-exponent - 1)}{digits}"
    mantissa: str = f"{digits[0]}.{digits[1:]}" if count > 1 else digits
    return f"{sign}{mantissa}e{'+' if exponent >= 0 else '-'}{abs(exponent)}"


def f64_text(value: float) -> str:
    """Gets the shortest text of the finite `value` that reads back to it."""
    if value == 0.0:
        return "0.0"
    negative: bool = value < 0.0
    digits, exponent = _split(repr(-value if negative else value))
    return _layout(negative, digits, exponent, -5, 15)


def f32_text(value: float) -> str:
    """Gets the shortest text of the finite `f32` `value` that reads back to it as an `f32`.

    - The digits are the fewest that read back, & of those the nearest to the value.
    - At a power of two, the next decimal above can read back with fewer digits than the nearest.
    """
    if value == 0.0:
        return "0.0"
    negative: bool = value < 0.0
    value = -value if negative else value
    low, high = 1, 9
    while low < high:
        middle: int = (low + high) // 2
        if _reads_back(f"{value:.{middle - 1}e}", value):
            high = middle
        else:
            low = middle + 1
    digits, exponent = _split(f"{value:.{low - 1}e}")
    if low > 1:
        shorter, shorter_exponent = _split(f"{value:.{low - 2}e}")
        above: str = str(int(shorter.ljust(low - 1, "0")) + 1)
        above_exponent: int = shorter_exponent + len(above) - (low - 1)
        above = above.rstrip("0")
        if _reads_back(f"{above}e{above_exponent - len(above) + 1}", value):
            digits, exponent = above, above_exponent
    return _layout(negative, digits, exponent, -6, 12)


def _reads_back(text: str, value: float) -> bool:
    """Checks if the decimal `text` reads back as the `f32` `value`."""
    try:
        return to_f32(float(text)) == value
    except OverflowError:
        return False


def base64_text(data: bytes) -> str:
    """Gets the base-64 text of the `data`, with its `=` padding."""
    return base64.b64encode(data).decode("ascii")


def base64_from_text(text: str) -> bytes | None:
    """Gets the bytes of the base-64 `text`, or `None` if it isn't in its one form."""
    try:
        data: bytes = binascii.a2b_base64(text, strict_mode=True)
    except (binascii.Error, ValueError):
        return None
    return data if base64_text(data) == text else None


def date_to_text(days: int) -> str:
    """Gets the ISO 8601 calendar date of the `days` since 1970-01-01. (ex: `2026-11-22`)"""
    year, month, day = _civil_from_days(days)
    if 0 <= year <= 9999:
        return f"{year:04}-{month:02}-{day:02}"
    return f"{'-' if year < 0 else '+'}{abs(year):04}-{month:02}-{day:02}"


def date_from_text(text: str) -> int | None:
    """Gets the days since 1970-01-01 of the ISO 8601 calendar date `text`, in its one form."""
    sign: int | None = None
    rest: str = text
    if text[:1] in ("-", "+"):
        sign = -1 if text[0] == "-" else 1
        rest = text[1:]
    parts: list[str] = rest.split("-")
    if len(parts) != 3:
        return None
    year_text, month_text, day_text = parts
    if len(month_text) != 2 or len(day_text) != 2:
        return None
    if not all(_DIGITS.fullmatch(part) for part in parts):
        return None
    if len(year_text) < 4 or len(year_text) > 7:
        return None
    if len(year_text) > 4 and year_text.startswith("0"):
        return None
    year: int = (sign or 1) * int(year_text)
    if (sign is not None) == (0 <= year <= 9999):
        return None
    month, day = int(month_text), int(day_text)
    if not 1 <= month <= 12 or not 1 <= day <= _days_in_month(year, month):
        return None
    days: int = _days_from_civil(year, month, day)
    return days if -(2**31) <= days < 2**31 else None


def _days_in_month(year: int, month: int) -> int:
    if month == 2:
        return 29 if year % 4 == 0 and (year % 100 != 0 or year % 400 == 0) else 28
    return 30 if month in (4, 6, 9, 11) else 31


def _days_from_civil(year: int, month: int, day: int) -> int:
    """Gets the days since 1970-01-01 of the date, by Howard Hinnant's `days_from_civil`."""
    year = year - 1 if month <= 2 else year
    era: int = year // 400
    year_of_era: int = year - era * 400
    day_of_year: int = (
        (153 * (month - 3 if month > 2 else month + 9) + 2) // 5 + day - 1
    )
    day_of_era: int = (
        year_of_era * 365 + year_of_era // 4 - year_of_era // 100 + day_of_year
    )
    return era * 146_097 + day_of_era - 719_468


def _civil_from_days(days: int) -> tuple[int, int, int]:
    """Gets the date of the days since 1970-01-01, by Howard Hinnant's `civil_from_days`."""
    days += 719_468
    era: int = days // 146_097
    day_of_era: int = days - era * 146_097
    year_of_era: int = (
        day_of_era - day_of_era // 1460 + day_of_era // 36_524 - day_of_era // 146_096
    ) // 365
    day_of_year: int = day_of_era - (
        365 * year_of_era + year_of_era // 4 - year_of_era // 100
    )
    shifted_month: int = (5 * day_of_year + 2) // 153
    day: int = day_of_year - (153 * shifted_month + 2) // 5 + 1
    month: int = shifted_month + 3 if shifted_month < 10 else shifted_month - 9
    return year_of_era + era * 400 + (1 if month <= 2 else 0), month, day


def time_of_day_from_text(text: str) -> int | None:
    """Gets the nanoseconds of the ISO 8601 time of day `text`, with a fraction of 1 to 9 digits."""
    time, dot, fraction = text.partition(".")
    parts: list[str] = time.split(":")
    if len(parts) != 3 or not all(
        len(part) == 2 and _DIGITS.fullmatch(part) for part in parts
    ):
        return None
    if dot and not (1 <= len(fraction) <= 9 and _DIGITS.fullmatch(fraction)):
        return None
    hour, minute, second = (int(part) for part in parts)
    if hour > 23 or minute > 59 or second > 59:
        return None
    nanosecond: int = int(fraction.ljust(9, "0")) if dot else 0
    return ((hour * 60 + minute) * 60 + second) * 1_000_000_000 + nanosecond


def int_from_text(text: str, signed: bool) -> int | None:
    """Gets the integer of the decimal `text`, which has no spaces & no `_`."""
    if (_SIGNED if signed else _UNSIGNED).fullmatch(text) is None:
        return None
    return int(text)


def tag_from_text(text: str) -> int | None:
    """Gets the tag number of the `text`: only digits, with no leading zero, from 1 to 65,535."""
    if _TAG.fullmatch(text) is None:
        return None
    tag: int = int(text)
    return tag if tag <= 65_535 else None
