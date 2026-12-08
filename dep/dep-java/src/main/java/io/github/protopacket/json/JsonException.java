package io.github.protopacket.json;

/**
 * An error reading JSON text, which is not valid JSON or not a value of its type.
 *
 * <p>The exception has no stack trace, since a reader of bad input throws it often.
 */
public final class JsonException extends Exception {

    private static final long serialVersionUID = 1L;

    /**
     * Creates a new JSON exception.
     *
     * @param message the message
     */
    public JsonException(String message) {
        super(message, null, false, false);
    }
}
