"""The transport of the calls of a client over HTTP, to the ASGI application of their service."""

from __future__ import annotations

import asyncio
import http.client
import math
import urllib.error
import urllib.parse
import urllib.request
from collections.abc import Mapping
from typing import Any, Final

from proto_packet._client import ClientError, ClientErrorKind, Transport
from proto_packet._service import Format, ServiceError, ServiceErrorReason

DEFAULT_TIMEOUT: Final[float] = 30.0
"""The default HTTP call timeout in seconds."""

DEFAULT_MAX_RESPONSE_BYTES: Final[int] = 64 * 1024 * 1024
"""The default maximum response body size in bytes."""

_CHUNK_SIZE: Final[int] = 8 * 1024
_HEADER_SEPARATORS: Final[frozenset[str]] = frozenset('()<>@,;:\\"/[]?={}')


def _default_opener() -> urllib.request.OpenerDirector:
    """Creates an opener with only HTTP and HTTPS handlers and no redirects."""
    opener = urllib.request.OpenerDirector()
    opener.add_handler(urllib.request.HTTPHandler())
    opener.add_handler(urllib.request.HTTPSHandler())
    opener.add_handler(urllib.request.HTTPDefaultErrorHandler())
    opener.add_handler(urllib.request.HTTPErrorProcessor())
    return opener


def _validate_url(url: str) -> urllib.parse.SplitResult:
    """Validates that the base URL is an absolute HTTP or HTTPS URL."""
    parts = urllib.parse.urlsplit(url)
    if parts.scheme not in ("http", "https") or not parts.netloc:
        raise ValueError("base URL must be an absolute http or https URL")
    return parts


def _validate_segment(segment: str, label: str) -> None:
    """Checks that a URL path segment is safe and free of separators or control chars."""
    if not segment or segment in (".", ".."):
        raise ClientError(ClientErrorKind.TRANSPORT, f"invalid {label} segment")
    for ch in segment:
        code: int = ord(ch)
        if ch in "/\\?#%" or code <= 0x1F or code == 0x7F:
            raise ClientError(ClientErrorKind.TRANSPORT, f"invalid {label} segment")


def _validate_header(name: str, value: str) -> None:
    """Validates an HTTP header name and value against injection and control characters."""
    if not name or any(
        ord(ch) <= 0x20 or ord(ch) >= 0x7F or ch in _HEADER_SEPARATORS for ch in name
    ):
        raise ValueError(f"invalid header name: {name!r}")
    if any((ord(ch) < 0x20 and ch != "\t") or ord(ch) == 0x7F for ch in value):
        raise ValueError("invalid header value")


