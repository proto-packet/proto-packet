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
 * its call is authorized.
 */
public final class ServiceHttpHandler implements HttpHandler {

    /** The routes of the service, with the authorization of a request. */
    private final Route route;

    /**
     * Creates a new handler of a service without a context, which every call is authorized for.
     *
     * @param service the service
     */
    public ServiceHttpHandler(Service<Void> service) {
        this(service, (String name, String call, HttpExchange exchange) -> null);
    }

    /**
     * Creates a new handler of a service, with the authorizer of its calls.
     *
     * @param <C> the type of the context of a call
     * @param service the service
     * @param authorizer the authorizer
     */
    public <C> ServiceHttpHandler(Service<C> service, Authorizer<C> authorizer) {
        HttpRouter<C> router = new HttpRouter<>(service);
        String name = service.name();
        Objects.requireNonNull(authorizer);
        this.route =
                (HttpExchange exchange) -> {
                    URI uri = exchange.getRequestURI();
                    return router.route(
                            exchange.getRequestMethod(),
                            uri.getRawPath(),
                            uri.getRawQuery(),
                            exchange.getRequestHeaders().getFirst("Content-Type"),
                            (String call) -> authorizer.authorize(name, call, exchange),
                            () -> exchange.getRequestBody().readAllBytes());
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
            byte[] body = response.body();
            exchange.getResponseHeaders().set("Content-Type", response.contentType());
            exchange.sendResponseHeaders(response.status(), body.length == 0 ? -1 : body.length);
            if (body.length != 0) {
                exchange.getResponseBody().write(body);
            }
        }
    }
}
