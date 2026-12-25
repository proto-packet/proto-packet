package io.github.protopacket.service;

import com.sun.net.httpserver.HttpExchange;
import com.sun.net.httpserver.HttpHandler;

import java.io.IOException;
import java.net.URI;
import java.util.Objects;

/**
 * The handler of a service for the HTTP server of the JDK, with the routes of an {@link
 * HttpRouter}.
 *
 * <p>A server serves it at the path of the service. (ex: {@code
 * server.createContext("/services.Greeter/", handler)}) The body of a request is read whole, once
 * its call is authorized. The body of a refused call is read up to the limit and dropped, before
 * the response.
 */
public final class ServiceHttpHandler implements HttpHandler {

    /** The routes of the service, with the authorization of a request. */
    private final Route route;

    /** The maximum request body size in bytes. */
    private final int maxRequestBytes;

    /**
     * Creates a new handler of a service without a context, which every call is authorized for.
     *
     * @param service the service
     */
    public ServiceHttpHandler(Service<Void> service) {
        this(
                service,
                (String name, String call, HttpExchange exchange) -> null,
                HttpRouter.DEFAULT_MAX_REQUEST_BYTES);
    }

    /**
     * Creates a new handler of a service, with the authorizer of its calls.
     *
     * @param <C> the type of the context of a call
     * @param service the service
     * @param authorizer the authorizer
     */
    public <C> ServiceHttpHandler(Service<C> service, Authorizer<C> authorizer) {
        this(service, authorizer, HttpRouter.DEFAULT_MAX_REQUEST_BYTES);
    }

    /**
     * Creates a new handler of a service, with the authorizer of its calls and a request body
     * limit.
     *
     * @param <C> the type of the context of a call
     * @param service the service
     * @param authorizer the authorizer
     * @param maxRequestBytes the maximum request body size in bytes
     * @throws IllegalArgumentException if {@code maxRequestBytes} is negative
     */
    public <C> ServiceHttpHandler(
            Service<C> service, Authorizer<C> authorizer, int maxRequestBytes) {
        if (maxRequestBytes < 0) {
            throw new IllegalArgumentException("max request bytes must not be negative");
        }
        HttpRouter<C> router = new HttpRouter<>(service);
        String name = service.name();
        Objects.requireNonNull(authorizer);
        this.maxRequestBytes = maxRequestBytes;
        this.route =
                (HttpExchange exchange) -> {
                    URI uri = exchange.getRequestURI();
                    return router.route(
                            exchange.getRequestMethod(),
                            uri.getRawPath(),
                            uri.getRawQuery(),
                            exchange.getRequestHeaders().getFirst("Content-Type"),
                            (String call) -> authorizer.authorize(name, call, exchange),
                            () ->
                                    HttpRouter.readBody(
                                            exchange.getRequestBody(),
                                            exchange.getRequestHeaders().getFirst("Content-Length"),
                                            maxRequestBytes));
                };
    }

    /** The routes of a service, with the authorization of a request. */
    @FunctionalInterface
    private interface Route {

        /**
         * Routes the request of an exchange.
         *
         * @param exchange the exchange
         * @return the response
         * @throws IOException if the body of the request can't be read
         */
        HttpRouter.Response route(HttpExchange exchange) throws IOException;
    }

    @Override
    public void handle(HttpExchange exchange) throws IOException {
        try (exchange) {
            HttpRouter.Response response = this.route.route(exchange);
            HttpRouter.dropBody(
                    exchange.getRequestBody(),
                    exchange.getRequestHeaders().getFirst("Content-Length"),
                    this.maxRequestBytes);
            byte[] body = response.body();
            exchange.getResponseHeaders().set("Content-Type", response.contentType());
            String allow = response.allow();
            if (allow != null) {
                exchange.getResponseHeaders().set("Allow", allow);
            }
            exchange.sendResponseHeaders(response.status(), body.length == 0 ? -1 : body.length);
            if (body.length != 0) {
                exchange.getResponseBody().write(body);
            }
        }
    }
}
