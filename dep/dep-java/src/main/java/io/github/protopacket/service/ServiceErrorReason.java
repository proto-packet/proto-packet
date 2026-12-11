package io.github.protopacket.service;

import java.util.Optional;

/** The reason for a service error, which is an HTTP status. */
public enum ServiceErrorReason {

    /** 400 Bad Request. */
    BAD_REQUEST(400, "Bad Request"),

    /** 401 Unauthorized. */
    UNAUTHORIZED(401, "Unauthorized"),

    /** 403 Forbidden. */
    FORBIDDEN(403, "Forbidden"),

    /** 404 Not Found. */
    NOT_FOUND(404, "Not Found"),

    /** 405 Method Not Allowed. */
    METHOD_NOT_ALLOWED(405, "Method Not Allowed"),

    /** 408 Request Timeout. */
    REQUEST_TIMEOUT(408, "Request Timeout"),

    /** 409 Conflict. */
    CONFLICT(409, "Conflict"),

    /** 415 Unsupported Media Type. */
    UNSUPPORTED_MEDIA_TYPE(415, "Unsupported Media Type"),

    /** 429 Too Many Requests. */
    TOO_MANY_REQUESTS(429, "Too Many Requests"),

    /** 500 Internal Server Error. */
    INTERNAL_SERVER_ERROR(500, "Internal Server Error"),

    /** 501 Not Implemented. */
    NOT_IMPLEMENTED(501, "Not Implemented"),

    /** 502 Bad Gateway. */
    BAD_GATEWAY(502, "Bad Gateway"),

    /** 503 Service Unavailable. */
    SERVICE_UNAVAILABLE(503, "Service Unavailable"),

    /** 504 Gateway Timeout. */
    GATEWAY_TIMEOUT(504, "Gateway Timeout");

    /** The HTTP status code. */
    private final int statusCode;

    /** The HTTP reason phrase. */
    private final String reasonPhrase;

    ServiceErrorReason(int statusCode, String reasonPhrase) {
        this.statusCode = statusCode;
        this.reasonPhrase = reasonPhrase;
    }

    /**
     * Gets the reason with an HTTP status code. (ex: {@code 404})
     *
     * @param statusCode the status code
     * @return the reason, or empty if no reason has the status code
     */
    public static Optional<ServiceErrorReason> fromStatusCode(int statusCode) {
        for (ServiceErrorReason reason : values()) {
            if (reason.statusCode == statusCode) {
                return Optional.of(reason);
            }
        }
        return Optional.empty();
    }

    /**
     * Gets the HTTP status code.
     *
     * @return the status code
     */
    public int statusCode() {
        return this.statusCode;
    }

    /**
     * Gets the HTTP reason phrase. (ex: {@code Not Found})
     *
     * @return the reason phrase
     */
    public String reasonPhrase() {
        return this.reasonPhrase;
    }

    /**
     * Gets the status code and the reason phrase. (ex: {@code 404 Not Found})
     *
     * @return the text
     */
    @Override
    public String toString() {
        return this.statusCode + " " + this.reasonPhrase;
    }
}
