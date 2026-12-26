package io.github.protopacket.test

import com.sun.net.httpserver.HttpExchange
import com.sun.net.httpserver.HttpServer
import enums.colors.Color
import io.github.protopacket.json.JsonReader
import io.github.protopacket.service.Authorizer
import io.github.protopacket.service.ClientException
import io.github.protopacket.service.Format
import io.github.protopacket.service.HttpRouter
import io.github.protopacket.service.HttpTransport
import io.github.protopacket.service.LocalTransport
import io.github.protopacket.service.Service
import io.github.protopacket.service.ServiceErrorReason
import io.github.protopacket.service.ServiceException
import io.github.protopacket.service.ServiceHttpHandler
import io.github.protopacket.service.Transport
import io.github.protopacket.unsigned.UIntList
import java.net.InetSocketAddress
import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.nio.file.Files
import java.nio.file.Path
import java.util.Optional
import org.junit.jupiter.api.Assertions.assertArrayEquals
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import services.GreetRequest
import services.GreetResponse
import services.Greeter
import services.GreeterClient
import services.GreeterService
import services.Names
import services.NamesClient
import services.NamesService
import services.Silent
import services.SilentService
import structs.nested.Point
import sub_services.Carts
import sub_services.CartsService
import sub_services.Items
import sub_services.ItemsService
import sub_services.ShopClient
import sub_services.SubNamesClient

/** The greeter of the tests. */
open class TestGreeter : Greeter<Void?> {

    override fun greet(context: Void?, request: GreetRequest): GreetResponse {
        val name: String = request.name ?: throw ServiceException(ServiceErrorReason.BAD_REQUEST)
        return GreetResponse(greeting = "Hello, $name!")
    }

    override fun step(context: Void?, request: Point): Point = Point(request.x + 1u, request.y + 1u)

    override fun color(context: Void?, request: UShort): Optional<Color> {
        val tagNumber: Int = request.toInt()
        return if (tagNumber == 0) Optional.empty() else Optional.of(Color.fromTagNumber(tagNumber))
    }

    override fun sum(context: Void?, request: UIntList): ULong =
        request.fold(0uL) { sum: ULong, number: UInt -> sum + number }
}

/** The service with calls named like keywords and like functions of the tests. */
class TestNames : Names<Void?> {

    override fun type(context: Void?, request: UInt): UInt = request + 1u

    override fun self(context: Void?, request: UInt): UInt = request + 2u

    override fun handle(context: Void?, request: UInt): UInt = request + 3u

    override fun new(context: Void?, request: UInt): UInt = request + 4u
}

/** The items of the tests, whose prices are 100 times their numbers. */
class TestItems : Items<Void?> {

    override fun price(context: Void?, request: UInt): ULong = request * 100uL
}

/** The carts of the tests, which have one more item than their numbers. */
class TestCarts : Carts<Void?> {

    override fun count(context: Void?, request: UInt): UInt = request + 1u
}

/** The service without calls of the tests. */
class TestSilent : Silent<Void?>

/** The greeter of the tests whose `step` fails with an exception of its own. */
class FailingGreeter : TestGreeter() {

    override fun step(context: Void?, request: Point): Point =
        throw IllegalStateException("a secret")
}

/** The service of the tests with a context, which is the number its calls add to a request. */
class AddingNames : Names<Int> {

    override fun type(context: Int, request: UInt): UInt = request + context.toUInt()

    override fun self(context: Int, request: UInt): UInt = request + context.toUInt()

    override fun handle(context: Int, request: UInt): UInt = request + context.toUInt()

    override fun new(context: Int, request: UInt): UInt = request + context.toUInt()
}

/**
 * The authorizer of the tests, whose key is the number that is the context.
 *
 * The `new` call needs a key of at least 100.
 */
class NumberKeys : Authorizer<Int> {

