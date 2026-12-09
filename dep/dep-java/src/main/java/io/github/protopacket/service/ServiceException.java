package io.github.protopacket.service;

import java.util.Objects;

/**
 * An error of a call of a service, with its reason and an optional message.
 *
 * <p>It is shown as its reason, with its message after a colon if it has one. (ex: {@code 400 Bad
 * Request: no name})
 */
public final class ServiceException extends Exception {

    private static final long serialVersionUID = 1L;

    /** The reason. */
    private final ServiceErrorReason reason;

    /**
     * Creates a new service exception without a message.
     *
     * @param reason the reason
     */
    public ServiceException(ServiceErrorReason reason) {
        this(reason, null);
    }

    /**
     * Creates a new service exception.
     *
     * @param reason the reason
     * @param message the message, which says more than the reason (ex: why a request is bad), or
     *     {@code null}
     */
    public ServiceException(ServiceErrorReason reason, String message) {
        super(message);
        this.reason = Objects.requireNonNull(reason);
    }

    /**
     * Gets the reason.
     *
     * @return the reason
     */
    public ServiceErrorReason reason() {
        return this.reason;
    }

    @Override
    public String toString() {
        String message = getMessage();
        return message == null ? this.reason.toString() : this.reason + ": " + message;
    }
}
