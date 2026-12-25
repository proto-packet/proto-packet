"""The codec of a type, and the codecs of the scalar types."""

from __future__ import annotations

import struct
import uuid
from collections.abc import Sequence
from typing import Any, Final, NoReturn

from proto_packet._errors import DecodeError, EncodeError, Reason
from proto_packet._json import describe, expect_str, fail, json_string
from proto_packet._text import (
    date_from_text,
    date_to_text,
    f32_text,
    f64_text,
    int_from_text,
    int_to_f32,
    time_of_day_from_text,
    to_f32,
)
from proto_packet._values import (
    Date,
    Duration,
    Microtime,
    Millitime,
    Nanotime,
    TimeOfDay,
)

MAX_LEN: Final = 0xFFFF_FFFF
"""The most bytes of a variable-size struct, a message, a variant, a list, an array and map keys."""

MAX_NESTED_LEVELS: Final = 64
"""The most levels a value nests: a struct, a message and a variant is each a level."""


def decode_error(reason: Reason, detail: str | None = None) -> NoReturn:
    """Fails to decode with the `reason`."""
    raise DecodeError(reason, detail)


def encode_error(reason: Reason, detail: str | None = None) -> NoReturn:
    """Fails to encode with the `reason`."""
    raise EncodeError(reason, detail)


def check_size(s: int, e: int, size: int) -> None:
    """Checks the bytes from `s` to `e` are the `size` of a fixed-size value."""
    if e - s != size:
        decode_error(
            Reason.TOO_SHORT if e - s < size else Reason.TOO_LONG,
            f"expected {size} bytes, got {e - s}",
        )


def check_header(s: int, e: int, size: int) -> None:
    """Checks the bytes from `s` to `e` hold a header of the `size`, and are at most `u32::MAX`."""
    if e - s < size:
        decode_error(Reason.TOO_SHORT, f"expected at least {size} bytes, got {e - s}")
    if e - s > MAX_LEN:
        decode_error(Reason.TOO_LARGE)


def check_level(levels: int) -> None:
    """Checks a struct, a message or a variant fits in the `levels` that are left for it."""
    if levels < 1:
        raise DecodeError(Reason.NESTED_TOO_DEEP)


def check_encode_level(levels: int) -> None:
    """Checks a struct, a message or a variant fits in the `levels` that are left for it."""
    if levels < 1:
        raise EncodeError(Reason.NESTED_TOO_DEEP)


def check_zeros(b: bytes, s: int, e: int) -> None:
    """Checks the bytes from `s` to `e` of an absent fixed-size value are zeros."""
    if b.count(0, s, e) != e - s:
        decode_error(Reason.INVALID_OPTIONAL)


def check_len(out: bytearray, start: int) -> None:
    """Checks the value written from `start` is at most `u32::MAX` bytes."""
    if len(out) - start > MAX_LEN:
        encode_error(Reason.TOO_LARGE)


