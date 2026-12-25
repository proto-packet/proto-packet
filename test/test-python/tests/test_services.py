"""The services: their calls in each format, their errors, the shared vectors, the HTTP app and the clients."""

from __future__ import annotations

import asyncio
import http.server
import inspect
import json
import socket
import threading
import unittest
import unittest.mock
import urllib.request
from collections.abc import Callable, Coroutine, Mapping
from pathlib import Path
from typing import Any, NamedTuple

import proto_packet as pp
from proto_packet import _http_transport
from proto_packet import support as pps

from proto_packet_names import keywords, renames
from proto_packet_test import deprecated
from proto_packet_test.enums.colors import Color
from proto_packet_test.services import (
    Greeter,
    GreeterClient,
    GreeterService,
    GreetRequest,
    GreetResponse,
    Names,
    NamesClient,
    NamesService,
    Silent,
    SilentService,
)
from proto_packet_test.structs.nested import Point
from proto_packet_test.sub_services import (
    Carts,
    CartsService,
    Items,
    ItemsClient,
    ItemsService,
    ShopClient,
    SubNamesClient,
)
from tests.support import check_codec, le32

VECTORS: Path = Path(__file__).parents[2] / "vectors" / "services.jsonl"
"""The calls of the test services, which the test project of each language checks too."""

REASONS: list[tuple[pp.ServiceErrorReason, int, str]] = [
    (pp.ServiceErrorReason.BAD_REQUEST, 400, "Bad Request"),
    (pp.ServiceErrorReason.UNAUTHORIZED, 401, "Unauthorized"),
    (pp.ServiceErrorReason.FORBIDDEN, 403, "Forbidden"),
    (pp.ServiceErrorReason.NOT_FOUND, 404, "Not Found"),
    (pp.ServiceErrorReason.METHOD_NOT_ALLOWED, 405, "Method Not Allowed"),
    (pp.ServiceErrorReason.REQUEST_TIMEOUT, 408, "Request Timeout"),
    (pp.ServiceErrorReason.CONFLICT, 409, "Conflict"),
    (pp.ServiceErrorReason.UNSUPPORTED_MEDIA_TYPE, 415, "Unsupported Media Type"),
    (pp.ServiceErrorReason.TOO_MANY_REQUESTS, 429, "Too Many Requests"),
    (pp.ServiceErrorReason.INTERNAL_SERVER_ERROR, 500, "Internal Server Error"),
    (pp.ServiceErrorReason.NOT_IMPLEMENTED, 501, "Not Implemented"),
    (pp.ServiceErrorReason.BAD_GATEWAY, 502, "Bad Gateway"),
    (pp.ServiceErrorReason.SERVICE_UNAVAILABLE, 503, "Service Unavailable"),
    (pp.ServiceErrorReason.GATEWAY_TIMEOUT, 504, "Gateway Timeout"),
]
"""Each reason of an error, with its HTTP status code and its reason phrase."""


class TestGreeter(Greeter[None]):
    """The greeter of the tests."""

    async def greet(self, context: None, request: GreetRequest) -> GreetResponse:
        if request.name is None:
            raise pp.ServiceError(pp.ServiceErrorReason.BAD_REQUEST)
        return GreetResponse(greeting=f"Hello, {request.name}!")

    async def step(self, context: None, request: Point) -> Point:
        return Point(request.x + 1, request.y + 1)

    async def color(self, context: None, request: int) -> Color | int | None:
        if request == 0:
            return None
        return Color(request) if request in Color else request

    async def sum(self, context: None, request: tuple[int, ...]) -> int:
        return sum(request)


class TestNames(Names[None]):
    """The service with calls named like keywords and like functions of the tests."""

    async def type(self, context: None, request: int) -> int:
        return request + 1

    async def self(self, context: None, request: int) -> int:
        return request + 2

    async def handle(self, context: None, request: int) -> int:
        return request + 3

    async def new(self, context: None, request: int) -> int:
        return request + 4


class TestItems(Items[None]):
    """The items of the tests, whose prices are 100 times their numbers."""

    async def price(self, context: None, request: int) -> int:
        return request * 100


class TestCarts(Carts[None]):
    """The carts of the tests, which have one more item than their numbers."""

    async def count(self, context: None, request: int) -> int:
        return request + 1


class TestSilent(Silent[None]):
    """The service without calls of the tests."""


class FailingNames(TestNames):
    """A service whose `type` call raises the `error`, or answers a `u32` that is out of range."""

    def __init__(self, error: Exception | None) -> None:
        self.error: Exception | None = error

    async def type(self, context: None, request: int) -> int:
        if self.error is None:
            return -request
        raise self.error


class AddingNames(Names[int]):
    """The service of the tests with a context, which is the number its calls add to a request."""

    async def type(self, context: int, request: int) -> int:
        return request + context

    async def self(self, context: int, request: int) -> int:
        return request + context

    async def handle(self, context: int, request: int) -> int:
        return request + context

    async def new(self, context: int, request: int) -> int:
        return request + context


async def number_keys(service: str, call: str, scope: Mapping[str, Any]) -> int:
    """The authorizer of the tests, whose key is the number that is the context.

    - The `new` call needs a key of at least 100.
    """
    assert service == "services.Names", service
    key: bytes = dict(scope["headers"]).get(b"authorization", b"")
    if not key.isdigit():
        raise pp.ServiceError(pp.ServiceErrorReason.UNAUTHORIZED)
    number: int = int(key)
    if call == "new" and number < 100:
        raise pp.ServiceError(pp.ServiceErrorReason.FORBIDDEN)
    return number


