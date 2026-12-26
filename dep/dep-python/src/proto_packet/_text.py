"""The text forms of values: floats, decimals, base-64, dates, times of day and integers."""

from __future__ import annotations

import base64
import binascii
import math
import re
import struct
from typing import Final

_F16: struct.Struct = struct.Struct("<e")
_F16_U16: struct.Struct = struct.Struct("<H")
_F32: struct.Struct = struct.Struct("<f")

_F32_POWERS: tuple[float, ...] = tuple(float(10**places) for places in range(12))
"""The powers of ten whose product with an `f32` is exact in a `float`."""

_UNSIGNED: re.Pattern[str] = re.compile(r"[0-9]+")
_SIGNED: re.Pattern[str] = re.compile(r"-?[0-9]+")
_TAG: re.Pattern[str] = re.compile(r"[1-9][0-9]{0,4}")
_DIGITS: re.Pattern[str] = re.compile(r"[0-9]+")


def to_f32(value: float) -> float:
    """Rounds the `value` to the nearest `f32`.

    - Raises `OverflowError` for a finite value too large for an `f32`.
    """
    result: float = _F32.unpack(_F32.pack(value))[0]
    return result


def int_to_f32(value: int) -> float:
    """Rounds the `value` of up to 64 bits to the nearest `f32`.

    - A `float` rounds a larger value to 53 bits, so its low bits are first folded into one bit.
      Then the value is only rounded once.
    """
    if value.bit_length() > 53:
        value = (value >> 11 | (value & 0x7FF != 0)) << 11
    return to_f32(value)


def _split(text: str) -> tuple[str, int]:
    """Splits the `repr` of a positive float into its digits and the exponent of its first digit."""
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
    value = float(value)
    if value == 0.0:
        return "0.0"
    negative: bool = value < 0.0
    if 1e-4 <= (-value if negative else value) < 1e16:
        return repr(value)
    digits, exponent = _split(repr(-value if negative else value))
    return _layout(negative, digits, exponent, -5, 15)


def f32_text(value: float) -> str:
    """Gets the shortest text of the finite `f32` `value` that reads back to it as an `f32`.

    - The digits are the fewest that read back, and of those the nearest to the value.
    - At a power of two, the next decimal above can read back with fewer digits than the nearest.
    """
    if value == 0.0:
        return "0.0"
    negative: bool = value < 0.0
    value = -value if negative else value
    if 0.001 <= value < 1e7:
        return f"-{_f32_fixed(value)}" if negative else _f32_fixed(value)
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


