"""The value types of the generated code that Python doesn't have."""

from __future__ import annotations

import dataclasses
import datetime
import math
import struct
from collections.abc import ItemsView, Iterable, Iterator, Mapping
from typing import ClassVar, Self, final, overload

from proto_packet._text import (
    F128_EXP_MASK,
    F128_NAN_BITS,
    F128_SIGN,
    date_from_text,
    date_to_text,
    f128_from_text,
    f128_parts,
    f128_text,
    time_of_day_from_text,
)

_I32_MIN: int = -(2**31)
_I32_MAX: int = 2**31 - 1
_I64_MIN: int = -(2**63)
_I64_MAX: int = 2**63 - 1

_DAY_NANOS: int = 86_400_000_000_000
_EPOCH_ORDINAL: int = datetime.date(1970, 1, 1).toordinal()
_EPOCH: datetime.datetime = datetime.datetime(1970, 1, 1, tzinfo=datetime.UTC)


@final
@dataclasses.dataclass(frozen=True, slots=True)
class Some[T]:
    """A present optional value whose type is optional too, so `None` can't tell it apart.

    - An `option<option<u8>>` is `Some[int | None] | None`: absent, `Some(None)` or `Some(5)`.
    - A message field of an optional type is one too.
    """

    value: T
    """The value, which can be `None`."""


@final
class FrozenMap[K, V](Mapping[K, V]):
    """A map that can't change, so it can be hashed and be the key of another map.

    - It is the value of a `map<K, V>`, in any order: it is encoded in the order of its keys.
    """

    __slots__ = ("_hash", "_items")

    _items: dict[K, V]
    _hash: int | None

    @overload
    def __init__(self, items: Mapping[K, V] = ..., /) -> None: ...

    @overload
    def __init__(self, items: Iterable[tuple[K, V]], /) -> None: ...

    def __init__(self, items: Mapping[K, V] | Iterable[tuple[K, V]] = (), /) -> None:
        self._items = dict(items)
        self._hash = None

    def __getitem__(self, key: K) -> V:
        return self._items[key]

    def __iter__(self) -> Iterator[K]:
        return iter(self._items)

    def __len__(self) -> int:
        return len(self._items)

    def __contains__(self, key: object) -> bool:
        return key in self._items

    def items(self) -> ItemsView[K, V]:
        return self._items.items()

    def __eq__(self, other: object) -> bool:
        if isinstance(other, FrozenMap):
            return self._items == other._items
        if isinstance(other, Mapping):
            return self._items == dict(other)
        return NotImplemented

    def __hash__(self) -> int:
        if self._hash is None:
            self._hash = hash(frozenset(self._items.items()))
        return self._hash

    def __repr__(self) -> str:
        return f"FrozenMap({self._items!r})"


_F64: struct.Struct = struct.Struct("<d")
_U64: struct.Struct = struct.Struct("<Q")


