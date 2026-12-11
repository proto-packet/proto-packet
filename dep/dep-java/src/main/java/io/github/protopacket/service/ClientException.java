package io.github.protopacket.service;

import java.util.Objects;
import java.util.Optional;

/**
 * An error of a call of a client, with its kind.
 *
 * <p>It is shown as its kind and its message. (ex: {@code invalid response: not enough bytes}) An
 * error of the service is shown as the service exception.
 */
public final class ClientException extends Exception {

    private static final long serialVersionUID = 1L;

    /** The kind. */
    private final Kind kind;

    /**
     * Creates a new client exception of the error a service answered with.
     *
     * @param error the error of the service
     */
    public ClientException(ServiceException error) {
        super(error.getMessage(), error);
        this.kind = Kind.SERVICE;
    }

    /**
     * Creates a new client exception that isn't an error of the service.
     *
     * @param kind the kind
     * @param message the message (ex: {@code unexpected status: 418})
     * @param cause the cause, or {@code null}
     * @throws IllegalArgumentException if the kind is {@code SERVICE}, which has its own constructor
     */
    public ClientException(Kind kind, String message, Throwable cause) {
        super(message, cause);
        if (Objects.requireNonNull(kind) == Kind.SERVICE) {
            throw new IllegalArgumentException("a service error needs its service exception");
        }
        this.kind = kind;
    }

    /** The kind of an error of a call. */
    public enum Kind {

        /** The request can't be encoded. */
        INVALID_REQUEST,

        /** The call didn't reach the service, or its response didn't come back. */
        TRANSPORT,

        /** The service answered with an error. */
        SERVICE,

        /** The response can't be decoded. */
        INVALID_RESPONSE
    }

    /**
     * Gets the kind.
     *
     * @return the kind
     */
    public Kind kind() {
        return this.kind;
    }

    /**
     * Gets the error of the service, if the service answered with one.
     *
     * @return the error, or empty if the kind isn't {@code SERVICE}
     */
    public Optional<ServiceException> serviceException() {
        return this.kind == Kind.SERVICE
                ? Optional.of((ServiceException) getCause())
                : Optional.empty();
    }

    @Override
    public String toString() {
        return switch (this.kind) {
            case INVALID_REQUEST -> "invalid request: " + getMessage();
            case TRANSPORT -> "transport error: " + getMessage();
            case SERVICE -> getCause().toString();
            case INVALID_RESPONSE -> "invalid response: " + getMessage();
        };
    }
}