def _f32_fixed(value: float) -> str:
    """Gets the text of the `f32` `value` from 0.001 to 10,000,000, with the fewest decimal places.

    - The decimals between the half-way points to the next `f32` values read back to the value.
    - A half-way point has too many decimal places to be the text itself.
    - The value and the half-way points times 10^11 have at most 52 bits, so they are exact.
    """
    fraction, exponent = math.frexp(value)
    half: float = 2.0 ** (exponent - 25)
    low: float = value - (half / 2 if fraction == 0.5 else half)
    high: float = value + half
    places: int = 0
    number: int = round(value)
    while not low * _F32_POWERS[places] < number < high * _F32_POWERS[places]:
        places += 1
        number = round(value * _F32_POWERS[places])
    digits: str = str(number)
    if places == 0:
        return f"{digits}.0"
    if len(digits) <= places:
        return f"0.{digits.zfill(places)}"
    return f"{digits[:-places]}.{digits[-places:]}"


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

    - It uses the exact IEEE 754 rounding interval so asymmetric powers of 2 stay minimal.
    """
    if value == 0.0:
        return "0.0"
    bits: int = _F16_U16.unpack(_F16.pack(value))[0]
    mag_bits: int = bits & 0x7FFF
    is_even: bool = (mag_bits & 1) == 0
    exp_field: int = mag_bits >> 10
    frac: int = mag_bits & 0x03FF
    if exp_field == 0:
        sig, bit_exp = frac, 1 - 15 - 10
    else:
        sig, bit_exp = frac | (1 << 10), exp_field - 15 - 10
    asymmetric: bool = exp_field > 1 and frac == 0
    if asymmetric:
        r_val, d_lo, d_hi, common_exp = sig << 2, 1, 2, bit_exp - 2
    else:
        r_val, d_lo, d_hi, common_exp = sig << 1, 1, 1, bit_exp - 1

    s: int = 1
    if common_exp >= 0:
        r_val <<= common_exp
        d_lo <<= common_exp
        d_hi <<= common_exp
    else:
        s <<= -common_exp

    k: int = 0
    hi: int = r_val + d_hi
    while hi > 10 * s or (is_even and hi == 10 * s):
        s *= 10
        k += 1
    while hi < s or (not is_even and hi == s):
        r_val *= 10
        d_lo *= 10
        d_hi *= 10
        hi = r_val + d_hi
        k -= 1

    digits: int = 0
    while True:
        digit, r_val = divmod(r_val, s)
        low_ok: bool = r_val <= d_lo if is_even else r_val < d_lo
        high_ok: bool = r_val + d_hi >= s if is_even else r_val + d_hi > s
        if not low_ok and not high_ok:
            digits = digits * 10 + digit
            r_val *= 10
            d_lo *= 10
            d_hi *= 10
            k -= 1
        elif low_ok and not high_ok:
            digits = digits * 10 + digit
            break
        elif not low_ok and high_ok:
            digits = digits * 10 + digit + 1
            break
        else:
            two_r: int = r_val * 2
            if two_r < s:
                chosen: int = digit
            elif two_r > s:
                chosen = digit + 1
            else:
                chosen = digit + (digit & 1)
            digits = digits * 10 + chosen
            break

    mag: float = digits * (10.0**k) if k >= 0 else digits / (10.0**-k)
    return f64_text(-mag if bits & 0x8000 else mag)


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

_MAX_DIGITS: Final = 11_600
"""The maximum number of exact significant digits retained before sticky truncation."""

_MAX_EXP: Final = 1_000_000
"""The largest exponent of a parsed `f128`, which any larger one is clamped to."""

_MAX_RAW_EXP: Final = 1_000_000_000_000
"""The bound on the raw parsed exponent before adding the decimal-point shift."""

_DECIMAL: re.Pattern[str] = re.compile(
    r"(-?)([0-9]+)(?:\.([0-9]+))?(?:[eE]([+-]?)([0-9]+))?"
)


def f128_parts(magnitude: int) -> tuple[int, int]:
    """Gets the integer significand and the exponent of its lowest bit of a finite `f128` magnitude."""
    exp: int = magnitude >> _F128_FRACTION_BITS
    fraction: int = magnitude & ((1 << _F128_FRACTION_BITS) - 1)
    if exp == 0:
        return fraction, _F128_MIN_BIT_EXP
    return fraction | 1 << _F128_FRACTION_BITS, exp - 1 + _F128_MIN_BIT_EXP


def f128_text(bits: int) -> str:
    """Gets the shortest decimal of the finite `f128` `bits` that reads back to them.

    - It is laid out like the text of an `f64` in JSON. (ex: `0.1` or `1.5e+300`)
    - It uses exact interval arithmetic on big integers to extract the shortest digits in one pass.
    """
    magnitude: int = bits & ~F128_SIGN
    if magnitude == 0:
        return "0.0"
    significand, bit_exp = f128_parts(magnitude)
    is_even: bool = (significand & 1) == 0
    asymmetric: bool = (
        significand == (1 << _F128_FRACTION_BITS) and bit_exp > _F128_MIN_BIT_EXP
    )
    if asymmetric:
        r_val, d_lo, d_hi, common_exp = significand << 2, 1, 2, bit_exp - 2
    else:
        r_val, d_lo, d_hi, common_exp = significand << 1, 1, 1, bit_exp - 1

    hi_num: int = r_val + d_hi
    k: int = math.floor((hi_num.bit_length() - 1 + common_exp) * math.log10(2))

    s: int = 1
    if common_exp >= 0:
        r_val <<= common_exp
        d_lo <<= common_exp
        d_hi <<= common_exp
    else:
        s <<= -common_exp
    if k >= 0:
        s *= 10**k
    else:
        p: int = 10**-k
        r_val *= p
        d_lo *= p
        d_hi *= p

    while True:
        hi: int = r_val + d_hi
        ten_s: int = 10 * s
        if hi > ten_s or (is_even and hi == ten_s):
            s = ten_s
            k += 1
        elif hi < s or (not is_even and hi == s):
            r_val *= 10
            d_lo *= 10
            d_hi *= 10
            k -= 1
        else:
            break

    out_digits: list[str] = []
    while True:
        digit, r_val = divmod(r_val, s)
        low_ok: bool = r_val <= d_lo if is_even else r_val < d_lo
        high_ok: bool = r_val + d_hi >= s if is_even else r_val + d_hi > s
        if not low_ok and not high_ok:
            out_digits.append(chr(48 + digit))
            r_val *= 10
            d_lo *= 10
            d_hi *= 10
            k -= 1
        elif low_ok and not high_ok:
            out_digits.append(chr(48 + digit))
            break
        elif not low_ok and high_ok:
            out_digits.append(chr(48 + digit + 1))
            break
        else:
            two_r: int = r_val << 1
            if two_r < s:
                chosen: int = digit
            elif two_r > s:
                chosen = digit + 1
            else:
                chosen = digit + (digit & 1)
            out_digits.append(chr(48 + chosen))
            break

    text: str = "".join(out_digits)
    stripped: str = text.rstrip("0")
    return _layout(bits >= F128_SIGN, stripped, k + len(text) - 1, -5, 15)


def _digits_to_int(digits: str) -> int:
    """Converts a long ASCII decimal string to an `int` without hitting `int_max_str_digits`."""
    value: int = 0
    chunk_size: int = 1000
    for start in range(0, len(digits), chunk_size):
        chunk: str = digits[start : start + chunk_size]
        value = value * (10 ** len(chunk)) + int(chunk)
    return value


def _f128_nearest(digits: int, digit_count: int, exponent: int) -> int:
    """Gets the bits of the `f128` magnitude nearest to `digits * 10^exponent`, with ties to even.

    - A number past the largest `f128` is infinite.
    """
    if digits == 0:
        return 0
    sci: int = exponent + digit_count - 1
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

    - The text is an optional `-`, digits, an optional `.` and digits, and an optional exponent.
    - A number past the largest `f128` is infinite, and trailing digits past full precision fold into a sticky digit.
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
    raw_exp: int = 0
    if exp_digits is not None:
        exp_stripped: str = exp_digits.lstrip("0")
        raw_exp = (
            _MAX_RAW_EXP
            if len(exp_stripped) > 13
            else min(int(exp_stripped or "0"), _MAX_RAW_EXP)
        )
        if exp_sign == "-":
            raw_exp = -raw_exp

    whole_ltrimmed: str = whole.lstrip("0")
    frac_rtrimmed: str = fraction.rstrip("0")
    if whole_ltrimmed:
        if frac_rtrimmed:
            head: str = whole_ltrimmed
            tail: str = frac_rtrimmed
            shift: int = -len(frac_rtrimmed)
        else:
            whole_trimmed: str = whole_ltrimmed.rstrip("0")
            head = whole_trimmed
            tail = ""
            shift = len(whole_ltrimmed) - len(whole_trimmed)
    elif frac_rtrimmed:
        head = frac_rtrimmed.lstrip("0")
        tail = ""
        shift = -len(frac_rtrimmed)
    else:
        return 0

    total_len: int = len(head) + len(tail)
    if total_len <= _MAX_DIGITS:
        digits_str: str = head + tail
        extra_exp: int = 0
    else:
        take_head: int = min(len(head), _MAX_DIGITS)
        take_tail: int = _MAX_DIGITS - take_head
        digits_str = head[:take_head] + tail[:take_tail] + "1"
        extra_exp = total_len - (_MAX_DIGITS + 1)

    net_exp: int = raw_exp + shift + extra_exp
    exp: int = max(-_MAX_EXP, min(_MAX_EXP, net_exp))
    magnitude: int = _f128_nearest(_digits_to_int(digits_str), len(digits_str), exp)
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

    - The text is an optional `-`, digits, and then an optional `.` and from 1 to `scale` digits.
    - Nothing is rounded, so text with more digits after the point is rejected.
    """
    if scale < 0 or precision < 1:
        return None
    match: re.Match[str] | None = _FIXED.fullmatch(text)
    if match is None:
        return None
    sign, whole, fraction = match.groups()
    fraction = fraction or ""
    if len(fraction) > scale:
        return None
    pad: int = scale - len(fraction)
    whole_trimmed: str = whole.lstrip("0")
    if whole_trimmed:
        digits: str = whole_trimmed + fraction + ("0" * pad)
    else:
        frac_trimmed: str = fraction.lstrip("0")
        digits = frac_trimmed + ("0" * pad) if frac_trimmed else ""
    if len(digits) > precision:
        return None
    scaled: int = int(digits) if digits else 0
    return -scaled if sign else scaled


