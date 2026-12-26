"""Security, DoS, HTTP, JSON and codec hardening tests for the Python runtime."""

from __future__ import annotations

import asyncio
import decimal
import http.server
import math
import threading
import unittest
import uuid
from collections.abc import MutableMapping
from typing import Any

import proto_packet as pp
from proto_packet import support as pps
from proto_packet._asgi import asgi_app
from proto_packet._collections import decode_elements
from proto_packet._http_transport import HttpTransport
from proto_packet._text import f16_text, int_from_text

from proto_packet_test.services import GreeterService, GreetRequest
from proto_packet_test.structs import optional_fields
from proto_packet_test.structs.nested import Point
from tests.test_services import TestGreeter


class _HardeningHandler(http.server.BaseHTTPRequestHandler):
    def do_POST(self) -> None:
        length = int(self.headers.get("Content-Length", "0"))
        _ = self.rfile.read(length)
        if self.path.startswith("/api/services.Greeter/redirect"):
            self.send_response(302)
            self.send_header("Location", "/api/services.Greeter/echo")
            self.end_headers()
            return
        if self.path.startswith("/api/services.Greeter/echo"):
            auth = self.headers.get("Authorization", "")
            body = f"{self.path}|{auth}".encode()
            self.send_response(200)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        if self.path.startswith("/api/services.Greeter/big"):
            body = b"x" * 64
            self.send_response(200)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        if self.path.startswith("/api/services.Greeter/proxy502"):
            body = b"upstream gateway failed"
            self.send_response(502)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        if self.path.startswith("/api/services.Greeter/badutf8"):
            body = b"\xff\xfe"
            self.send_response(502)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        self.send_response(404)
        self.end_headers()

    def log_message(self, format: str, *args: object) -> None:
        pass


