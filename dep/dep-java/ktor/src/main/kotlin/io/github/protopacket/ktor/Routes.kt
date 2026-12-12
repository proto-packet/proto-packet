package io.github.protopacket.ktor

import io.github.protopacket.service.HttpRouter
import io.github.protopacket.service.Service
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.server.application.ApplicationCall
import io.ktor.server.request.httpMethod
import io.ktor.server.request.queryString
import io.ktor.server.request.receiveChannel
import io.ktor.server.response.respondBytes
import io.ktor.server.routing.Route
import io.ktor.server.routing.RoutingCall
import io.ktor.server.routing.route
import io.ktor.utils.io.ByteReadChannel
import io.ktor.utils.io.jvm.javaio.toInputStream
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** The parameter of the path of a call after the name of its service, in segments. */
private const val CALL_PARAM: String = "call"

/** Serves a [service] without a context, which every call is authorized for. */
public fun Route.protoPacket(service: Service<Void?>) {
    this.protoPacket(service) { _: String, _: String, _: ApplicationCall -> null }
}

/**
 * Serves a [service] with the routes of an [HttpRouter], once the [authorizer] authorizes a call.
 * - Each path of the service in this route is routed. (ex: `/services.Greeter/greet`)
 * - Its call is the path after the service, decoded by Ktor.
 * - The router runs on `Dispatchers.IO`, since a call blocks its thread.
 * - The body of a request is read whole, once its call is authorized.
 */
public fun <C> Route.protoPacket(service: Service<C>, authorizer: Authorizer<C>) {
    val router: HttpRouter<C> = HttpRouter(service)
    val name: String = service.name()
    this.route("/$name/{$CALL_PARAM...}") {
        handle {
            val call: RoutingCall = this.call
            val path: String =
                "/$name/" + call.parameters.getAll(CALL_PARAM).orEmpty().joinToString("/")
            val body: ByteReadChannel = call.receiveChannel()
            val response: HttpRouter.Response =
                withContext(Dispatchers.IO) {
                    router.route(
                        call.request.httpMethod.value,
                        path,
                        call.request.queryString().ifEmpty { null },
                        call.request.headers[HttpHeaders.ContentType],
                        { callName: String -> authorizer.authorize(name, callName, call) },
                        { body.toInputStream().readAllBytes() },
                    )
                }
            call.respondBytes(
                response.body(),
                ContentType.parse(response.contentType()),
                HttpStatusCode.fromValue(response.status()),
            )
        }
    }
}