@final
class Float128:
    """An `f128`, kept as its IEEE 754 bits, since Python has no such float.

    - `-0.0` is `0.0`, and any NaN is the one NaN.
    - It is ordered by number with the NaN last, and equals only the same bits.
    - Its text is its shortest decimal that reads back to it. (ex: `0.1` or `NaN`)
    """

    __slots__ = ("_bits",)

    _bits: int

    def __init__(self, value: float | str = 0.0) -> None:
        """Creates the float of the `value`.

        - A `float` is exact, and an `int` or decimal text is the nearest float, with ties to even.
        - Raises `ValueError` for text that isn't a number, `NaN`, `Infinity` or `-Infinity`.
        """
        if isinstance(value, str) or (
            isinstance(value, int) and type(value) is not bool
        ):
            bits: int | None = f128_from_text(
                value if isinstance(value, str) else int.__repr__(value)
            )
            if bits is None:
                raise ValueError(f"not an `f128`: {value!r}")
            self._bits = bits
        else:
            self._bits = _f128_of_float(float(value))

    @classmethod
    def from_bits(cls, bits: int) -> Self:
        """Creates the float of its `bits`.

        - Raises `ValueError` for bits of `-0.0` or of a NaN that isn't the one NaN.
        """
        if not 0 <= bits < 1 << 128 or not is_f128_bits(bits):
            raise ValueError(f"not the bits of an `f128`: {bits:#x}")
        value: Self = cls.__new__(cls)
        value._bits = bits
        return value

    @property
    def bits(self) -> int:
        """Gets the bits."""
        return self._bits

    def is_nan(self) -> bool:
        """Checks if the float is the NaN."""
        return self._bits == F128_NAN_BITS

    def is_finite(self) -> bool:
        """Checks if the float is neither infinite nor the NaN."""
        return self._bits & F128_EXP_MASK != F128_EXP_MASK

    def __float__(self) -> float:
        """Gets the `float` nearest to the float, with ties to even, and infinite past the largest."""
        bits: int = self._bits
        magnitude: int = bits & ~F128_SIGN
        if magnitude > F128_EXP_MASK:
            return math.nan
        value: float = math.inf
        if magnitude != F128_EXP_MASK:
            significand, bit_exp = f128_parts(magnitude)
            try:
                if bit_exp >= 0:
                    value = float(significand << bit_exp)
                else:
                    value = significand / (1 << -bit_exp)
            except OverflowError:
                value = math.inf
        return -value if bits & F128_SIGN else value

    def _key(self) -> int:
        """Gets the key whose order is the order of the float: by number, with the NaN last."""
        bits: int = self._bits
        return ~bits & ((1 << 128) - 1) if bits & F128_SIGN else bits | F128_SIGN

    def __eq__(self, other: object) -> bool:
        if not isinstance(other, Float128):
            return NotImplemented
        return self._bits == other._bits

    def __hash__(self) -> int:
        return hash(self._bits)

    def __lt__(self, other: Float128) -> bool:
        return self._key() < other._key()

    def __le__(self, other: Float128) -> bool:
        return self._key() <= other._key()

    def __gt__(self, other: Float128) -> bool:
        return self._key() > other._key()

    def __ge__(self, other: Float128) -> bool:
        return self._key() >= other._key()

    def __str__(self) -> str:
        bits: int = self._bits
        if bits == F128_NAN_BITS:
            return "NaN"
        if bits & ~F128_SIGN == F128_EXP_MASK:
            return "-Infinity" if bits & F128_SIGN else "Infinity"
        return f128_text(bits)

    def __repr__(self) -> str:
        return f"Float128({str(self)!r})"


def is_f128_bits(bits: int) -> bool:
    """Checks if the `bits` are an `f128`: `-0.0` and any NaN but the one NaN are not."""
    if bits & ~F128_SIGN > F128_EXP_MASK:
        return bits == F128_NAN_BITS
    return bits != F128_SIGN


def _f128_of_float(value: float) -> int:
    """Gets the bits of the `f128` of the `value`, which is exact."""
    bits: int = _U64.unpack(_F64.pack(value))[0]
    exp: int = bits >> 52 & 0x7FF
    fraction: int = bits & ((1 << 52) - 1)
    if exp == 0x7FF:
        return F128_NAN_BITS if fraction else (bits >> 63) << 127 | F128_EXP_MASK
    if exp == 0:
        if fraction == 0:
            return 0
        top: int = fraction.bit_length() - 1
        exp = top - 1074 + 16383
        fraction = (fraction << (112 - top)) & ((1 << 112) - 1)
    else:
        exp += 16383 - 1023
        fraction <<= 60
    return (bits >> 63) << 127 | exp << 112 | fraction


