package io.github.protopacket;

/** An error encoding a value that has no encoding. */
public final class EncodeException extends RuntimeException {

    private static final long serialVersionUID = 1L;

    /** The reason. */
    private final Reason reason;

    /**
     * Creates a new encode exception.
     *
     * @param reason the reason
     */
    public EncodeException(Reason reason) {
        super(reason.message());
        this.reason = reason;
    }

    /**
     * Gets the reason.
     *
     * @return the reason
     */
    public Reason reason() {
        return this.reason;
    }

    /** The reason a value has no encoding. */
    public enum Reason {

        /** A value nests more than {@link Packet#MAX_NESTED_LEVELS} levels. */
        NESTED_TOO_DEEP("too many nested levels"),

        /** A char is not a Unicode scalar value. */
        INVALID_CHAR("invalid char"),

        /** A string has half of a surrogate pair, which UTF-8 can't hold. */
        INVALID_STRING("a string with half of a surrogate pair"),

        /** Two keys of a map, or two elements of a set, are equal in the order of their type. */
        REPEATED_KEY("a repeated key"),

        /** A decimal has more digits than its {@code fixed<P, S>}, before or after the point. */
        INVALID_FIXED("a decimal with more digits than its type"),

        /**
         * A value, or an end in it, is more than {@code u32::MAX} bytes, or a {@code bigint} is too
         * long for JSON.
         */
        TOO_LARGE("too large");

        /** The message. */
        private final String message;

        Reason(String message) {
            this.message = message;
        }

        /**
         * Gets the message.
         *
         * @return the message
         */
        public String message() {
            return this.message;
        }
    }
}
