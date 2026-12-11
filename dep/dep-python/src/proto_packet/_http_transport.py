"""The transport of the calls of a client over HTTP, to the ASGI application of their service."""

from __future__ import annotations

import asyncio
import http.client
import urllib.error
import urllib.request
from collections.abc import Mapping

from proto_packet._client import ClientError, ClientErrorKind, Transport
from proto_packet._service import Format, ServiceError, ServiceErrorReason


class HttpTransport(Transport):
    """A transport that calls a service over HTTP, like `asgi_app` serves it.

    - Each call is a `POST` of its request to `{url}/{name}/{call}`, with the media type of its format.
    - An error is the reason of its status, with the body after its reason phrase as its message.
    - A status that isn't a reason is a `TRANSPORT` error, & so is any status but 200 that isn't an error.
    - A call is made with `urllib` in a thread, so it doesn't block the event loop.
    """

    __slots__ = ("_format", "_headers", "_opener", "_url")

    def __init__(
        self, url: str, *, opener: urllib.request.OpenerDirector | None = None
    ) -> None:
        """Creates a transport of the services at the `url`. (ex: `https://example.com/api`)

        - The calls are made with the `opener`, which is `urllib`'s default one without it.
        """
        self._url: str = url.rstrip("/")
        self._opener: urllib.request.OpenerDirector = (
            urllib.request.build_opener() if opener is None else opener
        )
        self._headers: Mapping[str, str] = {}
        self._format: Format = Format.BINARY

    @property
    def format(self) -> Format:
        return self._format

    def with_header(self, name: str, value: str) -> HttpTransport:
        """Gets a copy of the transport that sends the header with the `name` & the `value` with every call.

        - A header of the same name is replaced. (ex: `Authorization`)
        """
        transport: HttpTransport = self._copy()
        transport._headers = {**self._headers, name: value}
        return transport

    def with_format(self, format: Format) -> HttpTransport:
        """Gets a copy of the transport that makes its calls in the `format`, which is binary by default."""
        transport: HttpTransport = self._copy()
        transport._format = format
        return transport

    def _copy(self) -> HttpTransport:
        """Gets a copy of the transport."""
        transport: HttpTransport = HttpTransport(self._url, opener=self._opener)
        transport._headers = self._headers
        transport._format = self._format
        return transport

    async def call(self, service: str, call: str, request: bytes) -> bytes:
        url: str = f"{self._url}/{service}/{call}"
        return await asyncio.to_thread(self._post, url, request)

    def _post(self, url: str, request: bytes) -> bytes:
        """Posts the `request` to the `url`. Gets the body of the response."""
        headers: dict[str, str] = {
            **self._headers,
            "Content-Type": self._format.media_type,
        }
        http_request = urllib.request.Request(
            url, data=request, headers=headers, method="POST"
        )
        try:
            with self._opener.open(http_request) as response:
                status: int = response.status
                body: bytes = response.read()
        except urllib.error.HTTPError as error:
            with error:
                body = error.read()
            raise _status_error(error.code, body) from error
        except (OSError, http.client.HTTPException) as error:
            raise ClientError(ClientErrorKind.TRANSPORT, str(error)) from error
        if status != 200:
            raise _status_error(status, body)
        return body


def _status_error(status: int, body: bytes) -> ClientError:
    """Gets the error of a response with the `status` & the `body`, which isn't a success."""
    reason: ServiceErrorReason | None = ServiceErrorReason.from_status_code(status)
    if reason is None:
        message: str = f"unexpected status: {status}"
        return ClientError(ClientErrorKind.TRANSPORT, message)
    try:
        text: str | None = body.decode()
    except UnicodeDecodeError:
        text = None
    prefix: str = f"{reason.reason_phrase}: "
    if text is None or not text.startswith(prefix):
        return ClientError.from_service_error(ServiceError(reason))
    return ClientError.from_service_error(ServiceError(reason, text[len(prefix) :]))