class _Probability:
    """A probability, kept as the unsigned integer `bits` of `bits / MAX`, so 0 and 1 are exact.

    - It is ordered by its bits, and equals only a probability of its class with the same bits.
    """

    __slots__ = ("_bits",)

    _MAX: ClassVar[int]
    """The largest bits, which are the probability 1."""

    _bits: int

    def __init__(self, value: float) -> None:
        """Creates the probability nearest to the `value`.

        - The `value` is clamped to 0 and 1, and NaN is 0.
        - A tie rounds away from 0.
        """
        value = float(value)
        scaled: float = 0.0 if value != value else min(max(value, 0.0), 1.0) * self._MAX
        bits: int = math.floor(scaled)
        self._bits = bits + 1 if scaled - bits >= 0.5 else bits

    @classmethod
    def from_bits(cls, bits: int) -> Self:
        """Creates the probability of the `bits`, which is `bits / MAX`.

        - Raises `ValueError` for bits past the largest.
        """
        _check_range(bits, 0, cls._MAX, cls.__name__)
        value: Self = cls.__new__(cls)
        value._bits = bits
        return value

    @property
    def bits(self) -> int:
        """Gets the bits, which are `probability * MAX`."""
        return self._bits

    def __float__(self) -> float:
        """Gets the `float` nearest to `bits / MAX`, which is read back as the same probability."""
        return self._bits / self._MAX

    def __eq__(self, other: object) -> bool:
        if not isinstance(other, _Probability) or type(other) is not type(self):
            return NotImplemented
        return self._bits == other._bits

    def __hash__(self) -> int:
        return hash(self._bits)

    def __lt__(self, other: Self) -> bool:
        return self._bits < other._bits

    def __le__(self, other: Self) -> bool:
        return self._bits <= other._bits

    def __gt__(self, other: Self) -> bool:
        return self._bits > other._bits

    def __ge__(self, other: Self) -> bool:
        return self._bits >= other._bits

    def __repr__(self) -> str:
        return f"{type(self).__name__}({float(self)!r})"


@final
class Probability8(_Probability):
    """A `p8`: a `u8` of `bits / 255`."""

    __slots__ = ()

    _MAX = 0xFF


@final
class Probability16(_Probability):
    """A `p16`: a `u16` of `bits / 65,535`."""

    __slots__ = ()

    _MAX = 0xFFFF


@final
class Probability32(_Probability):
    """A `p32`: a `u32` of `bits / 4,294,967,295`."""

    __slots__ = ()

    _MAX = 0xFFFF_FFFF


def _check_range(value: int, low: int, high: int, name: str) -> None:
    if not low <= value <= high:
        raise ValueError(f"a `{name}` out of range: {value}")


class Date(int):
    """A `date`: the days since 1970-01-01, in the proleptic Gregorian calendar."""

    __slots__ = ()

    def __new__(cls, days: int) -> Self:
        _check_range(days, _I32_MIN, _I32_MAX, "date")
        return super().__new__(cls, days)

    @classmethod
    def from_date(cls, date: datetime.date) -> Self:
        """Creates the `date` of the Python `date`."""
        return cls(date.toordinal() - _EPOCH_ORDINAL)

    @classmethod
    def from_isoformat(cls, text: str) -> Self:
        """Creates the `date` of the ISO 8601 calendar date `text`, like `2026-11-22`."""
        days: int | None = date_from_text(text)
        if days is None:
            raise ValueError(f"not a date: {text!r}")
        return cls(days)

    def to_date(self) -> datetime.date:
        """Gets the Python `date`, which only has the years 1 to 9999."""
        return datetime.date.fromordinal(self + _EPOCH_ORDINAL)

    def isoformat(self) -> str:
        """Gets the ISO 8601 calendar date, with a sign for a year before 0 or after 9999."""
        return date_to_text(self)

    def __repr__(self) -> str:
        return f"Date({int(self)})"


