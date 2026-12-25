"""The codecs of `f16`, `f128`, `fixed<P, S>`, the probabilities and `bigint`."""

from __future__ import annotations

import decimal
import math
import struct
from collections.abc import Sequence
from typing import Any, Final

from proto_packet._codec import (
    NAN,
    Codec,
    FloatCodec,
    check_size,
    decode_error,
    encode_error,
)
from proto_packet._errors import Reason
from proto_packet._json import describe, expect_str, fail, json_string
from proto_packet._text import (
    MAX_BIG_INT_DIGITS,
    big_int_from_text,
    f16_text,
    f64_text,
    f128_from_text,
    fixed_from_text,
    fixed_text,
    to_f16,
)
from proto_packet._values import (
    Float128,
    Probability8,
    Probability16,
    Probability32,
    _Probability,
    is_f128_bits,
)

_F16_NAN_BITS: Final = 0x7E00


def check_f16(b: bytes, s: int) -> float:
    """Checks the `f16` at `s`, which is `0.0` or a NaN, is `0.0` or the one NaN."""
    bits: int = int.from_bytes(b[s : s + 2], "little")
    if bits == 0:
        return 0.0
    if bits == _F16_NAN_BITS:
        return NAN
    decode_error(Reason.INVALID_FLOAT)


class Float16Codec(FloatCodec):
    """An `f16`, which is a `float` rounded to the nearest `f16` when it is written.

    - Its JSON is a number: the shortest decimal that reads back to the same `f16`.
    - A JSON number is read as the nearest `f16`, and one past the largest is rejected.
    """

    __slots__ = ()

    def __init__(self) -> None:
        super().__init__(False)
        self.size = 2
        self._code = "e"
        self._struct = struct.Struct("<e")
        self._check = check_f16

    def write_json(self, v: float, out: list[str]) -> None:
        if math.isfinite(v):
            out.append(f16_text(to_f16(v)))
        else:
            super().write_json(v, out)

    def read_json(self, j: Any, levels: int) -> float:
        if type(j) is float or type(j) is int:
            try:
                value: float = float(j)
                if math.isfinite(value):
                    return to_f16(value)
            except OverflowError:
                pass
            fail(f"a float too large for an `f16`: {j!r}")
        return super().read_json(j, levels)


def f128_bits(v: Float128) -> int:
    """Gets the bits of the `f128` `v`."""
    if not isinstance(v, Float128):
        encode_error(Reason.OUT_OF_RANGE, f"{v!r} isn't a `pp.Float128`")
    return v.bits


class Float128Codec(Codec[Float128]):
    """An `f128`, as a `pp.Float128`.

    - Its JSON is the text of its shortest decimal, so no precision is lost. (ex: `"0.1"`)
    - A JSON number is rejected, since it would be read as an `f64`.
    """

    __slots__ = ()

    def __init__(self) -> None:
        super().__init__(16, natural=True)

    def decode(self, b: bytes, s: int, e: int, levels: int) -> Float128:
        check_size(s, e, 16)
        return self.of(b[s:e])

    def encode(self, v: Float128, out: bytearray, levels: int) -> None:
        out += f128_bits(v).to_bytes(16, "little")

    def read(self, m: memoryview, s: int, e: int) -> Any:
        return Float128.from_bits(int.from_bytes(m[s:e], "little"))

    def of(self, raw: Any) -> Float128:
        bits: int = int.from_bytes(raw, "little")
        if not is_f128_bits(bits):
            decode_error(Reason.INVALID_FLOAT)
        return Float128.from_bits(bits)

    def raw(self, v: Float128) -> Any:
        return f128_bits(v).to_bytes(16, "little")

    def write_json(self, v: Float128, out: list[str]) -> None:
        f128_bits(v)
        out.append(f'"{v}"')

    def read_json(self, j: Any, levels: int) -> Float128:
        text: str = expect_str(j, "an `f128`")
        bits: int | None = f128_from_text(text)
        if bits is None:
            fail(f"expected the text of an `f128`, got {json_string(text)}")
        return Float128.from_bits(bits)


