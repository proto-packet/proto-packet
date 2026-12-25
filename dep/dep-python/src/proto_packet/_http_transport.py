"""The transport of the calls of a client over HTTP, to the ASGI application of their service."""

from __future__ import annotations

import asyncio
import collections
import concurrent.futures
import contextvars
import copy
import functools
import http.client
import math
import os
import select
import socket
import sys
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
import weakref
from collections.abc import Callable, Mapping
from typing import TYPE_CHECKING, Any, Final

from proto_packet._client import ClientError, ClientErrorKind, Transport
from proto_packet._service import Format, ServiceError, ServiceErrorReason

if TYPE_CHECKING:
    import ssl

DEFAULT_TIMEOUT: Final[float] = 30.0
"""The default HTTP call timeout in seconds."""

DEFAULT_MAX_RESPONSE_BYTES: Final[int] = 64 * 1024 * 1024
"""The default maximum response body size in bytes."""

DEFAULT_MAX_CONNECTIONS: Final[int] = 100
"""The default maximum number of connections, and so of calls at once."""

_CHUNK_SIZE: Final[int] = 8 * 1024
_HEADER_SEPARATORS: Final[frozenset[str]] = frozenset('()<>@,;:\\"/[]?={}')

_USER_AGENT: Final[str] = (
    f"Python-urllib/{sys.version_info.major}.{sys.version_info.minor}"
)
"""The user agent that `urllib` sends too, for the calls with an `opener`."""

_MAX_IDLE_SECONDS: Final[float] = 4.0
"""How long an idle connection is kept, which is less than the 5 seconds after which uvicorn closes it."""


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


def _ssl_context() -> ssl.SSLContext:
    """Creates the context of HTTPS connections, which checks the certificate of the server."""
    import ssl

    context: ssl.SSLContext = ssl.create_default_context()
    context.set_alpn_protocols(["http/1.1"])
    return context


def _is_readable(connection: http.client.HTTPConnection) -> bool:
    """Checks if the idle `connection` has something to read, such as its end."""
    if sys.platform == "win32":
        return bool(select.select([connection.sock], [], [], 0)[0])
    poll = select.poll()
    poll.register(connection.sock, select.POLLIN)
    return bool(poll.poll(0))


def _close_all(
    idle: collections.deque[tuple[float, http.client.HTTPConnection]],
) -> None:
    """Closes and removes the `idle` connections."""
    while idle:
        idle.pop()[1].close()


class _Pool:
    """The threads that make the calls of a transport, and the connections they keep open.

    - A forked process starts over, since it has no threads and must not use the connections of its parent.
    """

    __slots__ = (
        "__weakref__",
        "_idle",
        "_lock",
        "_max_connections",
        "_process",
        "_threads",
    )

    def __init__(self, max_connections: int) -> None:
        """Creates the pool."""
        self._max_connections: int = max_connections
        self._idle: collections.deque[tuple[float, http.client.HTTPConnection]] = (
            collections.deque()
        )
        self._start()
        weakref.finalize(self, _close_all, self._idle)

    def _start(self) -> None:
        """Starts without a thread and without a connection."""
        self._process: int = os.getpid()
        self._lock = threading.Lock()
        self._threads = concurrent.futures.ThreadPoolExecutor(
            self._max_connections, "proto-packet"
        )
        _close_all(self._idle)

    async def run(self, call: Callable[[], bytes]) -> bytes:
        """Runs the `call` in a thread."""
        if self._process != os.getpid():
            self._start()
        run = functools.partial(contextvars.copy_context().run, call)
        return await asyncio.get_running_loop().run_in_executor(self._threads, run)

    def take(self) -> http.client.HTTPConnection | None:
        """Takes the connection that was used last, or gets `None` if there is none that still works."""
        while True:
            with self._lock:
                if not self._idle:
                    return None
                since, connection = self._idle.pop()
            is_old: bool = time.monotonic() - since >= _MAX_IDLE_SECONDS
            if not is_old and not _is_readable(connection):
                return connection
            connection.close()

    def keep(self, connection: http.client.HTTPConnection) -> None:
        """Keeps the open `connection` for the next call, and closes the ones that were idle for too long."""
        now: float = time.monotonic()
        with self._lock:
            self._idle.append((now, connection))
            while self._idle and now - self._idle[0][0] >= _MAX_IDLE_SECONDS:
                self._idle.popleft()[1].close()


