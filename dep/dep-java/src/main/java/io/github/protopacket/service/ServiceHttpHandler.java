package io.github.protopacket.service;

import com.sun.net.httpserver.HttpExchange;
import com.sun.net.httpserver.HttpHandler;

import java.io.IOException;
import java.net.URI;

/**
 * The handler of a service for the HTTP server of the JDK, with the routes of an {@link
 * HttpRouter}.
 *
 * <p>A server serves it at the path of the service. (ex: {@code
 * server.createContext("/services.Greeter/", handler)}) The body of a request is read whole.
 */
public final class ServiceHttpHandler implements HttpHandler {

    /** The routes of the service. */
    private final HttpRouter router;

    /**
     * Creates a new handler of a service.
     *
     * @param service the service
     */
    public ServiceHttpHandler(Service service) {
        this.router = new HttpRouter(service);
    }

    @Override
    public void handle(HttpExchange exchange) throws IOException {
        try (exchange) {
            byte[] request = exchange.getRequestBody().readAllBytes();
            URI uri = exchange.getRequestURI();
            HttpRouter.Response response =
                    this.router.route(
                            exchange.getRequestMethod(),
                            uri.getRawPath(),
                            uri.getRawQuery(),
                            exchange.getRequestHeaders().getFirst("Content-Type"),
                            request);
            byte[] body = response.body();
            exchange.getResponseHeaders().set("Content-Type", response.contentType());
            exchange.sendResponseHeaders(response.status(), body.length == 0 ? -1 : body.length);
            if (body.length != 0) {
                exchange.getResponseBody().write(body);
            }
        }
    }
}
