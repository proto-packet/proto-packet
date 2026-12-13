package io.github.protopacket.service;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.lang.System.Logger.Level;
import java.nio.charset.StandardCharsets;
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

    /** The HTTP status code for a request body that exceeds the configured limit. */
    private static final int PAYLOAD_TOO_LARGE = 413;

    /** The chunk size for streaming request bodies. */
    private static final int BUFFER_SIZE = 8 * 1024;

    /** The query parameter with the name of the format of a call. */
    private static final String FORMAT_PARAM = "fmt=";

    /** The media type of the body of an error. */
    private static final String ERROR_MEDIA_TYPE = "text/plain; charset=utf-8";

    /** The logger of the exceptions that aren't service exceptions. */
    private static final System.Logger LOGGER = System.getLogger(HttpRouter.class.getName());

    /** The service. */
    private final Service<C> service;

    /** The start of the path of each call. (ex: {@code /services.Greeter/}) */
    private final String prefix;

    /**
     * Creates a new router of the routes of a service.
     *
     * @param service the service
     */
    public HttpRouter(Service<C> service) {
        this.service = Objects.requireNonNull(service);
        this.prefix = "/" + service.name() + "/";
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
        if (contentLength != null) {
            try {
                if (Long.parseLong(contentLength.trim()) > maxBytes) {
                    throw new PayloadTooLargeException(maxBytes);
                }
            } catch (NumberFormatException ignored) {
                // Fall back to counting bytes as they are read.
            }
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
        String call =
                path != null && path.startsWith(this.prefix)
                        ? path.substring(this.prefix.length())
                        : null;
        if (call == null || !this.service.calls().contains(call)) {
            return error(ServiceErrorReason.NOT_FOUND, null);
        }
        if (!method.equals("POST")) {
            return error(ServiceErrorReason.METHOD_NOT_ALLOWED, null);
        }
        C context;
        try {
            context = authorization.authorize(call);
        } catch (ServiceException error) {
            return error(error.reason(), error.getMessage());
        } catch (Exception error) {
            return failed(path, error);
        }
        Optional<Format> format = format(query, contentType);
        if (format.isEmpty()) {
            return error(ServiceErrorReason.UNSUPPORTED_MEDIA_TYPE, null);
        }
        byte[] request;
        try {
            request = body.read();
        } catch (PayloadTooLargeException error) {
            return new Response(
                    PAYLOAD_TOO_LARGE,
                    ERROR_MEDIA_TYPE,
                    "Payload Too Large".getBytes(StandardCharsets.UTF_8));
        }
        try {
            byte[] response = this.service.handle(context, call, format.get(), request);
            return new Response(200, format.get().mediaType(), response);
        } catch (ServiceException error) {
            return error(error.reason(), error.getMessage());
        } catch (Exception error) {
            return failed(path, error);
        }
    }

    /**
     * Gets the format of a call from the {@code fmt} parameter of its query, or from its content
     * type.
     *
     * @param query the query, or {@code null}
     * @param contentType the content type, or {@code null}
     * @return the format, or empty if it isn't supported
     */
    private static Optional<Format> format(String query, String contentType) {
        if (query != null) {
            for (String param : query.split("&", -1)) {
                if (param.startsWith(FORMAT_PARAM)) {
                    return Format.fromName(param.substring(FORMAT_PARAM.length()));
                }
            }
        }
        if (contentType == null) {
            return Optional.of(Format.BINARY);
        }
        int end = contentType.indexOf(';');
        String mediaType = end < 0 ? contentType : contentType.substring(0, end);
        if (!mediaType.chars().allMatch((int c) -> c < 0x80)) {
            return Optional.empty();
        }
        return Format.fromMediaType(mediaType);
    }

    /**
     * Creates the response of an error.
     *
     * @param reason the reason
     * @param message the message, or {@code null}
     * @return the response
     */
    private static Response error(ServiceErrorReason reason, String message) {
        String body =
                message == null ? reason.reasonPhrase() : reason.reasonPhrase() + ": " + message;
        return new Response(
                reason.statusCode(), ERROR_MEDIA_TYPE, body.getBytes(StandardCharsets.UTF_8));
    }

    /**
     * Logs an exception that isn't a service exception, and creates its response.
     *
     * @param path the path of the call
     * @param error the exception
     * @return the response
     */
    private static Response failed(String path, Exception error) {
        LOGGER.log(Level.ERROR, "the call failed: " + path, error);
        return error(ServiceErrorReason.INTERNAL_SERVER_ERROR, null);
    }
}