class HttpTransport(Transport):
    """A transport that calls a service over HTTP, like `asgi_app` serves it.

    - Each call is a `POST` of its request to `{url}/{name}/{call}`, with the media type of its format.
    - An error is the reason of its status, with the body after its reason phrase as its message.
    - A status that isn't a reason is a `TRANSPORT` error, and so is any status but 200 that isn't an error.
    - A call is made with `urllib` in a thread, so it doesn't block the event loop.
    """

    __slots__ = (
        "_format",
        "_headers",
        "_max_response_bytes",
        "_opener",
        "_timeout",
        "_url",
        "_url_parts",
    )

    def __init__(
        self,
        url: str,
        *,
        opener: urllib.request.OpenerDirector | None = None,
        timeout: float | None = DEFAULT_TIMEOUT,
        max_response_bytes: int = DEFAULT_MAX_RESPONSE_BYTES,
    ) -> None:
        """Creates a transport of the services at the `url`. (ex: `https://example.com/api`)

        - Without `opener`, uses an HTTP/HTTPS-only opener with redirects disabled.
        """
        self._url_parts: urllib.parse.SplitResult = _validate_url(url)
        if timeout is not None and (not math.isfinite(timeout) or timeout <= 0):
            raise ValueError("timeout must be a positive finite number or None")
        if max_response_bytes < 0:
            raise ValueError("max_response_bytes must not be negative")
        self._url: str = url
        self._opener: urllib.request.OpenerDirector = (
            _default_opener() if opener is None else opener
        )
        self._headers: Mapping[str, str] = {}
        self._format: Format = Format.BINARY
        self._timeout: float | None = timeout
        self._max_response_bytes: int = max_response_bytes

    @property
    def format(self) -> Format:
        return self._format

    @property
    def timeout(self) -> float | None:
        return self._timeout

    @property
    def max_response_bytes(self) -> int:
        return self._max_response_bytes

    def with_header(self, name: str, value: str) -> HttpTransport:
        """Gets a copy of the transport that sends the header with the `name` and the `value` with every call.

        - A header of the same name (ignoring ASCII case) is replaced. (ex: `Authorization`)
        """
        _validate_header(name, value)
        lower: str = name.lower()
        updated: dict[str, str] = {
            k: v for k, v in self._headers.items() if k.lower() != lower
        }
        updated[name] = value
        transport: HttpTransport = self._copy()
        transport._headers = updated
        return transport

    def with_format(self, format: Format) -> HttpTransport:
        """Gets a copy of the transport that makes its calls in the `format`, which is binary by default."""
        if not isinstance(format, Format):
            raise ValueError(f"unsupported format: {format!r}")
        transport: HttpTransport = self._copy()
        transport._format = format
        return transport

    def with_timeout(self, timeout: float | None) -> HttpTransport:
        """Gets a copy of the transport with the HTTP timeout in seconds, or `None`."""
        if timeout is not None and (not math.isfinite(timeout) or timeout <= 0):
            raise ValueError("timeout must be a positive finite number or None")
        transport: HttpTransport = self._copy()
        transport._timeout = timeout
        return transport

    def with_max_response_bytes(self, max_response_bytes: int) -> HttpTransport:
        """Gets a copy of the transport with the maximum response body size in bytes."""
        if max_response_bytes < 0:
            raise ValueError("max_response_bytes must not be negative")
        transport: HttpTransport = self._copy()
        transport._max_response_bytes = max_response_bytes
        return transport

    def _copy(self) -> HttpTransport:
        """Gets a copy of the transport."""
        transport: HttpTransport = HttpTransport(
            self._url,
            opener=self._opener,
            timeout=self._timeout,
            max_response_bytes=self._max_response_bytes,
        )
        transport._headers = self._headers
        transport._format = self._format
        return transport

    async def call(self, service: str, call: str, request: bytes) -> bytes:
        _validate_segment(service, "service")
        _validate_segment(call, "call")
        base_path: str = self._url_parts.path.rstrip("/")
        path: str = f"{base_path}/{service}/{call}"
        url: str = urllib.parse.urlunsplit(
            (
                self._url_parts.scheme,
                self._url_parts.netloc,
                path,
                self._url_parts.query,
                self._url_parts.fragment,
            )
        )
        return await asyncio.to_thread(self._post, url, request)

    def _post(self, url: str, request: bytes) -> bytes:
        """Posts the `request` to the `url`. Gets the body of the response."""
        headers: dict[str, str] = {
            **self._headers,
            "Content-Type": self._format.media_type,
        }
        try:
            http_request = urllib.request.Request(
                url, data=request, headers=headers, method="POST"
            )
            opened = (
                self._opener.open(http_request)
                if self._timeout is None
                else self._opener.open(http_request, timeout=self._timeout)
            )
            with opened as response:
                status: int = response.status
                body: bytes = _read_bounded(response, self._max_response_bytes)
        except urllib.error.HTTPError as error:
            with error:
                body = _read_bounded(error, self._max_response_bytes)
            raise _status_error(error.code, body) from error
        except ClientError:
            raise
        except (OSError, http.client.HTTPException, ValueError) as error:
            raise ClientError(ClientErrorKind.TRANSPORT, str(error)) from error
        if status != 200:
            raise _status_error(status, body)
        return body


def _read_bounded(response: Any, limit: int) -> bytes:
    """Reads an HTTP response body up to `limit` bytes."""
    headers: Any = getattr(response, "headers", None)
    if headers is not None:
        raw_length: Any = headers.get("Content-Length")
        if raw_length is not None:
            try:
                if int(str(raw_length).strip()) > limit:
                    raise ClientError(
                        ClientErrorKind.TRANSPORT,
                        f"response exceeds limit of {limit} bytes",
                    )
            except ValueError:
                pass
    buf: bytearray = bytearray()
    while True:
        chunk: bytes = response.read(_CHUNK_SIZE)
        if not chunk:
            break
        if len(buf) + len(chunk) > limit:
            raise ClientError(
                ClientErrorKind.TRANSPORT,
                f"response exceeds limit of {limit} bytes",
            )
        buf += chunk
    return bytes(buf)


def _status_error(status: int, body: bytes) -> ClientError:
    """Gets the error of a response with the `status` and the `body`, which isn't a success."""
    reason: ServiceErrorReason | None = ServiceErrorReason.from_status_code(status)
    if reason is None:
        message: str = f"unexpected status: {status}"
        return ClientError(ClientErrorKind.TRANSPORT, message)
    if not body:
        return ClientError.from_service_error(ServiceError(reason))
    try:
        text: str = body.decode("utf-8")
    except UnicodeDecodeError:
        return ClientError.from_service_error(ServiceError(reason))
    prefix: str = f"{reason.reason_phrase}: "
    if text.startswith(prefix):
        return ClientError.from_service_error(ServiceError(reason, text[len(prefix) :]))
    if text == reason.reason_phrase:
        return ClientError.from_service_error(ServiceError(reason))
    return ClientError.from_service_error(ServiceError(reason, text))
