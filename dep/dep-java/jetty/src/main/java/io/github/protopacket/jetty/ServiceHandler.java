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
 *   <li>The body of a refused call is read up to the limit and dropped, before the response.
 * </ul>
 */
public final class ServiceHandler extends Handler.Abstract {

    /** The start of the path of each call. (ex: {@code /services.Greeter/}) */
    private final String prefix;

    /** The routes of the service, with the authorization of a request. */
    private final Route route;

    /** The maximum request body size in bytes. */
    private final int maxRequestBytes;

    /**
     * Creates a new handler of a service without a context, which every call is authorized for.
     *
     * @param service the service
     */
    public ServiceHandler(Service<Void> service) {
        this(
                service,
                (String name, String call, Request request) -> null,
                HttpRouter.DEFAULT_MAX_REQUEST_BYTES);
    }

    /**
     * Creates a new handler of a service, with the authorizer of its calls.
     *
     * @param <C> the type of the context of a call
     * @param service the service
     * @param authorizer the authorizer
     */
    public <C> ServiceHandler(Service<C> service, Authorizer<C> authorizer) {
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
    public <C> ServiceHandler(Service<C> service, Authorizer<C> authorizer, int maxRequestBytes) {
        if (maxRequestBytes < 0) {
            throw new IllegalArgumentException("max request bytes must not be negative");
        }
        HttpRouter<C> router = new HttpRouter<>(service);
        String name = service.name();
        Objects.requireNonNull(authorizer);
        this.prefix = "/" + name + "/";
        this.maxRequestBytes = maxRequestBytes;
        this.route =
                (String path, Request request) ->
                        router.route(
                                request.getMethod(),
                                path,
                                request.getHttpURI().getQuery(),
                                request.getHeaders().get(HttpHeader.CONTENT_TYPE),
                                (String call) -> authorizer.authorize(name, call, request),
                                () ->
                                        HttpRouter.readBody(
                                                Content.Source.asInputStream(request),
                                                request.getHeaders().get(HttpHeader.CONTENT_LENGTH),
                                                maxRequestBytes));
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
        String path = rawPathInContext(request);
        if (!path.startsWith(this.prefix)) {
            return false;
        }
        HttpRouter.Response routed = this.route.route(path, request);
        Runnable respond = () -> respond(request, response, callback, routed);
        // a client that expects 100 Continue hasn't sent the body
        if (request.getHeaders().contains(HttpHeader.EXPECT)
                || request.getLength() > this.maxRequestBytes) {
            respond.run();
        } else {
            dropBody(request, this.maxRequestBytes, respond);
        }
        return true;
    }

    /**
     * Reads and drops what is left of the body of a request, up to a limit, and then runs the
     * {@code next} step.
     *
     * <p>Jetty closes the connection of a body that isn't read, and a client that is still sending
     * the body can get an error of its connection in place of the response. No thread waits for the
     * body.
     *
     * @param request the request
     * @param limit the most bytes to read
     * @param next the next step
     */
    private static void dropBody(Request request, long limit, Runnable next) {
        long left = limit;
        boolean ended = false;
        while (left >= 0 && !ended) {
            Content.Chunk chunk = request.read();
            if (chunk == null) {
                long rest = left;
                request.demand(() -> dropBody(request, rest, next));
                return;
            }
            left -= chunk.remaining();
            ended = chunk.isLast() || Content.Chunk.isFailure(chunk);
            chunk.release();
        }
        next.run();
    }

    /**
     * Writes the response of a request.
     *
     * @param request the request
     * @param response the response to write
     * @param callback the callback that completes the request
     * @param routed the response of the call
     */
    private static void respond(
            Request request, Response response, Callback callback, HttpRouter.Response routed) {
        // the response has to say that the connection closes when a body is still on its way
        request.consumeAvailable();
        response.setStatus(routed.status());
        response.getHeaders().put(HttpHeader.CONTENT_TYPE, routed.contentType());
        String allow = routed.allow();
        if (allow != null) {
            response.getHeaders().put(HttpHeader.ALLOW, allow);
        }
        response.write(true, ByteBuffer.wrap(routed.body()), callback);
    }

    /**
     * Gets the raw undecoded request path relative to the current context.
     *
     * @param request the request
     * @return the raw path in context, or empty if it does not match the context
     */
    private static String rawPathInContext(Request request) {
        String rawPath = request.getHttpURI().getPath();
        if (rawPath == null) {
            return "";
        }
        String contextPath = request.getContext().getContextPath();
        if (contextPath == null || contextPath.isEmpty() || contextPath.equals("/")) {
            return rawPath;
        }
        if (rawPath.startsWith(contextPath)
                && (rawPath.length() == contextPath.length()
                        || rawPath.charAt(contextPath.length()) == '/')) {
            return rawPath.substring(contextPath.length());
        }
        return "";
    }
}