    override fun authorize(service: String, call: String, exchange: HttpExchange): Int {
        assertEquals("services.Names", service)
        val key: Int =
            exchange.requestHeaders.getFirst("Authorization")?.toIntOrNull()
                ?: throw ServiceException(ServiceErrorReason.UNAUTHORIZED)
        if (call == "new" && key < 100) {
            throw ServiceException(ServiceErrorReason.FORBIDDEN)
        }
        return key
    }
}

/** Tests the generated services and clients, the shared service vectors and the HTTP routes. */
class ServiceTest {

    /** The router of the greeter of the tests. */
    private val router = HttpRouter(GreeterService(TestGreeter()))

    /** Handles the binary [request] of the [call] with the [service]. */
    private fun handle(service: Service<Void?>, call: String, vararg request: Byte): ByteArray =
        service.handle(null, call, Format.BINARY, request)

    /** Handles the JSON [request] of the [call] with the [service]. Gets the JSON response. */
    private fun handleJson(service: Service<Void?>, call: String, request: String): String =
        String(service.handle(null, call, Format.JSON, request.toByteArray()))

    /** Posts the [body] to the [uri] with the [client], with the [key] if it isn't `null`. */
    private fun postWithKey(
        client: HttpClient,
        uri: URI,
        key: String?,
        body: ByteArray,
    ): HttpResponse<ByteArray> {
        val request: HttpRequest.Builder =
            HttpRequest.newBuilder(uri).POST(HttpRequest.BodyPublishers.ofByteArray(body))
        if (key != null) {
            request.header("Authorization", key)
        }
        return client.send(request.build(), HttpResponse.BodyHandlers.ofByteArray())
    }

    /** Gets the reason of the service exception the [block] throws. */
    private fun reason(block: () -> Unit): ServiceErrorReason =
        assertThrows(ServiceException::class.java) { block() }.reason()

    /** Posts the [body] to the [path] of the greeter's router, with the [contentType]. */
    private fun post(
        path: String,
        body: ByteArray,
        contentType: String? = null,
    ): HttpRouter.Response {
        val query: String? = path.substringAfter('?', "").ifEmpty { null }
        return this.router.route("POST", path.substringBefore('?'), query, contentType, body)
    }

    /** Gets the text of the body of the [response]. */
    private fun text(response: HttpRouter.Response): String = String(response.body())

    /** Gets the client exception of the [kind] of a call the [block] makes. */
    private fun clientError(kind: ClientException.Kind, block: () -> Unit): ClientException {
        val error: ClientException = assertThrows(ClientException::class.java) { block() }
        assertEquals(kind, error.kind(), error.toString())
        return error
    }

    /** Gets the reason of the service error of a call the [block] makes. */
    private fun clientReason(block: () -> Unit): ServiceErrorReason =
        clientError(ClientException.Kind.SERVICE, block).serviceException().orElseThrow().reason()

    @Test
    fun names() {
        assertEquals("services.Greeter", GreeterService.NAME)
        assertEquals(listOf("greet", "step", "color", "sum"), GreeterService.CALLS)
        assertEquals(listOf("type", "self", "handle", "new"), NamesService.CALLS)
        assertTrue(SilentService.CALLS.isEmpty())

        val service = GreeterService(TestGreeter())
        assertEquals(GreeterService.NAME, service.name())
        assertEquals(GreeterService.CALLS, service.calls())
    }

    @Test
    fun calls() {
        val service = GreeterService(TestGreeter())

        val response: ByteArray = handle(service, "greet", *GreetRequest(name = "Ada").encode())
        assertEquals("Hello, Ada!", GreetResponse.decode(response).greeting)

        assertEquals(Point(2u, 3u), Point.decode(handle(service, "step", 1, 0, 0, 0, 2, 0, 0, 0)))

        // a response is any type, like a request: an optional enum is its tag number, or zero
        assertArrayEquals(byteArrayOf(2, 0), handle(service, "color", 2, 0))
        assertArrayEquals(byteArrayOf(0, 0), handle(service, "color", 0, 0))

        // a list is its elements
        assertArrayEquals(
            byteArrayOf(6, 0, 0, 0, 0, 0, 0, 0),
            handle(service, "sum", 1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0),
        )
    }

