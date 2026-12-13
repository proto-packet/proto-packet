package io.github.protopacket;

/**
 * An error decoding an encoded value, which is not a valid encoding of its type.
 *
 * <p>The exception has no stack trace, since a reader of bad input throws it often.
 */
public final class DecodeException extends Exception {

    private static final long serialVersionUID = 1L;

    /** The reason. */
    private final Reason reason;

    /**
     * Creates a new decode exception.
     *
     * @param reason the reason
     */
    public DecodeException(Reason reason) {
        super(reason.message(), null, false, false);
        this.reason = reason;
    }

    /**
     * Creates a new decode exception with a message of its own.
     *
     * @param reason the reason
     * @param message the message
     */
    public DecodeException(Reason reason, String message) {
        super(message, null, false, false);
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

    /** The reason an encoding is not valid. */
    public enum Reason {

        /** There were not enough bytes. */
        TOO_SHORT("not enough bytes"),

        /** There were too many bytes. */
        TOO_LONG("too many bytes"),

        /** A value, or an end in it, is more than {@code u32::MAX} bytes. */
        TOO_LARGE("too large"),

        /** An unused bit is not 0, or a bitset doesn't end with its 1 bit. */
        INVALID_BIT_PADDING("invalid bit padding"),

        /** An end is before the start of its element, or past the bytes. */
        INVALID_END("invalid end"),

        /** A string is not valid UTF-8. */
        INVALID_UTF8("invalid UTF-8"),

        /** A char is not a Unicode scalar value. */
        INVALID_CHAR("invalid char"),

        /** A float is {@code -0.0}, or a NaN with the wrong bits. */
        INVALID_FLOAT("invalid float"),

        /** A {@code fixed<P, S>} has more than {@code P} digits. */
        INVALID_FIXED("invalid fixed"),

        /** A {@code bigint} has more bytes than the fewest of its integer. */
        INVALID_BIG_INT("invalid bigint"),

        /** A time of day is not less than a day. */
        INVALID_TIME_OF_DAY("invalid time of day"),

        /** An absent optional value is not zeros or not empty, or a presence byte is not 0 or 1. */
        INVALID_OPTIONAL("invalid optional"),

        /** A {@code bool} is not 0 or 1. */
        INVALID_BOOL("invalid bool"),

        /** The length of a list does not fit its elements, or its count is 0. */
        INVALID_LIST("invalid list"),

        /** The keys and the values of a map do not match, or its keys are not strictly increasing. */
        INVALID_MAP("invalid map"),

        /** The elements of a set are not strictly increasing. */
        INVALID_SET("invalid set"),

        /** A message has bytes but no fields, or its high tags are not strictly increasing from 65. */
        INVALID_MESSAGE("invalid message"),

        /** An enum is 0, which is never a tag number. */
        INVALID_ENUM("invalid enum"),

        /** The tag of a variant is 0, which is never a tag number. */
        INVALID_VARIANT("invalid variant"),

        /** A value nests more than {@link Packet#MAX_NESTED_LEVELS} levels. */
        NESTED_TOO_DEEP("too many nested levels");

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