class HttpTransport(Transport):
    """A transport that calls a service over HTTP, like `asgi_app` serves it.

    - Each call is a `POST` of its request to `{url}/{name}/{call}`, with the media type of its format.
    - An error is the reason of its status, with the body after its reason phrase as its message.
    - A status that isn't a reason is a `TRANSPORT` error, and so is any status but 200 that isn't an error.
    - A call is made in a thread, so it doesn't block the event loop.
    - A connection is kept open for the next call, of the transport or of one of its copies.
    """

    __slots__ = (
        "_format",
        "_headers",
        "_max_response_bytes",
        "_opener",
        "_pool",
        "_ssl_context",
        "_timeout",
        "_url_parts",
    )

    def __init__(
        self,
        url: str,
        *,
        opener: urllib.request.OpenerDirector | None = None,
        timeout: float | None = DEFAULT_TIMEOUT,
        max_response_bytes: int = DEFAULT_MAX_RESPONSE_BYTES,
        max_connections: int = DEFAULT_MAX_CONNECTIONS,
    ) -> None:
        """Creates a transport of the services at the `url`. (ex: `https://example.com/api`)

        - It makes `max_connections` calls at once, and any more wait for one of them to end.
        - Without an `opener`, no redirect is followed.
        - An `opener` makes each call on a connection of its own.
        """
        self._url_parts: urllib.parse.SplitResult = _validate_url(url)
        if timeout is not None and (not math.isfinite(timeout) or timeout <= 0):
            raise ValueError("timeout must be a positive finite number or None")
        if max_response_bytes < 0:
            raise ValueError("max_response_bytes must not be negative")
        if max_connections < 1:
            raise ValueError("max_connections must be positive")
        self._opener: urllib.request.OpenerDirector | None = opener
        self._ssl_context: ssl.SSLContext | None = (
            _ssl_context()
            if opener is None and self._url_parts.scheme == "https"
            else None
        )
        self._pool: _Pool = _Pool(max_connections)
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
        transport: HttpTransport = copy.copy(self)
        transport._headers = updated
        return transport

    def with_format(self, format: Format) -> HttpTransport:
        """Gets a copy of the transport that makes its calls in the `format`, which is binary by default."""
        if not isinstance(format, Format):
            raise ValueError(f"unsupported format: {format!r}")
        transport: HttpTransport = copy.copy(self)
        transport._format = format
        return transport

    def with_timeout(self, timeout: float | None) -> HttpTransport:
        """Gets a copy of the transport with the HTTP timeout in seconds, or `None`."""
        if timeout is not None and (not math.isfinite(timeout) or timeout <= 0):
            raise ValueError("timeout must be a positive finite number or None")
        transport: HttpTransport = copy.copy(self)
        transport._timeout = timeout
        return transport

    def with_max_response_bytes(self, max_response_bytes: int) -> HttpTransport:
        """Gets a copy of the transport with the maximum response body size in bytes."""
        if max_response_bytes < 0:
            raise ValueError("max_response_bytes must not be negative")
        transport: HttpTransport = copy.copy(self)
        transport._max_response_bytes = max_response_bytes
        return transport

    async def call(self, service: str, call: str, request: bytes) -> bytes:
        _validate_segment(service, "service")
        _validate_segment(call, "call")
        base_path: str = self._url_parts.path.rstrip("/")
        path: str = f"{base_path}/{service}/{call}"
        return await self._pool.run(functools.partial(self._post, path, request))

    def _post(self, path: str, request: bytes) -> bytes:
        """Posts the `request` to the `path`. Gets the body of the response."""
        headers: dict[str, str] = {
            name.capitalize(): value for name, value in self._headers.items()
        }
        headers.pop("Transfer-encoding", None)
        headers["Content-length"] = str(len(request))
        headers["Content-type"] = self._format.media_type
        try:
            status, body = (
                self._send(path, headers, request)
                if self._opener is None
                else self._open(self._opener, path, headers, request)
            )
        except (OSError, http.client.HTTPException, ValueError) as error:
            raise ClientError(ClientErrorKind.TRANSPORT, str(error)) from error
        if status != 200:
            raise _status_error(status, body)
        return body

    def _send(
        self, path: str, headers: Mapping[str, str], request: bytes
    ) -> tuple[int, bytes]:
        """Posts the `request` on a kept connection, or on a new one. Gets the status and the body."""
        query: str = self._url_parts.query
        target: str = f"{path}?{query}" if query else path
        timeout: float | None = (
            socket.getdefaulttimeout() if self._timeout is None else self._timeout
        )
        connection: http.client.HTTPConnection | None = self._pool.take()
        if connection is None:
            connection = self._connect(timeout)
        else:
            connection.sock.settimeout(timeout)
        try:
            connection.request(
                "POST", target, request, {"User-agent": _USER_AGENT, **headers}
            )
            with connection.getresponse() as response:
                status: int = response.status
                body: bytes = _read_bounded(response, self._max_response_bytes)
        except BaseException:
            connection.close()
            raise
        # an interim status has another response after it, which isn't the one of the next call
        if status < 200 or connection.sock is None:
            connection.close()
        else:
            self._pool.keep(connection)
        return status, body

    def _connect(self, timeout: float | None) -> http.client.HTTPConnection:
        """Creates a connection to the server, which its first request opens."""
        host: str = self._url_parts.netloc
        if self._ssl_context is None:
            return http.client.HTTPConnection(host, timeout=timeout)
        return http.client.HTTPSConnection(
            host, timeout=timeout, context=self._ssl_context
        )

    def _open(
        self,
        opener: urllib.request.OpenerDirector,
        path: str,
        headers: Mapping[str, str],
        request: bytes,
    ) -> tuple[int, bytes]:
        """Posts the `request` with the `opener`. Gets the status and the body."""
        url: str = self._url_parts._replace(path=path).geturl()
        http_request = urllib.request.Request(
            url, data=request, headers=dict(headers), method="POST"
        )
        try:
            opened = (
                opener.open(http_request)
                if self._timeout is None
                else opener.open(http_request, timeout=self._timeout)
            )
        except urllib.error.HTTPError as error:
            with error:
                return error.code, _read_bounded(error, self._max_response_bytes)
        with opened as response:
            return response.status, _read_bounded(response, self._max_response_bytes)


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
    missing: int | None = getattr(response, "length", None)
    if missing:
        raise http.client.IncompleteRead(bytes(buf), missing)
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