    @Test
    fun errorReasons() {
        // each reason is an HTTP status, which it is shown as and answered with
        val statuses: List<Triple<ServiceErrorReason, Int, String>> =
            listOf(
                Triple(ServiceErrorReason.BAD_REQUEST, 400, "Bad Request"),
                Triple(ServiceErrorReason.UNAUTHORIZED, 401, "Unauthorized"),
                Triple(ServiceErrorReason.FORBIDDEN, 403, "Forbidden"),
                Triple(ServiceErrorReason.NOT_FOUND, 404, "Not Found"),
                Triple(ServiceErrorReason.METHOD_NOT_ALLOWED, 405, "Method Not Allowed"),
                Triple(ServiceErrorReason.REQUEST_TIMEOUT, 408, "Request Timeout"),
                Triple(ServiceErrorReason.CONFLICT, 409, "Conflict"),
                Triple(ServiceErrorReason.UNSUPPORTED_MEDIA_TYPE, 415, "Unsupported Media Type"),
                Triple(ServiceErrorReason.TOO_MANY_REQUESTS, 429, "Too Many Requests"),
                Triple(ServiceErrorReason.INTERNAL_SERVER_ERROR, 500, "Internal Server Error"),
                Triple(ServiceErrorReason.NOT_IMPLEMENTED, 501, "Not Implemented"),
                Triple(ServiceErrorReason.BAD_GATEWAY, 502, "Bad Gateway"),
                Triple(ServiceErrorReason.SERVICE_UNAVAILABLE, 503, "Service Unavailable"),
                Triple(ServiceErrorReason.GATEWAY_TIMEOUT, 504, "Gateway Timeout"),
            )
        assertEquals(ServiceErrorReason.entries, statuses.map { it.first })
        for ((reason, code, phrase) in statuses) {
            assertEquals(code, reason.statusCode(), reason.name)
            assertEquals(phrase, reason.reasonPhrase(), reason.name)
            assertEquals("$code $phrase", reason.toString(), reason.name)

            // a message says more than the reason
            assertNull(ServiceException(reason).message, reason.name)
            assertEquals("$code $phrase", ServiceException(reason).toString(), reason.name)
            assertEquals("$code $phrase: why", ServiceException(reason, "why").toString())
        }

        // the body of an error is its reason phrase and its message
        val router = HttpRouter(NamesService(TestNames()))
        val response: HttpRouter.Response =
            router.route("POST", "/services.Names/type", null, null, byteArrayOf(1))
        assertEquals(400, response.status())
        assertEquals("text/plain; charset=utf-8", response.contentType())
        assertEquals("Bad Request: not enough bytes", text(response))
    }

    @Test
    fun errors() {
        val service = GreeterService(TestGreeter())

        // a call the service doesn't have
        assertEquals(ServiceErrorReason.NOT_FOUND, reason { handle(service, "missing") })

        // a request that isn't valid for the call, with the reason it isn't as the message
        val error: ServiceException =
            assertThrows(ServiceException::class.java) { handle(service, "step", 1, 2, 3) }
        assertEquals(ServiceErrorReason.BAD_REQUEST, error.reason())
        assertEquals("not enough bytes", error.message)
        assertEquals(
            ServiceErrorReason.BAD_REQUEST,
            reason { handle(service, "greet", 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, -1) },
        )

        // an error of the call itself
        val failed: ServiceException =
            assertThrows(ServiceException::class.java) {
                handle(service, "greet", *GreetRequest().encode())
            }
        assertEquals(ServiceErrorReason.BAD_REQUEST, failed.reason())
        assertNull(failed.message)

        val silent = SilentService(TestSilent())
        assertEquals(ServiceErrorReason.NOT_FOUND, reason { handle(silent, "anything") })
    }

