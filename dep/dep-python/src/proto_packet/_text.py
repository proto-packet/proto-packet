"""The text forms of values: floats, decimals, base-64, dates, times of day & integers."""

from __future__ import annotations

import base64
import binascii
import math
import re
import struct
from typing import Final

_F16: struct.Struct = struct.Struct("<e")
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


def to_f16(value: float) -> float:
    """Rounds the `value` to the nearest `f16`, with ties to even.

    - Raises `OverflowError` for a finite value too large for an `f16`.
    """
    result: float = _F16.unpack(_F16.pack(value))[0]
    return result


def f16_text(value: float) -> str:
    """Gets the shortest text of the finite `f16` `value` that reads back to it as an `f16`.

    - It is the text of the shortest `f64` that does, so it is laid out like an `f64`.
    """
    if value == 0.0:
        return "0.0"
    for precision in range(5):
        shortest: float = float(f"{value:.{precision}e}")
        try:
            if to_f16(shortest) == value:
                return f64_text(shortest)
        except OverflowError:
            pass
    return f64_text(value)


F128_SIGN: Final = 1 << 127
"""The sign bit of an `f128`."""

F128_EXP_MASK: Final = 0x7FFF << 112
"""The bits of the exponent of an `f128`, which are the bits of its infinity."""

F128_NAN_BITS: Final = 0x7FFF_8000 << 96
"""The bits of the one NaN of an `f128`."""

_F128_FRACTION_BITS: Final = 112
_F128_MIN_BIT_EXP: Final = -16494
"""The exponent of the lowest bit of a subnormal `f128`."""

_F128_MAX_SCI_EXP: Final = 4932
"""The largest exponent of the first digit of a finite `f128`."""

_F128_MIN_SCI_EXP: Final = -4967
"""The exponent of the first digit below which an `f128` is 0."""

_MAX_DIGITS: Final = 1000
"""The most significant digits of a parsed `f128`, since its math is slow for more."""

_MAX_EXP: Final = 1_000_000
"""The largest exponent of a parsed `f128`, which any larger one is clamped to."""

_DECIMAL: re.Pattern[str] = re.compile(
    r"(-?)([0-9]+)(?:\.([0-9]+))?(?:[eE]([+-]?)([0-9]+))?"
)


def f128_parts(magnitude: int) -> tuple[int, int]:
    """Gets the integer significand & the exponent of its lowest bit of a finite `f128` magnitude."""
    exp: int = magnitude >> _F128_FRACTION_BITS
    fraction: int = magnitude & ((1 << _F128_FRACTION_BITS) - 1)
    if exp == 0:
        return fraction, _F128_MIN_BIT_EXP
    return fraction | 1 << _F128_FRACTION_BITS, exp - 1 + _F128_MIN_BIT_EXP


def f128_text(bits: int) -> str:
    """Gets the shortest decimal of the finite `f128` `bits` that reads back to them.

    - It is laid out like the text of an `f64` in JSON. (ex: `0.1` or `1.5e+300`)
    - The math is exact, with integers of any size, so it is slow but never wrong.
    """
    magnitude: int = bits & ~F128_SIGN
    if magnitude == 0:
        return "0.0"
    significand, bit_exp = f128_parts(magnitude)
    num: int = significand << bit_exp if bit_exp >= 0 else significand
    den: int = 1 if bit_exp >= 0 else 1 << -bit_exp
    sci: int = math.floor((significand.bit_length() - 1 + bit_exp) * math.log10(2))
    digits: int = 0
    exponent: int = 0
    for length in range(1, 37):
        digits, exponent, sci = _round_to_digits(num, den, length, sci)
        if _f128_nearest(digits, exponent) == magnitude:
            break
    text: str = str(digits)
    stripped: str = text.rstrip("0")
    return _layout(bits >= F128_SIGN, stripped, exponent + len(text) - 1, -5, 15)


def _round_to_digits(num: int, den: int, length: int, sci: int) -> tuple[int, int, int]:
    """Rounds `num / den` to the `length` digits, with ties to even.

    - The `sci` is a guess of the exponent of the first digit, which is fixed in place.
    - The result is the digits, the exponent of `10` they are multiplied by & the `sci`.
    """
    low: int = 10 ** (length - 1)
    high: int = 10**length
    while True:
        exp: int = sci - length + 1
        n: int = num * 10**-exp if exp < 0 else num
        d: int = den * 10**exp if exp > 0 else den
        digits, rest = divmod(n, d)
        if digits >= high:
            sci += 1
        elif digits < low:
            sci -= 1
        else:
            if 2 * rest > d or (2 * rest == d and digits & 1):
                digits += 1
            if digits == high:
                return low, exp + 1, sci + 1
            return digits, exp, sci


