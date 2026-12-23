"""The services of generated code: their formats, their errors and the calls they handle."""

from __future__ import annotations

import abc
import enum
import http
from collections.abc import Awaitable, Callable
from typing import ClassVar

from proto_packet._codec import Codec
from proto_packet._errors import DecodeError, EncodeError, JsonError
from proto_packet._packet import (
    decode_value,
    encode_value,
    json_value,
    read_json_value,
)


class Format(enum.Enum):
    """The format of the request and the response of a call, whose value is its name."""

    BINARY = "binary"
    """The binary encoding, which is the default."""

    JSON = "json"
    """JSON, as `to_json` writes it and `from_json` reads it."""

    @classmethod
    def from_name(cls, name: str) -> Format | None:
        """Gets the format with the `name`. (ex: `json`)"""
        try:
            return cls(name)
        except ValueError:
            return None

    @classmethod
    def from_media_type(cls, media_type: str) -> Format | None:
        """Gets the format with the `media_type`. (ex: `application/json; charset=utf-8`)

        - The parameters of the media type are ignored, and so is its case.
        """
        essence: str = media_type.partition(";")[0].strip()
        if not essence.isascii():
            return None
        essence = essence.lower()
        for format in cls:
            if format.media_type == essence:
                return format
        return None

    @property
    def media_type(self) -> str:
        """The media type. (ex: `application/json`)"""
        match self:
            case Format.BINARY:
                return "application/octet-stream"
            case Format.JSON:
                return "application/json"


class ServiceErrorReason(enum.Enum):
    """The reason for a service error, which is an HTTP status."""

    BAD_REQUEST = 400
    """400 Bad Request."""

    UNAUTHORIZED = 401
    """401 Unauthorized."""

    FORBIDDEN = 403
    """403 Forbidden."""

    NOT_FOUND = 404
    """404 Not Found."""

    METHOD_NOT_ALLOWED = 405
    """405 Method Not Allowed."""

    REQUEST_TIMEOUT = 408
    """408 Request Timeout."""

    CONFLICT = 409
    """409 Conflict."""

    UNSUPPORTED_MEDIA_TYPE = 415
    """415 Unsupported Media Type."""

    TOO_MANY_REQUESTS = 429
    """429 Too Many Requests."""

    INTERNAL_SERVER_ERROR = 500
    """500 Internal Server Error."""

    NOT_IMPLEMENTED = 501
    """501 Not Implemented."""

    BAD_GATEWAY = 502
    """502 Bad Gateway."""

    SERVICE_UNAVAILABLE = 503
    """503 Service Unavailable."""

    GATEWAY_TIMEOUT = 504
    """504 Gateway Timeout."""

    @classmethod
    def from_status_code(cls, status_code: int) -> ServiceErrorReason | None:
        """Gets the reason with the HTTP `status_code`. (ex: `404`)"""
        try:
            return cls(status_code)
        except ValueError:
            return None

    @property
    def status_code(self) -> int:
        """The HTTP status code. (ex: `404`)"""
        status_code: int = self.value
        return status_code

    @property
    def reason_phrase(self) -> str:
        """The HTTP reason phrase. (ex: `Not Found`)"""
        return http.HTTPStatus(self.value).phrase

    def __str__(self) -> str:
        return f"{self.status_code} {self.reason_phrase}"


class ServiceError(Exception):
    """An error of a call of a service. (ex: `400 Bad Request: why`)"""

    reason: ServiceErrorReason
    """Why the call failed."""

    message: str | None
    """The message, which says more than the reason. (ex: why a request is bad)"""

    def __init__(self, reason: ServiceErrorReason, message: str | None = None) -> None:
        super().__init__(str(reason) if message is None else f"{reason}: {message}")
        self.reason = reason
        self.message = message


class Service[C](abc.ABC):
    """A service that a transport can serve, which handles a call with its encoded request.

    - The generated code implements this for a wrapper of the class of a service.
    - The wrapper of a `Greeter` is a `GreeterService`.
    - A call has a context of the type `C`, which the transport gives it. (ex: the user who made it)
    - The request and the response are encoded like any other value, with no length.
    - They can also be JSON.
    """

    __slots__ = ()

    NAME: ClassVar[str]
    """The name of the service, which is its mod path and its type name. (ex: `services.Greeter`)"""

    CALLS: ClassVar[tuple[str, ...]]
    """The names of the calls."""

    @abc.abstractmethod
    async def handle(
        self, context: C, call: str, format: Format, request: bytes
    ) -> bytes:
        """Handles the `call` with its `context` and the `request` in the `format`.

        Gets the response in that format.

        - Raises `ServiceError` if there is no such call, the request is invalid, or the call fails.
        - Any other exception of the call is raised as it is.
        """


def decode_request[T](codec: Codec[T], format: Format, request: bytes) -> T:
    """Decodes the `request` of a call in the `format` with the `codec`.

    - Raises a `BAD_REQUEST` `ServiceError` if the `request` isn't a value of the type.
    - Raises an `UNSUPPORTED_MEDIA_TYPE` `ServiceError` if the `format` isn't supported.
    """
    try:
        match format:
            case Format.BINARY:
                return decode_value(codec, request)
            case Format.JSON:
                return read_json_value(codec, request)
            case _:
                raise ServiceError(ServiceErrorReason.UNSUPPORTED_MEDIA_TYPE)
    except (DecodeError, JsonError) as error:
        raise ServiceError(ServiceErrorReason.BAD_REQUEST, str(error)) from None


def encode_response[T](codec: Codec[T], format: Format, response: T) -> bytes:
    """Encodes the `response` of a call in the `format` with the `codec`.

    - Raises an `INTERNAL_SERVER_ERROR` `ServiceError` if the `response` can't be encoded.
    - Raises an `UNSUPPORTED_MEDIA_TYPE` `ServiceError` if the `format` isn't supported.
    """
    try:
        match format:
            case Format.BINARY:
                return encode_value(codec, response)
            case Format.JSON:
                return json_value(codec, response).encode()
            case _:
                raise ServiceError(ServiceErrorReason.UNSUPPORTED_MEDIA_TYPE)
    except EncodeError:
        raise ServiceError(ServiceErrorReason.INTERNAL_SERVER_ERROR) from None


async def handle_call[C, Q, R](
    method: Callable[[C, Q], Awaitable[R]],
    request_codec: Codec[Q],
    response_codec: Codec[R],
    context: C,
    format: Format,
    request: bytes,
) -> bytes:
    """Handles a call by the `method` of a service, with its `context` and the `request` in the `format`.

    - The request is decoded with the `request_codec`, and the response encoded with the other.
    """
    decoded: Q = decode_request(request_codec, format, request)
    response: R = await method(context, decoded)
    return encode_response(response_codec, format, response)