class Codec[T]:
    """How a value of a type is encoded, decoded, ordered and written as JSON.

    - A value is decoded from the bytes of `b` from `s` to `e`, and is appended to `out`.
    - The `levels` are the levels left for the value, which a type that counts them checks.
    - A type that doesn't count them passes them on as they are, since its values fit in them.
    """

    __slots__ = (
        "is_bit",
        "is_never_zero",
        "is_optional",
        "is_text_key",
        "natural",
        "size",
    )

    size: int | None
    """The size of every encoded value, or `None` for a variable-size type."""

    is_bit: bool
    """If an element of an array or a list is a bit, which only a `bool` is."""

    is_never_zero: bool
    """If no value is zeros or no bytes, which only an enum and a variant are."""

    is_optional: bool
    """If a value is optional, so an optional value of the type wraps it in `Some`."""

    is_text_key: bool
    """If a value is a JSON key as text, so a map of such keys is a JSON object."""

    natural: bool
    """If Python orders the values in the order of the type, so they sort without a key."""

    def __init__(
        self,
        size: int | None,
        *,
        is_bit: bool = False,
        is_never_zero: bool = False,
        is_optional: bool = False,
        is_text_key: bool = False,
        natural: bool = False,
    ) -> None:
        self.size = size
        self.is_bit = is_bit
        self.is_never_zero = is_never_zero
        self.is_optional = is_optional
        self.is_text_key = is_text_key
        self.natural = natural

    def decode(self, b: bytes, s: int, e: int, levels: int) -> T:
        """Decodes a value from its bytes."""
        raise NotImplementedError

    def encode(self, v: T, out: bytearray, levels: int) -> None:
        """Encodes the value."""
        raise NotImplementedError

    def key(self, v: T) -> Any:
        """Gets the key that sorts the value in the order of its type."""
        return v

    def write_json(self, v: T, out: list[str]) -> None:
        """Writes the JSON text of the value."""
        raise NotImplementedError

    def read_json(self, j: Any, levels: int) -> T:
        """Reads a value from its parsed JSON."""
        raise NotImplementedError

    def key_text(self, v: T) -> str:
        """Gets the text of the value as a JSON key."""
        raise NotImplementedError

    def read_key_text(self, text: str) -> T:
        """Reads a value from its text as a JSON key."""
        raise NotImplementedError

    def of(self, raw: Any) -> T:
        """Gets the value of what `struct` unpacks from its bytes in the header of a struct."""
        raise NotImplementedError

    def raw(self, v: T) -> Any:
        """Gets what `struct` packs as the bytes of the value in the header of a struct."""
        raise NotImplementedError

    def read(self, m: memoryview, s: int, e: int) -> Any:
        """Reads the value from the valid bytes of `m` from `s` to `e`, in place where it can.

        - A value that has no view is decoded. (ex: an `int`)
        """
        return self.decode(m[s:e].tobytes(), 0, e - s, MAX_NESTED_LEVELS)

    def decode_packed(self, b: bytes, s: int, e: int, levels: int) -> tuple[T, ...]:
        """Decodes the values of a fixed size other than 0, back to back."""
        size: int = self.size or 1
        return tuple(self.decode(b, a, a + size, levels) for a in range(s, e, size))

    def encode_packed(self, values: Sequence[T], out: bytearray, levels: int) -> None:
        """Encodes the values of a fixed size other than 0, back to back."""
        for v in values:
            self.encode(v, out, levels)

    def write_absent(self, out: bytearray) -> None:
        """Writes an absent value in the place of a value, which is zeros or no bytes."""
        if self.size:
            out += bytes(self.size)

    def check_absent(self, b: bytes, s: int, e: int) -> None:
        """Checks the bytes of an absent value are zeros, or none for a variable-size type."""
        if self.size is None:
            if s != e:
                decode_error(Reason.INVALID_OPTIONAL)
        else:
            check_size(s, e, self.size)
            check_zeros(b, s, e)


class IntCodec(Codec[int]):
    """An integer of up to 64 bits.

    - A JSON value of 64 bits is text, since a reader could take a number as a float.
    - A JSON key of fewer bits is the text of a JSON number, so it has no leading zeros.
    """

    __slots__ = ("_code", "_high", "_low", "_quoted", "_signed", "_struct")

    def __init__(self, code: str, size: int, signed: bool) -> None:
        super().__init__(size, is_text_key=True, natural=True)
        self._code: str = code
        self._struct: struct.Struct = struct.Struct("<" + code)
        self._signed: bool = signed
        self._low: int = -(1 << (size * 8 - 1)) if signed else 0
        self._high: int = (1 << (size * 8 - 1)) - 1 if signed else (1 << (size * 8)) - 1
        self._quoted: bool = size == 8

    def decode(self, b: bytes, s: int, e: int, levels: int) -> int:
        if e - s != self.size:
            check_size(s, e, self._struct.size)
        value: int = self._struct.unpack_from(b, s)[0]
        return value

    def encode(self, v: int, out: bytearray, levels: int) -> None:
        if isinstance(v, bool):
            encode_error(
                Reason.OUT_OF_RANGE, f"{v!r} isn't a value of its integer type"
            )
        out += self._struct.pack(v)

    def read(self, m: memoryview, s: int, e: int) -> Any:
        return self._struct.unpack_from(m, s)[0]

    def decode_packed(self, b: bytes, s: int, e: int, levels: int) -> tuple[int, ...]:
        count: int = (e - s) // self._struct.size
        values: tuple[int, ...] = struct.unpack_from(f"<{count}{self._code}", b, s)
        return values

    def encode_packed(self, values: Sequence[int], out: bytearray, levels: int) -> None:
        if any(isinstance(v, bool) for v in values):
            encode_error(Reason.OUT_OF_RANGE, "a bool isn't a value of an integer type")
        out += struct.pack(f"<{len(values)}{self._code}", *values)

    def check(self, v: int) -> int:
        """Checks the `v` is a value of the type."""
        if not self._low <= v <= self._high or isinstance(v, bool):
            encode_error(
                Reason.OUT_OF_RANGE, f"{v!r} isn't a value of its integer type"
            )
        return v

    def write_json(self, v: int, out: list[str]) -> None:
        text: str = int.__repr__(self.check(v))
        out.append(f'"{text}"' if self._quoted else text)

    def read_json(self, j: Any, levels: int) -> int:
        if type(j) is str and self._quoted:
            return self.read_key_text(j)
        if type(j) is not int or not self._low <= j <= self._high:
            fail(
                f"expected an integer from {self._low} to {self._high}, got {describe(j)}"
            )
        value: int = j
        return value

    def key_text(self, v: int) -> str:
        return int.__repr__(self.check(v))

    def read_key_text(self, text: str) -> int:
        value: int | None = int_from_text(text, self._signed)
        if (
            value is None
            or not self._low <= value <= self._high
            or not (self._quoted or int.__repr__(value) == text)
        ):
            fail(
                f"expected an integer from {self._low} to {self._high}, got {json_string(text)}"
            )
        return value