class FixedCodec(Codec[decimal.Decimal]):
    """A `fixed<P, S>`, as a `decimal.Decimal` of at most `P` digits, `S` of them after the point.

    - It is its scaled integer, the decimal times `10^S`: an `i64`, or an `i128` past 18 digits.
    - A decoded decimal has exactly `S` digits after the point. (ex: `Decimal('12.50')`)
    - Its JSON is its text with exactly `S` digits after the point, so no precision is lost.
    - Nothing is rounded, so a value or JSON text with more digits after the point is rejected.
    """

    __slots__ = ("_max", "_precision", "_scale", "_struct")

    def __init__(self, precision: int, scale: int) -> None:
        if not (1 <= precision <= 38 and 0 <= scale <= precision):
            raise ValueError(f"invalid fixed<{precision}, {scale}> precision or scale")
        is_i64: bool = precision <= 18
        super().__init__(8 if is_i64 else 16, is_text_key=True, natural=True)
        self._precision: int = precision
        self._scale: int = scale
        self._max: int = 10**precision - 1
        self._struct: struct.Struct | None = struct.Struct("<q") if is_i64 else None

    def _decimal(self, scaled: int) -> decimal.Decimal:
        """Gets the decimal of the `scaled` integer, with exactly `S` digits after the point."""
        return decimal.Decimal(f"{scaled}e-{self._scale}")

    def scaled(self, v: decimal.Decimal) -> int:
        """Gets the scaled integer of the decimal `v`, which also can be an `int`."""
        if isinstance(v, int) and not isinstance(v, bool):
            scaled: int = v * (10**self._scale)
            if -self._max <= scaled <= self._max:
                return scaled
        elif isinstance(v, decimal.Decimal) and v.is_finite():
            if v.is_zero():
                return 0
            if v.adjusted() < self._precision - self._scale:
                sign, digits, exp = v.as_tuple()
                assert isinstance(exp, int)
                end: int = len(digits)
                while end > 0 and digits[end - 1] == 0:
                    end -= 1
                eff_exp: int = exp + (len(digits) - end)
                shift: int = eff_exp + self._scale
                if shift >= 0:
                    mag: int = 0
                    for d in digits[:end]:
                        mag = mag * 10 + d
                    scaled = mag * (10**shift)
                    if sign:
                        scaled = -scaled
                    if -self._max <= scaled <= self._max:
                        return scaled
        encode_error(
            Reason.OUT_OF_RANGE,
            f"{v!r} isn't a `fixed<{self._precision}, {self._scale}>`",
        )

    def decode(self, b: bytes, s: int, e: int, levels: int) -> decimal.Decimal:
        check_size(s, e, 8 if self._struct else 16)
        if self._struct:
            return self.of(self._struct.unpack_from(b, s)[0])
        return self.of(b[s:e])

    def encode(self, v: decimal.Decimal, out: bytearray, levels: int) -> None:
        out += self.scaled(v).to_bytes(8 if self._struct else 16, "little", signed=True)

    def read(self, m: memoryview, s: int, e: int) -> Any:
        return self._decimal(int.from_bytes(m[s:e], "little", signed=True))

    def of(self, raw: Any) -> decimal.Decimal:
        scaled: int = (
            raw if type(raw) is int else int.from_bytes(raw, "little", signed=True)
        )
        if not -self._max <= scaled <= self._max:
            decode_error(Reason.INVALID_FIXED)
        return self._decimal(scaled)

    def raw(self, v: decimal.Decimal) -> Any:
        scaled: int = self.scaled(v)
        return scaled if self._struct else scaled.to_bytes(16, "little", signed=True)

    def decode_packed(
        self, b: bytes, s: int, e: int, levels: int
    ) -> tuple[decimal.Decimal, ...]:
        if self._struct is None:
            return super().decode_packed(b, s, e, levels)
        values: tuple[int, ...] = struct.unpack_from(f"<{(e - s) // 8}q", b, s)
        return tuple(map(self.of, values))

    def write_json(self, v: decimal.Decimal, out: list[str]) -> None:
        out.append(f'"{self.key_text(v)}"')

    def read_json(self, j: Any, levels: int) -> decimal.Decimal:
        if type(j) is int:
            return self.read_key_text(int.__repr__(j))
        return self.read_key_text(expect_str(j, "a decimal"))

    def key_text(self, v: decimal.Decimal) -> str:
        return fixed_text(self.scaled(v), self._scale)

    def read_key_text(self, text: str) -> decimal.Decimal:
        scaled: int | None = fixed_from_text(text, self._precision, self._scale)
        if scaled is None:
            fail(
                f"expected a decimal of {self._precision} digits, {self._scale} after"
                f" the point, got {json_string(text)}"
            )
        return self._decimal(scaled)


