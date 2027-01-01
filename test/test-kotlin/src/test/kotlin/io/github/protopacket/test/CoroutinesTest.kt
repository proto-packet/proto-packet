package io.github.protopacket.test

import io.github.protopacket.coroutines.SuspendHttpRouter
import io.github.protopacket.ktor.SuspendAuthorizer
import io.github.protopacket.ktor.protoPacket
import io.github.protopacket.service.ClientException
import io.github.protopacket.service.Format
import io.github.protopacket.service.HttpRouter
import io.github.protopacket.service.HttpTransport
import io.github.protopacket.service.LocalTransport
import io.github.protopacket.service.ServiceErrorReason
import io.github.protopacket.service.ServiceException
import io.github.protopacket.test.suspending.library.Book
import io.github.protopacket.test.suspending.library.Books
import io.github.protopacket.test.suspending.library.BooksClient
import io.github.protopacket.test.suspending.library.BooksService
import io.github.protopacket.test.suspending.library.Empty
import io.github.protopacket.test.suspending.library.EmptyService
import io.github.protopacket.test.suspending.library.Library
import io.github.protopacket.test.suspending.library.LibraryClient
import io.github.protopacket.test.suspending.library.LibraryService
import io.ktor.server.application.ApplicationCall
import io.ktor.server.cio.CIO
import io.ktor.server.engine.embeddedServer
import io.ktor.server.routing.routing
import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Job
import kotlinx.coroutines.TimeoutCancellationException
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Test

/** The books of the tests, whose context is the number they add to a request. */
class TestBooks : Books<Int> {

    /** Completes once a call waits. */
    val waiting: CompletableDeferred<Unit> = CompletableDeferred()

    /** Completes once a call that waits is cancelled. */
    val cancelled: CompletableDeferred<Unit> = CompletableDeferred()

    override suspend fun find(context: Int, request: UInt): Book {
        delay(1.milliseconds)
        if (request == 0u) {
            throw ServiceException(ServiceErrorReason.NOT_FOUND, "no book")
        }
        return Book(request + context.toUInt(), "Book $request")
    }

    override suspend fun wait_(context: Int, request: UInt): UInt {
        this.waiting.complete(Unit)
        try {
            awaitCancellation()
        } finally {
            this.cancelled.complete(Unit)
        }
    }

    /** Fails with an exception of its own for 0, and with a timeout of its own otherwise. */
    override suspend fun handle(context: Int, request: UInt): UInt {
        if (request == 0u) {
            throw IllegalStateException("a secret")
        }
        return withTimeout(1.milliseconds) { awaitCancellation() }
    }

    @Deprecated("Deprecated in the schema.")
    override suspend fun old(context: Int, request: UInt): UInt = request
}

/** The library of the tests, which has twice as many books as asked for. */
class TestLibrary : Library<Void?> {

    override suspend fun count(context: Void?, request: UInt): ULong = request * 2uL
}

/** The service without calls of the tests. */
class TestEmpty : Empty<Void?>

/** Tests the services and the clients with `suspend` calls. */
class CoroutinesTest {

    /** Gets the reason of the service error of a call the [block] makes. */
    private fun reason(block: suspend () -> Unit): ServiceErrorReason {
        val error: ClientException =
            assertThrows(ClientException::class.java) { runBlocking { block() } }
        assertEquals(ClientException.Kind.SERVICE, error.kind(), error.toString())
        return error.serviceException().orElseThrow().reason()
    }

    @Test
    fun localCalls() {
        assertEquals("library.Books", BooksService.NAME)
        assertEquals(listOf("find", "wait", "handle", "old"), BooksService.CALLS)
        for (format in Format.entries) {
            val books = BooksService(TestBooks()).toBlocking()
            val client = BooksClient(LocalTransport(books, 10).withFormat(format))
            assertEquals(Book(11u, "Book 1"), runBlocking { client.find(1u) })
            assertEquals(ServiceErrorReason.NOT_FOUND, reason { client.find(0u) })
        }

        // a client of a sub-service
        val library = LocalTransport(LibraryService(TestLibrary()).toBlocking(), null)
        assertEquals(6uL, runBlocking { LibraryClient(library).count(3u) })
        val books = LocalTransport(BooksService(TestBooks()).toBlocking(), 0)
        assertEquals(
            Book(2u, "Book 2"),
            runBlocking { LibraryClient(books).books().find(2u) },
        )

        val empty = LocalTransport(EmptyService(TestEmpty()).toBlocking(), null)
        assertEquals(
            ServiceErrorReason.NOT_FOUND,
            reason { empty.call("library.Empty", "missing", ByteArray(0)) },
        )
    }

    @Test
    fun localCancellation() = runBlocking {
        val books = TestBooks()
        val client = BooksClient(LocalTransport(BooksService(books).toBlocking(), 0))
        val call: Job = launch { client.wait_(1u) }
        withTimeout(10.seconds) {
            books.waiting.await()
            call.cancelAndJoin()
            books.cancelled.await()
        }
    }

