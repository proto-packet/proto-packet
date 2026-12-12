package io.github.protopacket.jetty;

import io.github.protopacket.service.HttpRouter;
import io.github.protopacket.service.Service;

import org.eclipse.jetty.http.HttpHeader;
import org.eclipse.jetty.io.Content;
import org.eclipse.jetty.server.Handler;
import org.eclipse.jetty.server.Request;
import org.eclipse.jetty.server.Response;
import org.eclipse.jetty.util.Callback;

import java.io.IOException;
import java.nio.ByteBuffer;
import java.util.Objects;

/**
 * The Jetty handler of a service, with the routes of an {@link HttpRouter}.
 *
 * <ul>
 *   <li>It handles the paths of its service, which are in the context of the handler. (ex: {@code
 *       /services.Greeter/greet})
 *   <li>It leaves any other path to the next handler, so a {@code Handler.Sequence} serves many
 *       services.
 *   <li>The body of a request is read whole, once its call is authorized.
 * </ul>
 */
public final class ServiceHandler extends Handler.Abstract {

    /** The start of the path of each call. (ex: {@code /services.Greeter/}) */
    private final String prefix;

    /** The routes of the service, with the authorization of a request. */
    private final Route route;

    /**
     * Creates a new handler of a service without a context, which every call is authorized for.
     *
     * @param service the service
     */
    public ServiceHandler(Service<Void> service) {
        this(service, (String name, String call, Request request) -> null);
    }

    /**
     * Creates a new handler of a service, with the authorizer of its calls.
     *
     * @param <C> the type of the context of a call
     * @param service the service
     * @param authorizer the authorizer
     */
    public <C> ServiceHandler(Service<C> service, Authorizer<C> authorizer) {
        HttpRouter<C> router = new HttpRouter<>(service);
        String name = service.name();
        Objects.requireNonNull(authorizer);
        this.prefix = "/" + name + "/";
        this.route =
                (String path, Request request) ->
                        router.route(
                                request.getMethod(),
                                path,
                                request.getHttpURI().getQuery(),
                                request.getHeaders().get(HttpHeader.CONTENT_TYPE),
                                (String call) -> authorizer.authorize(name, call, request),
                                () -> Content.Source.asInputStream(request).readAllBytes());
    }

    /** The routes of a service, with the authorization of a request. */
    @FunctionalInterface
    private interface Route {

        /**
         * Routes a request.
         *
         * @param path the path of the request in its context
         * @param request the request
         * @return the response
         * @throws IOException if the body of the request can't be read
         */
        HttpRouter.Response route(String path, Request request) throws IOException;
    }

    @Override
    public boolean handle(Request request, Response response, Callback callback)
            throws IOException {
        String path = Request.getPathInContext(request);
        if (!path.startsWith(this.prefix)) {
            return false;
        }
        HttpRouter.Response routed = this.route.route(path, request);
        response.setStatus(routed.status());
        response.getHeaders().put(HttpHeader.CONTENT_TYPE, routed.contentType());
        response.write(true, ByteBuffer.wrap(routed.body()), callback);
        return true;
    }
}