class ProbabilityCodec[P: _Probability](Codec[P]):
    """A `p8`, a `p16` or a `p32`, as its `pp.Probability8`, `pp.Probability16` or `pp.Probability32`.

    - It is its bits, and every bit pattern is a probability.
    - Its JSON is the number nearest to it, which is read back as it. (ex: `0.2`)
    - A JSON number from 0 to 1 is read as the nearest probability.
    """

    __slots__ = ("_code", "_struct", "_type")

    def __init__(self, probability_type: type[P], code: str) -> None:
        probability_struct: struct.Struct = struct.Struct("<" + code)
        super().__init__(probability_struct.size, natural=True)
        self._type: type[P] = probability_type
        self._code: str = code
        self._struct: struct.Struct = probability_struct

    def decode(self, b: bytes, s: int, e: int, levels: int) -> P:
        check_size(s, e, self._struct.size)
        return self._type.from_bits(self._struct.unpack_from(b, s)[0])

    def encode(self, v: P, out: bytearray, levels: int) -> None:
        out += self._struct.pack(self.raw(v))

    def read(self, m: memoryview, s: int, e: int) -> Any:
        return self._type.from_bits(self._struct.unpack_from(m, s)[0])

    def of(self, raw: Any) -> P:
        return self._type.from_bits(raw)

    def raw(self, v: P) -> Any:
        if type(v) is not self._type:
            encode_error(
                Reason.OUT_OF_RANGE, f"{v!r} isn't a `pp.{self._type.__name__}`"
            )
        return v.bits

    def decode_packed(self, b: bytes, s: int, e: int, levels: int) -> tuple[P, ...]:
        count: int = (e - s) // self._struct.size
        values: tuple[int, ...] = struct.unpack_from(f"<{count}{self._code}", b, s)
        return tuple(map(self._type.from_bits, values))

    def encode_packed(self, values: Sequence[P], out: bytearray, levels: int) -> None:
        out += struct.pack(f"<{len(values)}{self._code}", *map(self.raw, values))

    def write_json(self, v: P, out: list[str]) -> None:
        self.raw(v)
        out.append(f64_text(float(v)))

    def read_json(self, j: Any, levels: int) -> P:
        if (type(j) is float or type(j) is int) and 0 <= j <= 1:
            return self._type(j)
        fail(f"expected a number from 0 to 1, got {describe(j)}")


_BIG_INT_LIMIT: Final = 10**MAX_BIG_INT_DIGITS
"""The first integer with more than `MAX_BIG_INT_DIGITS` digits."""


class BigIntCodec(Codec[int]):
    """A `bigint`, as an `int` of any size: its fewest little-endian two's complement bytes.

    - 0 has no bytes, and more bytes than the fewest fail to decode.
    - Its JSON is its decimal text of at most 4,300 digits. (ex: `"-129"`)
    - An integer number of up to 64 bits is read too.
    """

    __slots__ = ()

    def __init__(self) -> None:
        super().__init__(None, is_text_key=True, natural=True)

    def decode(self, b: bytes, s: int, e: int, levels: int) -> int:
        if s == e:
            return 0
        last: int = b[e - 1]
        if (last == 0 and (e - s == 1 or b[e - 2] < 0x80)) or (
            last == 0xFF and e - s > 1 and b[e - 2] >= 0x80
        ):
            decode_error(Reason.INVALID_BIG_INT)
        return int.from_bytes(b[s:e], "little", signed=True)

    def encode(self, v: int, out: bytearray, levels: int) -> None:
        if not isinstance(v, int) or isinstance(v, bool):
            encode_error(Reason.OUT_OF_RANGE, f"{v!r} isn't an `int`")
        if v:
            size: int = ((v if v >= 0 else ~v).bit_length() + 8) // 8
            out += v.to_bytes(size, "little", signed=True)

    def read(self, m: memoryview, s: int, e: int) -> Any:
        return int.from_bytes(m[s:e], "little", signed=True)

    def write_json(self, v: int, out: list[str]) -> None:
        out.append(f'"{self.key_text(v)}"')

    def read_json(self, j: Any, levels: int) -> int:
        if type(j) is int:
            value: int = j
            return value
        return self.read_key_text(expect_str(j, "a `bigint`"))

    def key_text(self, v: int) -> str:
        if not isinstance(v, int) or isinstance(v, bool):
            encode_error(Reason.OUT_OF_RANGE, f"{v!r} isn't an `int`")
        if abs(v) >= _BIG_INT_LIMIT:
            encode_error(Reason.TOO_LARGE, "a `bigint` has too many digits for JSON")
        return int.__repr__(v)

    def read_key_text(self, text: str) -> int:
        value: int | None = big_int_from_text(text)
        if value is None:
            fail(
                f"expected the text of an integer of at most {MAX_BIG_INT_DIGITS} digits, "
                f"got {json_string(text)}"
            )
        return value


F16: Final = Float16Codec()
F128: Final = Float128Codec()
P8: Final = ProbabilityCodec(Probability8, "B")
P16: Final = ProbabilityCodec(Probability16, "H")
P32: Final = ProbabilityCodec(Probability32, "I")
BIGINT: Final = BigIntCodec()
