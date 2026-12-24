package io.github.protopacket.coroutines

import io.github.protopacket.service.Format
import io.github.protopacket.service.LocalTransport
import io.github.protopacket.service.Service
import io.github.protopacket.service.ServiceException
import kotlinx.coroutines.runBlocking

/**
 * A [Service] whose calls are `suspend` functions, with a context of the type [C].
 *
 * The code generated with `--coroutines` implements this with a class that holds an implementation
 * of the interface of a service. (ex: a `GreeterService` holds a `Greeter`)
 */
public interface SuspendService<C> {

    /** Gets the name of the service. (ex: `services.Greeter`) */
    public fun name(): String

    /** Gets the names of the calls, in the order of the schema. */
    public fun calls(): List<String>

    /**
     * Handles the [call] with its [context] and its [request] in the [format]. Gets the encoded
     * response, in the format.
     *
     * An exception of the implementation that isn't a [ServiceException] is thrown as it is.
     *
     * @throws ServiceException if there is no such call, the request isn't valid or the call fails
     */
    public suspend fun handle(
        context: C,
        call: String,
        format: Format,
        request: ByteArray,
    ): ByteArray

    /**
     * Gets the service with calls that block their thread, for what serves a [Service]. (ex: a
     * [LocalTransport])
     * - Interrupting the thread of a call cancels its coroutine.
     */
    public fun toBlocking(): Service<C> {
        val service: SuspendService<C> = this
        return object : Service<C> {

            override fun name(): String = service.name()

            override fun calls(): List<String> = service.calls()

            override fun handle(
                context: C,
                call: String,
                format: Format,
                request: ByteArray,
            ): ByteArray = runBlocking { service.handle(context, call, format, request) }
        }
    }
}
