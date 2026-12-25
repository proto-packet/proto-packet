package io.github.protopacket.service;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.Objects;
import java.util.Optional;

/**
 * The HTTP routes of a service, without a transport, so any HTTP server can serve it.
 *
 * <ul>
 *   <li>Each call is a {@code POST} to {@code /{name}/{call}}. (ex: {@code
 *       /services.Greeter/greet})
 *   <li>The request is the body, and so is the response.
 *   <li>The {@code fmt} query parameter is the format when it is given. (ex: {@code ?fmt=json})
 *   <li>Without it, the {@code Content-Type} of the request is the format, which is binary
 *       without either.
 *   <li>A call is authorized first, then a format that isn't supported is {@code 415 Unsupported
 *       Media Type}.
 *   <li>The body of a request is read once its call is authorized.
 *   <li>A server drops the body of a refused call with {@link #dropBody} before it responds.
 *   <li>An error is its HTTP status, with its reason phrase and its message as the body.
 *   <li>An exception that isn't a {@link ServiceException} is logged, and is {@code 500 Internal
 *       Server Error} without its message.
 * </ul>
 *
 * @param <C> the type of the context of a call
 */
public final class HttpRouter<C> {

    /** The default maximum request body size in bytes. */
    public static final int DEFAULT_MAX_REQUEST_BYTES = 2 * 1024 * 1024;

    /** The chunk size for streaming request bodies. */
    private static final int BUFFER_SIZE = 8 * 1024;

    /** The service. */
    private final Service<C> service;

    /** The routes of the service. */
    private final HttpRoutes routes;

    /**
     * Creates a new router of the routes of a service.
     *
     * @param service the service
     */
    public HttpRouter(Service<C> service) {
        this.service = Objects.requireNonNull(service);
        this.routes = new HttpRoutes(service.name(), service.calls());
    }

    /**
     * An HTTP response.
     *
     * @param status the status code
     * @param contentType the {@code Content-Type}
     * @param body the body
     */
    public record Response(int status, String contentType, byte[] body) {

        /**
         * Gets the value of the {@code Allow} header for this response, or {@code null} if none.
         *
         * @return {@code "POST"} for {@code 405 Method Not Allowed}, or {@code null}
         */
        public String allow() {
            return this.status == ServiceErrorReason.METHOD_NOT_ALLOWED.statusCode()
                    ? "POST"
                    : null;
        }
    }

    /** An exception thrown when a request body exceeds the configured byte limit. */
    public static final class PayloadTooLargeException extends IOException {

        private static final long serialVersionUID = 1L;

        /**
         * Creates a new exception for a request body exceeding {@code maxBytes}.
         *
         * @param maxBytes the byte limit
         */
        public PayloadTooLargeException(int maxBytes) {
            super("request exceeds limit of " + maxBytes + " bytes");
        }
    }

    /**
     * Reads a request body stream up to {@code maxBytes}.
     *
     * @param stream the request body stream
     * @param contentLength the {@code Content-Length} header value, or {@code null}
     * @param maxBytes the maximum allowed body size in bytes
     * @return the body bytes
     * @throws PayloadTooLargeException if the body exceeds {@code maxBytes}
     * @throws IOException if reading fails
     */
    public static byte[] readBody(InputStream stream, String contentLength, int maxBytes)
            throws IOException {
        if (maxBytes < 0) {
            throw new IllegalArgumentException("max request bytes must not be negative");
        }
        if (isTooLong(contentLength, maxBytes)) {
            throw new PayloadTooLargeException(maxBytes);
        }
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        byte[] buffer = new byte[BUFFER_SIZE];
        int total = 0;
        int read;
        while ((read = stream.read(buffer)) != -1) {
            if (read > maxBytes - total) {
                throw new PayloadTooLargeException(maxBytes);
            }
            out.write(buffer, 0, read);
            total += read;
        }
        return out.toByteArray();
    }

    /**
     * Reads and drops what is left of a request body stream, up to {@code maxBytes}.
     *
     * <p>A server closes the connection of a body that isn't read, and a client that is still
     * sending the body can get an error of its connection in place of the response.
     *
     * @param stream the request body stream
     * @param contentLength the {@code Content-Length} header value, or {@code null}
     * @param maxBytes the maximum allowed body size in bytes, and nothing of a longer body is read
     * @throws IOException if reading fails
     */
    public static void dropBody(InputStream stream, String contentLength, int maxBytes)
            throws IOException {
        if (isTooLong(contentLength, maxBytes)) {
            return;
        }
        byte[] buffer = new byte[BUFFER_SIZE];
        long left = maxBytes;
        int read;
        while (left >= 0 && (read = stream.read(buffer)) != -1) {
            left -= read;
        }
    }

