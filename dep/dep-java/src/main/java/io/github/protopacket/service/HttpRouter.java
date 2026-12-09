package io.github.protopacket.service;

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
 *   <li>A format that isn't supported is {@code 415 Unsupported Media Type}.
 *   <li>An error is its HTTP status, with its reason phrase and its message as the body.
 *   <li>An exception that isn't a {@link ServiceException} is logged, and is {@code 500 Internal
 *       Server Error} without its message.
 * </ul>
 */
public final class HttpRouter {

    /** The query parameter with the name of the format of a call. */
    private static final String FORMAT_PARAM = "fmt=";

    /** The media type of the body of an error. */
    private static final String ERROR_MEDIA_TYPE = "text/plain; charset=utf-8";

    /** The logger of the exceptions that aren't service exceptions. */
    private static final System.Logger LOGGER = System.getLogger(HttpRouter.class.getName());

    /** The service. */
    private final Service service;

    /** The start of the path of each call. (ex: {@code /services.Greeter/}) */
    private final String prefix;

    /**
     * Creates a new router of the routes of a service.
     *
     * @param service the service
     */
    public HttpRouter(Service service) {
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
    public record Response(int status, String contentType, byte[] body) {}

    /**
     * Gets the service.
     *
     * @return the service
     */
    public Service service() {
        return this.service;
    }

    /**
     * Routes an HTTP request to a call of the service.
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
        String call = path.startsWith(this.prefix) ? path.substring(this.prefix.length()) : null;
        if (call == null || !this.service.calls().contains(call)) {
            return error(ServiceErrorReason.NOT_FOUND, null);
        }
        if (!method.equals("POST")) {
            return error(ServiceErrorReason.METHOD_NOT_ALLOWED, null);
        }
        Optional<Format> format = format(query, contentType);
        if (format.isEmpty()) {
            return error(ServiceErrorReason.UNSUPPORTED_MEDIA_TYPE, null);
        }
        try {
            byte[] response = this.service.handle(call, format.get(), body);
            return new Response(200, format.get().mediaType(), response);
        } catch (ServiceException error) {
            return error(error.reason(), error.getMessage());
        } catch (Exception error) {
            LOGGER.log(Level.ERROR, "the call failed: " + path, error);
            return error(ServiceErrorReason.INTERNAL_SERVER_ERROR, null);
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
}