class Int128Codec(IntCodec):
    """An integer of 128 bits, which `struct` doesn't have."""

    __slots__ = ()

    def __init__(self, signed: bool) -> None:
        super().__init__("Q", 8, signed)
        self.size = 16
        self._low = -(1 << 127) if signed else 0
        self._high = (1 << 127) - 1 if signed else (1 << 128) - 1

    def decode(self, b: bytes, s: int, e: int, levels: int) -> int:
        check_size(s, e, 16)
        return int.from_bytes(b[s:e], "little", signed=self._signed)

    def encode(self, v: int, out: bytearray, levels: int) -> None:
        out += self.raw(v)

    def read(self, m: memoryview, s: int, e: int) -> Any:
        return int.from_bytes(m[s:e], "little", signed=self._signed)

    def of(self, raw: Any) -> int:
        return int.from_bytes(raw, "little", signed=self._signed)

    def raw(self, v: int) -> Any:
        if isinstance(v, bool):
            encode_error(
                Reason.OUT_OF_RANGE, f"{v!r} isn't a value of its integer type"
            )
        return v.to_bytes(16, "little", signed=self._signed)

    def decode_packed(self, b: bytes, s: int, e: int, levels: int) -> tuple[int, ...]:
        signed: bool = self._signed
        return tuple(
            int.from_bytes(b[a : a + 16], "little", signed=signed)
            for a in range(s, e, 16)
        )

    def encode_packed(self, values: Sequence[int], out: bytearray, levels: int) -> None:
        for v in values:
            out += self.raw(v)


NAN: Final = float("nan")
"""The one NaN of the format."""

_F32_NAN_BITS: Final = 0x7FC0_0000
_F64_NAN_BITS: Final = 0x7FF8_0000_0000_0000


def check_f32(b: bytes, s: int) -> float:
    """Checks the `f32` at `s`, which is `0.0` or a NaN, is `0.0` or the one NaN."""
    bits: int = int.from_bytes(b[s : s + 4], "little")
    if bits == 0:
        return 0.0
    if bits == _F32_NAN_BITS:
        return NAN
    decode_error(Reason.INVALID_FLOAT)


def check_f64(b: bytes, s: int) -> float:
    """Checks the `f64` at `s`, which is `0.0` or a NaN, is `0.0` or the one NaN."""
    bits: int = int.from_bytes(b[s : s + 8], "little")
    if bits == 0:
        return 0.0
    if bits == _F64_NAN_BITS:
        return NAN
    decode_error(Reason.INVALID_FLOAT)


def canonical(v: float) -> float:
    """Gets the float of the one encoding of `v`: `-0.0` is `0.0`, and any NaN is the one NaN."""
    return v + 0.0 if v == v else NAN


