package io.github.protopacket.codec;

import io.github.protopacket.EncodeException;
import io.github.protopacket.Writer;

import java.util.Arrays;

/**
 * The encoding of the values of a type, which a codec also decodes.
 *
 * <p>The builders and the bufs encode their values with encoders, whose values are any form of a
 * value of the type.
 *
 * @param <T> the type
 */
public interface Encoder<T> {

    /** The size of a type whose values are not all the same size. */
    int VARIABLE = -1;

    /** How an absent optional value of a type is encoded. */
    enum Absence {

        /** A presence byte of 0, then zeros or no bytes. A present value has a presence byte of 1. */
        PRESENCE_BYTE,

        /** The tag number 0 of an enum, which no case has. */
        ZERO_TAG,

        /** No bytes, which no variant is. */
        EMPTY
    }

    /**
     * Gets the size of every encoding, or {@link #VARIABLE}.
     *
     * @return the size
     */
    int size();

    /**
     * Gets how an absent optional value of the type is encoded, when it isn't a struct field.
     *
     * @return the absence
     */
    default Absence absence() {
        return Absence.PRESENCE_BYTE;
    }

    /**
     * Checks if a value is a bit, which lists and arrays store 8 to a byte.
     *
     * @return whether a value is a bit
     */
    default boolean isBit() {
        return false;
    }

    /**
     * Gets the bit of a value, if a value is a bit.
     *
     * @param value the value
     * @return the bit
     * @throws UnsupportedOperationException if a value is not a bit
     */
    default boolean toBit(T value) {
        throw new UnsupportedOperationException();
    }

    /**
     * Encodes the value.
     *
     * @param value the value
     * @param writer the writer
     */
    void encode(T value, Writer writer);

    /**
     * Gets the length of the encoding of the value.
     *
     * <p>The value is encoded to count its bytes, unless every encoding is the same size or the
     * type counts them without encoding.
     *
     * @param value the value
     * @return the length
     * @throws EncodeException if the value can't be encoded
     */
    default int encodedLength(T value) {
        int size = size();
        if (size != VARIABLE) {
            return size;
        }
        Writer writer = new Writer();
        encode(value, writer);
        return writer.length();
    }

    /**
     * Compares the encodings of two values by their unsigned bytes, with an encoding before the
     * ones it starts.
     *
     * <p>The values are encoded to compare them, unless the type compares them without encoding.
     *
     * @param a the first value
     * @param b the second value
     * @return the order of the encoding of {@code a} to the encoding of {@code b}
     * @throws EncodeException if a value can't be encoded
     */
    default int compareEncoded(T a, T b) {
        Writer writer = new Writer();
        encode(a, writer);
        byte[] encoded = writer.toByteArray();
        writer.clear();
        encode(b, writer);
        return Arrays.compareUnsigned(encoded, writer.toByteArray());
    }
}