    @Test
    fun jsonCalls() {
        val service = GreeterService(TestGreeter())

        // the request and the response are their JSON
        val testCases: List<Triple<String, String, String>> =
            listOf(
                Triple("greet", """{"name":"Ada"}""", """{"greeting":"Hello, Ada!"}"""),
                Triple("step", """{"x":1,"y":2}""", """{"x":2,"y":3}"""),
                Triple("color", "2", "\"Green\""),
                Triple("color", "0", "null"),
                // a `u64` is text
                Triple("sum", "[1,2,3]", "\"6\""),
            )
        for ((call, request, response) in testCases) {
            assertEquals(response, handleJson(service, call, request), "$call: $request")
        }

        // a request that isn't a value of the type
        val badRequest: ServiceErrorReason = ServiceErrorReason.BAD_REQUEST
        assertEquals(badRequest, reason { handleJson(service, "step", """{"x":1}""") })
        assertEquals(badRequest, reason { handleJson(service, "sum", "{") })
        assertEquals(badRequest, reason { handleJson(service, "sum", "[1] 2") })
        val notUtf8: ByteArray = byteArrayOf('"'.code.toByte(), -1, '"'.code.toByte())
        assertEquals(badRequest, reason { service.handle(null, "greet", Format.JSON, notUtf8) })
    }

    @Test
    fun formats() {
        for (format in Format.entries) {
            assertEquals(Optional.of(format), Format.fromName(format.formatName()))
            assertEquals(Optional.of(format), Format.fromMediaType(format.mediaType()))
        }
        assertEquals("binary", Format.BINARY.formatName())
        assertEquals("application/json", Format.JSON.mediaType())
        assertEquals(Optional.empty<Format>(), Format.fromName("yml"))
        assertEquals(
            Optional.of(Format.JSON),
            Format.fromMediaType("Application/JSON; charset=utf-8"),
        )
        assertEquals(Optional.empty<Format>(), Format.fromMediaType("text/plain"))
    }

    @Test
    fun callsNamedLikeKeywords() {
        val service = NamesService(TestNames())
        for ((index, call) in listOf("type", "self", "handle", "new").withIndex()) {
            val response: ByteArray = handle(service, call, 1, 0, 0, 0)
            assertArrayEquals(byteArrayOf((index + 2).toByte(), 0, 0, 0), response, call)
        }
    }

    @Test
    fun vectors() {
        val lines: List<String> = Files.readAllLines(Path.of(System.getProperty("serviceVectors")))
        assertEquals(42, lines.size)
        for (line in lines) {
            val reader = JsonReader(line)
            var serviceName: String? = null
            var call: String? = null
            var format: Format? = null
            var request: String? = null
            var response: String? = null
            var status = 0
            reader.beginObject()
            while (reader.hasNext()) {
                when (reader.nextName()) {
                    "service" -> serviceName = reader.nextString()
                    "call" -> call = reader.nextString()
                    "format" -> format = Format.fromName(reader.nextString()).orElseThrow()
                    "request" -> request = reader.nextString()
                    "response" -> response = reader.nextString()
                    "status" -> status = reader.nextNumber().toInt()
                    else -> reader.skipValue()
                }
            }
            reader.endObject()
            reader.end()

            val service: Service<Void?> =
                when (serviceName) {
                    "services.Greeter" -> GreeterService(TestGreeter())
                    "services.Names" -> NamesService(TestNames())
                    "services.Silent" -> SilentService(TestSilent())
                    else -> throw AssertionError("expected a test service: $line")
                }
            assertEquals(serviceName, service.name(), line)
            val vectorCall: String = checkNotNull(call)
            val vectorFormat: Format = checkNotNull(format)
            val requestBytes: ByteArray = vectorBytes(vectorFormat, checkNotNull(request))
            val expected: String? = response
            if (expected != null) {
                assertArrayEquals(
                    vectorBytes(vectorFormat, expected),
                    service.handle(null, vectorCall, vectorFormat, requestBytes),
                    line,
                )
            } else {
                val error: ServiceException =
                    assertThrows(
                        ServiceException::class.java,
                        {
                            service.handle(null, vectorCall, vectorFormat, requestBytes)
                        },
                        line,
                    )
                assertEquals(status, error.reason().statusCode(), line)
            }
        }
    }