class TestCommands(keywords.Commands[None]):
    """The service with calls named like Python keywords and like names its class uses."""

    async def ping(self, context: None, request: int) -> int:
        return request

    async def import_(self, context: None, request: int) -> int | None:
        return None if request == 0 else request

    async def abc_(self, context: None, request: int) -> int:
        return request + 1

    async def int_(self, context: None, request: int) -> int:
        return -request

    async def get_value(self, context: None, request: int) -> int:
        return request * 2

    async def context(self, context: None, request: keywords.C) -> keywords.C:
        return keywords.C(request.value + 1)

    async def transport_(self, context: None, request: int) -> int:
        return request + 2


class TestFinder(renames.Finder[None]):
    """The renamed service of the tests, which swaps the coordinates."""

    async def find(self, context: None, request: renames.Point) -> renames.Point:
        return renames.Point(request.y, request.first)


class FixedTransport(pp.Transport):
    """The transport of the tests that answers every call with the same `response`, in its `format`."""

    def __init__(self, format: pp.Format, response: bytes) -> None:
        self._format: pp.Format = format
        self.response: bytes = response

    @property
    def format(self) -> pp.Format:
        return self._format

    async def call(self, service: str, call: str, request: bytes) -> bytes:
        return self.response


def handle(
    service: pp.Service[None],
    call: str,
    request: bytes,
    format: pp.Format = pp.Format.BINARY,
) -> bytes:
    """Handles the `call` with the `request` in the `format` with the `service`."""
    return asyncio.run(service.handle(None, call, format, request))


def handle_json(service: pp.Service[None], call: str, request: str) -> str:
    """Handles the `call` with the JSON `request` with the `service`. Gets the JSON response."""
    return handle(service, call, request.encode(), pp.Format.JSON).decode()


def vector_bytes(format: pp.Format, text: str) -> bytes:
    """Gets the bytes of the `text` of a vector in the `format`: hex when binary, else the text."""
    return bytes.fromhex(text) if format is pp.Format.BINARY else text.encode()


type App = Callable[..., Coroutine[Any, Any, None]]
"""An ASGI application."""


class Response(NamedTuple):
    """The response of an ASGI application."""

    status: int
    """The HTTP status code."""

    headers: dict[bytes, bytes]
    """The headers by name."""

    body: bytes
    """The body."""

    error: Exception | None
    """The exception the application raised after it responded."""


def post(
    app: App,
    target: str,
    body: bytes,
    *,
    method: str = "POST",
    content_type: bytes | None = None,
    authorization: bytes | None = None,
) -> Response:
    """Sends the `body` to the `target` of the `app`, which is a path and an optional query.

    - The body is sent in two parts, the first byte and the rest.
    """
    path, _, query = target.partition("?")
    headers: list[tuple[bytes, bytes]] = []
    if content_type is not None:
        headers.append((b"content-type", content_type))
    if authorization is not None:
        headers.append((b"authorization", authorization))
    scope: dict[str, Any] = {
        "type": "http",
        "asgi": {"version": "3.0"},
        "http_version": "1.1",
        "method": method,
        "scheme": "http",
        "path": path,
        "raw_path": path.encode(),
        "query_string": query.encode(),
        "root_path": "",
        "headers": headers,
    }
    parts: list[dict[str, Any]] = [
        {"type": "http.request", "body": body[:1], "more_body": True},
        {"type": "http.request", "body": body[1:], "more_body": False},
    ]
    sent: list[dict[str, Any]] = []

    async def receive() -> dict[str, Any]:
        return parts.pop(0)

    async def send(message: dict[str, Any]) -> None:
        sent.append(message)

    error: Exception | None = None
    try:
        asyncio.run(app(scope, receive, send))
    except Exception as raised:
        error = raised
    start, end = sent
    return Response(start["status"], dict(start["headers"]), end["body"], error)


def call_events(
    app: App, headers: list[tuple[bytes, bytes]], messages: list[dict[str, Any]]
) -> list[Any]:
    """Gets what the `app` receives and sends in a call, where the server has the `messages`.

    - A message it receives is `receive`, and one it sends is its status, or `body`.
    """
    events: list[Any] = []
    left: list[dict[str, Any]] = list(messages)

    async def receive() -> dict[str, Any]:
        events.append("receive")
        return left.pop(0)

    async def send(message: dict[str, Any]) -> None:
        events.append(message.get("status", "body"))

    scope: dict[str, Any] = {
        "type": "http",
        "method": "POST",
        "path": "/services.Names/type",
        "query_string": b"",
        "headers": headers,
    }
    asyncio.run(app(scope, receive, send))
    return events


def serve(apps: Mapping[str, App]) -> http.server.ThreadingHTTPServer:
    """Serves the `apps` by the name of their service on a local port, in a thread.

    - Each request is run on the app of its service with `post`.
    - A `teapot` call of any service is `418 I'm a Teapot`.
    """

    class Handler(http.server.BaseHTTPRequestHandler):
        def do_POST(self) -> None:
            body: bytes = self.rfile.read(int(self.headers.get("Content-Length", 0)))
            _, service, call = self.path.split("/", 2)
            if call == "teapot":
                self.send_response(418)
                self.send_header("Content-Length", "0")
                self.end_headers()
                return
            content_type: str | None = self.headers.get("Content-Type")
            authorization: str | None = self.headers.get("Authorization")
            response: Response = post(
                apps[service],
                self.path,
                body,
                content_type=None if content_type is None else content_type.encode(),
                authorization=None if authorization is None else authorization.encode(),
            )
            self.send_response(response.status)
            for name, value in response.headers.items():
                self.send_header(name.decode(), value.decode())
            self.end_headers()
            self.wfile.write(response.body)

        def log_message(self, format: str, *args: Any) -> None:
            """Logs nothing, so the tests print nothing."""

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