_BIG_INT: re.Pattern[str] = re.compile(r"-?[0-9]+")

MAX_BIG_INT_DIGITS: Final = 4_300
"""The most digits of a `bigint` in JSON, which is Python's own limit for the text of an `int`."""


def big_int_from_text(text: str) -> int | None:
    """Gets the integer of the decimal `text`: an optional `-` and digits.

    - It has at most `MAX_BIG_INT_DIGITS` digits after its leading zeros.
    """
    if _BIG_INT.fullmatch(text) is None:
        return None
    negative: bool = text.startswith("-")
    digits: str = text[1:] if negative else text
    significant: str = digits.lstrip("0")
    if not significant:
        return 0
    if len(significant) > MAX_BIG_INT_DIGITS:
        return None
    try:
        value: int = int(significant)
    except ValueError:
        return None
    return -value if negative else value


def base64_text(data: bytes) -> str:
    """Gets the base-64 text of the `data`, with its `=` padding."""
    return base64.b64encode(data).decode("ascii")


def base64_decoded_len(text: str) -> int | None:
    """Gets the decoded byte length of padded base-64 text, or `None` if its length is invalid."""
    if len(text) % 4 != 0:
        return None
    if not text:
        return 0
    padding: int = 2 if text.endswith("==") else (1 if text.endswith("=") else 0)
    return len(text) // 4 * 3 - padding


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
    """Gets the integer of the decimal `text`, which has no spaces and no `_`."""
    if (_SIGNED if signed else _UNSIGNED).fullmatch(text) is None:
        return None
    negative: bool = text.startswith("-")
    digits: str = text[1:] if negative else text
    significant: str = digits.lstrip("0")
    if not significant:
        return 0
    try:
        value: int = int(significant)
    except ValueError:
        return None
    return -value if negative else value


def tag_from_text(text: str) -> int | None:
    """Gets the tag number of the `text`: only digits, with no leading zero, from 1 to 65,535."""
    if _TAG.fullmatch(text) is None:
        return None
    tag: int = int(text)
    return tag if tag <= 65_535 else None