    @Test
    fun router() = runBlocking {
        val router: SuspendHttpRouter<Int> = SuspendHttpRouter(BooksService(TestBooks()))
        val request: ByteArray = byteArrayOf(1, 0, 0, 0)

        /** Routes a request of the [method] to the [path], with the [contentType]. */
        suspend fun route(
            method: String,
            path: String,
            contentType: String? = null,
            authorize: suspend (String) -> Int = { 5 },
            body: suspend () -> ByteArray = { request },
        ): HttpRouter.Response = router.route(method, path, null, contentType, authorize, body)

        val found: HttpRouter.Response = route("POST", "/library.Books/find")
        assertEquals(200, found.status())
        assertEquals(Book(6u, "Book 1"), Book.decode(found.body()))
        assertEquals(404, route("POST", "/library.Books/missing").status())
        assertEquals(404, route("POST", "/library.Library/find").status())
        assertEquals("POST", route("GET", "/library.Books/find").allow())
        assertEquals(415, route("POST", "/library.Books/find", "text/csv").status())

        // a call is authorized before its body is read
        val unauthorized: HttpRouter.Response =
            route(
                "POST",
                "/library.Books/find",
                authorize = { throw ServiceException(ServiceErrorReason.UNAUTHORIZED) },
                body = { throw IllegalStateException("the body is read") },
            )
        assertEquals(401, unauthorized.status())
        val tooLarge: HttpRouter.Response =
            route(
                "POST",
                "/library.Books/find",
                body = { throw HttpRouter.PayloadTooLargeException(1) },
            )
        assertEquals(413, tooLarge.status())

        // an exception and a timeout of the service are errors without their messages
        for (number in listOf<Byte>(0, 1)) {
            val failed: HttpRouter.Response =
                route("POST", "/library.Books/handle", body = { byteArrayOf(number, 0, 0, 0) })
            assertEquals(500, failed.status())
            assertEquals("Internal Server Error", String(failed.body()))
        }

        // a cancelled request is cancelled, and not an error of the service
        assertThrows(TimeoutCancellationException::class.java) {
            runBlocking {
                withTimeout(20.milliseconds) { route("POST", "/library.Books/wait") }
            }
        }
        return@runBlocking
    }

    @Test
    fun ktor() {
        val books = TestBooks()
        val server =
            embeddedServer(CIO, port = 0, host = "127.0.0.1") {
                    routing {
                        protoPacket(
                            BooksService(books),
                            SuspendAuthorizer { service, call, request: ApplicationCall ->
                                delay(1.milliseconds)
                                assertEquals("library.Books", service)
                                val key: Int =
                                    request.request.headers["Authorization"]?.toIntOrNull()
                                        ?: throw ServiceException(ServiceErrorReason.UNAUTHORIZED)
                                if (call == "handle" && key < 100) {
                                    throw ServiceException(ServiceErrorReason.FORBIDDEN)
                                }
                                key
                            },
                        )
                        protoPacket(LibraryService(TestLibrary()), maxRequestBytes = 4)
                    }
                }
                .start(wait = false)
        try {
            HttpClient.newHttpClient().use { httpClient: HttpClient ->
                val port: Int = runBlocking { server.engine.resolvedConnectors().first().port }
                val url = "http://127.0.0.1:$port"
                val transport = HttpTransport(httpClient, url)
                val keyed: HttpTransport = transport.withHeader("Authorization", "10")
                for (format in Format.entries) {
                    val client = BooksClient(keyed.withFormat(format))
                    val found: List<Book> = runBlocking {
                        val calls: List<Deferred<Book>> =
                            (1u..32u).map { id: UInt -> async { client.find(id) } }
                        calls.awaitAll()
                    }
                    assertEquals((1u..32u).map { id: UInt -> Book(id + 10u, "Book $id") }, found)
                    assertEquals(ServiceErrorReason.NOT_FOUND, reason { client.find(0u) })
                    assertEquals(ServiceErrorReason.FORBIDDEN, reason { client.handle(0u) })
                }
                val unkeyed = BooksClient(transport)
                assertEquals(ServiceErrorReason.UNAUTHORIZED, reason { unkeyed.find(1u) })

                // an exception of the service has no message
                val admin = BooksClient(transport.withHeader("Authorization", "100"))
                val failed: ClientException =
                    assertThrows(ClientException::class.java) { runBlocking { admin.handle(0u) } }
                val error: ServiceException = failed.serviceException().orElseThrow()
                assertEquals(ServiceErrorReason.INTERNAL_SERVER_ERROR, error.reason())
                assertNull(error.message)

                // a body past the limit, with its length and without it
                assertEquals(6uL, runBlocking { LibraryClient(transport).count(3u) })
                val large = ByteArray(5)
                for (body in
                    listOf(
                        HttpRequest.BodyPublishers.ofByteArray(large),
                        HttpRequest.BodyPublishers.ofInputStream { large.inputStream() },
                    )) {
                    val response: HttpResponse<ByteArray> =
                        httpClient.send(
                            HttpRequest.newBuilder(URI.create("$url/library.Library/count"))
                                .POST(body)
                                .build(),
                            HttpResponse.BodyHandlers.ofByteArray(),
                        )
                    assertEquals(413, response.statusCode())
                }
            }
        } finally {
            server.stop(0, 0)
        }
    }
}
