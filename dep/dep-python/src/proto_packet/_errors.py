"""The errors of encoding, decoding and reading JSON."""

from __future__ import annotations

import enum


class Reason(enum.Enum):
    """Why a value can't be decoded or encoded."""

    TOO_SHORT = "too short"
    """There were not enough bytes."""

    TOO_LONG = "too long"
    """There were too many bytes."""

    TOO_LARGE = "too large"
    """A value, or an end in it, is more than `u32::MAX` bytes, or a `bigint` is too long for JSON."""

    INVALID_BIT_PADDING = "invalid bit padding"
    """An unused bit is not 0, or a bitset doesn't end with its 1 bit."""

    INVALID_END = "invalid end"
    """An end is before the start of its element, or past the bytes."""

    INVALID_UTF8 = "invalid UTF-8"
    """A string is not valid UTF-8, or has a surrogate that UTF-8 can't hold."""

    INVALID_CHAR = "invalid char"
    """A char is not a Unicode scalar value."""

    INVALID_FLOAT = "invalid float"
    """A float is `-0.0`, or a NaN with the wrong bits."""

    INVALID_FIXED = "invalid fixed"
    """A `fixed<P, S>` has more than `P` digits."""

    INVALID_BIG_INT = "invalid bigint"
    """A `bigint` has more bytes than the fewest bytes of its integer."""

    INVALID_TIME_OF_DAY = "invalid time of day"
    """A time of day is not less than a day."""

    INVALID_OPTIONAL = "invalid optional"
    """An absent optional value is not zeros or not empty, or a presence byte is not 0 or 1."""

    INVALID_BOOL = "invalid bool"
    """A `bool` byte is not 0 or 1."""

    INVALID_LIST = "invalid list"
    """The length of a list does not fit its elements, or its count is 0."""

    INVALID_MAP = "invalid map"
    """The keys and the values of a map do not match, or its keys are not strictly increasing."""

    INVALID_SET = "invalid set"
    """The elements of a set are not strictly increasing."""

    INVALID_MESSAGE = "invalid message"
    """A message has bytes but no fields, or its tags are not strictly increasing."""

    INVALID_ENUM = "invalid enum"
    """An enum is not a tag number from 1 to 65,535."""

    INVALID_VARIANT = "invalid variant"
    """The tag of a variant is not a tag number from 1 to 65,535, or is the tag of a known case."""

    NESTED_TOO_DEEP = "too many nested levels"
    """A value nests more than 64 levels."""

    OUT_OF_RANGE = "out of range"
    """A number is not a value of its type, or a value is not of its type."""

    INVALID_LENGTH = "invalid length"
    """An array doesn't have the length of its type."""


class DecodeError(ValueError):
    """An error decoding the bytes of a value."""

    reason: Reason
    """Why the bytes can't be decoded."""

    def __init__(self, reason: Reason, detail: str | None = None) -> None:
        super().__init__(
            reason.value if detail is None else f"{reason.value}: {detail}"
        )
        self.reason = reason


class EncodeError(ValueError):
    """An error encoding a value."""

    reason: Reason
    """Why the value can't be encoded."""

    def __init__(self, reason: Reason, detail: str | None = None) -> None:
        super().__init__(
            reason.value if detail is None else f"{reason.value}: {detail}"
        )
        self.reason = reason


class JsonError(ValueError):
    """An error reading a value from JSON."""