    /** Gets the bytes of the [text] of a vector in the [format]: hex, or the text. */
    private fun vectorBytes(format: Format, text: String): ByteArray =
        if (format == Format.BINARY) HEX.parseHex(text) else text.toByteArray()

    @Test
    fun routes() {
        var response: HttpRouter.Response = post("/services.Greeter/step", Point(5u, 6u).encode())
        assertEquals(200, response.status())
        assertEquals("application/octet-stream", response.contentType())
        assertEquals(Point(6u, 7u), Point.decode(response.body()))

        // an error is its status, with its reason phrase and its message as the body
        response = post("/services.Greeter/step", byteArrayOf(1))
        assertEquals(400, response.status())
        assertEquals("Bad Request: not enough bytes", text(response))

        // a path that isn't a call
        for (path in
            listOf(
                "/services.Greeter/missing",
                "/services.Greeter/Step",
                "/services.Greeter/farewell",
                "/services.Greeter/step/",
                "/services.Greeter",
                "/step",
                "/services.Names/type",
            )) {
            response = post(path, ByteArray(0))
            assertEquals(404, response.status(), path)
            assertEquals("Not Found", text(response), path)
        }

        // another method on the path of a call
        response = this.router.route("GET", "/services.Greeter/step", null, null, ByteArray(0))
        assertEquals(405, response.status())
        assertEquals("Method Not Allowed", text(response))
        response = this.router.route("GET", "/services.Greeter/missing", null, null, ByteArray(0))
        assertEquals(404, response.status())

        // an exception that isn't a service exception, without its message
        val failing = HttpRouter(GreeterService(FailingGreeter()))
        response =
            failing.route("POST", "/services.Greeter/step", null, null, Point(5u, 6u).encode())
        assertEquals(500, response.status())
        assertEquals("Internal Server Error", text(response))
    }

    @Test
    fun routeFormats() {
        val point: ByteArray = Point(5u, 6u).encode()
        val stepped: ByteArray = byteArrayOf(6, 0, 0, 0, 7, 0, 0, 0)
        val json: ByteArray = """{"x":5,"y":6}""".toByteArray()
        val jsonStepped: ByteArray = """{"x":6,"y":7}""".toByteArray()

        // the `fmt` query parameter is the format, which is binary without it
        val testCases: List<Triple<String, ByteArray, Pair<String, ByteArray>>> =
            listOf(
                Triple("", point, "application/octet-stream" to stepped),
                Triple("?fmt=binary", point, "application/octet-stream" to stepped),
                Triple("?fmt=json", json, "application/json" to jsonStepped),
                Triple("?a=b&fmt=json", json, "application/json" to jsonStepped),
            )
        for ((query, request, expected) in testCases) {
            val response: HttpRouter.Response = post("/services.Greeter/step$query", request)
            assertEquals(200, response.status(), query)
            assertEquals(expected.first, response.contentType(), query)
            assertArrayEquals(expected.second, response.body(), query)
        }

        // a format that isn't supported
        for (query in listOf("?fmt=yml", "?fmt=")) {
            val response: HttpRouter.Response = post("/services.Greeter/step$query", json)
            assertEquals(415, response.status(), query)
            assertEquals("Unsupported Media Type", text(response), query)
        }

        // the content type is the format without the `fmt` parameter, which is used first
        // its parameters are ignored, even with a byte that isn't ASCII
        val notAscii: Char = 0xFF.toChar()
        val contentTypes: List<Triple<String, String, Pair<ByteArray, Int>>> =
            listOf(
                Triple("", "application/json", json to 200),
                Triple("", "application/octet-stream", point to 200),
                Triple("?fmt=binary", "application/json", point to 200),
                Triple("", "text/plain", json to 415),
                Triple("", "Application/JSON ; charset=utf-8", json to 200),
                Triple("", "application/json; title=$notAscii", json to 200),
                Triple("", "application/json$notAscii", json to 415),
            )
        for ((query, contentType, expected) in contentTypes) {
            val response: HttpRouter.Response =
                post("/services.Greeter/step$query", expected.first, contentType)
            assertEquals(expected.second, response.status(), "$query $contentType")
        }

        // a JSON request that isn't valid
        assertEquals(400, post("/services.Greeter/step?fmt=json", point).status())
    }

