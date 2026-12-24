package io.github.protopacket.ktor

import io.github.protopacket.service.ServiceException
import io.ktor.server.application.ApplicationCall

/**
 * An [Authorizer] of the calls of a service with `suspend` calls, which can wait. (ex: for a
 * database)
 *
 * [protoPacket] runs it before the request is read, so a call that isn't authorized isn't decoded.
 * An exception of it that isn't a [ServiceException] is logged, and is `500 Internal Server Error`
 * without its message.
 */
public fun interface SuspendAuthorizer<C> {

    /**
     * Authorizes a [call] of a [service] (ex: `services.Greeter`) with its [request], whose body
     * isn't read. Gets the context of the call.
     *
     * @throws ServiceException if the call isn't authorized (ex: `UNAUTHORIZED`)
     */
    public suspend fun authorize(service: String, call: String, request: ApplicationCall): C
}
