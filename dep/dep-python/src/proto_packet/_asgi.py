"""The ASGI application of a service, which serves its calls over HTTP."""

from __future__ import annotations

from collections.abc import Awaitable, Callable, Coroutine, MutableMapping
from typing import Any, Final

from proto_packet._service import Format, Service, ServiceError, ServiceErrorReason

type Scope = MutableMapping[str, Any]
type AsgiMessage = MutableMapping[str, Any]
type Receive = Callable[[], Awaitable[AsgiMessage]]
type Send = Callable[[AsgiMessage], Awaitable[None]]
type AsgiApp = Callable[[Scope, Receive, Send], Coroutine[Any, Any, None]]

_FORMAT_PARAM: Final = "fmt"
"""The query parameter with the name of the format of a call."""

_TEXT: Final = b"text/plain; charset=utf-8"
"""The media type of the body of an error."""

DEFAULT_BODY_LIMIT: Final = 2 * 1024 * 1024
"""The most bytes of a request that `asgi_app` reads by default, which is axum's default."""


def asgi_app(service: Service, *, body_limit: int = DEFAULT_BODY_LIMIT) -> AsgiApp:
    """Creates the ASGI application of the `service`.

    - Each call is a `POST` to `/{name}/{call}`. (ex: `/services.Greeter/greet`)
    - Another path is `NOT_FOUND`, & another method is `METHOD_NOT_ALLOWED`.
    - The request is the body, & so is the response.
    - The `Content-Type` of the request is the format of the request & the response.
    - The `fmt` query parameter is the format when it is given. (ex: `?fmt=json`)
    - The format is binary without either.
    - A format that isn't supported is `UNSUPPORTED_MEDIA_TYPE`.
    - An error is its HTTP status, with its reason phrase & its message as the body.
    - Any other exception is a 500 without its message, & is raised again for the server to log.
    - A request of more than `body_limit` bytes is `413 Content Too Large`.
    - The lifespan events are completed, & any other scope is ignored.
    """
    calls: dict[str, str] = {f"/{service.NAME}/{call}": call for call in service.CALLS}

    async def app(scope: Scope, receive: Receive, send: Send) -> None:
        match scope["type"]:
            case "http":
                call: str | None = calls.get(scope["path"])
                await _serve(service, call, body_limit, scope, receive, send)
            case "lifespan":
                await _lifespan(receive, send)

    return app


async def _serve(
    service: Service,
    call: str | None,
    body_limit: int,
    scope: Scope,
    receive: Receive,
    send: Send,
) -> None:
    """Serves the HTTP request of the `scope` with the `call` of the `service`, if it is one.

    - The request has at most `body_limit` bytes.
    """
    if call is None:
        await _send_error(send, ServiceError(ServiceErrorReason.NOT_FOUND))
        return
    if scope["method"] != "POST":
        allow: tuple[bytes, bytes] = (b"allow", b"POST")
        await _send_error(
            send, ServiceError(ServiceErrorReason.METHOD_NOT_ALLOWED), allow
        )
        return
    format: Format | None = _call_format(scope)
    if format is None:
        await _send_error(send, ServiceError(ServiceErrorReason.UNSUPPORTED_MEDIA_TYPE))
        return
    request: bytes | None = await _read_body(receive, body_limit)
    if request is None:
        return
    if len(request) > body_limit:
        await _send(send, 413, _TEXT, b"Content Too Large")
        return
    try:
        response: bytes = await service.handle(call, format, request)
    except ServiceError as error:
        await _send_error(send, error)
        return
    except Exception:
        await _send_error(send, ServiceError(ServiceErrorReason.INTERNAL_SERVER_ERROR))
        raise
    await _send(send, 200, format.media_type.encode(), response)


def _call_format(scope: Scope) -> Format | None:
    """Gets the format of a call from the `fmt` parameter of its query, or from its content type.

    - The format is `None` if it isn't supported.
    """
    query: bytes = scope.get("query_string", b"")
    for param in query.decode("latin-1").split("&"):
        name, equals, value = param.partition("=")
        if name == _FORMAT_PARAM and equals:
            return Format.from_name(value)
    for name, value in scope.get("headers", ()):
        if name.lower() == b"content-type":
            return _media_type_format(value)
    return Format.BINARY


def _media_type_format(content_type: bytes) -> Format | None:
    """Gets the format of the `content_type`, without its parameters.

    - A parameter can have bytes that aren't ASCII, so the parameters are cut off first.
    """
    media_type: bytes = content_type.partition(b";")[0]
    if not media_type.isascii():
        return None
    return Format.from_media_type(media_type.decode("ascii"))


async def _read_body(receive: Receive, limit: int) -> bytes | None:
    """Reads the body of a request, or gets `None` if the client disconnects first.

    - The reading stops once the body has more than `limit` bytes.
    """
    body: bytearray = bytearray()
    while True:
        message: AsgiMessage = await receive()
        if message["type"] != "http.request":
            return None
        body += message.get("body", b"")
        if not message.get("more_body", False) or len(body) > limit:
            return bytes(body)


async def _send_error(
    send: Send, error: ServiceError, *headers: tuple[bytes, bytes]
) -> None:
    """Sends the `error` & the `headers`: its status, with its reason phrase & its message."""
    reason: ServiceErrorReason = error.reason
    text: str = reason.reason_phrase
    if error.message is not None:
        text = f"{text}: {error.message}"
    body: bytes = text.encode(errors="replace")
    await _send(send, reason.status_code, _TEXT, body, *headers)


async def _send(
    send: Send,
    status: int,
    content_type: bytes,
    body: bytes,
    *headers: tuple[bytes, bytes],
) -> None:
    """Sends the response with the `status`, the `content_type`, the `body` & the `headers`."""
    await send(
        {
            "type": "http.response.start",
            "status": status,
            "headers": [
                (b"content-type", content_type),
                (b"content-length", str(len(body)).encode()),
                *headers,
            ],
        }
    )
    await send({"type": "http.response.body", "body": body})


async def _lifespan(receive: Receive, send: Send) -> None:
    """Completes the startup & the shutdown of a server, since there is nothing to do for them."""
    while True:
        message: AsgiMessage = await receive()
        match message["type"]:
            case "lifespan.startup":
                await send({"type": "lifespan.startup.complete"})
            case "lifespan.shutdown":
                await send({"type": "lifespan.shutdown.complete"})
                return
