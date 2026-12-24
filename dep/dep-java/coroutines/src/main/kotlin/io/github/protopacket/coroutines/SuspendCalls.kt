package io.github.protopacket.coroutines

import io.github.protopacket.service.ClientException
import io.github.protopacket.service.Transport
import kotlinx.coroutines.future.await

/** The calls of the generated `suspend` clients, which aren't an API. */
public object SuspendCalls {

    /**
     * Makes the [call] of the [service] with its encoded [request] through the [transport]. Gets
     * the encoded response.
     * - Cancelling the coroutine stops the call.
     *
     * @throws ClientException if the call fails
     */
    public suspend fun call(
        transport: Transport,
        service: String,
        call: String,
        request: ByteArray,
    ): ByteArray = transport.callAsync(service, call, request).await()
}
