package io.github.protopacket.coroutines

import io.github.protopacket.service.Format
import io.github.protopacket.service.HttpRouter
import io.github.protopacket.service.HttpRoutes
import io.github.protopacket.service.ServiceErrorReason
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive

/** The HTTP routes of a [service] with `suspend` calls, which are those of an [HttpRouter]. */
public class SuspendHttpRouter<C>(
    /** The service. */
    public val service: SuspendService<C>
) {

    /** The routes of the service. */
    private val routes = HttpRoutes(service.name(), service.calls())

    /**
     * Routes an HTTP request to a call of the service, once the [authorization] authorizes the call
     * with its name.
     * - The [path] and the [query] aren't decoded, and the query is without its `?`.
     * - The [authorization] gets the context of the call.
     * - The [body] is read once the call is authorized.
     * - A cancelled request has no response, and a timeout of the service is an error of it.
     */
    public suspend fun route(
        method: String,
        path: String,
        query: String?,
        contentType: String?,
        authorization: suspend (call: String) -> C,
        body: suspend () -> ByteArray,
    ): HttpRouter.Response {
        val call: String =
            this.routes.call(path).orElse(null)
                ?: return HttpRoutes.error(ServiceErrorReason.NOT_FOUND, null)
        if (method != "POST") {
            return HttpRoutes.error(ServiceErrorReason.METHOD_NOT_ALLOWED, null)
        }
        val context: C =
            try {
                authorization(call)
            } catch (error: Exception) {
                currentCoroutineContext().ensureActive()
                return HttpRoutes.failed(path, error)
            }
        val format: Format =
            HttpRoutes.format(query, contentType).orElse(null)
                ?: return HttpRoutes.error(ServiceErrorReason.UNSUPPORTED_MEDIA_TYPE, null)
        val request: ByteArray =
            try {
                body()
            } catch (_: HttpRouter.PayloadTooLargeException) {
                return HttpRoutes.payloadTooLarge()
            }
        return try {
            HttpRoutes.success(format, this.service.handle(context, call, format, request))
        } catch (error: Exception) {
            currentCoroutineContext().ensureActive()
            HttpRoutes.failed(path, error)
        }
    }
}
