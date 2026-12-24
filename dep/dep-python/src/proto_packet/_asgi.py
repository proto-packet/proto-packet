"""The ASGI application of a service, which serves its calls over HTTP."""

from __future__ import annotations

from collections.abc import Awaitable, Callable, Coroutine, MutableMapping
from typing import Any, Final, cast, overload

from proto_packet._service import Format, Service, ServiceError, ServiceErrorReason

type Scope = MutableMapping[str, Any]
type AsgiMessage = MutableMapping[str, Any]
type Receive = Callable[[], Awaitable[AsgiMessage]]
type Send = Callable[[AsgiMessage], Awaitable[None]]
type AsgiApp = Callable[[Scope, Receive, Send], Coroutine[Any, Any, None]]

type Authorize[C] = Callable[[str, str, Scope], Awaitable[C]]
"""An authorizer of the calls of a service, which gets the context of a call from its request.

- It gets the name of the service, the name of the call and the ASGI scope of the request.
- It raises a `ServiceError`, like `UNAUTHORIZED` or `FORBIDDEN`, if the call isn't authorized.
- It runs before the request is read, so a call that isn't authorized isn't decoded.
"""

_FORMAT_PARAM: Final = "fmt"
"""The query parameter with the name of the format of a call."""

_TEXT: Final = b"text/plain; charset=utf-8"
"""The media type of the body of an error."""

DEFAULT_BODY_LIMIT: Final = 2 * 1024 * 1024
"""The most bytes of a request that `asgi_app` reads by default, which is axum's default."""


@overload
def asgi_app(
    service: Service[None], *, body_limit: int = DEFAULT_BODY_LIMIT
) -> AsgiApp: ...


@overload
def asgi_app[C](
    service: Service[C],
    *,
    authorize: Authorize[C],
    body_limit: int = DEFAULT_BODY_LIMIT,
) -> AsgiApp: ...


def asgi_app[C](
    service: Service[C],
    *,
    authorize: Authorize[C] | None = None,
    body_limit: int = DEFAULT_BODY_LIMIT,
) -> AsgiApp:
    """Creates the ASGI application of the `service`, with the `authorize` function of its calls.

    - Without `authorize`, every call is authorized and its context is `None`.
    - Each call is a `POST` to `/{name}/{call}`. (ex: `/services.Greeter/greet`)
    - Another path is `NOT_FOUND`, and another method is `METHOD_NOT_ALLOWED`.
    - The request is the body, and so is the response.
    - The `Content-Type` of the request is the format of the request and the response.
    - The `fmt` query parameter is the format when it is given. (ex: `?fmt=json`)
    - The format is binary without either.
    - A call is authorized first, then a format that isn't supported is `UNSUPPORTED_MEDIA_TYPE`.
    - An error is its HTTP status, with its reason phrase and its message as the body.
    - Any other exception is a 500 without its message, and is raised again for the server to log.
    - A request of more than `body_limit` bytes is `413 Content Too Large`.
    - The body of a refused call is read up to the limit and dropped, before the response.
    - The lifespan events are completed, and any other scope is ignored.
    """
    if body_limit < 0:
        raise ValueError("body_limit must not be negative")
    calls: dict[str, str] = {f"/{service.NAME}/{call}": call for call in service.CALLS}
    # without `authorize`, the overloads make the context `None`
    authorizer: Authorize[C] = (
        cast(Authorize[C], _authorize_all) if authorize is None else authorize
    )

    async def app(scope: Scope, receive: Receive, send: Send) -> None:
        match scope["type"]:
            case "http":
                call: str | None = calls.get(scope["path"])
                await _serve(
                    service, authorizer, call, body_limit, scope, receive, send
                )
            case "lifespan":
                await _lifespan(receive, send)

    return app


async def _authorize_all(service: str, call: str, scope: Scope) -> None:
    """Authorizes every call, whose context is `None`."""


async def _serve[C](
    service: Service[C],
    authorize: Authorize[C],
    call: str | None,
    body_limit: int,
    scope: Scope,
    receive: Receive,
    send: Send,
) -> None:
    """Serves the HTTP request of the `scope` with the `call` of the `service`, if it is one.

    - The call is served once `authorize` gets its context.
    - The request has at most `body_limit` bytes.
    """

    async def refuse(error: ServiceError, *headers: tuple[bytes, bytes]) -> None:
        """Sends the `error` of a call that isn't handled, once its body is dropped."""
        if await _drop_body(scope, receive, body_limit):
            await _send_error(send, error, *headers)

    if call is None:
        await refuse(ServiceError(ServiceErrorReason.NOT_FOUND))
        return
    if scope["method"] != "POST":
        allow: tuple[bytes, bytes] = (b"allow", b"POST")
        await refuse(ServiceError(ServiceErrorReason.METHOD_NOT_ALLOWED), allow)
        return
    try:
        context: C = await authorize(service.NAME, call, scope)
    except ServiceError as error:
        await refuse(error)
        return
    except Exception:
        await refuse(ServiceError(ServiceErrorReason.INTERNAL_SERVER_ERROR))
        raise
    format: Format | None = _call_format(scope)
    if format is None:
        await refuse(ServiceError(ServiceErrorReason.UNSUPPORTED_MEDIA_TYPE))
        return
    try:
        request: bytes | None = await _read_body(receive, body_limit)
    except _PayloadTooLarge:
        await _send(send, 413, _TEXT, b"Content Too Large")
        return
    if request is None:
        return
    try:
        response: bytes = await service.handle(context, call, format, request)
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


class _PayloadTooLarge(Exception):
    """Raised internally when a streamed request body exceeds the configured byte limit."""


async def _read_body(receive: Receive, limit: int) -> bytes | None:
    """Reads the body of a request, or gets `None` if the client disconnects first.

    - Raises `_PayloadTooLarge` before copying if a chunk would exceed `limit` bytes.
    """
    body: bytearray = bytearray()
    while True:
        message: AsgiMessage = await receive()
        if message["type"] != "http.request":
            return None
        chunk: bytes = message.get("body", b"")
        if len(body) + len(chunk) > limit:
            raise _PayloadTooLarge
        body += chunk
        if not message.get("more_body", False):
            return bytes(body)


async def _drop_body(scope: Scope, receive: Receive, limit: int) -> bool:
    """Reads and drops the body of a refused request, up to `limit` bytes.

    Returns if the client is still there for the response.

    - A server closes the connection of a body that isn't read, and a client that is still sending
      the body can get an error of its connection in place of the response.
    - Nothing is read of a body whose length is more than the `limit`.
    - A client that expects `100 Continue` hasn't sent the body.
    """
    for name, value in scope.get("headers", ()):
        match name.lower():
            case b"expect":
                return True
            case b"content-length" if value.isdigit() and int(value) > limit:
                return True
    while limit >= 0:
        message: AsgiMessage = await receive()
        if message["type"] != "http.request":
            return False
        limit -= len(message.get("body", b""))
        if not message.get("more_body", False):
            break
    return True


async def _send_error(
    send: Send, error: ServiceError, *headers: tuple[bytes, bytes]
) -> None:
    """Sends the `error` and the `headers`: its status, with its reason phrase and its message."""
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
    """Sends the response with the `status`, the `content_type`, the `body` and the `headers`."""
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
    """Completes the startup and the shutdown of a server, since there is nothing to do for them."""
    while True:
        message: AsgiMessage = await receive()
        match message["type"]:
            case "lifespan.startup":
                await send({"type": "lifespan.startup.complete"})
            case "lifespan.shutdown":
                await send({"type": "lifespan.shutdown.complete"})
                return
