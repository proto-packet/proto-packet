package io.github.protopacket.service;

/**
 * A transport of the calls of a client, which sends a call to its service and gets its response.
 *
 * <p>The request and the response are binary.
 */
@FunctionalInterface
public interface Transport {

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
}
