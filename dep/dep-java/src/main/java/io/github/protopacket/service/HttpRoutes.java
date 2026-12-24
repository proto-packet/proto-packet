package io.github.protopacket.service;

import java.lang.System.Logger.Level;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.Objects;
import java.util.Optional;

/**
 * The rules of the HTTP routes of a service, which every router of a service shares.
 *
 * <p>An {@link HttpRouter} has the rules, and serves a service with them.
 */
public final class HttpRoutes {

    /** The HTTP status code for a request body that exceeds the configured limit. */
    private static final int PAYLOAD_TOO_LARGE = 413;

    /** The query parameter with the name of the format of a call. */
    private static final String FORMAT_PARAM = "fmt=";

    /** The media type of the body of an error. */
    private static final String ERROR_MEDIA_TYPE = "text/plain; charset=utf-8";

    /** The logger of the exceptions that aren't service exceptions. */
    private static final System.Logger LOGGER = System.getLogger(HttpRouter.class.getName());

    /** The names of the calls. */
    private final List<String> calls;

    /** The start of the path of each call. (ex: {@code /services.Greeter/}) */
    private final String prefix;

    /**
     * Creates new routes of the calls of a service.
     *
     * @param service the name of the service
     * @param calls the names of the calls
     */
    public HttpRoutes(String service, List<String> calls) {
        this.calls = List.copyOf(calls);
        this.prefix = "/" + Objects.requireNonNull(service) + "/";
    }

    /**
     * Gets the name of the call of a path.
     *
     * @param path the path, which isn't decoded (ex: {@code /services.Greeter/greet})
     * @return the name, or empty if the service has no such call
     */
    public Optional<String> call(String path) {
        if (path == null || !path.startsWith(this.prefix)) {
            return Optional.empty();
        }
        String call = path.substring(this.prefix.length());
        return this.calls.contains(call) ? Optional.of(call) : Optional.empty();
    }

    /**
     * Gets the format of a call from the {@code fmt} parameter of its query, or from its content
     * type.
     *
     * @param query the query, or {@code null}
     * @param contentType the content type, or {@code null}
     * @return the format, or empty if it isn't supported
     */
    public static Optional<Format> format(String query, String contentType) {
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
     * Creates the response of a call.
     *
     * @param format the format
     * @param response the encoded response
     * @return the response
     */
    public static HttpRouter.Response success(Format format, byte[] response) {
        return new HttpRouter.Response(200, format.mediaType(), response);
    }

    /**
     * Creates the response of an error.
     *
     * @param reason the reason
     * @param message the message, or {@code null}
     * @return the response
     */
    public static HttpRouter.Response error(ServiceErrorReason reason, String message) {
        String body =
                message == null ? reason.reasonPhrase() : reason.reasonPhrase() + ": " + message;
        return new HttpRouter.Response(
                reason.statusCode(), ERROR_MEDIA_TYPE, body.getBytes(StandardCharsets.UTF_8));
    }

    /**
     * Creates the response of a request whose body exceeds the limit.
     *
     * @return the response
     */
    public static HttpRouter.Response payloadTooLarge() {
        return new HttpRouter.Response(
                PAYLOAD_TOO_LARGE,
                ERROR_MEDIA_TYPE,
                "Payload Too Large".getBytes(StandardCharsets.UTF_8));
    }

    /**
     * Creates the response of an exception of a call.
     *
     * <p>An exception that isn't a {@link ServiceException} is logged, and its message isn't in the
     * response.
     *
     * @param path the path of the call
     * @param error the exception
     * @return the response
     */
    public static HttpRouter.Response failed(String path, Exception error) {
        if (error instanceof ServiceException serviceError) {
            return error(serviceError.reason(), serviceError.getMessage());
        }
        LOGGER.log(Level.ERROR, "the call failed: " + path, error);
        return error(ServiceErrorReason.INTERNAL_SERVER_ERROR, null);
    }
}