    /**
     * Checks if a {@code Content-Length} is more than {@code maxBytes}.
     *
     * @param contentLength the {@code Content-Length} header value, or {@code null}
     * @param maxBytes the maximum allowed body size in bytes
     * @return {@code true} if it is, and {@code false} without a valid length
     */
    private static boolean isTooLong(String contentLength, int maxBytes) {
        if (contentLength == null) {
            return false;
        }
        try {
            return Long.parseLong(contentLength.trim()) > maxBytes;
        } catch (NumberFormatException ignored) {
            // the bytes are counted as they are read
            return false;
        }
    }

    /**
     * The authorization of a request, which gets the context of its call.
     *
     * @param <C> the type of the context
     */
    @FunctionalInterface
    public interface Authorization<C> {

        /**
         * Authorizes a call of the service with the request.
         *
         * @param call the name of the call
         * @return the context of the call
         * @throws ServiceException if the call isn't authorized (ex: {@code UNAUTHORIZED})
         */
        C authorize(String call) throws ServiceException;
    }

    /** The body of a request, which is read once its call is authorized. */
    @FunctionalInterface
    public interface RequestBody {

        /**
         * Reads the body.
         *
         * @return the body
         * @throws IOException if the body can't be read
         */
        byte[] read() throws IOException;
    }

    /**
     * The body of a request, whose reading throws only an {@code E}.
     *
     * @param <E> the type of the exception
     */
    @FunctionalInterface
    private interface Body<E extends Exception> {

        /**
         * Reads the body.
         *
         * @return the body
         * @throws E if the body can't be read
         * @throws PayloadTooLargeException if the body exceeds the configured limit
         */
        byte[] read() throws E, PayloadTooLargeException;
    }

    /**
     * Gets the service.
     *
     * @return the service
     */
    public Service<C> service() {
        return this.service;
    }

    /**
     * Routes an HTTP request to a call of the service, which every call is authorized for.
     *
     * <p>The context of the call is {@code null}, for a service without a context. (ex: a {@code
     * Service<Void>})
     *
     * @param method the method (ex: {@code POST})
     * @param path the path, which isn't decoded (ex: {@code /services.Greeter/greet})
     * @param query the query, which isn't decoded, without its {@code ?}, or {@code null}
     * @param contentType the {@code Content-Type} of the request, or {@code null}
     * @param body the body of the request
     * @return the response
     */
    public Response route(
            String method, String path, String query, String contentType, byte[] body) {
        return this.dispatch(method, path, query, contentType, (String call) -> null, () -> body);
    }

    /**
     * Routes an HTTP request to a call of the service, once the {@code authorization} authorizes
     * it.
     *
     * @param method the method (ex: {@code POST})
     * @param path the path, which isn't decoded (ex: {@code /services.Greeter/greet})
     * @param query the query, which isn't decoded, without its {@code ?}, or {@code null}
     * @param contentType the {@code Content-Type} of the request, or {@code null}
     * @param authorization the authorization of the request
     * @param body the body of the request
     * @return the response
     * @throws IOException if the body can't be read
     */
    public Response route(
            String method,
            String path,
            String query,
            String contentType,
            Authorization<C> authorization,
            RequestBody body)
            throws IOException {
        Objects.requireNonNull(authorization);
        return this.dispatch(method, path, query, contentType, authorization, body::read);
    }

    /**
     * Routes an HTTP request to a call of the service, once the {@code authorization} authorizes
     * it.
     *
     * @param <E> the type of the exception of the body
     * @param method the method
     * @param path the path
     * @param query the query, or {@code null}
     * @param contentType the {@code Content-Type} of the request, or {@code null}
     * @param authorization the authorization of the request
     * @param body the body of the request
     * @return the response
     * @throws E if the body can't be read
     */
    private <E extends Exception> Response dispatch(
            String method,
            String path,
            String query,
            String contentType,
            Authorization<C> authorization,
            Body<E> body)
            throws E {
        Optional<String> call = this.routes.call(path);
        if (call.isEmpty()) {
            return HttpRoutes.error(ServiceErrorReason.NOT_FOUND, null);
        }
        if (!method.equals("POST")) {
            return HttpRoutes.error(ServiceErrorReason.METHOD_NOT_ALLOWED, null);
        }
        C context;
        try {
            context = authorization.authorize(call.get());
        } catch (Exception error) {
            return HttpRoutes.failed(path, error);
        }
        Optional<Format> format = HttpRoutes.format(query, contentType);
        if (format.isEmpty()) {
            return HttpRoutes.error(ServiceErrorReason.UNSUPPORTED_MEDIA_TYPE, null);
        }
        byte[] request;
        try {
            request = body.read();
        } catch (PayloadTooLargeException error) {
            return HttpRoutes.payloadTooLarge();
        }
        try {
            byte[] response = this.service.handle(context, call.get(), format.get(), request);
            return HttpRoutes.success(format.get(), response);
        } catch (Exception error) {
            return HttpRoutes.failed(path, error);
        }
    }
}
