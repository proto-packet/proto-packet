package io.github.protopacket.service;

import java.util.List;

/**
 * A service that a transport can serve, which handles a call with its encoded request.
 *
 * <p>The generated code implements this with a class that holds an implementation of the interface
 * of a service. (ex: a {@code GreeterService} holds a {@code Greeter}) The request and the
 * response are encoded like any other value, with no length, or are in another {@link Format}.
 *
 * @param <C> the type of the context of a call, which the transport gives it (ex: the user who
 *     made it)
 */
public interface Service<C> {

    /**
     * Gets the name of the service, which is its mod path and its type name. (ex: {@code
     * services.Greeter})
     *
     * @return the name
     */
    String name();

    /**
     * Gets the names of the calls, in the order of the schema.
     *
     * @return the immutable names
     */
    List<String> calls();

    /**
     * Handles a call with its context and its request in a format.
     *
     * <p>An exception of the implementation that isn't a {@link ServiceException} is thrown as it
     * is.
     *
     * @param context the context of the call
     * @param call the name of the call
     * @param format the format of the request and the response
     * @param request the encoded request
     * @return the encoded response, in the format
     * @throws ServiceException if there is no such call, the request is not valid or the call
     *     fails
     */
    byte[] handle(C context, String call, Format format, byte[] request) throws ServiceException;
}
