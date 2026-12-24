package io.github.protopacket.service;

import io.github.protopacket.codec.AsyncCalls;

import java.util.concurrent.CompletableFuture;

/**
 * A transport of the calls of a client, which sends a call to its service and gets its response.
 *
 * <p>The request and the response are in the format of the transport.
 */
@FunctionalInterface
public interface Transport {

    /**
     * Gets the format of the requests and the responses, which is binary unless the transport says.
     *
     * @return the format
     */
    default Format format() {
        return Format.BINARY;
    }

    /**
     * Makes a call of a service with its request. (ex: {@code services.Greeter} and {@code greet})
     *
     * @param service the name of the service
     * @param call the name of the call
     * @param request the encoded request
     * @return the encoded response
     * @throws ClientException a {@code TRANSPORT} error if the call didn't reach the service or its
     *     response didn't come back, or a {@code SERVICE} error if the service answered with one
     */
    byte[] call(String service, String call, byte[] request) throws ClientException;

    /**
     * Makes a call of a service without blocking the thread that makes it.
     *
     * <p>It makes the call on a virtual thread, unless the transport has a call that blocks none.
     * Cancelling the future stops the call.
     *
     * @param service the name of the service
     * @param call the name of the call
     * @param request the encoded request
     * @return the future of the encoded response, which fails with the exception of {@link #call}
     */
    default CompletableFuture<byte[]> callAsync(String service, String call, byte[] request) {
        return AsyncCalls.run(() -> this.call(service, call, request));
    }
}
