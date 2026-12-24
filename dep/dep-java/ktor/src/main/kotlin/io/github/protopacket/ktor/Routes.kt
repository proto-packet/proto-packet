package io.github.protopacket.ktor

import io.github.protopacket.coroutines.SuspendHttpRouter
import io.github.protopacket.coroutines.SuspendService
import io.github.protopacket.service.HttpRouter
import io.github.protopacket.service.Service
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.server.application.ApplicationCall
import io.ktor.server.request.httpMethod
import io.ktor.server.request.queryString
import io.ktor.server.request.receiveChannel
import io.ktor.server.request.uri
import io.ktor.server.response.respondBytes
import io.ktor.server.routing.Route
import io.ktor.server.routing.RoutingCall
import io.ktor.server.routing.route
import io.ktor.utils.io.ByteReadChannel
import io.ktor.utils.io.jvm.javaio.toInputStream
import io.ktor.utils.io.readBuffer
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.io.readByteArray

/** The parameter of the path of a call after the name of its service, in segments. */
private const val CALL_PARAM: String = "call"

/** Serves a [service] without a context, which every call is authorized for. */
public fun Route.protoPacket(
    service: SuspendService<Void?>,
    maxRequestBytes: Int = HttpRouter.DEFAULT_MAX_REQUEST_BYTES,
) {
    this.protoPacket(
        service,
        { _: String, _: String, _: ApplicationCall -> null },
        maxRequestBytes,
    )
}

/**
 * Serves a [service] with `suspend` calls with the routes of a [SuspendHttpRouter], once the
 * [authorizer] authorizes a call.
 * - Each path of the service in this route is routed using its raw undecoded path. (ex:
 *   `/services.Greeter/greet`)
 * - A call runs in the coroutine of its request, so it must not block its thread.
 * - The body of a request is read up to [maxRequestBytes] once its call is authorized.
 */
public fun <C> Route.protoPacket(
    service: SuspendService<C>,
    authorizer: SuspendAuthorizer<C>,
    maxRequestBytes: Int = HttpRouter.DEFAULT_MAX_REQUEST_BYTES,
) {
    require(maxRequestBytes >= 0) { "max request bytes must not be negative" }
    val router: SuspendHttpRouter<C> = SuspendHttpRouter(service)
    val name: String = service.name()
    this.handleService(name) { call: RoutingCall, path: String ->
        router.route(
            call.request.httpMethod.value,
            path,
            call.request.queryString().ifEmpty { null },
            call.request.headers[HttpHeaders.ContentType],
            { callName: String -> authorizer.authorize(name, callName, call) },
            { readBody(call, maxRequestBytes) },
        )
    }
}

/** Serves a [service] without a context, which every call is authorized for. */
public fun Route.protoPacket(
    service: Service<Void?>,
    maxRequestBytes: Int = HttpRouter.DEFAULT_MAX_REQUEST_BYTES,
) {
    this.protoPacket(
        service,
        { _: String, _: String, _: ApplicationCall -> null },
        maxRequestBytes,
    )
}

/**
 * Serves a [service] with the routes of an [HttpRouter], once the [authorizer] authorizes a call.
 * - Each path of the service in this route is routed using its raw undecoded path. (ex:
 *   `/services.Greeter/greet`)
 * - The router runs on `Dispatchers.IO`, since a call blocks its thread.
 * - The body of a request is read up to [HttpRouter.DEFAULT_MAX_REQUEST_BYTES] once its call is
 *   authorized.
 */
public fun <C> Route.protoPacket(service: Service<C>, authorizer: Authorizer<C>) {
    this.protoPacket(service, authorizer, HttpRouter.DEFAULT_MAX_REQUEST_BYTES)
}

/**
 * Serves a [service] with the routes of an [HttpRouter], once the [authorizer] authorizes a call.
 * - Each path of the service in this route is routed using its raw undecoded path. (ex:
 *   `/services.Greeter/greet`)
 * - The router runs on `Dispatchers.IO`, since a call blocks its thread.
 * - The body of a request is read up to [maxRequestBytes] once its call is authorized.
 */
public fun <C> Route.protoPacket(
    service: Service<C>,
    authorizer: Authorizer<C>,
    maxRequestBytes: Int,
) {
    require(maxRequestBytes >= 0) { "max request bytes must not be negative" }
    val router: HttpRouter<C> = HttpRouter(service)
    val name: String = service.name()
    this.handleService(name) { call: RoutingCall, path: String ->
        val body: ByteReadChannel = call.receiveChannel()
        withContext(Dispatchers.IO) {
            router.route(
                call.request.httpMethod.value,
                path,
                call.request.queryString().ifEmpty { null },
                call.request.headers[HttpHeaders.ContentType],
                { callName: String -> authorizer.authorize(name, callName, call) },
                {
                    HttpRouter.readBody(
                        body.toInputStream(),
                        call.request.headers[HttpHeaders.ContentLength],
                        maxRequestBytes,
                    )
                },
            )
        }
    }
}

/**
 * Handles the paths of the service with the [name] in this route, with the response the [respond]
 * function gives for a call and its raw undecoded path.
 */
private fun Route.handleService(
    name: String,
    respond: suspend (call: RoutingCall, path: String) -> HttpRouter.Response,
) {
    this.route("/$name/{$CALL_PARAM...}") {
        handle {
            val call: RoutingCall = this.call
            val callSegments: Int = call.parameters.getAll(CALL_PARAM).orEmpty().size
            val path: String = rawServicePath(call.request.uri, callSegments)
            val response: HttpRouter.Response = respond(call, path)
            val allow: String? = response.allow()
            if (allow != null) {
                call.response.headers.append(HttpHeaders.Allow, allow)
            }
            call.respondBytes(
                response.body(),
                ContentType.parse(response.contentType()),
                HttpStatusCode.fromValue(response.status()),
            )
        }
    }
}

/**
 * Reads the body of the request of the [call] up to [maxBytes].
 *
 * @throws HttpRouter.PayloadTooLargeException if the body exceeds the limit
 */
private suspend fun readBody(call: RoutingCall, maxBytes: Int): ByteArray {
    val contentLength: Long? =
        call.request.headers[HttpHeaders.ContentLength]?.trim()?.toLongOrNull()
    if (contentLength != null && contentLength > maxBytes) {
        throw HttpRouter.PayloadTooLargeException(maxBytes)
    }
    val body: ByteArray = call.receiveChannel().readBuffer(maxBytes + 1L).readByteArray()
    if (body.size > maxBytes) {
        throw HttpRouter.PayloadTooLargeException(maxBytes)
    }
    return body
}

/** Extracts the raw undecoded service and call path segments from [rawUri]. */
private fun rawServicePath(rawUri: String, callSegmentCount: Int): String {
    val queryIndex: Int = rawUri.indexOf('?')
    val rawPath: String = if (queryIndex < 0) rawUri else rawUri.substring(0, queryIndex)
    val segments: List<String> = rawPath.split('/')
    val take: Int = callSegmentCount + 1
    if (segments.size <= take) {
        return rawPath
    }
    return "/" + segments.subList(segments.size - take, segments.size).joinToString("/")
}