    @Test
    fun httpServer() {
        val server: HttpServer = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        server.createContext("/", ServiceHttpHandler(GreeterService(TestGreeter())))
        server.start()
        try {
            HttpClient.newHttpClient().use { client: HttpClient ->
                val base: URI = URI.create("http://127.0.0.1:${server.address.port}")
                val body: HttpResponse.BodyHandler<String> = HttpResponse.BodyHandlers.ofString()

                var request: HttpRequest =
                    HttpRequest.newBuilder(base.resolve("/services.Greeter/step?fmt=json"))
                        .POST(HttpRequest.BodyPublishers.ofString("""{"x":5,"y":6}"""))
                        .build()
                var response: HttpResponse<String> = client.send(request, body)
                assertEquals(200, response.statusCode())
                assertEquals(
                    Optional.of("application/json"),
                    response.headers().firstValue("Content-Type"),
                )
                assertEquals("""{"x":6,"y":7}""", response.body())

                request =
                    HttpRequest.newBuilder(base.resolve("/services.Greeter/step"))
                        .header("Content-Type", "application/octet-stream")
                        .POST(HttpRequest.BodyPublishers.ofByteArray(byteArrayOf(1)))
                        .build()
                response = client.send(request, body)
                assertEquals(400, response.statusCode())
                assertEquals("Bad Request: not enough bytes", response.body())

                request =
                    HttpRequest.newBuilder(base.resolve("/services.Greeter/step")).GET().build()
                response = client.send(request, body)
                assertEquals(405, response.statusCode())
                assertEquals("Method Not Allowed", response.body())
            }
        } finally {
            server.stop(0)
        }
    }

    @Test
    fun routeAuthorization() {
        val server: HttpServer = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        server.createContext("/", ServiceHttpHandler(NamesService(AddingNames()), NumberKeys()))
        server.start()
        try {
            HttpClient.newHttpClient().use { client: HttpClient ->
                val base: URI = URI.create("http://127.0.0.1:${server.address.port}")
                val one: ByteArray = byteArrayOf(1, 0, 0, 0)

                // the context of a call is from its authorizer, which gets the call
                val testCases: List<Triple<String, String?, Pair<Int, ByteArray>>> =
                    listOf(
                        Triple("type", "10", 200 to byteArrayOf(11, 0, 0, 0)),
                        Triple("new", "100", 200 to byteArrayOf(101, 0, 0, 0)),
                        Triple("type", null, 401 to "Unauthorized".toByteArray()),
                        Triple("type", "ten", 401 to "Unauthorized".toByteArray()),
                        Triple("new", "10", 403 to "Forbidden".toByteArray()),
                        Triple("missing", "10", 404 to "Not Found".toByteArray()),
                    )
                for ((call, key, expected) in testCases) {
                    val response: HttpResponse<ByteArray> =
                        postWithKey(client, base.resolve("/services.Names/$call"), key, one)
                    assertEquals(expected.first, response.statusCode(), "call: $call, key: $key")
                    assertArrayEquals(expected.second, response.body(), "call: $call, key: $key")
                }

                // a call is authorized before its format is checked and its request is read
                for (path in listOf("/services.Names/type", "/services.Names/type?fmt=yml")) {
                    val response: HttpResponse<ByteArray> =
                        postWithKey(client, base.resolve(path), null, byteArrayOf(1))
                    assertEquals(401, response.statusCode(), path)
                }
                val response: HttpResponse<ByteArray> =
                    postWithKey(client, base.resolve("/services.Names/type"), "10", byteArrayOf(1))
                assertEquals(400, response.statusCode())
            }
        } finally {
            server.stop(0)
        }

        // the router reads the body of a call once it is authorized
        val router: HttpRouter<Int> = HttpRouter(NamesService(AddingNames()))
        var response: HttpRouter.Response =
            router.route(
                "POST",
                "/services.Names/type",
                null,
                null,
                { _: String -> throw ServiceException(ServiceErrorReason.UNAUTHORIZED) },
                { throw AssertionError("the body is read") },
            )
        assertEquals(401, response.status())
        response =
            router.route(
                "POST",
                "/services.Names/type",
                null,
                null,
                { _: String -> 10 },
                { byteArrayOf(1, 0, 0, 0) },
            )
        assertArrayEquals(byteArrayOf(11, 0, 0, 0), response.body())
    }