def _f128_nearest(digits: int, exponent: int) -> int:
    """Gets the bits of the `f128` magnitude nearest to `digits * 10^exponent`, with ties to even.

    - A number past the largest `f128` is infinite.
    """
    if digits == 0:
        return 0
    sci: int = exponent + len(str(digits)) - 1
    if sci < _F128_MIN_SCI_EXP:
        return 0
    if sci > _F128_MAX_SCI_EXP:
        return F128_EXP_MASK
    num: int = digits * 10**exponent if exponent >= 0 else digits
    den: int = 1 if exponent >= 0 else 10**-exponent
    bit_exp: int = num.bit_length() - den.bit_length() - _F128_FRACTION_BITS
    while True:
        bit_exp = max(bit_exp, _F128_MIN_BIT_EXP)
        n: int = num << -bit_exp if bit_exp < 0 else num
        d: int = den << bit_exp if bit_exp > 0 else den
        significand, rest = divmod(n, d)
        if significand >> (_F128_FRACTION_BITS + 1):
            bit_exp += 1
        elif significand >> _F128_FRACTION_BITS == 0 and bit_exp > _F128_MIN_BIT_EXP:
            bit_exp -= 1
        else:
            if 2 * rest > d or (2 * rest == d and significand & 1):
                significand += 1
            exp: int = 0
            if significand >> _F128_FRACTION_BITS:
                exp = bit_exp - _F128_MIN_BIT_EXP
            return min((exp << _F128_FRACTION_BITS) + significand, F128_EXP_MASK)


def f128_from_text(text: str) -> int | None:
    """Gets the bits of the `f128` nearest to the decimal `text`, with ties to even.

    - The text is an optional `-`, digits, an optional `.` & digits, & an optional exponent.
    - A number past the largest `f128` is infinite, & one with more than 1000 digits is rejected.
    - The text can also be `NaN`, `Infinity` or `-Infinity`.
    """
    if text == "NaN":
        return F128_NAN_BITS
    if text == "Infinity":
        return F128_EXP_MASK
    if text == "-Infinity":
        return F128_SIGN | F128_EXP_MASK
    match: re.Match[str] | None = _DECIMAL.fullmatch(text)
    if match is None:
        return None
    sign, whole, fraction, exp_sign, exp_digits = match.groups()
    fraction = fraction or ""
    joined: str = (whole + fraction).lstrip("0")
    stripped: str = joined.rstrip("0")
    if len(stripped) > _MAX_DIGITS:
        return None
    exp: int = 0
    if exp_digits is not None:
        exp_digits = exp_digits.lstrip("0")
        exp = _MAX_EXP if len(exp_digits) > 7 else min(int(exp_digits or "0"), _MAX_EXP)
        exp = -exp if exp_sign == "-" else exp
    exp += len(joined) - len(stripped) - len(fraction)
    magnitude: int = _f128_nearest(int(stripped or "0"), exp)
    return F128_SIGN | magnitude if sign and magnitude else magnitude


def fixed_text(scaled: int, scale: int) -> str:
    """Gets the text of the decimal `scaled / 10^scale`, with exactly `scale` digits after the point.

    - There is one `0` before the point when the decimal is less than 1. (ex: `-0.05`)
    - A decimal without a scale has no point. (ex: `12`)
    """
    sign: str = "-" if scaled < 0 else ""
    digits: str = str(abs(scaled)).rjust(scale + 1, "0")
    if scale == 0:
        return f"{sign}{digits}"
    return f"{sign}{digits[:-scale]}.{digits[-scale:]}"


_FIXED: re.Pattern[str] = re.compile(r"(-?)([0-9]+)(?:\.([0-9]+))?")


def fixed_from_text(text: str, precision: int, scale: int) -> int | None:
    """Gets the scaled integer of the decimal `text` of at most `precision` digits.

    - The text is an optional `-`, digits, & then an optional `.` & from 1 to `scale` digits.
    - Nothing is rounded, so text with more digits after the point is rejected.
    """
    match: re.Match[str] | None = _FIXED.fullmatch(text)
    if match is None:
        return None
    sign, whole, fraction = match.groups()
    fraction = fraction or ""
    if len(fraction) > scale:
        return None
    digits: str = (whole + fraction.ljust(scale, "0")).lstrip("0")
    if len(digits) > precision:
        return None
    scaled: int = int(digits or "0")
    return -scaled if sign else scaled


_BIG_INT: re.Pattern[str] = re.compile(r"-?[0-9]+")


def big_int_from_text(text: str) -> int | None:
    """Gets the integer of the decimal `text`: an optional `-` & digits."""
    if _BIG_INT.fullmatch(text) is None:
        return None
    try:
        return int(text)
    except ValueError:
        return None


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
