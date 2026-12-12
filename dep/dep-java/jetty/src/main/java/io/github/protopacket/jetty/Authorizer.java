package io.github.protopacket.jetty;

import io.github.protopacket.service.ServiceException;

import org.eclipse.jetty.server.Request;

/**
 * An authorizer of the calls of a service, which gets the context of a call from its Jetty
 * request.
 *
 * <p>A {@link ServiceHandler} runs it before the request is read, so a call that isn't authorized
 * isn't decoded. An exception of it that isn't a {@link ServiceException} is logged, and is {@code
 * 500 Internal Server Error} without its message.
 *
 * @param <C> the type of the context
 */
@FunctionalInterface
public interface Authorizer<C> {

    /**
     * Authorizes a call of a service with its request.
     *
     * @param service the name of the service (ex: {@code services.Greeter})
     * @param call the name of the call
     * @param request the request, whose body isn't read
     * @return the context of the call
     * @throws ServiceException if the call isn't authorized (ex: {@code UNAUTHORIZED})
     */
    C authorize(String service, String call, Request request) throws ServiceException;
}