    @Test
    fun clients() {
        val client = GreeterClient(LocalTransport(GreeterService(TestGreeter()), null))

        val response: GreetResponse = client.greet(GreetRequest(name = "Ada"))
        assertEquals("Hello, Ada!", response.greeting)
        assertEquals(Point(2u, 3u), client.step(Point(1u, 2u)))
        assertEquals(Optional.of(Color.GREEN), client.color(2u))
        assertEquals(Optional.empty<Color>(), client.color(0u))
        assertEquals(6uL, client.sum(UIntList.copyOf(listOf(1u, 2u, 3u))))

        // an error of the call
        assertEquals(ServiceErrorReason.BAD_REQUEST, clientReason { client.greet(GreetRequest()) })

        // the calls of a client are named like the functions of the interface
        val names = NamesClient(LocalTransport(NamesService(TestNames()), null))
        assertEquals(2u, names.type(1u))
        assertEquals(3u, names.self(1u))
        assertEquals(4u, names.handle(1u))
        assertEquals(5u, names.new(1u))
    }

    @Test
    fun subServiceClients() {
        val items = LocalTransport(ItemsService(TestItems()), null)
        val shop = ShopClient(items)
        assertEquals(300uL, shop.items().price(3u))
        assertEquals(400uL, shop.carts().items().price(4u))
        assertEquals(ServiceErrorReason.NOT_FOUND, clientReason { shop.carts().count(5u) })

        // a service with calls and a sub-service
        val carts = ShopClient(LocalTransport(CartsService(TestCarts()), null))
        assertEquals(6u, carts.carts().count(5u))

        // a sub-service of another schema file
        val greeters = ShopClient(LocalTransport(GreeterService(TestGreeter()), null))
        assertEquals(6uL, greeters.greeter().sum(UIntList.copyOf(listOf(1u, 2u, 3u))))

        // sub-services named like the members of a client and like keywords
        val names = SubNamesClient(items)
        assertEquals(100uL, names.transport().price(1u))
        assertEquals(200uL, names.new().price(2u))
        assertEquals(300uL, names.type().price(3u))
        assertEquals(400uL, names.self().price(4u))
        assertEquals(500uL, names.property().price(5u))
        assertEquals(600uL, names.goods().price(6u))
    }

    @Test
    fun jsonClients() {
        val transport: LocalTransport<Void?> =
            LocalTransport(GreeterService(TestGreeter()), null).withFormat(Format.JSON)
        assertEquals(Format.JSON, transport.format())
        val client = GreeterClient(transport)

        // a call is in the format of the transport
        val response: GreetResponse = client.greet(GreetRequest(name = "Ada"))
        assertEquals("Hello, Ada!", response.greeting)
        assertEquals(Point(2u, 3u), client.step(Point(1u, 2u)))
        assertEquals(Optional.of(Color.GREEN), client.color(2u))
        assertEquals(6uL, client.sum(UIntList.copyOf(listOf(1u, 2u, 3u))))
        assertEquals(ServiceErrorReason.BAD_REQUEST, clientReason { client.greet(GreetRequest()) })

        // a response that isn't JSON of the type
        val fixed =
            GreeterClient(
                object : Transport {
                    override fun format(): Format = Format.JSON

                    override fun call(
                        service: String,
                        call: String,
                        request: ByteArray,
                    ): ByteArray = """{"x":1}""".toByteArray()
                }
            )
        clientError(ClientException.Kind.INVALID_RESPONSE) { fixed.step(Point(1u, 2u)) }
    }

