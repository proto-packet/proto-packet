package io.github.protopacket.ktor

import io.github.protopacket.service.ServiceException
import io.ktor.server.application.ApplicationCall

/**
 * An authorizer of the calls of a service, which gets the context of a call from its Ktor call.
 *
 * [protoPacket] runs it before the request is read, so a call that isn't authorized isn't decoded.
 * An exception of it that isn't a [ServiceException] is logged, and is `500 Internal Server Error`
 * without its message.
 *
 * It isn't `suspend`, so a lookup that is (ex: a database) goes in Ktor's `Authentication` plugin
 * and the authorizer reads its principal.
 */
public fun interface Authorizer<C> {

    /**
     * Authorizes a [call] of a [service] (ex: `services.Greeter`) with its [request], whose body
     * isn't read. Gets the context of the call.
     *
     * @throws ServiceException if the call isn't authorized (ex: `UNAUTHORIZED`)
     */
    public fun authorize(service: String, call: String, request: ApplicationCall): C
}