class EchoServer(http.server.ThreadingHTTPServer):
    """A server on a local port that answers each request with its body, and counts its connections.

    - It answers the requests in rounds, so each request of a round needs its own connection.
    """

    request_queue_size = 128

    class Handler(http.server.BaseHTTPRequestHandler):
        """Answers the requests of a connection, which it keeps open."""

        protocol_version = "HTTP/1.1"
        server: EchoServer

        def setup(self) -> None:
            super().setup()
            with self.server.lock:
                self.server.connections += 1

        def do_POST(self) -> None:
            length = int(self.headers["Content-Length"])
            body: bytes = self.rfile.read(length)
            self.server.round.wait()
            self.send_response(200)
            self.send_header("Content-Length", str(length))
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, format: str, *args: Any) -> None:
            """Logs nothing, so the tests print nothing."""

    def __init__(self, calls: int) -> None:
        """Creates the server, whose rounds have the number of `calls`."""
        super().__init__(("127.0.0.1", 0), self.Handler)
        self.round = threading.Barrier(calls, timeout=10)
        self.lock = threading.Lock()
        self.connections: int = 0
        threading.Thread(target=self.serve_forever, daemon=True).start()

    @property
    def url(self) -> str:
        """The base URL of the server."""
        return f"http://127.0.0.1:{self.server_port}"