class FloatCodec(Codec[float]):
    """An `f32` or an `f64`.

    - A float that isn't finite is the JSON text of its name, like `"NaN"`.
    - An `f32` is rounded to an `f32` when it is written, in its shortest text as an `f32`.
    - A NaN is decoded as `NAN`, since a set finds a NaN by identity.
    """

    __slots__ = ("_check", "_code", "_is_f32", "_struct")

    def __init__(self, is_f32: bool) -> None:
        super().__init__(4 if is_f32 else 8)
        self._is_f32: bool = is_f32
        self._code: str = "f" if is_f32 else "d"
        self._struct: struct.Struct = struct.Struct("<" + self._code)
        self._check = check_f32 if is_f32 else check_f64

    def decode(self, b: bytes, s: int, e: int, levels: int) -> float:
        check_size(s, e, self._struct.size)
        value: float = self._struct.unpack_from(b, s)[0]
        if value == 0.0 or value != value:
            self._check(b, s)
        return value if value == value else NAN

    def encode(self, v: float, out: bytearray, levels: int) -> None:
        out += self._struct.pack(v + 0.0 if v == v else NAN)

    def read(self, m: memoryview, s: int, e: int) -> Any:
        value: float = self._struct.unpack_from(m, s)[0]
        return value if value == value else NAN

    def decode_packed(self, b: bytes, s: int, e: int, levels: int) -> tuple[float, ...]:
        size: int = self._struct.size
        values: tuple[float, ...] = struct.unpack_from(
            f"<{(e - s) // size}{self._code}", b, s
        )
        if 0.0 in values or any(v != v for v in values):
            for a in range(s, e, size):
                value: float = values[(a - s) // size]
                if value == 0.0 or value != value:
                    self._check(b, a)
            return tuple(v if v == v else NAN for v in values)
        return values

    def encode_packed(
        self, values: Sequence[float], out: bytearray, levels: int
    ) -> None:
        out += struct.pack(f"<{len(values)}{self._code}", *map(canonical, values))

    def key(self, v: float) -> Any:
        return (True, 0.0) if v != v else (False, v)

    def write_json(self, v: float, out: list[str]) -> None:
        if v != v:
            out.append('"NaN"')
        elif v in (float("inf"), float("-inf")):
            out.append('"Infinity"' if v > 0 else '"-Infinity"')
        elif self._is_f32:
            out.append(f32_text(to_f32(v)))
        else:
            out.append(f64_text(v))

    def read_json(self, j: Any, levels: int) -> float:
        if type(j) is str:
            if j == "NaN":
                return NAN
            if j == "Infinity":
                return float("inf")
            if j == "-Infinity":
                return float("-inf")
        elif type(j) is int:
            return int_to_f32(j) if self._is_f32 else float(j)
        elif type(j) is float:
            try:
                if j - j == 0.0:
                    return to_f32(j) if self._is_f32 else j
            except OverflowError:
                pass
            fail(f"a float too large: {j!r}")
        fail(f"expected a number, `NaN`, `Infinity` or `-Infinity`, got {describe(j)}")


class BoolCodec(Codec[bool]):
    """A `bool`, which is a bit of an array or a list, and a byte anywhere else."""

    __slots__ = ()

    def __init__(self) -> None:
        super().__init__(1, is_bit=True, natural=True)

    def decode(self, b: bytes, s: int, e: int, levels: int) -> bool:
        check_size(s, e, 1)
        byte: int = b[s]
        if byte > 1:
            decode_error(Reason.INVALID_BOOL)
        return byte == 1

    def encode(self, v: bool, out: bytearray, levels: int) -> None:
        out.append(1 if v else 0)

    def read(self, m: memoryview, s: int, e: int) -> Any:
        return m[s] == 1

    def write_json(self, v: bool, out: list[str]) -> None:
        out.append("true" if v else "false")

    def read_json(self, j: Any, levels: int) -> bool:
        if type(j) is not bool:
            fail(f"expected a bool, got {describe(j)}")
        value: bool = j
        return value


def to_char(code: int) -> str:
    """Gets the `char` of the `code`, a Unicode scalar value."""
    if 0xD800 <= code <= 0xDFFF or code > 0x10FFFF:
        decode_error(Reason.INVALID_CHAR)
    return chr(code)


def char_code(v: str) -> int:
    """Gets the code of the `char` `v`, a Unicode scalar value."""
    if len(v) != 1 or 0xD800 <= ord(v) <= 0xDFFF:
        encode_error(Reason.INVALID_CHAR, f"{v!r} isn't one Unicode scalar value")
    return ord(v)


class CharCodec(Codec[str]):
    """A `char`, which is a string of one Unicode scalar value."""

    __slots__ = ()

    _U32: Final = struct.Struct("<I")

    def __init__(self) -> None:
        super().__init__(4, is_text_key=True, natural=True)

    def decode(self, b: bytes, s: int, e: int, levels: int) -> str:
        check_size(s, e, 4)
        code: int = self._U32.unpack_from(b, s)[0]
        return to_char(code)

    def encode(self, v: str, out: bytearray, levels: int) -> None:
        out += self._U32.pack(char_code(v))

    def read(self, m: memoryview, s: int, e: int) -> Any:
        return chr(self._U32.unpack_from(m, s)[0])

    def of(self, raw: Any) -> str:
        return to_char(raw)

    def raw(self, v: str) -> Any:
        return char_code(v)

    def decode_packed(self, b: bytes, s: int, e: int, levels: int) -> tuple[str, ...]:
        codes: tuple[int, ...] = struct.unpack_from(f"<{(e - s) // 4}I", b, s)
        return tuple(map(to_char, codes))

    def write_json(self, v: str, out: list[str]) -> None:
        char_code(v)
        out.append(json_string(v))

    def read_json(self, j: Any, levels: int) -> str:
        return self.read_key_text(expect_str(j, "a `char`"))

    def key_text(self, v: str) -> str:
        char_code(v)
        return v

    def read_key_text(self, text: str) -> str:
        if len(text) != 1 or 0xD800 <= ord(text) <= 0xDFFF:
            fail(f"expected one character, got {json_string(text)}")
        return text


def to_uuid(data: bytes) -> uuid.UUID:
    """Gets the `uuid` of its 16 bytes."""
    return uuid.UUID(bytes=data)


class UuidCodec(Codec[uuid.UUID]):
    """A `uuid`, whose bytes are those of RFC 9562."""

    __slots__ = ()

    def __init__(self) -> None:
        super().__init__(16, is_text_key=True, natural=True)

    def decode(self, b: bytes, s: int, e: int, levels: int) -> uuid.UUID:
        check_size(s, e, 16)
        return uuid.UUID(bytes=b[s:e])

    def encode(self, v: uuid.UUID, out: bytearray, levels: int) -> None:
        out += v.bytes

    def read(self, m: memoryview, s: int, e: int) -> Any:
        return uuid.UUID(bytes=m[s:e].tobytes())

    def of(self, raw: Any) -> uuid.UUID:
        return uuid.UUID(bytes=raw)

    def raw(self, v: uuid.UUID) -> Any:
        return v.bytes

    def write_json(self, v: uuid.UUID, out: list[str]) -> None:
        out.append(f'"{v}"')

    def read_json(self, j: Any, levels: int) -> uuid.UUID:
        return self.read_key_text(expect_str(j, "a `uuid`"))

    def key_text(self, v: uuid.UUID) -> str:
        return str(v)

    def read_key_text(self, text: str) -> uuid.UUID:
        body: str = text
        if len(body) == 45 and body[:9].lower() == "urn:uuid:":
            body = body[9:]
        elif len(body) == 38 and body.startswith("{") and body.endswith("}"):
            body = body[1:-1]
        if len(body) == 32:
            if not all(ch in "0123456789abcdefABCDEF" for ch in body):
                fail(f"expected a `uuid`, got {json_string(text)}")
            return uuid.UUID(hex=body)
        if len(body) == 36:
            try:
                value: uuid.UUID = uuid.UUID(body)
            except ValueError:
                fail(f"expected a `uuid`, got {json_string(text)}")
            if str(value) != body.lower():
                fail(f"expected a `uuid`, got {json_string(text)}")
            return value
        fail(f"expected a `uuid`, got {json_string(text)}")


def to_str(b: bytes, s: int, e: int) -> str:
    """Gets the string of the UTF-8 bytes from `s` to `e`."""
    try:
        return b[s:e].decode()
    except UnicodeDecodeError:
        decode_error(Reason.INVALID_UTF8)


def str_bytes(v: str) -> bytes:
    """Gets the UTF-8 bytes of the string."""
    try:
        return v.encode()
    except UnicodeEncodeError:
        encode_error(Reason.INVALID_UTF8, "a string with a surrogate")


class StringCodec(Codec[str]):
    """A `string`."""

    __slots__ = ()

    def __init__(self) -> None:
        super().__init__(None, is_text_key=True, natural=True)

    def decode(self, b: bytes, s: int, e: int, levels: int) -> str:
        return to_str(b, s, e)

    def encode(self, v: str, out: bytearray, levels: int) -> None:
        out += str_bytes(v)

    def read(self, m: memoryview, s: int, e: int) -> Any:
        return str(m[s:e], "utf-8")

    def write_json(self, v: str, out: list[str]) -> None:
        str_bytes(v)
        out.append(json_string(v))

    def read_json(self, j: Any, levels: int) -> str:
        return expect_str(j, "a `string`")

    def key_text(self, v: str) -> str:
        str_bytes(v)
        return v

    def read_key_text(self, text: str) -> str:
        try:
            text.encode("utf-8")
        except UnicodeEncodeError:
            fail("a string with a surrogate")
        return text


class DateCodec(Codec[Date]):
    """A `date`, whose JSON is its ISO 8601 calendar date."""

    __slots__ = ()

    _I32: Final = struct.Struct("<i")

    def __init__(self) -> None:
        super().__init__(4, is_text_key=True, natural=True)

    def decode(self, b: bytes, s: int, e: int, levels: int) -> Date:
        check_size(s, e, 4)
        return int.__new__(Date, self._I32.unpack_from(b, s)[0])

    def encode(self, v: Date, out: bytearray, levels: int) -> None:
        out += self._I32.pack(v)

    def read(self, m: memoryview, s: int, e: int) -> Any:
        return int.__new__(Date, self._I32.unpack_from(m, s)[0])

    def of(self, raw: Any) -> Date:
        return int.__new__(Date, raw)

    def raw(self, v: Date) -> Any:
        return v

    def decode_packed(self, b: bytes, s: int, e: int, levels: int) -> tuple[Date, ...]:
        values: tuple[int, ...] = struct.unpack_from(f"<{(e - s) // 4}i", b, s)
        return tuple(int.__new__(Date, v) for v in values)

    def write_json(self, v: Date, out: list[str]) -> None:
        out.append(f'"{self.key_text(v)}"')

    def read_json(self, j: Any, levels: int) -> Date:
        return self.read_key_text(expect_str(j, "a `date`"))

    def key_text(self, v: Date) -> str:
        if not -(2**31) <= v < 2**31:
            encode_error(Reason.OUT_OF_RANGE, f"{v!r} isn't a `date`")
        return date_to_text(v)

    def read_key_text(self, text: str) -> Date:
        days: int | None = date_from_text(text)
        if days is None:
            fail(f"expected an ISO 8601 calendar date, got {json_string(text)}")
        return int.__new__(Date, days)


_DAY_NANOS: Final = 86_400_000_000_000


def to_time_of_day(nanoseconds: int) -> TimeOfDay:
    """Gets the `timeofday` of the nanoseconds since midnight, which are less than a day."""
    if nanoseconds >= _DAY_NANOS:
        decode_error(Reason.INVALID_TIME_OF_DAY)
    return int.__new__(TimeOfDay, nanoseconds)


def time_of_day_nanos(v: TimeOfDay) -> int:
    """Gets the nanoseconds of the `timeofday`, which are less than a day."""
    if not 0 <= v < _DAY_NANOS:
        encode_error(Reason.OUT_OF_RANGE, f"{v!r} isn't less than a day")
    return v


class TimeOfDayCodec(Codec[TimeOfDay]):
    """A `timeofday`, whose JSON is its ISO 8601 time."""

    __slots__ = ()

    _U64: Final = struct.Struct("<Q")

    def __init__(self) -> None:
        super().__init__(8, is_text_key=True, natural=True)

    def decode(self, b: bytes, s: int, e: int, levels: int) -> TimeOfDay:
        check_size(s, e, 8)
        return to_time_of_day(self._U64.unpack_from(b, s)[0])

    def encode(self, v: TimeOfDay, out: bytearray, levels: int) -> None:
        out += self._U64.pack(time_of_day_nanos(v))

    def read(self, m: memoryview, s: int, e: int) -> Any:
        return int.__new__(TimeOfDay, self._U64.unpack_from(m, s)[0])

    def of(self, raw: Any) -> TimeOfDay:
        return to_time_of_day(raw)

    def raw(self, v: TimeOfDay) -> Any:
        return time_of_day_nanos(v)

    def decode_packed(
        self, b: bytes, s: int, e: int, levels: int
    ) -> tuple[TimeOfDay, ...]:
        values: tuple[int, ...] = struct.unpack_from(f"<{(e - s) // 8}Q", b, s)
        return tuple(map(to_time_of_day, values))

    def write_json(self, v: TimeOfDay, out: list[str]) -> None:
        out.append(f'"{self.key_text(v)}"')

    def read_json(self, j: Any, levels: int) -> TimeOfDay:
        return self.read_key_text(expect_str(j, "a `timeofday`"))

    def key_text(self, v: TimeOfDay) -> str:
        return int.__new__(TimeOfDay, time_of_day_nanos(v)).isoformat()

    def read_key_text(self, text: str) -> TimeOfDay:
        nanoseconds: int | None = time_of_day_from_text(text)
        if nanoseconds is None:
            fail(f"expected an ISO 8601 time of day, got {json_string(text)}")
        return int.__new__(TimeOfDay, nanoseconds)


class InstantCodec[I: (Nanotime, Microtime, Millitime, Duration)](Codec[I]):
    """A `nanotime`, a `microtime`, a `millitime` or a `duration`, which is an `i64`."""

    __slots__ = ("_type",)

    _I64: Final = IntCodec("q", 8, True)

    def __init__(self, time_type: type[I]) -> None:
        super().__init__(8, is_text_key=True, natural=True)
        self._type: type[I] = time_type

    def decode(self, b: bytes, s: int, e: int, levels: int) -> I:
        return int.__new__(self._type, self._I64.decode(b, s, e, levels))

    def encode(self, v: I, out: bytearray, levels: int) -> None:
        self._I64.encode(v, out, levels)

    def read(self, m: memoryview, s: int, e: int) -> Any:
        return int.__new__(self._type, self._I64.read(m, s, e))

    def of(self, raw: Any) -> I:
        return int.__new__(self._type, raw)

    def raw(self, v: I) -> Any:
        return v

    def decode_packed(self, b: bytes, s: int, e: int, levels: int) -> tuple[I, ...]:
        time_type: type[I] = self._type
        return tuple(
            int.__new__(time_type, v) for v in self._I64.decode_packed(b, s, e, levels)
        )

    def write_json(self, v: I, out: list[str]) -> None:
        self._I64.write_json(v, out)

    def read_json(self, j: Any, levels: int) -> I:
        return int.__new__(self._type, self._I64.read_json(j, levels))

    def key_text(self, v: I) -> str:
        return self._I64.key_text(v)

    def read_key_text(self, text: str) -> I:
        return int.__new__(self._type, self._I64.read_key_text(text))


U8: Final = IntCodec("B", 1, False)
U16: Final = IntCodec("H", 2, False)
U32: Final = IntCodec("I", 4, False)
U64: Final = IntCodec("Q", 8, False)
U128: Final = Int128Codec(False)
I8: Final = IntCodec("b", 1, True)
I16: Final = IntCodec("h", 2, True)
I32: Final = IntCodec("i", 4, True)
I64: Final = IntCodec("q", 8, True)
I128: Final = Int128Codec(True)
F32: Final = FloatCodec(True)
F64: Final = FloatCodec(False)
BOOL: Final = BoolCodec()
CHAR: Final = CharCodec()
UUID: Final = UuidCodec()
STRING: Final = StringCodec()
DATE: Final = DateCodec()
TIME_OF_DAY: Final = TimeOfDayCodec()
NANOTIME: Final = InstantCodec(Nanotime)
MICROTIME: Final = InstantCodec(Microtime)
MILLITIME: Final = InstantCodec(Millitime)
DURATION: Final = InstantCodec(Duration)
