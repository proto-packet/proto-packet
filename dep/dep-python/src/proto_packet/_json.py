"""The reading and the writing of JSON text."""

from __future__ import annotations

import json
import re
from json.encoder import encode_basestring
from typing import Any, NoReturn

from proto_packet._errors import JsonError

MAX_NESTED_LEVELS: int = 64
"""The most levels a value nests: a struct, a message and a variant is each a level."""

MAX_JSON_DEPTH: int = 128
"""The most nested JSON objects or arrays accepted while parsing."""

_STRING: re.Pattern[str] = re.compile(r'"(?:[^"\\]+|\\.)*+(?:"|\\?\Z)', re.DOTALL)
"""A JSON string, or the start of one that doesn't end."""

_NOT_BRACKETS: re.Pattern[str] = re.compile(r"[^{}\[\]]+")


class JsonObject(list[tuple[str, Any]]):
    """A JSON object as its entries, in order, so a repeated key isn't lost."""

    __slots__ = ()


def _reject_constant(name: str) -> NoReturn:
    raise JsonError(f"not a JSON value: {name}")


def _parse_json_int(text: str) -> int | float:
    """Parses a JSON integer token, as a `float` where Rust's `serde_json` reads one.

    - `-0` is a `float`, and so is an integer that neither a `u64` nor an `i64` holds.
    """
    if text == "-0" or len(text) > 20:
        return float(text)
    value: int = int(text)
    return value if -(1 << 63) <= value < 1 << 64 else float(text)


def _check_json_depth(text: str) -> None:
    """Checks that JSON container nesting depth does not exceed `MAX_JSON_DEPTH`.

    - A text with no more opening brackets than that can't nest deeper.
    """
    if text.count("{") + text.count("[") <= MAX_JSON_DEPTH:
        return
    depth: int = 0
    for ch in _NOT_BRACKETS.sub("", _STRING.sub("", text)):
        if ch in "{[":
            depth += 1
            if depth > MAX_JSON_DEPTH:
                raise JsonError("too many nested JSON values")
        elif depth > 0:
            depth -= 1


def _check_surrogates(value: Any) -> None:
    """Rejects any string containing lone UTF-16 surrogates in the parsed JSON tree."""
    stack: list[Any] = [value]
    while stack:
        item: Any = stack.pop()
        if type(item) is str:
            try:
                item.encode("utf-8")
            except UnicodeEncodeError:
                raise JsonError("invalid JSON: lone surrogate in string") from None
        elif isinstance(item, JsonObject):
            for k, v in item:
                try:
                    k.encode("utf-8")
                except UnicodeEncodeError:
                    raise JsonError("invalid JSON: lone surrogate in string") from None
                stack.append(v)
        elif type(item) is list:
            stack.extend(item)


def parse_json(text: str | bytes | bytearray) -> Any:
    """Parses the JSON `text`, with each object as a `JsonObject`."""
    try:
        if isinstance(text, (bytes, bytearray)):
            text_str: str = text.decode("utf-8")
        else:
            text.encode("utf-8")
            text_str = text
    except UnicodeError as error:
        raise JsonError(f"invalid UTF-8: {error}") from None
    _check_json_depth(text_str)
    try:
        parsed: Any = json.loads(
            text_str,
            object_pairs_hook=JsonObject,
            parse_constant=_reject_constant,
            parse_int=_parse_json_int,
        )
    except RecursionError:
        raise JsonError("too many nested JSON values") from None
    except (json.JSONDecodeError, ValueError) as error:
        raise JsonError(f"invalid JSON: {error}") from None
    if "\\u" in text_str:
        _check_surrogates(parsed)
    return parsed


def json_string(text: str) -> str:
    """Gets the JSON text of the string, which escapes only what JSON must."""
    return encode_basestring(text)


def fail(message: str) -> NoReturn:
    """Fails to read a value from JSON with the `message`."""
    raise JsonError(message)


def expect_object(j: Any, name: str) -> JsonObject:
    """Gets the JSON object `j` of a value of the type with the `name`."""
    if not isinstance(j, JsonObject):
        fail(f"expected a `{name}` as an object, got {describe(j)}")
    return j


def expect_list(j: Any, what: str) -> list[Any]:
    """Gets the JSON array `j` of a value that is `what`."""
    if type(j) is not list:
        fail(f"expected {what} as an array, got {describe(j)}")
    result: list[Any] = j
    return result


def expect_str(j: Any, what: str) -> str:
    """Gets the JSON string `j` of a value that is `what`."""
    if type(j) is not str:
        fail(f"expected {what} as a string, got {describe(j)}")
    result: str = j
    return result


def describe(j: Any) -> str:
    """Describes the JSON value `j` for an error."""
    if isinstance(j, JsonObject):
        return "an object"
    if type(j) is list:
        return "an array"
    if j is None:
        return "null"
    if type(j) is bool:
        return "a bool"
    if type(j) is str:
        return f"the string {json_string(j)}"
    return f"the number {j!r}"


def enter_level(levels: int, name: str) -> None:
    """Checks that a struct, a message or a variant with the `name` fits in the `levels` left."""
    if levels < 1:
        fail(f"a `{name}` nests more than {MAX_NESTED_LEVELS} levels")


def check_repeated(seen: set[str], key: str, name: str) -> None:
    """Checks the field or the case `key` of the type with the `name` wasn't read yet."""
    if key in seen:
        fail(f"a repeated field `{key}` of a `{name}`")
    seen.add(key)


def object_start(out: list[str]) -> int:
    """Starts a JSON object whose entries each start with a `,`. Returns where they start."""
    return len(out)


def object_end(out: list[str], start: int) -> None:
    """Ends the JSON object whose entries start at `start`, turning the first `,` into `{`."""
    if len(out) == start:
        out.append("{}")
    else:
        out[start] = "{" + out[start][1:]
        out.append("}")
