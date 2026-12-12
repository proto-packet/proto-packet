package io.github.protopacket.test

import io.github.protopacket.ktor.Authorizer
import io.github.protopacket.ktor.protoPacket
import io.github.protopacket.service.ClientException
import io.github.protopacket.service.Format
import io.github.protopacket.service.HttpTransport
import io.github.protopacket.service.ServiceErrorReason
import io.github.protopacket.service.ServiceException
import io.github.protopacket.types.IntList
import io.ktor.server.application.ApplicationCall
import io.ktor.server.cio.CIO
import io.ktor.server.cio.CIOApplicationEngine
import io.ktor.server.engine.EmbeddedServer
import io.ktor.server.engine.embeddedServer
import io.ktor.server.routing.route
import io.ktor.server.routing.routing
import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import kotlinx.coroutines.runBlocking
import org.junit.jupiter.api.AfterEach
import org.junit.jupiter.api.Assertions.assertArrayEquals
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.BeforeEach
import org.junit.jupiter.api.Test
import services.GreetRequest
import services.GreeterClient
import services.GreeterService
import services.NamesClient
import services.NamesService
import structs.nested.Point

/**
 * The Ktor authorizer of the tests, whose key is the number that is the context.
 *
 * The `new` call needs a key of at least 100.
 */
class KtorNumberKeys : Authorizer<Int> {

    override fun authorize(service: String, call: String, request: ApplicationCall): Int {
        assertEquals("services.Names", service)
        val key: Int =
            request.request.headers["Authorization"]?.toIntOrNull()
                ?: throw ServiceException(ServiceErrorReason.UNAUTHORIZED)
        if (call == "new" && key < 100) {
            throw ServiceException(ServiceErrorReason.FORBIDDEN)
        }
        return key
    }
}

/** Tests the Ktor routes of a service, called by the HTTP transport. */
class KtorTest {

    /** The server of the tests. */
    private lateinit var server:
        EmbeddedServer<CIOApplicationEngine, CIOApplicationEngine.Configuration>

    /** The URL of the server. */
    private lateinit var url: String

    /** The client of the server. */
    private lateinit var client: HttpClient

    /**
     * Starts a server on a free port.
     * - The names service has its authorizer, & the greeter has none.
     * - The failing greeter is in the `/failing` route.
     */
    @BeforeEach
    fun start() {
        this.server =
            embeddedServer(CIO, port = 0, host = "127.0.0.1") {
                    routing {
                        protoPacket(NamesService(AddingNames()), KtorNumberKeys())
                        protoPacket(GreeterService(TestGreeter()))
                        route("/failing") { protoPacket(GreeterService(FailingGreeter())) }
                    }
                }
                .start(wait = false)
        val port: Int = runBlocking { server.engine.resolvedConnectors().first().port }
        this.url = "http://127.0.0.1:$port"
        this.client = HttpClient.newHttpClient()
    }

    /** Stops the server. */
    @AfterEach
    fun stop() {
        this.client.close()
        this.server.stop(0, 0)
    }

    /** Gets the reason of the service error of a call the [block] makes. */
    private fun reason(block: () -> Unit): ServiceErrorReason {
        val error: ClientException = assertThrows(ClientException::class.java) { block() }
        assertEquals(ClientException.Kind.SERVICE, error.kind(), error.toString())
        return error.serviceException().orElseThrow().reason()
    }

    @Test
    fun calls() {
        val transport = HttpTransport(this.client, this.url)
        val client = GreeterClient(transport)
        assertEquals("Hello, Ada!", client.greet(GreetRequest(name = "Ada")).greeting)
        assertEquals(Point(2, 3), client.step(Point(1, 2)))
        assertEquals(6L, client.sum(IntList.of(1, 2, 3)))

        // a call in JSON
        val json = GreeterClient(transport.withFormat(Format.JSON))
        assertEquals(Point(2, 3), json.step(Point(1, 2)))
        assertEquals(6L, json.sum(IntList.of(1, 2, 3)))
        assertEquals(ServiceErrorReason.BAD_REQUEST, reason { json.greet(GreetRequest()) })
    }

    @Test
    fun authorization() {
        val transport = HttpTransport(this.client, this.url)

        // the context of a call is from its authorizer, which gets the call
        assertEquals(11, NamesClient(transport.withHeader("Authorization", "10")).type(1))
        assertEquals(101, NamesClient(transport.withHeader("Authorization", "100")).new(1))
        val keyed = NamesClient(transport.withHeader("Authorization", "10"))
        assertEquals(ServiceErrorReason.FORBIDDEN, reason { keyed.new(1) })
        val unkeyed = NamesClient(transport)
        assertEquals(ServiceErrorReason.UNAUTHORIZED, reason { unkeyed.type(1) })

        // a call is authorized before its request is read
        assertEquals(
            ServiceErrorReason.UNAUTHORIZED,
            reason { transport.call("services.Names", "type", byteArrayOf(1)) },
        )
    }

    @Test
    fun errors() {
        val transport = HttpTransport(this.client, this.url)

        // an error is the reason of its status, with its message from the body
        var error: ServiceException =
            assertThrows(ClientException::class.java) {
                    transport.call("services.Greeter", "step", byteArrayOf(1))
                }
                .serviceException()
                .orElseThrow()
        assertEquals(ServiceErrorReason.BAD_REQUEST, error.reason())
        assertEquals("not enough bytes", error.message)

        // a call the service doesn't have, & a service the server doesn't have
        for (path in listOf("services.Greeter/missing", "services.Greeter/step/a")) {
            val service: String = path.substringBefore('/')
            val call: String = path.substringAfter('/')
            assertEquals(
                ServiceErrorReason.NOT_FOUND,
                reason { transport.call(service, call, ByteArray(0)) },
                path,
            )
        }
        assertEquals(
            ServiceErrorReason.NOT_FOUND,
            reason { transport.call("services.Silent", "missing", ByteArray(0)) },
        )

        // another method on the path of a call
        val request: HttpRequest =
            HttpRequest.newBuilder(URI.create("${this.url}/services.Greeter/step")).GET().build()
        val response: HttpResponse<ByteArray> =
            this.client.send(request, HttpResponse.BodyHandlers.ofByteArray())
        assertEquals(405, response.statusCode())
        assertArrayEquals("Method Not Allowed".toByteArray(), response.body())

        // an exception that isn't a service exception, without its message
        val failing = GreeterClient(HttpTransport(this.client, "${this.url}/failing"))
        error =
            assertThrows(ClientException::class.java) { failing.step(Point(1, 2)) }
                .serviceException()
                .orElseThrow()
        assertEquals(ServiceErrorReason.INTERNAL_SERVER_ERROR, error.reason())
        assertNull(error.message)
    }

    @Test
    fun routes() {
        // a service in a route serves the paths in its route
        val failing = GreeterClient(HttpTransport(this.client, "${this.url}/failing"))
        val request = GreetRequest(name = "Ada")
        assertEquals("Hello, Ada!", failing.greet(request).greeting)
        val other = GreeterClient(HttpTransport(this.client, "${this.url}/other"))
        assertEquals(ServiceErrorReason.NOT_FOUND, reason { other.greet(request) })
    }
}