class TimeOfDay(int):
    """A `timeofday`: the nanoseconds since midnight, less than a day."""

    __slots__ = ()

    def __new__(cls, nanoseconds: int) -> Self:
        _check_range(nanoseconds, 0, _DAY_NANOS - 1, "timeofday")
        return super().__new__(cls, nanoseconds)

    @classmethod
    def from_parts(
        cls, hour: int, minute: int, second: int, nanosecond: int = 0
    ) -> Self:
        """Creates the time of the parts."""
        if not (0 <= hour < 24 and 0 <= minute < 60 and 0 <= second < 60):
            raise ValueError(f"not a time of day: {hour}:{minute}:{second}")
        _check_range(nanosecond, 0, 999_999_999, "nanosecond")
        return cls(((hour * 60 + minute) * 60 + second) * 1_000_000_000 + nanosecond)

    @classmethod
    def from_time(cls, time: datetime.time) -> Self:
        """Creates the time of the Python `time`, without its time zone."""
        return cls.from_parts(
            time.hour, time.minute, time.second, time.microsecond * 1000
        )

    @classmethod
    def from_isoformat(cls, text: str) -> Self:
        """Creates the time of the ISO 8601 `text`, like `09:30:00.25`."""
        nanoseconds: int | None = time_of_day_from_text(text)
        if nanoseconds is None:
            raise ValueError(f"not a time of day: {text!r}")
        return cls(nanoseconds)

    @property
    def hour(self) -> int:
        """Gets the hour, from 0 to 23."""
        return self // 3_600_000_000_000

    @property
    def minute(self) -> int:
        """Gets the minute, from 0 to 59."""
        return self // 60_000_000_000 % 60

    @property
    def second(self) -> int:
        """Gets the second, from 0 to 59."""
        return self // 1_000_000_000 % 60

    @property
    def nanosecond(self) -> int:
        """Gets the nanosecond of the second."""
        return self % 1_000_000_000

    def to_time(self) -> datetime.time:
        """Gets the Python `time`, whose microseconds drop the nanoseconds past them."""
        return datetime.time(
            self.hour, self.minute, self.second, self.nanosecond // 1000
        )

    def isoformat(self) -> str:
        """Gets the ISO 8601 time, with a fraction of a second only when it isn't 0."""
        text: str = f"{self.hour:02}:{self.minute:02}:{self.second:02}"
        nanosecond: int = self.nanosecond
        if nanosecond == 0:
            return text
        return f"{text}.{nanosecond:09}".rstrip("0")

    def __repr__(self) -> str:
        return f"TimeOfDay({int(self)})"


class _Instant(int):
    """A time of an `i64` count of units since 1970-01-01 00:00:00 UTC."""

    __slots__ = ()

    _NANOS: int = 1
    """The nanoseconds of a unit."""

    def __new__(cls, value: int) -> Self:
        _check_range(value, _I64_MIN, _I64_MAX, cls.__name__.lower())
        return super().__new__(cls, value)

    @classmethod
    def from_datetime(cls, time: datetime.datetime) -> Self:
        """Creates the time of the Python `datetime`, where a naive one is in UTC."""
        if time.tzinfo is None:
            time = time.replace(tzinfo=datetime.UTC)
        return cls(_micros(time - _EPOCH) * 1000 // cls._NANOS)

    def to_datetime(self) -> datetime.datetime:
        """Gets the Python `datetime` in UTC, whose microseconds drop the units past them."""
        return _EPOCH + datetime.timedelta(microseconds=self * self._NANOS // 1000)

    def __repr__(self) -> str:
        return f"{type(self).__name__}({int(self)})"


def _micros(delta: datetime.timedelta) -> int:
    return (delta.days * 86_400 + delta.seconds) * 1_000_000 + delta.microseconds


class Nanotime(_Instant):
    """A `nanotime`: the nanoseconds since 1970-01-01 00:00:00 UTC."""

    __slots__ = ()


class Microtime(_Instant):
    """A `microtime`: the microseconds since 1970-01-01 00:00:00 UTC."""

    __slots__ = ()

    _NANOS = 1000


class Millitime(_Instant):
    """A `millitime`: the milliseconds since 1970-01-01 00:00:00 UTC."""

    __slots__ = ()

    _NANOS = 1_000_000


class Duration(int):
    """A `duration`: a number of nanoseconds."""

    __slots__ = ()

    def __new__(cls, nanoseconds: int) -> Self:
        _check_range(nanoseconds, _I64_MIN, _I64_MAX, "duration")
        return super().__new__(cls, nanoseconds)

    @classmethod
    def from_timedelta(cls, delta: datetime.timedelta) -> Self:
        """Creates the duration of the Python `timedelta`."""
        return cls(_micros(delta) * 1000)

    def to_timedelta(self) -> datetime.timedelta:
        """Gets the Python `timedelta`, whose microseconds drop the nanoseconds past them."""
        return datetime.timedelta(microseconds=self // 1000)

    def __repr__(self) -> str:
        return f"Duration({int(self)})"
