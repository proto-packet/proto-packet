"""The value types of the generated code that Python doesn't have."""

from __future__ import annotations

import dataclasses
import datetime
from collections.abc import ItemsView, Iterable, Iterator, Mapping
from typing import Self, final, overload

from proto_packet._text import date_from_text, date_to_text, time_of_day_from_text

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
    """A map that can't change, so it can be hashed & be the key of another map.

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