class TestHardening(unittest.TestCase):
    def test_http_transport_hardening(self) -> None:
        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), _HardeningHandler)
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            port = server.server_address[1]
            base = f"http://127.0.0.1:{port}/api/?v=1#frag"

            # Rejects non-HTTP URLs, invalid timeouts, negative limits, and CRLF headers.
            with self.assertRaises(ValueError):
                HttpTransport("file:///etc/passwd")
            with self.assertRaises(ValueError):
                HttpTransport("/relative")
            with self.assertRaises(ValueError):
                HttpTransport(base, timeout=0)
            with self.assertRaises(ValueError):
                HttpTransport(base, timeout=math.nan)
            with self.assertRaises(ValueError):
                HttpTransport(base, max_response_bytes=-1)

            transport = HttpTransport(base)
            with self.assertRaises(ValueError):
                transport.with_header("Bad Name", "ok")
            with self.assertRaises(ValueError):
                transport.with_header("X-Test", "bad\r\nvalue")
            with self.assertRaises(ValueError):
                transport.with_format("json")  # type: ignore[arg-type]

            # Replaces headers case-insensitively and preserves base URL query.
            replaced = transport.with_header("Authorization", "first").with_header(
                "authorization", "second"
            )
            echoed = asyncio.run(replaced.call("services.Greeter", "echo", b""))
            self.assertEqual(echoed, b"/api/services.Greeter/echo?v=1|second")

            # Disables redirects by default.
            with self.assertRaises(pp.ClientError) as ctx:
                asyncio.run(transport.call("services.Greeter", "redirect", b""))
            self.assertEqual(ctx.exception.kind, pp.ClientErrorKind.TRANSPORT)

            # Rejects unsafe service/call segments.
            for bad in ["", ".", "..", "a/b", "a\\b", "a?b", "a#b", "a%2Fb", "a\nb"]:
                with self.assertRaises(pp.ClientError) as ctx:
                    asyncio.run(transport.call(bad, "echo", b""))
                self.assertEqual(ctx.exception.kind, pp.ClientErrorKind.TRANSPORT)
                with self.assertRaises(pp.ClientError) as ctx:
                    asyncio.run(transport.call("services.Greeter", bad, b""))
                self.assertEqual(ctx.exception.kind, pp.ClientErrorKind.TRANSPORT)

            # Enforces max_response_bytes cap.
            capped = transport.with_max_response_bytes(32)
            with self.assertRaises(pp.ClientError) as ctx:
                asyncio.run(capped.call("services.Greeter", "big", b""))
            self.assertEqual(ctx.exception.kind, pp.ClientErrorKind.TRANSPORT)

            # Preserves proxy 502 UTF-8 detail and drops invalid UTF-8 detail.
            with self.assertRaises(pp.ClientError) as ctx:
                asyncio.run(capped.call("services.Greeter", "proxy502", b""))
            self.assertEqual(ctx.exception.kind, pp.ClientErrorKind.SERVICE)
            assert ctx.exception.service_error is not None
            self.assertEqual(
                ctx.exception.service_error.reason, pp.ServiceErrorReason.BAD_GATEWAY
            )
            self.assertEqual(
                ctx.exception.service_error.message, "upstream gateway failed"
            )

            with self.assertRaises(pp.ClientError) as ctx:
                asyncio.run(capped.call("services.Greeter", "badutf8", b""))
            assert ctx.exception.service_error is not None
            self.assertIsNone(ctx.exception.service_error.message)
        finally:
            server.shutdown()
            server.server_close()

    def test_asgi_and_service_hardening(self) -> None:
        service = GreeterService(TestGreeter())
        with self.assertRaises(ValueError):
            asgi_app(service, body_limit=-1)

        # Oversized single chunk returns 413 without allocating past limit.
        app = asgi_app(service, body_limit=8)
        sent: list[dict[str, Any]] = []

        async def receive() -> dict[str, Any]:
            return {"type": "http.request", "body": b"x" * 16, "more_body": False}

        async def send(message: MutableMapping[str, Any]) -> None:
            sent.append(dict(message))

        scope: dict[str, Any] = {
            "type": "http",
            "method": "POST",
            "path": "/services.Greeter/step",
            "query_string": b"",
            "headers": [],
        }
        asyncio.run(app(scope, receive, send))
        self.assertEqual(sent[0]["status"], 413)

        # Unknown format is rejected explicitly.
        with self.assertRaises(pp.ServiceError) as ctx:
            pps.decode_request(pps.U32, "yaml", b"")  # type: ignore[arg-type]
        self.assertEqual(
            ctx.exception.reason, pp.ServiceErrorReason.UNSUPPORTED_MEDIA_TYPE
        )
        with self.assertRaises(pp.ServiceError) as ctx:
            pps.encode_response(pps.U32, "yaml", 1)  # type: ignore[arg-type]
        self.assertEqual(
            ctx.exception.reason, pp.ServiceErrorReason.UNSUPPORTED_MEDIA_TYPE
        )

    def test_json_and_codec_hardening(self) -> None:
        # Rejects JSON container depth > 128.
        deep = '{"x":1,"y":2,"skip":' + "[" * 150 + "]" * 150 + "}"
        with self.assertRaises(pp.JsonError):
            Point.from_json(deep)

        # Accepts many brackets that don't nest, and counts none in a string.
        flat = r'{"x":1,"y":2,"skip":["\"' + "[" * 150 + r'\\"' + ",{}" * 150 + "]}"
        self.assertEqual(Point.from_json(flat), Point(1, 2))
        with self.assertRaises(pp.JsonError):
            Point.from_json(flat[:-2] + "," + "[" * 150 + "]" * 150 + "]}")

        # Catches >4300-digit unquoted integer literal as JsonError.
        huge_int = '{"x":' + "9" * 5000 + ',"y":0}'
        with self.assertRaises(pp.JsonError):
            Point.from_json(huge_int)

        # Rejects unquoted -0 for integers.
        with self.assertRaises(pp.JsonError):
            Point.from_json('{"x":-0,"y":0}')

        # Rejects lone surrogates in JSON strings (including skipped fields).
        with self.assertRaises(pp.JsonError):
            GreetRequest.from_json(r'{"name":"\uD800"}')
        with self.assertRaises(pp.JsonError):
            Point.from_json(r'{"x":1,"y":2,"skip":"\uD800"}')
        with self.assertRaises(pp.JsonError):
            pps.CHAR.read_key_text("\ud800")
        with self.assertRaises(pp.JsonError):
            pps.STRING.read_key_text("\ud800")

        # Accepts simple 32-char, braced, and urn:uuid UUIDs.
        sample = uuid.UUID("12345678-1234-5678-1234-567812345678")
        for text in [
            "12345678123456781234567812345678",
            "{12345678-1234-5678-1234-567812345678}",
            "urn:uuid:12345678-1234-5678-1234-567812345678",
        ]:
            self.assertEqual(pps.UUID.read_key_text(text), sample)

        # Rejects highCount > 65535 - 64 as INVALID_MESSAGE.
        with self.assertRaises(pp.DecodeError) as decode_ctx:
            GreetRequest.decode(bytes.fromhex("c0ff0000000000000000"))
        self.assertEqual(decode_ctx.exception.reason, pp.Reason.INVALID_MESSAGE)

        # Rejects duplicate null optional fields on structs and messages.
        for dup in [
            '{"name":null,"name":"Ada"}',
            '{"name":"Ada","name":null}',
            '{"name":null,"name":null}',
            '{"name":null,"1":"QWRh"}',
        ]:
            with self.assertRaises(pp.JsonError):
                GreetRequest.from_json(dup)
        for dup in [
            '{"one":null,"one":1}',
            '{"one":1,"one":null}',
            '{"one":null,"one":null}',
        ]:
            with self.assertRaises(pp.JsonError):
                optional_fields.IntegerFields.from_json(dup)

        # Unknown fields O(N log N) and duplicate rejection.
        entries = ",".join(f'"{tag}":"AQ=="' for tag in range(2100, 100, -1))
        msg = GreetRequest.from_json("{" + entries + "}")
        self.assertEqual(len(msg.unknown_fields), 2000)
        self.assertEqual(msg.unknown_fields[0].tag, 101)
        self.assertEqual(msg.unknown_fields[-1].tag, 2100)
        with self.assertRaises(pp.JsonError):
            GreetRequest.from_json('{"200":"AQ==","100":"AQ==","200":"Ag=="}')

        # FixedCodec handles Decimal('0E+20') and rejects extreme exponents without DoS.
        fixed = pps.FixedCodec(10, 2)
        self.assertEqual(fixed.scaled(decimal.Decimal("0E+20")), 0)
        self.assertEqual(fixed.scaled(decimal.Decimal("0E-10000000")), 0)
        with self.assertRaises(pp.EncodeError):
            fixed.scaled(decimal.Decimal("1e-10000000"))
        with self.assertRaises(pp.EncodeError):
            fixed.scaled(decimal.Decimal("1e+10000000"))

        # Rejects bool in integer and bigint codecs.
        with self.assertRaises(pp.EncodeError):
            pps.U32.encode(True, bytearray(), 64)
        with self.assertRaises(pp.EncodeError):
            pps.U128.encode(True, bytearray(), 64)
        with self.assertRaises(pp.EncodeError):
            pps.BIGINT.encode(True, bytearray(), 64)
        with self.assertRaises(pp.EncodeError):
            pps.BIGINT.write_json(True, [])

        # Rejects leading '+' and trims leading zeros.
        self.assertIsNone(int_from_text("+1", False))
        self.assertIsNone(int_from_text("+1", True))
        self.assertEqual(int_from_text("0" * 5000 + "7", False), 7)
        self.assertEqual(pps.BIGINT.read_key_text("0" * 5000 + "7"), 7)
        self.assertEqual(
            fixed.read_key_text("0" * 5000 + "1.25"), decimal.Decimal("1.25")
        )

        # Exact f16 shortest decimal and >4300-digit f128 decimal parsing.
        self.assertEqual(f16_text(float.fromhex("0x1.0000000000000p-13")), "0.0001221")
        long_fraction = "1." + ("0" * 11_700) + "5"
        self.assertEqual(pp.Float128(long_fraction), pp.Float128(1.0))

        # decode_elements handles count == 0 for variable-size elements.
        self.assertEqual(decode_elements(pps.STRING, b"", 0, 0, 0, 64), ())

        # FixedBytesCodec rejects wrong-length base64 early.
        with self.assertRaises(pp.JsonError):
            pps.FixedBytesCodec(3).read_json("A" * 1024, 64)

        # Generated struct float decode canonicalizes NaN and checks presence before float bits.
        opt_nan = optional_fields.FloatFields(one=float("nan"), two=None)
        decoded_opt = optional_fields.FloatFields.decode(opt_nan.encode())
        self.assertIs(decoded_opt.one, pps.NAN)

        # Absent optional f32 with -0.0 bytes reports INVALID_OPTIONAL, not INVALID_FLOAT.
        bad_absent_f32 = bytes.fromhex("00000080") + bytes(8) + bytes(1)
        with self.assertRaises(pp.DecodeError) as opt_ctx:
            optional_fields.FloatFields.decode(bad_absent_f32)
        self.assertEqual(opt_ctx.exception.reason, pp.Reason.INVALID_OPTIONAL)