class TestServices(unittest.TestCase):
    """The services."""

    def check_error(
        self,
        service: pp.Service[None],
        call: str,
        request: bytes,
        reason: pp.ServiceErrorReason,
        format: pp.Format = pp.Format.BINARY,
    ) -> pp.ServiceError:
        """Checks the `call` with the `request` fails with the `reason`. Gets the error."""
        with self.assertRaises(pp.ServiceError) as context:
            handle(service, call, request, format)
        self.assertEqual(context.exception.reason, reason)
        return context.exception

    def check_client_error(
        self, call: Coroutine[Any, Any, object], kind: pp.ClientErrorKind
    ) -> pp.ClientError:
        """Checks the `call` of a client fails with the `kind` of error. Gets the error."""
        with self.assertRaises(pp.ClientError) as context:
            asyncio.run(call)
        self.assertEqual(context.exception.kind, kind)
        return context.exception

    def check_client_reason(
        self, call: Coroutine[Any, Any, object], reason: pp.ServiceErrorReason
    ) -> pp.ServiceError:
        """Checks the `call` of a client fails with a service error of the `reason`. Gets it."""
        error = self.check_client_error(call, pp.ClientErrorKind.SERVICE)
        service_error: pp.ServiceError | None = error.service_error
        assert service_error is not None
        self.assertEqual(service_error.reason, reason)
        return service_error

    def test_names(self) -> None:
        """The name of a service and its calls are their names in the schema, in order."""
        self.assertEqual(GreeterService.NAME, "services.Greeter")
        self.assertEqual(GreeterService.CALLS, ("greet", "step", "color", "sum"))
        self.assertEqual(NamesService.NAME, "services.Names")
        self.assertEqual(NamesService.CALLS, ("type", "self", "handle", "new"))
        self.assertEqual(SilentService.NAME, "services.Silent")
        self.assertEqual(SilentService.CALLS, ())

    def test_calls(self) -> None:
        """A call decodes its request, and encodes its response, which are of any type."""
        service = GreeterService(TestGreeter())
        request: bytes = GreetRequest(name="Ada").encode()
        response: bytes = handle(service, "greet", request)
        self.assertEqual(GreetResponse.decode(response).greeting, "Hello, Ada!")
        response = handle(service, "step", bytes([1, 0, 0, 0, 2, 0, 0, 0]))
        self.assertEqual(Point.decode(response), Point(2, 3))

        # an optional enum is its tag number, or zero
        self.assertEqual(handle(service, "color", b"\x02\x00"), b"\x02\x00")
        self.assertEqual(handle(service, "color", b"\x00\x00"), b"\x00\x00")

        # a list is its elements
        request = le32(1) + le32(2) + le32(3)
        self.assertEqual(handle(service, "sum", request), (6).to_bytes(8, "little"))

    def test_messages(self) -> None:
        """The request and the response of a call are like any other message."""
        check_codec(self, GreetRequest(), b"", "{}")
        data: bytes = bytes.fromhex("00000100000000000000416461")
        check_codec(self, GreetRequest(name="Ada"), data, '{"name":"Ada"}')
        check_codec(self, GreetResponse(), b"", "{}")
        data = bytes.fromhex("0000010000000000000048656c6c6f2c2041646121")
        text: str = '{"greeting":"Hello, Ada!"}'
        check_codec(self, GreetResponse(greeting="Hello, Ada!"), data, text)

    def test_error_reasons(self) -> None:
        """Each reason is an HTTP status, which it is shown as and answered with."""
        self.assertEqual(
            [reason for reason, _, _ in REASONS], list(pp.ServiceErrorReason)
        )
        for reason, code, phrase in REASONS:
            with self.subTest(reason=reason):
                self.assertEqual(reason.status_code, code)
                self.assertEqual(reason.reason_phrase, phrase)
                self.assertEqual(str(reason), f"{code} {phrase}")

                # a message says more than the reason
                error = pp.ServiceError(reason)
                self.assertIsNone(error.message)
                self.assertEqual(str(error), f"{code} {phrase}")
                error = pp.ServiceError(reason, "why")
                self.assertEqual(error.message, "why")
                self.assertEqual(str(error), f"{code} {phrase}: why")
                app: App = pp.asgi_app(NamesService(FailingNames(error)))
                response: Response = post(app, "/services.Names/type", le32(1))
                self.assertEqual(response.status, code)
                self.assertEqual(response.body, f"{phrase}: why".encode())
                self.assertIsNone(response.error)

    def test_errors(self) -> None:
        """A call that isn't one, a request that isn't valid and a call that fails are errors."""
        service = GreeterService(TestGreeter())
        not_found = pp.ServiceErrorReason.NOT_FOUND
        bad_request = pp.ServiceErrorReason.BAD_REQUEST

        # a call the service doesn't have, or that is reserved or in another case
        for call in ["missing", "farewell", "Greet"]:
            self.check_error(service, call, b"", not_found)

        # a request that isn't valid for the call, with the reason it isn't as the message
        error = self.check_error(service, "step", b"\x01\x02\x03", bad_request)
        self.assertEqual(error.message, "too short: expected 8 bytes, got 3")
        request: bytes = bytes([0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0xFF])
        self.check_error(service, "greet", request, bad_request)

        # an error of the call itself
        error = self.check_error(service, "greet", GreetRequest().encode(), bad_request)
        self.assertIsNone(error.message)

        # a response that can't be encoded does not leak internal codec details
        names = NamesService(FailingNames(None))
        internal = pp.ServiceErrorReason.INTERNAL_SERVER_ERROR
        error = self.check_error(names, "type", le32(1), internal)
        self.assertIsNone(error.message)

        # any other exception of the call is raised as it is
        with self.assertRaises(KeyError):
            handle(NamesService(FailingNames(KeyError("x"))), "type", le32(1))

        self.check_error(SilentService(TestSilent()), "anything", b"", not_found)

    def test_json_calls(self) -> None:
        """A JSON request and response are the JSON of their types."""
        service = GreeterService(TestGreeter())
        test_cases: list[tuple[str, str, str]] = [
            ("greet", '{"name":"Ada"}', '{"greeting":"Hello, Ada!"}'),
            ("step", '{"x":1,"y":2}', '{"x":2,"y":3}'),
            ("color", "2", '"Green"'),
            ("color", "0", "null"),
            # a `u64` is text
            ("sum", "[1,2,3]", '"6"'),
        ]
        for call, request, response in test_cases:
            with self.subTest(call=call, request=request):
                self.assertEqual(handle_json(service, call, request), response)

        # a request that isn't a value of the type
        json_format = pp.Format.JSON
        bad_request = pp.ServiceErrorReason.BAD_REQUEST
        self.check_error(service, "step", b'{"x":1}', bad_request, json_format)
        self.check_error(service, "sum", b"{", bad_request, json_format)

    def test_json_floats(self) -> None:
        """A float is read as the nearest one, so it reads back from the JSON it is written as."""
        value: float = 6.55e78
        text: bytes = pps.encode_response(pps.F64, pp.Format.JSON, value)
        self.assertEqual(pps.decode_request(pps.F64, pp.Format.JSON, text), value)

    def test_formats(self) -> None:
        """A format is found by its name, or by its media type without its parameters or case."""
        for format in pp.Format:
            self.assertEqual(pp.Format.from_name(format.value), format)
            self.assertEqual(pp.Format.from_media_type(format.media_type), format)
        self.assertEqual(pp.Format.BINARY.media_type, "application/octet-stream")
        self.assertEqual(pp.Format.JSON.media_type, "application/json")
        self.assertIsNone(pp.Format.from_name("yml"))
        self.assertIsNone(pp.Format.from_name("JSON"))
        self.assertEqual(
            pp.Format.from_media_type("Application/JSON; charset=utf-8"),
            pp.Format.JSON,
        )
        self.assertIsNone(pp.Format.from_media_type("text/plain"))

    def test_calls_named_like_keywords(self) -> None:
        """A call named like a keyword or like a member of the wrapper is any other call."""
        service = NamesService(TestNames())
        for call, response in [("type", 2), ("self", 3), ("handle", 4), ("new", 5)]:
            with self.subTest(call=call):
                self.assertEqual(handle(service, call, le32(1)), le32(response))

    def test_python_names(self) -> None:
        """A call named like a keyword or a name its class uses gets a trailing `_`.

        - A renamed service and call keep their names in the schema.
        """
        service = keywords.CommandsService(TestCommands())
        self.assertEqual(service.NAME, "keywords.Commands")
        self.assertEqual(
            service.CALLS,
            ("ping", "import", "abc", "int", "getValue", "context", "transport"),
        )
        test_cases: list[tuple[str, bytes, bytes]] = [
            ("ping", b"\x07", b"\x07"),
            # an optional `u8` has a presence byte
            ("import", b"\x07", b"\x01\x07"),
            ("import", b"\x00", b"\x00\x00"),
            ("abc", b"\x07", b"\x08"),
            ("int", le32(7), (-7).to_bytes(4, "little", signed=True)),
            ("getValue", b"\x07", b"\x0e"),
            # a call named like the context, with a struct named like the type of the context
            ("context", b"\x07", b"\x08"),
            ("transport", b"\x07", b"\x09"),
        ]
        for call, request, response in test_cases:
            with self.subTest(call=call, request=request):
                self.assertEqual(handle(service, call, request), response)
        self.assertEqual(handle_json(service, "import", "0"), "null")

        # the methods of a client are named like the methods of the service
        client = keywords.CommandsClient(pp.LocalTransport(service, None))
        self.assertIsNone(asyncio.run(client.import_(0)))
        self.assertEqual(asyncio.run(client.get_value(7)), 14)
        self.assertEqual(asyncio.run(client.transport_(7)), 9)

        finder = renames.FinderService(TestFinder())
        self.assertEqual(finder.NAME, "renames.Locator")
        self.assertEqual(finder.CALLS, ("locate",))
        point: bytes = renames.Point(1, 2).encode()
        found: bytes = handle(finder, "locate", point)
        self.assertEqual(renames.Point.decode(found), renames.Point(2, 1))
        self.check_error(finder, "find", point, pp.ServiceErrorReason.NOT_FOUND)

    def test_docs(self) -> None:
        """A call has its comment as its docstring, and a deprecated service or call says so."""
        doc: str = inspect.getdoc(deprecated.Pinger.old_ping) or ""
        self.assertEqual(doc, "An old ping. Use a ping instead.\n\nDeprecated.")
        doc = inspect.getdoc(deprecated.OldGreeterService) or ""
        self.assertEqual(
            doc,
            "An implementation of `OldGreeter` as a runtime service.\n\nDeprecated.",
        )

    def test_vectors(self) -> None:
        """Each shared call gives exactly the response or the status of the Rust code."""
        services: dict[str, pp.Service[None]] = {
            "services.Greeter": GreeterService(TestGreeter()),
            "services.Names": NamesService(TestNames()),
            "services.Silent": SilentService(TestSilent()),
        }
        with VECTORS.open(encoding="utf-8") as file:
            vectors: list[dict[str, Any]] = [json.loads(line) for line in file]
        self.assertTrue(vectors)
        for vector in vectors:
            with self.subTest(vector=vector):
                format = pp.Format(vector["format"])
                service: pp.Service[None] = services[vector["service"]]
                request: bytes = vector_bytes(format, vector["request"])
                if "response" in vector:
                    expected: bytes = vector_bytes(format, vector["response"])
                    response = handle(service, vector["call"], request, format)
                    self.assertEqual(response, expected)
                else:
                    with self.assertRaises(pp.ServiceError) as context:
                        handle(service, vector["call"], request, format)
                    status: int = context.exception.reason.status_code
                    self.assertEqual(status, vector["status"])

    def test_routes(self) -> None:
        """A call is a `POST` to its path, and any other request is an error."""
        app: App = pp.asgi_app(GreeterService(TestGreeter()))
        response: Response = post(app, "/services.Greeter/step", Point(5, 6).encode())
        self.assertEqual(response.status, 200)
        self.assertEqual(Point.decode(response.body), Point(6, 7))
        self.assertEqual(response.headers[b"content-length"], b"8")

        # an error is its status, with its reason phrase and its message as the body
        response = post(app, "/services.Greeter/step", b"\x01")
        self.assertEqual(response.status, 400)
        self.assertEqual(
            response.body, b"Bad Request: too short: expected 8 bytes, got 1"
        )
        self.assertEqual(
            response.headers[b"content-type"], b"text/plain; charset=utf-8"
        )

        # a path that isn't a call
        for path in ["/services.Greeter/missing", "/services.Greeter/farewell", "/"]:
            with self.subTest(path=path):
                response = post(app, path, b"")
                self.assertEqual(response.status, 404)
                self.assertEqual(response.body, b"Not Found")

        # another method on the path of a call
        response = post(app, "/services.Greeter/step", b"", method="GET")
        self.assertEqual(response.status, 405)
        self.assertEqual(response.headers[b"allow"], b"POST")

        # an exception that isn't a service error, which is raised again after the response
        app = pp.asgi_app(NamesService(FailingNames(KeyError("secret"))))
        response = post(app, "/services.Names/type", le32(1))
        self.assertEqual(response.status, 500)
        self.assertEqual(response.body, b"Internal Server Error")
        self.assertIsInstance(response.error, KeyError)

    def test_route_authorization(self) -> None:
        """The context of a call is from its authorizer, which gets the service and the call."""
        app: App = pp.asgi_app(NamesService(AddingNames()), authorize=number_keys)
        test_cases: list[tuple[str, bytes | None, int, bytes]] = [
            ("type", b"10", 200, le32(11)),
            ("new", b"100", 200, le32(101)),
            ("type", None, 401, b"Unauthorized"),
            ("type", b"ten", 401, b"Unauthorized"),
            ("new", b"10", 403, b"Forbidden"),
            ("missing", b"10", 404, b"Not Found"),
        ]
        for call, key, status, body in test_cases:
            with self.subTest(call=call, key=key):
                target: str = f"/services.Names/{call}"
                response: Response = post(app, target, le32(1), authorization=key)
                self.assertEqual((response.status, response.body), (status, body))
                self.assertIsNone(response.error)

        # a call is authorized before its format is checked and its request is read
        for target in ["/services.Names/type", "/services.Names/type?fmt=yml"]:
            with self.subTest(target=target):
                response = post(app, target, b"\x01")
                self.assertEqual(response.status, 401)
        response = post(app, "/services.Names/type", b"\x01", authorization=b"10")
        self.assertEqual(response.status, 400)

    def test_refused_bodies(self) -> None:
        """The body of a refused call is read up to the limit and dropped, before the response."""
        app: App = pp.asgi_app(
            NamesService(AddingNames()), authorize=number_keys, body_limit=10
        )
        more: dict[str, Any] = {
            "type": "http.request",
            "body": b"1234",
            "more_body": True,
        }
        last: dict[str, Any] = {"type": "http.request", "body": b"5678"}
        gone: dict[str, Any] = {"type": "http.disconnect"}
        # the headers, the messages of the server, how many of them are read, and if the call is answered
        type Headers = list[tuple[bytes, bytes]]
        test_cases: list[tuple[Headers, list[dict[str, Any]], int, bool]] = [
            ([], [last], 1, True),
            ([(b"content-length", b"8")], [more, last], 2, True),
            # a body over the limit
            ([], [more, more, more, more, last], 3, True),
            ([(b"Content-Length", b"11")], [more, more, last], 0, True),
            # a client that expects `100 Continue` hasn't sent the body
            ([(b"Expect", b"100-continue")], [more, last], 0, True),
            # a client that is gone
            ([], [more, gone], 2, False),
        ]
        for headers, messages, read, answered in test_cases:
            with self.subTest(headers=headers, messages=len(messages)):
                events: list[Any] = call_events(app, headers, messages)
                answer: list[Any] = [401, "body"] if answered else []
                self.assertEqual(events, ["receive"] * read + answer)

    def test_route_body_limits(self) -> None:
        """A request of more than the body limit is `413 Content Too Large`."""
        point: bytes = Point(5, 6).encode()
        app: App = pp.asgi_app(GreeterService(TestGreeter()), body_limit=len(point))
        response: Response = post(app, "/services.Greeter/step", point)
        self.assertEqual(response.status, 200)
        response = post(app, "/services.Greeter/step", point + b"\x00")
        self.assertEqual(response.status, 413)
        self.assertEqual(response.body, b"Content Too Large")

        # the default limit
        app = pp.asgi_app(GreeterService(TestGreeter()))
        response = post(app, "/services.Greeter/step", bytes(pp.DEFAULT_BODY_LIMIT + 1))
        self.assertEqual(response.status, 413)

    def test_route_formats(self) -> None:
        """The format is the `fmt` query parameter, else the content type, else binary."""
        app: App = pp.asgi_app(GreeterService(TestGreeter()))
        point: bytes = Point(5, 6).encode()
        stepped: bytes = Point(6, 7).encode()
        text: bytes = b'{"x":5,"y":6}'

        # the `fmt` query parameter is the format, which is binary without it
        test_cases: list[tuple[str, bytes, bytes, bytes]] = [
            ("", point, b"application/octet-stream", stepped),
            ("?fmt=binary", point, b"application/octet-stream", stepped),
            ("?fmt=json", text, b"application/json", b'{"x":6,"y":7}'),
            ("?a=b&fmt=json", text, b"application/json", b'{"x":6,"y":7}'),
        ]
        for query, request, content_type, body in test_cases:
            with self.subTest(query=query):
                response: Response = post(
                    app, f"/services.Greeter/step{query}", request
                )
                self.assertEqual(response.status, 200)
                self.assertEqual(response.headers[b"content-type"], content_type)
                self.assertEqual(response.body, body)

        # a format that isn't supported
        for query in ["?fmt=yml", "?fmt="]:
            with self.subTest(query=query):
                response = post(app, f"/services.Greeter/step{query}", text)
                self.assertEqual(response.status, 415)
                self.assertEqual(response.body, b"Unsupported Media Type")

        # the content type is the format without the `fmt` parameter, which is used first
        # its parameters are ignored, even with a byte that isn't ASCII
        type_cases: list[tuple[str, bytes, bytes, int]] = [
            ("", b"application/json", text, 200),
            ("", b"application/octet-stream", point, 200),
            ("?fmt=binary", b"application/json", point, 200),
            ("", b"text/plain", text, 415),
            ("", b"Application/JSON ; charset=utf-8", text, 200),
            ("", b"application/json; title=\xff", text, 200),
            ("", b"application/json\xff", text, 415),
        ]
        for query, content_type, request, status in type_cases:
            with self.subTest(query=query, content_type=content_type):
                target: str = f"/services.Greeter/step{query}"
                response = post(app, target, request, content_type=content_type)
                self.assertEqual(response.status, status)

        # a JSON request that isn't valid
        response = post(app, "/services.Greeter/step?fmt=json", point)
        self.assertEqual(response.status, 400)

    def test_lifespan(self) -> None:
        """The startup and the shutdown of a server are completed."""
        app: App = pp.asgi_app(SilentService(TestSilent()))
        events: list[dict[str, Any]] = [
            {"type": "lifespan.startup"},
            {"type": "lifespan.shutdown"},
        ]
        sent: list[dict[str, Any]] = []

        async def receive() -> dict[str, Any]:
            return events.pop(0)

        async def send(message: dict[str, Any]) -> None:
            sent.append(message)

        asyncio.run(app({"type": "lifespan"}, receive, send))
        self.assertEqual(
            sent,
            [
                {"type": "lifespan.startup.complete"},
                {"type": "lifespan.shutdown.complete"},
            ],
        )

    def test_clients(self) -> None:
        """A client makes each call through its transport, with a request and a response of any type."""
        transport = pp.LocalTransport(GreeterService(TestGreeter()), None)
        client = GreeterClient(transport)
        response: GreetResponse = asyncio.run(client.greet(GreetRequest(name="Ada")))
        self.assertEqual(response.greeting, "Hello, Ada!")
        self.assertEqual(asyncio.run(client.step(Point(1, 2))), Point(2, 3))
        self.assertEqual(asyncio.run(client.color(2)), Color.GREEN)
        self.assertIsNone(asyncio.run(client.color(0)))
        self.assertEqual(asyncio.run(client.sum((1, 2, 3))), 6)

        # an error of the call
        bad_request = pp.ServiceErrorReason.BAD_REQUEST
        self.check_client_reason(client.greet(GreetRequest()), bad_request)

        # the methods of a client are named like the methods of the service
        names = NamesClient(pp.LocalTransport(NamesService(TestNames()), None))
        self.assertEqual(asyncio.run(names.type(1)), 2)
        self.assertEqual(asyncio.run(names.self(1)), 3)
        self.assertEqual(asyncio.run(names.handle(1)), 4)
        self.assertEqual(asyncio.run(names.new(1)), 5)

    def test_sub_service_clients(self) -> None:
        """A client has the client of each sub-service, with its own transport."""
        items = pp.LocalTransport(ItemsService(TestItems()), None)
        shop = ShopClient(items)
        names = SubNamesClient(items)
        clients: list[ItemsClient] = [
            shop.items,
            shop.carts.items,
            names.transport_,
            names.new,
            names.type,
            names.self,
            names.property_,
            names.goods,
        ]
        for client in clients:
            self.assertIs(client.transport, items)
            self.assertEqual(asyncio.run(client.price(3)), 300)
        self.check_client_reason(shop.carts.count(5), pp.ServiceErrorReason.NOT_FOUND)

        # a service with calls and a sub-service
        shop = ShopClient(pp.LocalTransport(CartsService(TestCarts()), None))
        self.assertEqual(asyncio.run(shop.carts.count(5)), 6)

        # a sub-service of another schema file
        shop = ShopClient(pp.LocalTransport(GreeterService(TestGreeter()), None))
        self.assertEqual(asyncio.run(shop.greeter.sum((1, 2, 3))), 6)

        # a sub-service without calls has no client
        self.assertFalse(hasattr(shop, "silent"))

    def test_json_clients(self) -> None:
        """A client makes each call in the format of its transport."""
        service = GreeterService(TestGreeter())
        transport = pp.LocalTransport(service, None, pp.Format.JSON)
        self.assertIs(transport.format, pp.Format.JSON)
        client = GreeterClient(transport)

        # a call is in the format of the transport
        response: GreetResponse = asyncio.run(client.greet(GreetRequest(name="Ada")))
        self.assertEqual(response.greeting, "Hello, Ada!")
        self.assertEqual(asyncio.run(client.step(Point(1, 2))), Point(2, 3))
        self.assertEqual(asyncio.run(client.color(2)), Color.GREEN)
        self.assertEqual(asyncio.run(client.sum((1, 2, 3))), 6)
        bad_request = pp.ServiceErrorReason.BAD_REQUEST
        self.check_client_reason(client.greet(GreetRequest()), bad_request)

        # a response that isn't JSON of the type
        client = GreeterClient(FixedTransport(pp.Format.JSON, b'{"x":1}'))
        invalid_response = pp.ClientErrorKind.INVALID_RESPONSE
        self.check_client_error(client.step(Point(1, 2)), invalid_response)

    def test_client_errors(self) -> None:
        """A request or a response that isn't valid, and a call of another service, are errors."""
        # a local transport gives every call the same context
        transport = pp.LocalTransport(NamesService(AddingNames()), 10)
        self.assertEqual(asyncio.run(NamesClient(transport).type(1)), 11)

        # a local transport only has its own service
        not_found = pp.ServiceErrorReason.NOT_FOUND
        found = transport.call("services.Greeter", "type", le32(1))
        self.check_client_reason(found, not_found)
        self.check_client_reason(
            transport.call("services.Names", "missing", b""), not_found
        )

        # a request that can't be encoded
        names = NamesClient(pp.LocalTransport(NamesService(TestNames()), None))
        invalid_request = pp.ClientErrorKind.INVALID_REQUEST
        error = self.check_client_error(names.type(-1), invalid_request)
        self.assertTrue(str(error).startswith("invalid request: out of range: "))

        # a response that isn't a value of the type
        client = GreeterClient(FixedTransport(pp.Format.BINARY, b"\x01\x02\x03"))
        invalid_response = pp.ClientErrorKind.INVALID_RESPONSE
        self.check_client_error(client.step(Point(1, 2)), invalid_response)

    def test_http_clients(self) -> None:
        """An HTTP transport posts each call to the ASGI app of its service, with its headers and in its format."""
        names: App = pp.asgi_app(NamesService(AddingNames()), authorize=number_keys)
        greeter: App = pp.asgi_app(GreeterService(TestGreeter()))
        server = serve({"services.Names": names, "services.Greeter": greeter})
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        transport = pp.HttpTransport(f"http://127.0.0.1:{server.server_port}/")

        # a call goes to the app, and its headers go with it
        client = GreeterClient(transport)
        self.assertEqual(asyncio.run(client.step(Point(1, 2))), Point(2, 3))
        self.assertEqual(asyncio.run(client.sum((1, 2, 3))), 6)
        keyed = NamesClient(transport.with_header("Authorization", "10"))
        self.assertEqual(asyncio.run(keyed.type(1)), 11)

        # an error is the reason of its status, with its message from the body
        self.check_client_reason(keyed.new(1), pp.ServiceErrorReason.FORBIDDEN)
        unauthorized = pp.ServiceErrorReason.UNAUTHORIZED
        self.check_client_reason(NamesClient(transport).type(1), unauthorized)
        bad_request = pp.ServiceErrorReason.BAD_REQUEST
        found = transport.call("services.Greeter", "step", b"\x01")
        error = self.check_client_reason(found, bad_request)
        self.assertEqual(error.message, "too short: expected 8 bytes, got 1")
        not_found = pp.ServiceErrorReason.NOT_FOUND
        self.check_client_reason(
            transport.call("services.Greeter", "missing", b""), not_found
        )

        # a call in JSON, and its error
        json_transport = transport.with_format(pp.Format.JSON)
        client = GreeterClient(json_transport)
        self.assertEqual(asyncio.run(client.step(Point(1, 2))), Point(2, 3))
        self.assertEqual(asyncio.run(client.sum((1, 2, 3))), 6)
        self.check_client_reason(client.greet(GreetRequest()), bad_request)
        found = json_transport.call("services.Greeter", "step", b"[1]")
        self.check_client_reason(found, bad_request)

        # a status that isn't a reason
        teapot = transport.call("services.Greeter", "teapot", b"")
        client_error = self.check_client_error(teapot, pp.ClientErrorKind.TRANSPORT)
        self.assertEqual(str(client_error), "transport error: unexpected status: 418")

    def test_http_connections(self) -> None:
        """An HTTP transport and its copies keep the connections of the calls they made at once."""
        server = self.echo_server(32)
        transport = pp.HttpTransport(server.url)

        async def call_at_once(transport: pp.HttpTransport) -> None:
            calls = [transport.call("service", "call", b"%d" % i) for i in range(32)]
            self.assertEqual(
                await asyncio.gather(*calls), [b"%d" % i for i in range(32)]
            )

        asyncio.run(call_at_once(transport))
        asyncio.run(call_at_once(transport.with_header("Authorization", "key")))
        asyncio.run(call_at_once(transport.with_format(pp.Format.JSON)))
        self.assertEqual(server.connections, 32)

    def test_http_connection_limits(self) -> None:
        """An HTTP transport makes as many calls at once as it may have connections."""
        server = self.echo_server(1)
        with self.assertRaises(ValueError):
            pp.HttpTransport(server.url, max_connections=0)
        transport = pp.HttpTransport(server.url, max_connections=2)

        async def call_at_once() -> None:
            calls = [transport.call("service", "call", b"%d" % i) for i in range(32)]
            self.assertEqual(
                await asyncio.gather(*calls), [b"%d" % i for i in range(32)]
            )

        asyncio.run(call_at_once())
        self.assertLessEqual(server.connections, 2)

    def test_http_connection_reuse(self) -> None:
        """A connection isn't used again once it was idle for too long, or after a fork."""
        server = self.echo_server(1)
        transport = pp.HttpTransport(server.url)

        def check_call(connections: int) -> None:
            response = asyncio.run(transport.call("service", "call", b"a"))
            self.assertEqual(response, b"a")
            self.assertEqual(server.connections, connections)

        check_call(1)
        check_call(1)
        with unittest.mock.patch.object(_http_transport, "_MAX_IDLE_SECONDS", 0.0):
            check_call(2)
            check_call(3)
        check_call(4)
        with unittest.mock.patch("os.getpid", return_value=0):
            check_call(5)
            check_call(5)

        # an opener makes each call on a connection of its own
        transport = pp.HttpTransport(
            server.url,
            opener=urllib.request.build_opener(urllib.request.ProxyHandler({})),
        )
        check_call(6)
        check_call(7)

    def test_http_closed_connections(self) -> None:
        """A connection that the server closed isn't used again."""
        listener = socket.create_server(("127.0.0.1", 0))
        self.addCleanup(listener.close)
        transport = pp.HttpTransport(f"http://127.0.0.1:{listener.getsockname()[1]}")

        async def answer(response: bytes) -> bytes:
            """Makes a call to a server that answers with the `response` and then closes."""

            def serve_one() -> None:
                connection, _ = listener.accept()
                with connection:
                    connection.recv(65536)
                    connection.sendall(response)

            served = asyncio.create_task(asyncio.to_thread(serve_one))
            body = await transport.call("service", "call", b"")
            await served
            return body

        # each of these responses keeps the connection open, which the server closes anyway
        for _ in range(3):
            response = b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\n\r\na"
            self.assertEqual(asyncio.run(answer(response)), b"a")

        # a response that ends early
        for response in (
            b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\na",
            b"HTTP/1.1 400 Bad Request\r\nContent-Length: 2\r\n\r\na",
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n1\r\na\r\n",
            b"",
        ):
            self.check_client_error(answer(response), pp.ClientErrorKind.TRANSPORT)

        # an interim response, whose connection has the final one next
        response = b"HTTP/1.1 103 Early Hints\r\n\r\nHTTP/1.1 200 OK\r\nContent-Length: 1\r\n\r\na"
        self.check_client_error(answer(response), pp.ClientErrorKind.TRANSPORT)
        response = b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\n\r\nb"
        self.assertEqual(asyncio.run(answer(response)), b"b")

    def echo_server(self, calls: int) -> EchoServer:
        """Starts a server that answers the number of `calls` in each of its rounds."""
        server = EchoServer(calls)
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        return server