    @Test
    fun clientErrors() {
        // a local transport gives every call the same context
        val transport: LocalTransport<Int> = LocalTransport(NamesService(AddingNames()), 10)
        assertEquals(11u, NamesClient(transport).type(1u))

        // a local transport only has its own service
        val notFound: ServiceErrorReason = ServiceErrorReason.NOT_FOUND
        val one: ByteArray = byteArrayOf(1, 0, 0, 0)
        assertEquals(notFound, clientReason { transport.call("services.Greeter", "type", one) })
        assertEquals(notFound, clientReason { transport.call("services.Names", "missing", one) })

        // a response that isn't a value of the type
        val client = GreeterClient(Transport { _, _, _ -> byteArrayOf(1, 2, 3) })
        val error: ClientException =
            clientError(ClientException.Kind.INVALID_RESPONSE) { client.step(Point(1u, 2u)) }
        assertEquals("invalid response: not enough bytes", error.toString())
    }

    @Test
    fun httpClients() {
        val server: HttpServer = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        server.createContext(
            "/services.Names/",
            ServiceHttpHandler(NamesService(AddingNames()), NumberKeys()),
        )
        server.createContext(
            "/services.Greeter/",
            ServiceHttpHandler(GreeterService(TestGreeter())),
        )
        server.createContext("/services.Greeter/teapot") { exchange: HttpExchange ->
            exchange.use { exchange.sendResponseHeaders(418, -1) }
        }
        server.start()
        try {
            HttpClient.newHttpClient().use { httpClient: HttpClient ->
                val url = "http://127.0.0.1:${server.address.port}/"

                // a call goes to the router, and its headers go with it
                val transport = HttpTransport(httpClient, url)
                val client = GreeterClient(transport)
                assertEquals(Point(2u, 3u), client.step(Point(1u, 2u)))
                assertEquals(6uL, client.sum(UIntList.copyOf(listOf(1u, 2u, 3u))))
                val names = NamesClient(transport.withHeader("Authorization", "10"))
                assertEquals(11u, names.type(1u))

                // an error is the reason of its status, with its message from the body
                assertEquals(ServiceErrorReason.FORBIDDEN, clientReason { names.new(1u) })
                val unkeyed = NamesClient(transport)
                assertEquals(ServiceErrorReason.UNAUTHORIZED, clientReason { unkeyed.type(1u) })
                val error: ServiceException =
                    clientError(ClientException.Kind.SERVICE) {
                            transport.call("services.Greeter", "step", byteArrayOf(1))
                        }
                        .serviceException()
                        .orElseThrow()
                assertEquals(ServiceErrorReason.BAD_REQUEST, error.reason())
                assertEquals("not enough bytes", error.message)
                assertEquals(
                    ServiceErrorReason.NOT_FOUND,
                    clientReason { transport.call("services.Greeter", "missing", ByteArray(0)) },
                )

                // a call in JSON, and its error
                val json: HttpTransport = transport.withFormat(Format.JSON)
                val jsonClient = GreeterClient(json)
                assertEquals(Point(2u, 3u), jsonClient.step(Point(1u, 2u)))
                assertEquals(6uL, jsonClient.sum(UIntList.copyOf(listOf(1u, 2u, 3u))))
                assertEquals(
                    ServiceErrorReason.BAD_REQUEST,
                    clientReason { jsonClient.greet(GreetRequest()) },
                )
                assertEquals(
                    ServiceErrorReason.BAD_REQUEST,
                    clientReason { json.call("services.Greeter", "step", "[1]".toByteArray()) },
                )

                // a status that isn't a reason
                clientError(ClientException.Kind.TRANSPORT) {
                    transport.call("services.Greeter", "teapot", ByteArray(0))
                }
            }
        } finally {
            server.stop(0)
        }
    }
}
