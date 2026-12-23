"""The clients of generated code: the transports of their calls and their errors."""

from __future__ import annotations

import abc
import dataclasses
import enum

from proto_packet._codec import Codec
from proto_packet._errors import DecodeError, EncodeError, JsonError
from proto_packet._packet import (
    decode_value,
    encode_value,
    json_value,
    read_json_value,
)
from proto_packet._service import Format, Service, ServiceError, ServiceErrorReason


class ClientErrorKind(enum.Enum):
    """The kind of a client error, whose value is how its message starts."""

    INVALID_REQUEST = "invalid request"
    """The request can't be encoded."""

    TRANSPORT = "transport error"
    """The call didn't reach the service, or its response didn't come back."""

    SERVICE = "service error"
    """The service answered with an error."""

    INVALID_RESPONSE = "invalid response"
    """The response can't be decoded."""


class ClientError(Exception):
    """An error of a call of a client. (ex: `transport error: unexpected status: 418`)

    - The exception that caused it, if any, is its `__cause__`.
    """

    kind: ClientErrorKind
    """What went wrong."""

    service_error: ServiceError | None
    """The error the service answered with, for a `SERVICE` error."""

    def __init__(
        self,
        kind: ClientErrorKind,
        message: str,
        service_error: ServiceError | None = None,
    ) -> None:
        super().__init__(f"{kind.value}: {message}")
        self.kind = kind
        self.service_error = service_error

    @classmethod
    def from_service_error(cls, error: ServiceError) -> ClientError:
        """Creates a `SERVICE` error of the `error` the service answered with."""
        return cls(ClientErrorKind.SERVICE, str(error), error)


class Transport(abc.ABC):
    """A transport of the calls of a client, which sends a call to its service and gets its
    response.

    - The request and the response are in the format of the transport.
    """

    __slots__ = ()

    @property
    def format(self) -> Format:
        """The format of the requests and the responses, which is binary unless the transport says."""
        return Format.BINARY

    @abc.abstractmethod
    async def call(self, service: str, call: str, request: bytes) -> bytes:
        """Calls the `call` of the `service` with the `request`. (ex: `services.Greeter` and
        `greet`)

        Gets the response.

        - Raises a `TRANSPORT` `ClientError` if the call didn't reach the service, or its response didn't come back.
        - Raises a `SERVICE` `ClientError` if the service answered with an error.
        """


@dataclasses.dataclass(frozen=True, slots=True)
class LocalTransport[C](Transport):
    """A transport that calls a service in this process, with the same context for every call.

    - A call of another service is `NOT_FOUND`.
    - Any exception of the call that isn't a `ServiceError` is raised as it is.
    """

    service: Service[C]
    """The service of the calls."""

    context: C
    """The context of every call."""

    format: Format = Format.BINARY
    """The format of the requests and the responses."""

    async def call(self, service: str, call: str, request: bytes) -> bytes:
        if service != self.service.NAME:
            not_found = ServiceError(ServiceErrorReason.NOT_FOUND)
            raise ClientError.from_service_error(not_found)
        try:
            return await self.service.handle(self.context, call, self.format, request)
        except ServiceError as error:
            raise ClientError.from_service_error(error) from error


async def make_call[Q, R](
    transport: Transport,
    service: str,
    call: str,
    request_codec: Codec[Q],
    response_codec: Codec[R],
    request: Q,
) -> R:
    """Makes the `call` of the `service` with the `request` through the `transport`.

    - The request is encoded with the `request_codec`, and the response decoded with the other.
    - The request and the response are in the format of the `transport`.
    - Raises an `INVALID_REQUEST` `ClientError` if the `request` can't be encoded.
    - Raises an `INVALID_RESPONSE` `ClientError` if the response isn't a value of the type.
    """
    format: Format = transport.format
    try:
        match format:
            case Format.BINARY:
                encoded: bytes = encode_value(request_codec, request)
            case Format.JSON:
                encoded = json_value(request_codec, request).encode()
            case _:
                raise ClientError(
                    ClientErrorKind.INVALID_REQUEST,
                    f"unsupported format: {format!r}",
                )
    except EncodeError as error:
        raise ClientError(ClientErrorKind.INVALID_REQUEST, str(error)) from error
    response: bytes = await transport.call(service, call, encoded)
    try:
        match format:
            case Format.BINARY:
                return decode_value(response_codec, response)
            case Format.JSON:
                return read_json_value(response_codec, response)
            case _:
                raise ClientError(
                    ClientErrorKind.INVALID_RESPONSE,
                    f"unsupported format: {format!r}",
                )
    except (DecodeError, JsonError) as error:
        raise ClientError(ClientErrorKind.INVALID_RESPONSE, str(error)) from error
